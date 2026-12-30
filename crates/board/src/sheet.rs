//! What a drawing connects.
use crate::{
    doc::{Board, Item, Kit},
    model::{IN, OUT},
};
use compguru_afdk::file::{Element, Model, Net, Params, Pin, Placed, Shape};
use std::collections::HashMap;

/// Where the legs of an element end, in the order of their numbers.
pub fn ends(shape: &Shape, [x, y]: [i32; 2]) -> impl Iterator<Item = [i32; 2]> {
    let left = shape
        .left
        .iter()
        .map(move |l| [x - 1, y + i32::from(l.row)]);
    let side = x + shape.size[0] + 1;
    let right = shape.right.iter();
    left.chain(right.map(move |l| [side, y + i32::from(l.row)]))
}

/// Whether two elements look the same and have the same legs.
pub fn alike(a: &Shape, b: &Shape) -> bool {
    let legs = |s: &Shape| {
        let all = s.left.iter().chain(&s.right);
        all.map(|l| (l.label.clone(), l.row)).collect::<Vec<_>>()
    };
    a.size == b.size && a.left.len() == b.left.len() && legs(a) == legs(b)
}

/// The lines of a circuit, numbered from 0.
#[derive(Debug, Default)]
pub struct Lines {
    pub count: usize,
    /// For each element the line at each leg. A free leg has none.
    pub legs: Vec<Vec<Option<usize>>>,
    pub wires: Vec<usize>,
    pub names: Vec<usize>,
}

#[derive(Default)]
struct Groups {
    parent: Vec<usize>,
    points: HashMap<[i32; 2], usize>,
}

impl Groups {
    fn new_one(&mut self) -> usize {
        self.parent.push(self.parent.len());
        self.parent.len() - 1
    }

    fn at(&mut self, point: [i32; 2]) -> usize {
        if let Some(&g) = self.points.get(&point) {
            return g;
        }
        let g = self.new_one();
        self.points.insert(point, g);
        g
    }

    fn root(&mut self, mut g: usize) -> usize {
        while self.parent[g] != g {
            self.parent[g] = self.parent[self.parent[g]];
            g = self.parent[g];
        }
        g
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        self.parent[a.max(b)] = a.min(b);
    }
}

impl Lines {
    /// Ends that share a cell are joined, and so are equal names.
    pub fn new(board: &Board, kit: &Kit) -> Self {
        let mut g = Groups::default();
        let mut named: HashMap<&str, usize> = HashMap::new();
        for &[a, b, c, d] in &board.wires {
            let (from, to) = (g.at([a, b]), g.at([c, d]));
            g.join(from, to);
        }
        for n in &board.names {
            let at = g.at(n.at);
            let first = *named.entry(&n.name).or_insert(at);
            g.join(first, at);
        }
        let mut touched: HashMap<[i32; 2], usize> = HashMap::new();
        let legs: Vec<Vec<[i32; 2]>> = board
            .elements
            .iter()
            .map(|e| {
                let shape = kit.get(&e.part).map(|k| &k.shape);
                shape.map_or(vec![], |s| ends(s, e.at).collect())
            })
            .collect();
        for &point in legs.iter().flatten() {
            *touched.entry(point).or_default() += 1;
        }
        let mut numbers: HashMap<usize, usize> = HashMap::new();
        let mut number = |g: &mut Groups, at: usize| {
            let root = g.root(at);
            let next = numbers.len();
            *numbers.entry(root).or_insert(next)
        };
        let mut lines = Self::default();
        for &[a, b, ..] in &board.wires {
            let at = g.at([a, b]);
            lines.wires.push(number(&mut g, at));
        }
        for n in &board.names {
            let at = g.at(n.at);
            lines.names.push(number(&mut g, at));
        }
        for legs in legs {
            let line = |point: [i32; 2]| {
                let free = !g.points.contains_key(&point) && touched[&point] < 2;
                (!free).then(|| {
                    let at = g.at(point);
                    number(&mut g, at)
                })
            };
            lines.legs.push(legs.into_iter().map(line).collect());
        }
        lines.count = numbers.len();
        lines
    }

    /// Names in the order they were given, each once, and their lines.
    pub fn signals<'a>(&self, board: &'a Board) -> Vec<(&'a str, usize)> {
        let mut all: Vec<(&str, usize)> = vec![];
        for (n, &line) in board.names.iter().zip(&self.names) {
            if !n.name.is_empty() && all.iter().all(|a| a.0 != n.name) {
                all.push((&n.name, line));
            }
        }
        all
    }
}

/// The lines as a project keeps them. The first ones belong to the pins, and
/// pins that say how they work get it from the elements.
pub fn nets(board: &Board, kit: &Kit, mut pins: Vec<Pin>) -> Model {
    let lines = Lines::new(board, kit);
    let signals = lines.signals(board);
    let mut of: Vec<Option<usize>> = vec![None; lines.count];
    let mut nets = vec![];
    for (i, pin) in pins.iter().enumerate() {
        nets.push(Net {
            pin: i as u8 + 1,
            ..Default::default()
        });
        if let Some((_, line)) = signals.iter().find(|s| s.0 == pin.name) {
            of[*line].get_or_insert(i);
        }
    }
    let mut elements = vec![];
    let mut kinds = vec![vec![]; pins.len()];
    let mut inner: Vec<Net> = vec![Net::default(); lines.count];
    for (item, legs) in board.elements.iter().zip(&lines.legs) {
        let (Some(part), Some(element)) = (kit.part(&item.part), kit.get(&item.part)) else {
            continue;
        };
        elements.push(Placed {
            part,
            inverted: item.flags(element),
            params: item.params(element),
        });
        for (leg, line) in legs.iter().enumerate() {
            let Some(line) = *line else { continue };
            let end = [elements.len() as i32, leg as i32 + 1];
            match of[line] {
                Some(pin) => {
                    nets[pin].ends.push(end);
                    kinds[pin].push(kind(&element.model, leg + 1));
                }
                None => inner[line].ends.push(end),
            }
        }
    }
    for (pin, kinds) in pins.iter_mut().zip(kinds) {
        if pin.kind == 0 {
            let all = kinds.iter().fold(0, |a, k| a | k & 6);
            let sure = all & 4 != 0 && kinds.iter().any(|k| k & 5 == 4);
            let maybe = !kinds.is_empty() && kinds.iter().all(|k| k & 1 != 0);
            pin.kind = match all {
                _ if sure => OUT,
                0 => IN,
                all => all | u8::from(maybe),
            };
        }
    }
    let inner = inner.into_iter().filter(|n| n.ends.len() > 1);
    nets.extend(inner.map(|n| Net { inner: 1, ..n }));
    Model::Net {
        nets,
        elements,
        pins,
        spare: 1,
    }
}

/// The kind of the pin that a leg belongs to.
pub(crate) fn kind(model: &Model, leg: usize) -> u8 {
    let (Model::Net { pins, .. }
    | Model::Gate { pins, .. }
    | Model::Automaton { pins, .. }
    | Model::Register { pins, .. }
    | Model::Generator { pins, .. }
    | Model::Memory { pins, .. }
    | Model::Matrix { pins, .. }) = model;
    let of = |p: &&Pin| {
        let first = usize::from(p.leg);
        (first..first + usize::from(p.width)).contains(&leg)
    };
    pins.iter().find(of).map_or(IN, |p| p.kind)
}

/// A circuit as an element: its signals are the legs with the same names.
pub fn element(board: &Board, kit: &Kit, shape: &Shape) -> Model {
    let signals = crate::own::signals_of(board, kit);
    let left = shape.left.len();
    let legs = shape.left.iter().chain(&shape.right).enumerate();
    // Any leg can stand on any side.
    let input = |i: usize, name: &str| {
        let signal = signals.iter().find(|s| s.name == name);
        signal.map_or(i < left, |s| s.input)
    };
    let pins = legs.map(|(i, leg)| Pin {
        width: 1,
        kind: if input(i, &leg.label) { IN } else { OUT },
        inverted: 0,
        shown: 1,
        leg: i as u8 + 1,
        name: leg.label.clone(),
    });
    let mut model = nets(board, kit, pins.collect());
    if let Model::Net { spare, .. } = &mut model {
        *spare = 0;
    }
    model
}

/// An element with the numbers it has on this sheet.
#[derive(Debug)]
pub struct Numbers<'a> {
    pub element: &'a Element,
    pub params: Params,
    pub inverted: Vec<u8>,
}

pub fn numbers<'a>(board: &Board, kit: &'a Kit) -> Vec<Option<Numbers<'a>>> {
    let one = |item: &Item| {
        let element = kit.get(&item.part)?;
        Some(Numbers {
            element,
            params: item.params(element),
            inverted: item.flags(element),
        })
    };
    board.elements.iter().map(one).collect()
}
