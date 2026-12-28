//! A drawn circuit as an element for other circuits.
use crate::{
    doc::{Board, Body, Kit, Own},
    model::IN,
    sheet::Lines,
};
use compguru_afdk::file::{Leg, Model, Shape};
use serde::Serialize;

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
    let kit = Kit::new(board);
    let lines = Lines::new(board, &kit);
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
    for (line, clocks) in clocks(board, &kit, &lines).iter().enumerate() {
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

/// `legs` are the signals that others may connect to.
pub fn element(board: &Board, key: &str, name: &str, legs: &[String]) -> Own {
    let all = signals(board);
    let side = |input: bool| -> Vec<Leg> {
        let names = legs.iter().filter(|name| {
            let mut found = all.iter().filter(|s| s.name == **name);
            found.any(|s| s.input == input)
        });
        let leg = |(i, name): (usize, &String)| Leg {
            label: name.clone(),
            row: (i + 1).min(255) as u8,
            ..Default::default()
        };
        names.enumerate().map(leg).collect()
    };
    let (left, right) = (side(true), side(false));
    let long = |legs: &[Leg]| legs.iter().map(|l| l.label.chars().count()).max();
    let longest = long(&left).max(long(&right)).unwrap_or(1);
    // Two characters of a label take about one and a half cells.
    let column = (longest * 3).div_ceil(4).max(2) as i32;
    let title = (name.chars().count() * 3).div_ceil(4).max(2) as i32;
    let rows = left.len().max(right.len()) as i32;
    let kit = Kit::new(board);
    let lines = Lines::new(board, &kit);
    let clocks = clocks(board, &kit, &lines);
    let given = lines.signals(board).into_iter();
    let outside: Vec<usize> = given
        .filter(|(name, _)| legs.iter().any(|l| l == name))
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
        legs: vec![],
        shape: Shape {
            left,
            right,
            fields: 2,
            column,
            size: [2 * column + title, (rows + 1).max(2)],
            title: name.into(),
            at: [1, 1],
            ..Default::default()
        },
        body: Body::Board(Box::new(board)),
    }
}
