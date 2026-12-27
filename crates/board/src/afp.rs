//! Projects and libraries of AFDK as circuits on our sheet.
use crate::{
    doc::{Board, Body, Item, Name, Own, Press, Products, unpack},
    library, model,
};
use compguru_afdk::{
    File, Result, fail,
    file::{Content, Element, Model, Params, Part, Shape},
};
use std::collections::HashMap;

/// Delays there differ from the round number by up to this share by chance.
const CHANCE: f64 = 0.002;

fn same(a: &Shape, b: &Shape) -> bool {
    let legs = |s: &Shape| {
        let all = s.left.iter().chain(&s.right);
        all.map(|l| (l.label.clone(), l.row)).collect::<Vec<_>>()
    };
    a.size == b.size && a.left.len() == b.left.len() && legs(a) == legs(b)
}

/// The key of a standard element. Other editions of the library use the same
/// numbers for elements of other sizes.
fn known(part: Part, shape: &Shape) -> Option<String> {
    let standard = library::by_part(part)?;
    same(&standard.element.shape, shape).then(|| standard.key.into())
}

fn number(v: f32) -> f64 {
    let v = f64::from(v);
    let round = (v * 100.0).round() / 100.0;
    if (v - round).abs() <= CHANCE * v {
        round
    } else {
        (v * 1e6).round() / 1e6
    }
}

/// What AFDK reads from a RAM that nobody has written: ones everywhere.
fn unwritten(shape: &Shape) -> Vec<u32> {
    match model::understand(shape) {
        Some(Model::Memory { flags, .. }) => {
            let ones = u32::MAX.checked_shr(32 - u32::from(flags[2]).min(32));
            vec![ones.unwrap_or(0); 1 << flags[1].min(15)]
        }
        _ => vec![],
    }
}

/// Numbers that are not those of a new element.
fn changed(item: &mut Item, params: &Params, shape: &Shape) {
    let delays: &[f32] = match params {
        Params::Net(d) => std::slice::from_ref(d),
        Params::Gate(d) | Params::Automaton(d) => d,
        Params::Register(d) => d,
        Params::Generator(waves) => {
            item.waves = waves.iter().rev().map(|w| w.map(number)).collect();
            &[]
        }
        Params::Memory(contents, d) => {
            item.words = contents.as_ref().map_or_else(|| unwritten(shape), unpack);
            d
        }
        Params::Matrix {
            delays,
            size,
            links,
        } => {
            item.products = Some(Products::read(*size, links));
            delays
        }
    };
    item.delays = delays.iter().map(|&d| number(d)).collect();
    if item.delays.iter().all(|&d| d == 1.0) {
        item.delays.clear();
    }
}

/// The circuit of a project with the layout of its author.
pub fn read(file: &File) -> Result<Board> {
    let Content::Element(e) = &file.item.content else {
        return fail("afdk_library", "");
    };
    let mut board = drawing(e)?;
    let Some(views) = &file.views else {
        return Ok(board);
    };
    let Model::Net { pins, .. } = &e.model else {
        return fail("afdk_library", "");
    };
    // A column may join several signals or show one that is not there now.
    let drawn = |name: &str| board.names.iter().any(|n| n.name == name);
    let columns = views.columns.iter().filter(|c| drawn(&c.name));
    board.table = columns.map(|c| c.name.clone()).collect();
    let pin = |row: &[u8; 2]| {
        let pin = usize::from(row[0]).checked_sub(1).and_then(|i| pins.get(i));
        let name = pin.map_or("", |p| &p.name);
        if drawn(name) {
            name.into()
        } else {
            String::new()
        }
    };
    board.diagram = views.diagram.iter().map(pin).collect();
    // The first row holds the values of the moment when it was saved.
    if let Some(now) = views.rows.first() {
        for (c, v) in views.columns.iter().zip(now) {
            let input = pins.iter().any(|p| p.name == c.name && p.kind == 2);
            if input && *v == 0 {
                board.presses.push(Press {
                    at: 0.0,
                    signal: c.name.clone(),
                    value: false,
                });
            }
        }
    }
    Ok(board)
}

fn drawing(e: &Element) -> Result<Board> {
    let Model::Net { elements, .. } = &e.model else {
        return fail("afdk_library", "");
    };
    if elements.len() != e.symbols.len() {
        return fail("afdk_damaged", "");
    }
    let mut board = Board::default();
    let mut keys: HashMap<Part, Vec<(Shape, String)>> = HashMap::new();
    for (symbol, placed) in e.symbols.iter().zip(elements) {
        let shapes = keys.entry(symbol.part).or_default();
        let key = match shapes.iter().find(|s| s.0 == symbol.shape) {
            Some((_, key)) => key.clone(),
            None => {
                let key = known(symbol.part, &symbol.shape).unwrap_or_else(|| {
                    let key = format!("own{}", board.library.len() + 1);
                    board.library.push(Own {
                        key: key.clone(),
                        name: String::new(),
                        part: Some(symbol.part),
                        shape: symbol.shape.clone(),
                        body: Body::Shape,
                    });
                    key
                });
                shapes.push((symbol.shape.clone(), key.clone()));
                key
            }
        };
        let flags = placed.inverted.iter().zip(1..);
        let mut item = Item {
            part: key,
            at: [symbol.frame[0], symbol.frame[1]],
            inverted: flags
                .filter(|(f, _)| **f != 0)
                .map(|(_, leg)| leg)
                .collect(),
            ..Default::default()
        };
        changed(&mut item, &placed.params, &symbol.shape);
        board.elements.push(item);
    }
    for w in &e.wires {
        if w.by != [0, 0] {
            let [x, y] = w.at;
            board.wires.push([x, y, x + w.by[0], y + w.by[1]]);
        } else if !w.signal.name.is_empty() {
            board.names.push(Name {
                name: w.signal.name.clone(),
                at: w.at,
                shift: w.name,
            });
        }
    }
    Ok(board)
}

/// The elements of a library that a circuit can use.
pub fn library(file: &File) -> Result<Vec<Own>> {
    let Content::Library { id, .. } = file.item.content else {
        return fail("afdk_not_a_library", "");
    };
    let mut all = vec![];
    collect(&file.item.items, id, &mut all);
    Ok(all)
}

fn collect(items: &[compguru_afdk::file::Item], id: i32, all: &mut Vec<Own>) {
    for item in items {
        if let Content::Element(e) = &item.content {
            let part = [id, e.id];
            let standard = library::by_part(part).is_some_and(|s| same(&s.element.shape, &e.shape));
            if !standard {
                all.push(Own {
                    key: format!("{id:08x}-{:08x}", e.id),
                    name: item.name.clone(),
                    part: Some(part),
                    shape: e.shape.clone(),
                    body: match model::understand(&e.shape) {
                        Some(_) => Body::Shape,
                        None => Body::Model(Box::new((e.model.clone(), e.params.clone()))),
                    },
                });
            }
        }
        collect(&item.items, id, all);
    }
}
