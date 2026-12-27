//! Projects and libraries of AFDK as circuits on our sheet.
use crate::{
    doc::{Board, Body, Item, Name, Own, Press, Products, unpack},
    library, model,
    sheet::alike,
};
use compguru_afdk::{
    File, Result, fail,
    file::{self, Column, Content, Element, Model, Params, Part, Shape},
};
use std::collections::HashMap;

/// Delays there differ from the round number by up to this share by chance.
const CHANCE: f64 = 0.002;

/// The key of a standard element. Other editions of the library use the same
/// numbers for elements of other sizes.
fn known(part: Part, shape: &Shape) -> Option<String> {
    let standard = library::by_part(part)?;
    alike(&standard.element.shape, shape).then(|| standard.key.into())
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

/// Takes AFDK's elements whose circle says the contrary for ours and back: the
/// one of the two has an inverter where the other has none.
pub(crate) fn turn(item: &mut file::Item) {
    if let Content::Element(e) = &mut item.content {
        if let Model::Net { elements, .. } = &mut e.model {
            for placed in elements {
                let leg = library::contrary(placed.part);
                if let Some(flag) = leg.and_then(|leg| placed.inverted.get_mut(leg - 1)) {
                    *flag ^= 1;
                }
            }
        }
        for symbol in &mut e.symbols {
            let leg = library::contrary(symbol.part);
            if let Some(circle) = leg.and_then(|leg| symbol.left.get_mut(leg - 1)) {
                *circle ^= 1;
            }
        }
    }
    item.items.iter_mut().for_each(turn);
}

/// What of a project does not come with `read`: `words` are columns that join
/// several signals, `sets` are rows of values that a person has written.
pub fn lost(file: &File) -> Vec<&'static str> {
    let Some(views) = &file.views else {
        return vec![];
    };
    let words = views.columns.iter().any(|c| c.width > 1);
    // A table with every combination of the inputs is worked out anew.
    let Content::Element(e) = &file.item.content else {
        return vec![];
    };
    let Model::Net { pins, .. } = &e.model else {
        return vec![];
    };
    let input = |c: &&Column| pins.iter().any(|p| p.name == c.name && p.kind == 2);
    let inputs = views.columns.iter().filter(input).count() as u32;
    let rows = views.rows.len().saturating_sub(1);
    let sets = rows > 0 && 1usize.checked_shl(inputs) != Some(rows);
    let all = [(words, "words"), (sets, "sets")];
    all.into_iter().filter(|l| l.0).map(|l| l.1).collect()
}

/// The circuit of a project with the layout of its author.
pub fn read(file: &File) -> Result<Board> {
    let mut item = file.item.clone();
    turn(&mut item);
    let Content::Element(e) = &item.content else {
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
                        ..Default::default()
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
    let mut item = file.item.clone();
    turn(&mut item);
    let mut all = vec![];
    collect(&item.items, id, &mut all);
    let content: Vec<_> = all.iter().map(|o| (&o.name, &o.shape, &o.body)).collect();
    let edition = library::digest(&content).max(1);
    all.iter_mut().for_each(|o| o.edition = edition);
    Ok(all)
}

fn collect(items: &[file::Item], id: i32, all: &mut Vec<Own>) {
    for item in items {
        if let Content::Element(e) = &item.content {
            let part = [id, e.id];
            let standard = library::by_part(part);
            if standard.is_none_or(|s| !alike(&s.element.shape, &e.shape)) {
                all.push(Own {
                    key: format!("{id:08x}-{:08x}", e.id),
                    name: item.name.clone(),
                    part: Some(part),
                    shape: e.shape.clone(),
                    body: Body::Model(Box::new((e.model.clone(), e.params.clone()))),
                    ..Default::default()
                });
            }
        }
        collect(&item.items, id, all);
    }
}
