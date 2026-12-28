//! Where the names of a drawing stand.
use crate::{
    doc::{Board, FAR, Kit, Name},
    sheet::{Lines, ends},
};

/// Left, top, right and bottom in cells.
type Area = [f64; 4];

/// Pairs that are looked at. A drawing that needs more is not one of a person,
/// and the rest of its names stay where they are.
const PATIENCE: usize = 100_000_000;
/// How many rows from its point a name may go: farther it seems to belong to
/// something else.
const ROWS: i32 = 2;

/// Half of the thickness of a line.
const THIN: f64 = 0.08;

fn meet(a: &Area, b: &Area) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

fn line([x, y]: [i32; 2], [to, down]: [i32; 2]) -> Area {
    let [x, y, to, down] = [x, y, to, down].map(f64::from);
    let (left, right) = (x.min(to), x.max(to));
    let (top, bottom) = (y.min(down), y.max(down));
    [left - THIN, top - THIN, right + THIN, bottom + THIN]
}

/// About as wide as the page writes it, in cells.
fn long(name: &str) -> f64 {
    let wide = |c: char| match c {
        _ if c.is_alphabetic() => 0.65,
        _ if c.is_numeric() => 0.5,
        _ => 0.3,
    };
    name.chars().map(wide).sum()
}

/// How far from the end of a leg the middle of a name is.
fn beside(name: &str) -> i32 {
    (long(name) / 2.0 + 0.4).ceil() as i32 + 1
}

/// The cells that a name takes with the digit beside it, as the page draws
/// them: `labelOf` there knows the same places.
fn label(name: &Name) -> Area {
    let [x, y] = name.at.map(f64::from);
    let [dx, dy] = name.shift.map(f64::from);
    let long = long(&name.name);
    let (left, right, y) = match (name.shift[0].signum(), name.shift[1]) {
        (-1, 0) => (x - 1.6 - long, x - 0.3, y),
        (1, 0) => (x + 0.3, x + 1.6 + long, y),
        _ => (x + dx - long / 2.0, x + dx + long / 2.0 + 1.3, y + dy),
    };
    [left, y - 0.5, right, y + 0.5]
}

/// What a name must cross on its way when it stands two rows from its point.
fn way(name: &Name) -> Option<Area> {
    let ([x, y], [dx, dy]) = (name.at, name.shift);
    let side = dy.signum();
    let near = [x, y + side];
    (dy.abs() > 1).then(|| line(near, [x + dx, y + dy]))
}

/// Places around a point, the nearest to the present one first.
fn places(name: &Name) -> Vec<[i32; 2]> {
    let [right, down] = name.shift;
    let k = beside(&name.name);
    let rows = (-ROWS..=ROWS).filter(|&dy| dy != 0);
    let mut all: Vec<_> = rows
        .flat_map(|dy| (-k - 1..=k + 1).map(move |dx| [dx, dy]))
        .chain([[-k, 0], [k, 0]])
        .collect();
    all.sort_by_key(|&[dx, dy]| {
        let far = (dx - right).abs() + (dy - down).abs();
        (far, dy.abs(), dy, -dx * right.signum())
    });
    all
}

struct Drawing {
    elements: Vec<Area>,
    /// Lines and legs with the number of the signal.
    lines: Vec<(Area, Option<usize>)>,
    names: Vec<Area>,
}

impl Drawing {
    fn new(board: &Board) -> (Self, Vec<usize>) {
        let kit = Kit::new(board);
        let signals = Lines::new(board, &kit);
        let wires = board.wires.iter().zip(&signals.wires);
        let wires = wires.map(|(&[a, b, c, d], &of)| (line([a, b], [c, d]), Some(of)));
        let mut all = Self {
            elements: vec![],
            lines: wires.collect(),
            names: board.names.iter().map(label).collect(),
        };
        for (item, legs) in board.elements.iter().zip(&signals.legs) {
            let Some(shape) = kit.get(&item.part).map(|e| &e.shape) else {
                continue;
            };
            let ([x, y], [w, h]) = (item.at, shape.size);
            all.elements.push([x, y, x + w, y + h].map(f64::from));
            for (end, &of) in ends(shape, item.at).zip(legs) {
                let side = if end[0] < x { x } else { x + w };
                all.lines.push((line(end, [side, end[1]]), of));
            }
        }
        (all, signals.names)
    }

    /// Whether the name `i` would lie on something there. Lines of its own
    /// signal do not count where its author has put it.
    fn covered(&self, i: usize, name: &Name, own: Option<usize>) -> bool {
        let (label, way) = (label(name), way(name).filter(|_| own.is_none()));
        let on = |a: &Area| meet(&label, a) || way.is_some_and(|w| meet(&w, a));
        let foreign = |of: &Option<usize>| own.is_none() || *of != own;
        self.elements.iter().any(on)
            || self.lines.iter().any(|(a, of)| foreign(of) && on(a))
            || self.names.iter().enumerate().any(|(k, a)| k != i && on(a))
    }
}

/// Names that lie on an element, on another name or on a line of another signal
/// go to the nearest free place around their points. One that finds none stays.
///
/// A place that is free for one name is off all others, so each turn leaves
/// fewer of them covered, and a drawing that was settled does not change.
pub fn settle(board: &mut Board) {
    // Numbers that are too large do not add up. The page refuses them later.
    let mut sizes = board.library.iter().flat_map(|o| o.shape.size);
    if board.validate().is_err() || !sizes.all(|n| (0..=FAR).contains(&n)) {
        return;
    }
    let (mut drawing, signals) = Drawing::new(board);
    let pairs = drawing.elements.len() + drawing.lines.len() + drawing.names.len();
    let mut patience = PATIENCE;
    let mut spent = |places: usize| {
        patience = patience.saturating_sub(places.saturating_mul(pairs));
        patience == 0
    };
    let mut moved = true;
    while std::mem::take(&mut moved) {
        for (i, &own) in signals.iter().enumerate() {
            let mut name = board.names[i].clone();
            if spent(1) {
                return;
            }
            if !drawing.covered(i, &name, Some(own)) {
                continue;
            }
            let places = places(&name);
            if spent(places.len()) {
                return;
            }
            let free = places.into_iter().find(|&place| {
                name.shift = place;
                !drawing.covered(i, &name, None)
            });
            if free.is_some() {
                drawing.names[i] = label(&name);
                board.names[i] = name;
                moved = true;
            }
        }
    }
}
