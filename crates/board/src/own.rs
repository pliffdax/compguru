//! A drawn circuit as an element for other circuits.
use crate::{
    doc::{Board, Body, Kit, Own},
    model::IN,
    sheet::Lines,
};
use compguru_afdk::file::{Leg, Model, Shape};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct Signal {
    pub name: String,
    pub input: bool,
    /// Whether it becomes a leg if the person does not say otherwise.
    pub leg: bool,
}

/// For each line, the generators behind it if nothing else drives it and
/// they drive nothing else. Such a signal can come from outside instead. One
/// that is called 0 or 1 is a constant.
fn clocks(board: &Board, kit: &Kit, lines: &Lines) -> Vec<Vec<usize>> {
    let mut all = vec![vec![]; lines.count];
    let mut other = vec![false; lines.count];
    for (i, (item, legs)) in board.elements.iter().zip(&lines.legs).enumerate() {
        let Some(e) = kit.get(&item.part) else {
            continue;
        };
        let out = |(leg, line): (usize, &Option<usize>)| {
            line.filter(|_| crate::sheet::kind(&e.model, leg + 1) & 4 != 0)
        };
        let driven: Vec<usize> = legs.iter().enumerate().filter_map(out).collect();
        match (&e.model, &driven[..]) {
            (Model::Generator { .. }, &[line]) => all[line].push(i),
            _ => driven.iter().for_each(|&line| other[line] = true),
        }
    }
    for (name, line) in lines.signals(board) {
        other[line] |= matches!(name, "0" | "1");
    }
    for (clocks, other) in all.iter_mut().zip(other) {
        if other {
            clocks.clear();
        }
    }
    all
}

/// The named signals of a circuit from the top to the bottom. Those that only
/// lead from one element to another stay inside.
pub fn signals(board: &Board) -> Vec<Signal> {
    signals_of(board, &Kit::new(board))
}

/// The same when the elements are known already.
pub(crate) fn signals_of(board: &Board, kit: &Kit) -> Vec<Signal> {
    let lines = Lines::new(board, kit);
    let mut driven = vec![false; lines.count];
    let mut read = vec![false; lines.count];
    for (item, legs) in board.elements.iter().zip(&lines.legs) {
        let Some(e) = kit.get(&item.part) else {
            continue;
        };
        for (i, line) in legs.iter().enumerate() {
            let Some(line) = *line else { continue };
            let kind = crate::sheet::kind(&e.model, i + 1);
            driven[line] |= kind & 4 != 0;
            read[line] |= kind & 6 == IN;
        }
    }
    // A clock belongs to the circuit around an element.
    for (line, clocks) in clocks(board, kit, &lines).iter().enumerate() {
        driven[line] &= clocks.is_empty();
    }
    let mut all: Vec<_> = lines
        .signals(board)
        .into_iter()
        .map(|(name, line)| {
            let at = board.names.iter().filter(|n| n.name == name).map(|n| n.at);
            (at.map(|[x, y]| [y, x]).min(), name, line)
        })
        .collect();
    all.sort();
    let ends = all.iter().any(|(_, _, l)| driven[*l] && !read[*l]);
    let one = |&(_, name, line): &(_, &str, usize)| Signal {
        name: name.into(),
        input: !driven[line],
        leg: !driven[line] || !read[line] || !ends,
    };
    all.iter().map(one).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
}

/// How a leg is drawn, where it is not as usual.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    /// Inputs stand on the left and outputs on the right.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    /// Free rows above it.
    #[serde(skip_serializing_if = "none")]
    pub gap: u8,
    /// A line above it, and what is written under this line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// Neither of these two changes what the leg does.
    #[serde(skip_serializing_if = "none")]
    pub circle: bool,
    #[serde(skip_serializing_if = "none")]
    pub slash: bool,
}

fn none<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// The last row that a leg can have: AFDK keeps it in one byte.
const LAST: usize = 255;

/// The legs of one side from the top to the bottom, and the lines between them.
fn side(legs: &[&(String, Look)]) -> (Vec<Leg>, Vec<(String, u8)>) {
    let (mut all, mut lines) = (vec![], vec![]);
    let mut row = 1;
    for (name, look) in legs {
        row += usize::from(look.gap);
        if let Some(text) = &look.line {
            lines.push((text.clone(), row.min(LAST) as u8));
            row += 1;
        }
        all.push(Leg {
            label: name.clone(),
            row: row.min(LAST) as u8,
            spare: 0,
            circle: look.circle.into(),
            slash: look.slash.into(),
        });
        row += 1;
    }
    (all, lines)
}

/// Whether every leg gets a row of its own.
pub fn fits(legs: &[(String, Look)]) -> bool {
    let rows =
        |(_, look): &(String, Look)| 1 + usize::from(look.gap) + usize::from(look.line.is_some());
    legs.iter().map(rows).sum::<usize>() <= LAST
}

/// `legs` are the signals that others may connect to.
pub fn element(board: &Board, key: &str, name: &str, legs: &[String]) -> Own {
    let plain = legs.iter().map(|l| (l.clone(), Look::default()));
    drawn(board, key, name, name, &plain.collect::<Vec<_>>())
}

/// The same with a look and a title of one's choice.
pub fn drawn(board: &Board, key: &str, name: &str, title: &str, legs: &[(String, Look)]) -> Own {
    let all = signals(board);
    let of = |which: Side| {
        let here = |(name, look): &&(String, Look)| {
            let found = all.iter().find(|s| s.name == *name);
            let usual = |s: &Signal| if s.input { Side::Left } else { Side::Right };
            found.is_some_and(|s| look.side.unwrap_or(usual(s)) == which)
        };
        side(&legs.iter().filter(here).collect::<Vec<_>>())
    };
    let ((left, left_lines), (right, right_lines)) = (of(Side::Left), of(Side::Right));
    let long = |legs: &[Leg]| legs.iter().map(|l| l.label.chars().count()).max();
    let longest = long(&left).max(long(&right)).unwrap_or(1);
    // Two characters of a label take about one and a half cells.
    let column = (longest * 3).div_ceil(4).max(2) as i32;
    // So does the sign of a group beside it.
    let signs = left_lines.iter().chain(&right_lines);
    let sign = signs.map(|(text, _)| text.chars().count()).max();
    let middle = title.chars().count().max(sign.unwrap_or(0));
    let middle = (middle * 3).div_ceil(4).max(2) as i32;
    let last = left.iter().chain(&right).map(|l| i32::from(l.row)).max();
    let rows = last.unwrap_or(0);
    let kit = Kit::new(board);
    let lines = Lines::new(board, &kit);
    let clocks = clocks(board, &kit, &lines);
    let given = lines.signals(board).into_iter();
    let outside: Vec<usize> = given
        .filter(|(name, _)| legs.iter().any(|l| l.0 == *name))
        .flat_map(|(_, line)| clocks[line].iter().copied())
        .collect();
    let inside = board.elements.iter().enumerate();
    let board = Board {
        elements: inside
            .filter(|(i, _)| !outside.contains(i))
            .map(|(_, e)| e.clone())
            .collect(),
        presses: vec![],
        table: vec![],
        diagram: vec![],
        time: 0.0,
        spread: 0.0,
        load: 0,
        ..board.clone()
    };
    Own {
        key: key.into(),
        name: name.into(),
        part: None,
        edition: 0,
        note: String::new(),
        folder: vec![],
        legs: vec![],
        shape: Shape {
            left,
            right,
            left_lines,
            right_lines,
            fields: 2,
            column,
            size: [2 * column + middle, (rows + 1).max(2)],
            title: title.into(),
            at: [1, 1],
            ..Default::default()
        },
        body: Body::Board(Box::new(board)),
    }
}
