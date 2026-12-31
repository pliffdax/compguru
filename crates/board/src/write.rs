//! Our sheet as a project of AFDK.
use crate::{
    afp,
    doc::{Board, Body, Kit, Name, Own},
    flow,
    graph::Trigger,
    library,
    model::{OUT, OWN_MACHINE},
    sheet::{Lines, ends, kind, nets},
    split,
};
use compguru_afdk::{
    File, Result, fail,
    file::{Column, Content, Element, Item, Model, Params, Part, Pin, Symbol, Views, Wire},
    fitting,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// AFDK numbers named signals with one byte.
const NAMES: usize = 255;
/// Folders inside of folders. A file has room for a few more.
const FOLDERS: usize = 24;
/// The numbers of D and of RS in our automata. AFDK does not know the second one.
const D: u8 = 1 + Trigger::D as u8;
const RS: u8 = 1 + Trigger::Rs as u8;
/// Free cells between a drawing and what is written under it.
const GAP: i32 = 4;

#[derive(Debug)]
pub struct Export {
    pub file: File,
    /// Elements that AFDK does not have. The person opens this library there
    /// before the project.
    pub library: Option<File>,
    /// Which elements of the sheet are drawn under it as circuits of gates.
    pub split: Vec<usize>,
    /// Which elements of the sheet need the library.
    pub kept: Vec<usize>,
    /// Elements of somebody else's libraries, which have to be there as well.
    pub foreign: Vec<String>,
    /// Automata that get D flip-flops there in the place of RS. That changes their
    /// formulas and nothing else. An empty name is that of the board itself.
    pub turned: Vec<String>,
}

/// Elements that AFDK does not have become circuits of gates under the
/// drawing. With `whole` they go to a library instead, and so do those that
/// gates cannot replace. `date` counts days since 30 December 1899.
pub fn write(board: &Board, date: f64, whole: bool) -> Result<Export> {
    let kit = Kit::new(board);
    let mut unknown = vec![];
    let mut parts = vec![];
    for (i, item) in board.elements.iter().enumerate() {
        if kit.get(&item.part).is_none() {
            unknown.push(board.called(&item.part));
        } else if ours(&kit, &item.part) {
            parts.push(i);
        }
        unknown.extend_from_slice(kit.missing(&item.part));
    }
    if !unknown.is_empty() {
        let mut seen = HashSet::new();
        unknown.retain(|name| seen.insert(name.clone()));
        return fail("board_unknown_element", unknown.join(", "));
    }
    // Of the board as the person has drawn it: what is drawn apart loses its name.
    let mut turned = BTreeSet::new();
    with_rs(board, &kit, None, &mut turned);
    let (mut drawn, split, kept) = match whole {
        true => (board.clone(), vec![], parts),
        false => apart(board, &kit)?,
    };
    if !split.is_empty() {
        if names(&drawn).len() > NAMES {
            return write(board, date, true);
        }
        // The lines inside of the circuits are of no interest in the table.
        if drawn.table.is_empty() {
            drawn.table = names(board).into_iter().map(Into::into).collect();
        }
    }
    let kit = Kit::new(&drawn);
    let library = match kept.is_empty() {
        true => None,
        false => Some(brought(&drawn, &kit, date)?),
    };
    let mut file = project(&drawn, &kit, date)?;
    let id = match &library {
        Some(File { item, .. }) => match item.content {
            Content::Library { id, .. } => id,
            _ => library::OURS,
        },
        None => library::OURS,
    };
    renumber(&mut file.item, id, &kit);
    afp::turn(&mut file.item);
    Ok(Export {
        file,
        library,
        split,
        kept,
        foreign: foreign(&drawn, &kit)?,
        turned: turned.into_iter().collect(),
    })
}

/// Whether AFDK gets the element from us: it is not a standard one and does not
/// come from a library there.
fn ours(kit: &Kit, key: &str) -> bool {
    let part = kit.part(key);
    part.is_some_and(|p| p[0] == library::OURS && kit.theirs(p).is_none())
}

/// The names of the automata with RS flip-flops, those inside of others included.
/// `outer` is what the board is called as an element: an automaton is alone in its
/// board, and the name that the person gave is that of the board.
fn with_rs(board: &Board, kit: &Kit, outer: Option<&str>, all: &mut BTreeSet<String>) {
    for item in &board.elements {
        let own = board.library.iter().find(|o| o.key == item.part);
        if let (Some(Body::Board(inner)), Some(kit)) =
            (own.map(|o| &o.body), kit.inside(&item.part))
        {
            with_rs(inner, &kit, Some(&board.called(&item.part)), all);
        }
        let model = kit.get(&item.part).map(|e| &e.model);
        if let Some(Model::Automaton { flags, .. }) = model
            && flags[1] == OWN_MACHINE | RS
        {
            all.insert(outer.unwrap_or_default().into());
        }
    }
}

/// Elements of other libraries, those inside of others included. AFDK knows
/// them by their numbers alone, so two editions cannot be told apart there.
fn foreign(board: &Board, kit: &Kit) -> Result<Vec<String>> {
    fn collect(board: &Board, kit: &Kit, all: &mut BTreeMap<Part, (Part, String)>) -> Result<()> {
        for item in &board.elements {
            let own = board.library.iter().find(|o| o.key == item.part);
            if let (Some(Body::Board(inner)), Some(kit)) =
                (own.map(|o| &o.body), kit.inside(&item.part))
            {
                collect(inner, &kit, all)?;
            }
            let Some(is) = kit.part(&item.part) else {
                continue;
            };
            let Some(part) = kit.theirs(is) else { continue };
            let name = board.called(&item.part);
            let known = all.entry(part).or_insert_with(|| (is, name.clone()));
            if known.0 != is {
                return fail("afdk_editions", name);
            }
        }
        Ok(())
    }
    let mut all = BTreeMap::new();
    collect(board, kit, &mut all)?;
    let mut names: Vec<String> = all.into_values().map(|(_, name)| name).collect();
    names.sort();
    names.dedup();
    Ok(names)
}

/// The board with circuits of standard elements instead of ours, which of the
/// elements went away and which had to stay.
fn apart(board: &Board, kit: &Kit) -> Result<(Board, Vec<usize>, Vec<usize>)> {
    let mut drawn = board.clone();
    let (mut split, mut kept, mut pieces) = (vec![], vec![], vec![]);
    let mut names = Names::new(&mut drawn, kit);
    for (i, item) in board.elements.iter().enumerate() {
        if !ours(kit, &item.part) {
            continue;
        }
        match names.pieces(board, kit, i)? {
            Some(all) => {
                split.push(i);
                pieces.extend(all);
            }
            None => kept.push(i),
        }
    }
    let mut at = 0;
    drawn.elements.retain(|_| {
        at += 1;
        !split.contains(&(at - 1))
    });
    for piece in pieces {
        under(&mut drawn, piece);
    }
    Ok((drawn, split, kept))
}

/// The drawing inside of an element of the person, made of standard elements.
fn inside(board: &Board, kit: &Kit, item: &crate::doc::Item) -> Result<Option<Board>> {
    let own = board.library.iter().find(|o| o.key == item.part);
    let (Some(Body::Board(inner)), Some(kit)) = (own.map(|o| &o.body), kit.inside(&item.part))
    else {
        return Ok(None);
    };
    // An inverter at a leg is not in the drawing.
    if !item.inverted.is_empty() {
        return Ok(None);
    }
    let (mut piece, _, kept) = apart(inner, &kit)?;
    if !kept.is_empty() {
        return Ok(None);
    }
    let scale = item.delays.first().copied().unwrap_or(1.0);
    if scale != 1.0 {
        let kit = Kit::new(&piece);
        for item in &mut piece.elements {
            let Some(e) = kit.get(&item.part) else {
                continue;
            };
            let params = item.params(e);
            item.delays = delays(&params)
                .iter()
                .map(|&d| f64::from(d) * scale)
                .collect();
        }
    }
    Ok(Some(piece))
}

fn delays(params: &Params) -> &[f32] {
    match params {
        Params::Net(scale) => std::slice::from_ref(scale),
        Params::Gate(d) | Params::Automaton(d) => d,
        Params::Register(d) => d,
        Params::Memory(_, d) => d,
        Params::Matrix { delays, .. } => delays,
        Params::Generator(_) => &[],
    }
}

/// Names for the lines at the legs of the elements that go away.
struct Names<'a> {
    drawn: &'a mut Board,
    lines: Lines,
    of: HashMap<usize, String>,
    used: HashSet<String>,
}

impl<'a> Names<'a> {
    fn new(drawn: &'a mut Board, kit: &Kit) -> Self {
        let lines = Lines::new(drawn, kit);
        let signals = lines.signals(drawn);
        let of = signals.iter().rev().map(|s| (s.1, s.0.into())).collect();
        let used = signals.iter().map(|s| s.0.into()).collect();
        Self {
            lines,
            of,
            used,
            drawn,
        }
    }

    /// Lines inside of two circuits may not have one name. `new` has those
    /// that lead outside.
    fn rename(&mut self, piece: &mut Board, mut new: HashMap<String, String>) {
        for n in &mut piece.names {
            if n.name.is_empty() {
                continue;
            }
            let name = new.entry(n.name.clone()).or_insert_with(|| {
                let more = (2..).map(|i| format!("{}_{i}", n.name));
                let mut all = std::iter::once(n.name.clone()).chain(more);
                let name = all.find(|name| !self.used.contains(name));
                name.expect("numbers do not end")
            });
            self.used.insert(name.clone());
            n.name.clone_from(name);
        }
    }

    /// The circuit of one element, with the names of the lines around it. An
    /// element with many outputs becomes several circuits.
    fn pieces(&mut self, board: &Board, kit: &Kit, i: usize) -> Result<Option<Vec<Board>>> {
        let item = &board.elements[i];
        let Some(e) = kit.get(&item.part) else {
            return Ok(None);
        };
        let legs = self.lines.legs[i].clone();
        let mut names = vec![];
        let mut added = vec![];
        for (line, at) in legs.iter().zip(ends(&e.shape, item.at)) {
            names.push(line.map(|line| {
                if let Some(name) = self.of.get(&line) {
                    return name.clone();
                }
                let name = (1..).map(|n| format!("W{n}"));
                let name = name.into_iter().find(|n| !self.used.contains(n));
                let name = name.expect("numbers do not end");
                self.used.insert(name.clone());
                self.of.insert(line, name.clone());
                added.push(Name {
                    name: name.clone(),
                    at,
                    shift: [0, -1],
                });
                name
            }));
        }
        if let Some(mut piece) = inside(board, kit, item)? {
            let labels = e.shape.left.iter().chain(&e.shape.right);
            let outer = labels.zip(&names);
            let outer = outer.filter_map(|(l, name)| Some((l.label.clone(), name.clone()?)));
            self.rename(&mut piece, outer.collect());
            self.drawn.names.extend(added);
            return Ok(Some(vec![piece]));
        }
        let prefix = format!("E{}_", i + 1);
        let output = |leg: usize| kind(&e.model, leg + 1) & OUT != 0;
        let outputs: Vec<usize> = (0..names.len())
            .filter(|&i| output(i) && names[i].is_some())
            .collect();
        let mut pieces = vec![];
        for some in outputs.chunks(compguru_net::MAX_OUTPUTS) {
            let mut names = names.clone();
            for (i, name) in names.iter_mut().enumerate().filter(|(i, _)| output(*i)) {
                name.take_if(|_| !some.contains(&i));
            }
            let network = split::network(kit, e, &item.flags(e), &names, &prefix);
            // Too large a circuit is not drawn. The library keeps it.
            let file = network.map(|n| compguru_afdk::project(0.0, &n, &[]));
            let Some(Ok(file)) = file else {
                // The names stay unused, so they are not drawn either.
                for n in added {
                    self.of.retain(|_, name| *name != n.name);
                }
                return Ok(None);
            };
            let mut piece = afp::drawn(&file)?;
            let outer = names.iter().flatten().map(|n| (n.clone(), n.clone()));
            self.rename(&mut piece, outer.collect());
            let scale = item.delays.first().copied().unwrap_or(1.0);
            if scale != 1.0 {
                for e in &mut piece.elements {
                    e.delays = vec![scale; 2];
                }
            }
            pieces.push(piece);
        }
        self.drawn.names.extend(added);
        Ok(Some(pieces))
    }
}

/// The cells that a drawing takes.
fn frame(board: &Board, kit: &Kit) -> Option<[i32; 4]> {
    let mut points: Vec<[i32; 2]> = vec![];
    for item in &board.elements {
        let size = kit.get(&item.part).map_or([0, 0], |e| e.shape.size);
        points.push(item.at);
        points.push([item.at[0] + size[0], item.at[1] + size[1]]);
    }
    points.extend(
        board
            .wires
            .iter()
            .flat_map(|w| [[w[0], w[1]], [w[2], w[3]]]),
    );
    points.extend(board.names.iter().map(|n| n.at));
    let x = points.iter().map(|p| p[0]);
    let y = points.iter().map(|p| p[1]);
    Some([x.clone().min()?, y.clone().min()?, x.max()?, y.max()?])
}

fn under(board: &mut Board, mut piece: Board) {
    let (kit, own) = (Kit::new(board), Kit::new(&piece));
    let Some([left, top, ..]) = frame(&piece, &own) else {
        return;
    };
    let (x, y) = frame(board, &kit).map_or((0, 0), |[x, _, _, y]| (x, y + GAP));
    let [dx, dy] = [x - left, y - top];
    for mut own in piece.library {
        let key = own.key.clone();
        if piece.elements.iter().all(|e| e.part != key) {
            continue;
        }
        let mut found = board.library.iter();
        match found.find(|o| o.key == key) {
            Some(o) if *o == own => continue,
            Some(_) => {
                let free = |key: &String| board.library.iter().all(|o| o.key != *key);
                let mut keys = (2..).map(|n| format!("{key}_{n}"));
                own.key = keys.find(free).expect("numbers do not end");
                for e in piece.elements.iter_mut().filter(|e| e.part == key) {
                    e.part.clone_from(&own.key);
                }
            }
            None => {}
        }
        board.library.push(own);
    }
    board
        .elements
        .extend(piece.elements.into_iter().map(|mut e| {
            e.at = [e.at[0] + dx, e.at[1] + dy];
            e
        }));
    let moved = |[a, b, c, d]: [i32; 4]| [a + dx, b + dy, c + dx, d + dy];
    board.wires.extend(piece.wires.into_iter().map(moved));
    board.names.extend(piece.names.into_iter().map(|mut n| {
        n.at = [n.at[0] + dx, n.at[1] + dy];
        n
    }));
}

fn drawing(board: &Board, kit: &Kit) -> (Vec<Symbol>, Vec<Wire>) {
    let symbol = |item: &crate::doc::Item| {
        let e = kit.get(&item.part)?;
        let flags = item.flags(e);
        let legs = e.shape.left.iter().chain(&e.shape.right);
        let mut circles: Vec<u8> = legs.zip(&flags).map(|(l, f)| l.circle ^ f).collect();
        let right = circles.split_off(e.shape.left.len());
        let ([x, y], [w, h]) = (item.at, e.shape.size);
        Some(Symbol {
            frame: [x, y, x + w, y + h],
            back: [-x, -y],
            at: [x, y],
            left: circles,
            right,
            part: kit.part(&item.part)?,
            shape: e.shape.clone(),
        })
    };
    let pin = |name: &str| Pin {
        width: 1,
        kind: 1,
        name: name.into(),
        ..Default::default()
    };
    let wire = |&[a, b, c, d]: &[i32; 4]| Wire {
        signal: pin(""),
        at: [a, b],
        by: [c - a, d - b],
        name: [0, -1],
    };
    let name = |n: &Name| Wire {
        signal: pin(&n.name),
        at: n.at,
        by: [0, 0],
        name: n.shift,
    };
    let mut wires: Vec<Wire> = board.wires.iter().map(wire).collect();
    wires.extend(board.names.iter().filter(|n| !n.name.is_empty()).map(name));
    (board.elements.iter().filter_map(symbol).collect(), wires)
}

/// Each name once.
fn names(board: &Board) -> Vec<&str> {
    let mut known = HashSet::new();
    let all = board.names.iter().map(|n| n.name.as_str());
    all.filter(|n| !n.is_empty() && known.insert(*n)).collect()
}

fn project(board: &Board, kit: &Kit, date: f64) -> Result<File> {
    let names = names(board);
    if names.len() > NAMES {
        return fail("afdk_size", "");
    }
    let pin = |name: &&str| Pin {
        width: 1,
        name: (*name).into(),
        ..Default::default()
    };
    let model = nets(board, kit, names.iter().map(pin).collect());
    let number = |name: &str| names.iter().position(|n| *n == name).map(|i| i + 1);
    // AFDK gets the signals of a word one by one.
    let (table, diagram) = (board.singles(&board.table), board.singles(&board.diagram));
    let shown: Vec<&str> = match table.is_empty() {
        true => names.clone(),
        false => table.iter().map(String::as_str).collect(),
    };
    let columns: Vec<Column> = shown
        .iter()
        .filter_map(|name| {
            Some(Column {
                listed: 1,
                checked: 1,
                pin: number(name)? as i32,
                width: 1,
                name: (*name).into(),
                ..Default::default()
            })
        })
        .collect();
    let first = |name: &str| {
        let press = board
            .presses
            .iter()
            .find(|p| p.signal == name && p.at <= 0.0);
        press.is_none_or(|p| p.value)
    };
    let row = columns.iter().map(|c| first(&c.name).into()).collect();
    // Nothing means every signal here, and none there.
    let lines: Vec<&str> = match diagram.is_empty() {
        true => names.clone(),
        false => diagram.iter().map(String::as_str).collect(),
    };
    let line = |name: &&str| [number(name).unwrap_or(0) as u8, 0];
    let views = Views {
        diagram: lines.iter().map(line).collect(),
        rows: vec![row],
        columns,
    };
    let (symbols, wires) = drawing(board, kit);
    let mut shape = library::by_key("inverter")
        .expect("a gate")
        .element
        .shape
        .clone();
    shape.size = [5, 2];
    shape.title.clear();
    shape.right[0].circle = 0;
    let element = Element {
        shape,
        model,
        symbols,
        wires,
        ..Default::default()
    };
    Ok(File {
        item: Item {
            date,
            content: Content::Element(Box::new(element)),
            ..Default::default()
        },
        views: Some(views),
    })
}

/// A library with every element that AFDK does not have, those inside of
/// others included.
fn brought(board: &Board, kit: &Kit, date: f64) -> Result<File> {
    let mut all = BTreeMap::new();
    collect(board, kit, &mut all)?;
    // Other elements are another library, also when they have the same names.
    let content: Vec<_> = all
        .iter()
        .map(|(name, (e, _))| (name, &e.shape, &e.model, &e.params))
        .collect();
    let id = library::digest(&content) as i32;
    let mut items = vec![];
    for (name, (e, own)) in all {
        let item = Item {
            name,
            date,
            note: own.map_or(String::new(), |o| fitting(&o.note)),
            content: Content::Element(Box::new(e)),
            ..Default::default()
        };
        let folder = own.map_or(&[][..], |o| &o.folder);
        put(&mut items, &folder[..folder.len().min(FOLDERS)], item);
    }
    for item in &mut items {
        renumber(item, id, kit);
        afp::turn(item);
    }
    Ok(File {
        item: Item {
            name: "Comp Guru".into(),
            date,
            content: Content::Library { id, spare: 0 },
            items,
            ..Default::default()
        },
        views: None,
    })
}

/// Puts an element into its folder, which is made if it is not there.
fn put(items: &mut Vec<Item>, folder: &[String], item: Item) {
    let Some((first, rest)) = folder.split_first() else {
        items.push(item);
        return;
    };
    let name = fitting(first);
    let known = |i: &Item| matches!(i.content, Content::Folder) && i.name == name;
    let at = items.iter().position(known).unwrap_or_else(|| {
        items.push(Item {
            date: item.date,
            name: name.clone(),
            ..Default::default()
        });
        items.len() - 1
    });
    put(&mut items[at].items, rest, item);
}

/// Every element that AFDK gets from us by its name, with what the person says
/// of it.
fn collect<'a>(
    board: &'a Board,
    kit: &Kit,
    all: &mut BTreeMap<String, (Element, Option<&'a Own>)>,
) -> Result<()> {
    for item in &board.elements {
        let own = board.library.iter().find(|o| o.key == item.part);
        let name = match own {
            Some(o) if !o.name.is_empty() => &o.name,
            _ => &item.part,
        };
        let (Some(part), Some(e)) = (kit.part(&item.part), kit.get(&item.part)) else {
            continue;
        };
        if !ours(kit, &item.part) || all.values().any(|(e, _)| e.id == part[1]) {
            continue;
        }
        let mut e = e.clone();
        if let Model::Automaton {
            flags,
            nodes,
            wires,
            ..
        } = &mut e.model
            && flags[1] & OWN_MACHINE != 0
        {
            flags[1] &= !OWN_MACHINE;
            if flags[1] == RS {
                flags[1] = D;
            }
            *wires = flow::wires(nodes);
        }
        let mut inner = None;
        if let Some(Body::Board(drawn)) = own.map(|o| &o.body)
            && let Some(kit) = kit.inside(&item.part)
        {
            (e.symbols, e.wires) = drawing(drawn, &kit);
            inner = Some((drawn, kit));
        } else if matches!(e.model, Model::Net { .. }) {
            draw(kit, &mut e)?;
        }
        // Another element may have the same name, for one inside of this one.
        let more = (2..).map(|n| format!("{name}_{n}"));
        let mut names = std::iter::once(name.clone()).chain(more);
        let free = names.find(|name| !all.contains_key(name));
        all.insert(free.expect("numbers do not end"), (e, own));
        if let Some((drawn, kit)) = inner {
            collect(drawn, &kit, all)?;
        }
    }
    Ok(())
}

/// A circuit of gates that nobody has drawn yet.
fn draw(kit: &Kit, e: &mut Element) -> Result<()> {
    let Model::Net { pins: ours, .. } = &e.model else {
        return Ok(());
    };
    let mut names = vec![None; e.shape.left.len() + e.shape.right.len()];
    for p in ours {
        names[usize::from(p.leg) - 1] = Some(p.name.clone());
    }
    let mut plain = e.clone();
    if let Model::Net { pins, .. } = &mut plain.model {
        pins.iter_mut().for_each(|p| p.inverted = 0);
    }
    let Some(network) = split::network(kit, &plain, &[], &names, "g") else {
        return Ok(());
    };
    let file = compguru_afdk::project(0.0, &network, &[])?;
    let Content::Element(drawn) = file.item.content else {
        return Ok(());
    };
    let mut model = drawn.model;
    if let Model::Net { pins, spare, .. } = &mut model {
        *spare = 0;
        for p in pins {
            if let Some(o) = ours.iter().find(|o| o.name == p.name) {
                *p = o.clone();
            }
        }
    }
    (e.model, e.symbols, e.wires) = (model, drawn.symbols, drawn.wires);
    Ok(())
}

/// Our own elements get the number of the library that holds them, and those of
/// others the one that they have there.
fn renumber(item: &mut Item, id: i32, kit: &Kit) {
    let put = |part: &mut Part| {
        if let Some(theirs) = kit.theirs(*part) {
            *part = theirs;
        } else if part[0] == library::OURS {
            part[0] = id;
        }
    };
    if let Content::Element(e) = &mut item.content {
        if let Model::Net { elements, .. } = &mut e.model {
            elements.iter_mut().for_each(|p| put(&mut p.part));
        }
        e.symbols.iter_mut().for_each(|s| put(&mut s.part));
    }
    item.items.iter_mut().for_each(|i| renumber(i, id, kit));
}
