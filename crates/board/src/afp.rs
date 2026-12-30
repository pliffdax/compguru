//! Projects and libraries of AFDK as circuits on our sheet.
use crate::{
    doc::{Board, Body, Item, Name, Own, Press, Products, unpack, word},
    library, model, names,
    sheet::alike,
};
use compguru_afdk::{
    File, Result, fail,
    file::{self, Bits, Column, Content, Element, Model, Params, Part, Shape, Views},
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

pub(crate) fn number(v: f32) -> f64 {
    let v = f64::from(v);
    let round = (v * 100.0).round() / 100.0;
    if (v - round).abs() <= CHANCE * v {
        round
    } else {
        (v * 1e6).round() / 1e6
    }
}

/// The words of a memory. AFDK reads ones from one that nobody has written,
/// and a RAM without words means that here as well.
fn words(contents: Option<&Bits>, shape: &Shape) -> Vec<u32> {
    let Some(Model::Memory { flags, .. }) = model::understand(shape) else {
        return contents.map(unpack).unwrap_or_default();
    };
    match (contents.map(unpack), flags[0] != 0) {
        (Some(words), false) if words.is_empty() => vec![0],
        (Some(words), _) => words,
        (None, false) => vec![],
        (None, true) => {
            let ones = u32::MAX.checked_shr(32 - u32::from(flags[2]).min(32));
            vec![ones.unwrap_or(0); 1 << flags[1].min(15)]
        }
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
            item.words = words(contents.as_ref(), shape);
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

/// The signals of a column that joins several of them, if its name says which
/// they are and all of them are there.
fn joined(column: &Column, drawn: &dyn Fn(&str) -> bool) -> bool {
    let all = word(&column.name).filter(|_| !drawn(&column.name));
    all.is_some_and(|all| all.iter().all(|n| drawn(n)))
}

/// What the inputs are in the rows that a person has written. A table with
/// every combination of the inputs is worked out anew and has none.
pub fn sets(file: &File) -> Vec<Vec<Press>> {
    let (Some(views), Content::Element(e)) = (&file.views, &file.item.content) else {
        return vec![];
    };
    let Model::Net { pins, .. } = &e.model else {
        return vec![];
    };
    let input = |c: &Column| c.width == 1 && pins.iter().any(|p| p.name == c.name && p.kind == 2);
    let inputs = views.columns.iter().filter(|c| input(c)).count() as u32;
    let rows = views.rows.get(1..).unwrap_or_default();
    if rows.is_empty() || 1usize.checked_shl(inputs) == Some(rows.len()) {
        return vec![];
    }
    rows.iter().map(|row| pressed(views, row, &input)).collect()
}

/// The inputs that are 0 in a row. The others are 1 by themselves.
fn pressed(views: &Views, row: &[i32], input: &dyn Fn(&Column) -> bool) -> Vec<Press> {
    let low = views
        .columns
        .iter()
        .zip(row)
        .filter(|(c, v)| **v == 0 && input(c));
    low.map(|(c, _)| Press {
        at: 0.0,
        signal: c.name.clone(),
        value: false,
    })
    .collect()
}

/// What of a project does not come with `read` and `sets`: `words` are columns
/// that join signals which cannot be told by the name.
pub fn lost(file: &File) -> Vec<&'static str> {
    let Some(views) = &file.views else {
        return vec![];
    };
    let Content::Element(e) = &file.item.content else {
        return vec![];
    };
    let Model::Net { pins, .. } = &e.model else {
        return vec![];
    };
    let drawn = |name: &str| pins.iter().any(|p| p.name == name);
    let unknown = |c: &Column| c.width > 1 && !joined(c, &drawn);
    match views.columns.iter().any(unknown) {
        true => vec!["words"],
        false => vec![],
    }
}

/// The circuit of a project with the layout of its author. AFDK has no digits
/// beside the names, so some of these need another place here.
pub fn read(file: &File) -> Result<Board> {
    let mut board = drawn(file)?;
    names::settle(&mut board);
    Ok(board)
}

/// The same with every name where the file has it.
pub(crate) fn drawn(file: &File) -> Result<Board> {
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
    let columns = views.columns.iter();
    let columns = columns.filter(|c| drawn(&c.name) || joined(c, &drawn));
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
    // The first row holds values as well, zeros where a person has never been.
    // AFDK does not look at them and starts with ones at every input.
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
    collect(&item.items, id, &mut vec![], &mut all);
    let content: Vec<_> = all.iter().map(|o| (&o.name, &o.shape, &o.body)).collect();
    let edition = library::digest(&content).max(1);
    all.iter_mut().for_each(|o| o.edition = edition);
    Ok(all)
}

fn collect(items: &[file::Item], id: i32, way: &mut Vec<String>, all: &mut Vec<Own>) {
    for item in items {
        if let Content::Element(e) = &item.content {
            let part = [id, e.id];
            let standard = library::by_part(part);
            if standard.is_none_or(|s| !alike(&s.element.shape, &e.shape)) {
                all.push(Own {
                    key: format!("{id:08x}-{:08x}", e.id),
                    name: item.name.clone(),
                    part: Some(part),
                    note: item.note.trim().into(),
                    folder: way.clone(),
                    shape: e.shape.clone(),
                    body: Body::Model(Box::new((e.model.clone(), e.params.clone()))),
                    ..Default::default()
                });
            }
        }
        way.push(item.name.clone());
        collect(&item.items, id, way, all);
        way.pop();
    }
}
