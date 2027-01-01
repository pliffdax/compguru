//! One circuit, and the text that keeps it.
use crate::{
    id_of,
    library::{linked, plain},
    new_id,
    standard::{Controls, Sizes, key_of, name_of},
};
use compguru_afdk::file::{Leg as ShapeLeg, Shape};
use compguru_board::{
    doc::{Board, Body, Item, Name, Own, Press, Products, word},
    graph::{Graph, Trigger},
    own,
};
use compguru_net::{Diagnostic, Result, fail};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Before the ID of a circuit of the same project, in the key of an element.
pub const HERE: &str = "here/";
/// AFDK numbers the legs of an element with one byte.
pub const MOST_LEGS: usize = 255;
const STANDARD: &str = "std/";
const AFDK: &str = "afdk/";

/// A named end of a circuit, which is a leg when the circuit is an element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Leg {
    pub id: String,
    /// The signal of that name.
    pub name: String,
    #[serde(default, skip_serializing_if = "usual")]
    pub look: own::Look,
}

fn usual(look: &own::Look) -> bool {
    *look == own::Look::default()
}

/// How a circuit looks as an element, as the person has put it together.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Face {
    /// Nothing if it is the name of the circuit.
    pub title: Option<String>,
    pub note: String,
    pub folder: Vec<String>,
    /// The legs from the top to the bottom by the names of their signals.
    pub legs: Vec<(String, own::Look)>,
}

/// Letters in a title and in the sign of a group of legs.
const TITLE: usize = 100;
const SIGN: usize = 40;
/// AFDK takes no longer text.
const NOTE: usize = 255;
/// Letters in the name of a folder, and folders inside of folders.
const FOLDER: usize = 100;
const DEEP: usize = 8;
/// A file of AFDK has no more of them.
const FOLDERS: usize = 32;

impl Face {
    /// The same with everything cut that is too much. Only what a file brings
    /// can be so.
    pub(crate) fn mended(mut self) -> Self {
        let cut = |text: &str, most: usize| -> String { text.trim().chars().take(most).collect() };
        self.title = self.title.map(|t| cut(&t, TITLE)).filter(|t| !t.is_empty());
        self.note = cut(&self.note, NOTE);
        self.folder = self.folder.iter().map(|f| cut(f, FOLDER)).collect();
        self.folder.retain(|f| !f.is_empty());
        self.folder.truncate(DEEP);
        for (_, look) in &mut self.legs {
            look.line = look.line.as_deref().map(|l| cut(l, SIGN));
        }
        if !own::fits(&self.legs) {
            for (_, look) in &mut self.legs {
                (look.gap, look.line) = (0, None);
            }
        }
        self
    }

    pub fn check(&self) -> Result<()> {
        let short = |text: &str, most: usize| text.chars().nth(most).is_none();
        let names: HashSet<&str> = self.legs.iter().map(|l| l.0.as_str()).collect();
        let mut signs = self.legs.iter().filter_map(|l| l.1.line.as_deref());
        let fits = self.legs.len() <= MOST_LEGS
            && own::fits(&self.legs)
            && self.title.as_deref().is_none_or(|t| short(t, TITLE));
        let folder = self
            .folder
            .iter()
            .all(|f| !f.trim().is_empty() && short(f, FOLDER));
        if !folder || self.folder.len() > DEEP || !short(&self.note, NOTE) {
            return fail("circuit_note", "");
        }
        if !fits || names.len() < self.legs.len() || !signs.all(|t| short(t, SIGN)) {
            return fail("circuit_legs", "");
        }
        Ok(())
    }
}

/// What the inputs do in time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InputSet {
    pub name: String,
    pub presses: Vec<Press>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Circuit {
    pub name: String,
    /// What is written on it as an element, if it is not the name.
    pub title: Option<String>,
    /// What the element is for, in the words of its author.
    pub note: String,
    /// Where it lies in the library, from the outermost folder.
    pub folder: Vec<String>,
    /// The legs in their order. Nothing means that nobody has used it yet.
    pub legs: Vec<Leg>,
    /// A state machine. The drawing below is made of it then, and what the
    /// person changes is the graph.
    pub graph: Option<Graph>,
    /// The drawing with the presses of the current set. Its library has the
    /// looks of the circuits that it uses, and elements of AFDK's libraries.
    pub board: Board,
    /// All sets of inputs. The current one is in `board` as well.
    pub sets: Vec<InputSet>,
    pub current: usize,
}

/// An element as the file has it.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Placed {
    id: String,
    #[serde(rename = "use")]
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    inputs: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    outputs: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    groups: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    words: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    digits: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    controls: Option<Controls>,
    at: [i32; 2],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    inverted: Vec<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    delays: Vec<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    waves: Vec<[f64; 3]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    contents: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    products: Option<Products>,
}

/// How a circuit of the project looked when the lines around it were drawn. A
/// leg that has moved or gone since then does not take a line to another one.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Look {
    #[serde(rename = "use")]
    key: String,
    /// The name of the circuit if the title is another one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    title: String,
    size: [i32; 2],
    column: i32,
    left: Vec<Seen>,
    right: Vec<Seen>,
    /// Lines between the legs of each side: what stands under them, and the row.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    left_lines: Vec<(String, u8)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    right_lines: Vec<(String, u8)>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Seen {
    id: String,
    name: String,
    row: u8,
    #[serde(default, skip_serializing_if = "none")]
    circle: bool,
    #[serde(default, skip_serializing_if = "none")]
    slash: bool,
}

fn none(sign: &bool) -> bool {
    !sign
}

impl Look {
    fn new(own: &Own) -> Self {
        let mut ids = own.legs.iter().cloned();
        let mut side = |legs: &[ShapeLeg]| -> Vec<Seen> {
            let one = |l: &ShapeLeg| Seen {
                id: ids.next().unwrap_or_default(),
                name: l.label.clone(),
                row: l.row,
                circle: l.circle != 0,
                slash: l.slash != 0,
            };
            legs.iter().map(one).collect()
        };
        Self {
            key: own.key.clone(),
            name: Some(own.name.clone()).filter(|n| *n != own.shape.title),
            title: own.shape.title.clone(),
            size: own.shape.size,
            column: own.shape.column,
            left: side(&own.shape.left),
            right: side(&own.shape.right),
            left_lines: own.shape.left_lines.clone(),
            right_lines: own.shape.right_lines.clone(),
        }
    }

    fn own(self) -> Result<Own> {
        let all = self.left.iter().chain(&self.right);
        let fits = |n: i32| (1..=1000).contains(&n);
        if !plain(&self.key)
            || !self.size.into_iter().all(fits)
            || !fits(self.column)
            || self.left.len() + self.right.len() > MOST_LEGS
            || self.left_lines.len() + self.right_lines.len() > MOST_LEGS
        {
            return fail("project_damaged", "looks");
        }
        let legs = all.map(|l| l.id.clone()).collect();
        let side = |legs: Vec<Seen>| -> Vec<ShapeLeg> {
            let one = |l: Seen| ShapeLeg {
                label: l.name,
                row: l.row,
                spare: 0,
                circle: l.circle.into(),
                slash: l.slash.into(),
            };
            legs.into_iter().map(one).collect()
        };
        Ok(Own {
            key: self.key,
            name: self.name.unwrap_or_else(|| self.title.clone()),
            shape: Shape {
                left: side(self.left),
                right: side(self.right),
                left_lines: self.left_lines,
                right_lines: self.right_lines,
                fields: 2,
                column: self.column,
                size: self.size,
                title: self.title,
                at: [1, 1],
                ..Default::default()
            },
            legs,
            ..Default::default()
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Text {
    name: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    note: String,
    #[serde(default)]
    folder: Vec<String>,
    #[serde(default)]
    graph: Option<Graph>,
    #[serde(default)]
    legs: Vec<Leg>,
    #[serde(default)]
    elements: Vec<Placed>,
    #[serde(default)]
    wires: Vec<[i32; 4]>,
    #[serde(default)]
    names: Vec<Name>,
    #[serde(default)]
    looks: Vec<Look>,
    #[serde(default)]
    afdk: Vec<Own>,
    #[serde(default)]
    inputs: Vec<InputSet>,
    #[serde(default)]
    current: usize,
    #[serde(default)]
    table: Vec<String>,
    #[serde(default)]
    diagram: Vec<String>,
    #[serde(default)]
    spread: f64,
    #[serde(default)]
    chance: u32,
    #[serde(default)]
    instant: bool,
    #[serde(default)]
    pulses: bool,
    #[serde(default)]
    load: usize,
}

pub(crate) fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("numbers, texts and lists")
}

impl Placed {
    fn new(item: &Item) -> Self {
        let (kind, sizes) = match name_of(&item.part) {
            Some((name, sizes)) => (format!("{STANDARD}{name}"), sizes),
            None if linked(&item.part) => (item.part.clone(), Sizes::default()),
            None => (format!("{AFDK}{}", item.part), Sizes::default()),
        };
        let item = item.clone();
        Self {
            id: item.id,
            kind,
            inputs: sizes.inputs,
            outputs: sizes.outputs,
            groups: sizes.groups,
            words: sizes.words,
            digits: sizes.digits,
            controls: sizes.controls,
            at: item.at,
            inverted: item.inverted,
            delays: item.delays,
            waves: item.waves,
            contents: item.words,
            products: item.products,
        }
    }

    fn item(self) -> Result<Item> {
        let sizes = Sizes {
            inputs: self.inputs,
            outputs: self.outputs,
            groups: self.groups,
            words: self.words,
            digits: self.digits,
            controls: self.controls,
        };
        let key = if let Some(name) = self.kind.strip_prefix(STANDARD) {
            key_of(name, sizes)
        } else if sizes != Sizes::default() {
            None
        } else if let Some(key) = self.kind.strip_prefix(AFDK) {
            Some(key.to_owned())
        } else {
            Some(self.kind.clone()).filter(|k| plain(k))
        };
        let Some(part) = key else {
            return fail("project_element", json(&(&self.kind, sizes)));
        };
        Ok(Item {
            id: self.id,
            part,
            at: self.at,
            inverted: self.inverted,
            delays: self.delays,
            waves: self.waves,
            words: self.contents,
            products: self.products,
        })
    }
}

impl Circuit {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            sets: vec![InputSet::default()],
            ..Default::default()
        }
    }

    /// A state machine instead of a drawing.
    pub fn machine(name: &str, graph: Graph) -> Self {
        let mut circuit = Self::new(name);
        circuit.draw(graph);
        circuit
    }

    /// Takes a changed graph. A leg goes along when one signal gets another
    /// name and nothing else happens.
    pub fn draw(&mut self, graph: Graph) {
        let old = self.graph.replace(graph);
        let names = |g: &Graph| g.machine().names();
        let now = self.graph.as_ref().map(names).unwrap_or_default();
        let was = old.as_ref().map(names).unwrap_or_default();
        for (was, now) in was.iter().zip(&now) {
            let gone: Vec<_> = was.iter().filter(|n| !now.contains(n)).collect();
            let come: Vec<_> = now.iter().filter(|n| !was.contains(n)).collect();
            if let ([gone], [come]) = (&gone[..], &come[..]) {
                self.call(gone, come);
            }
            // A leg of that name may have stayed without a signal. It gets it back.
            if let ([gone], [come]) = (&gone[..], &come[..])
                && self.legs.iter().all(|l| l.name != **come)
                && let Some(leg) = self.legs.iter_mut().find(|l| l.name == **gone)
            {
                leg.name.clone_from(come);
            }
        }
        self.change(self.board.clone());
    }

    /// A signal has another name: so do its presses and its rows.
    fn call(&mut self, old: &str, new: &str) {
        let sets = self.sets.iter_mut().map(|s| &mut s.presses);
        for p in sets.chain([&mut self.board.presses]).flatten() {
            if p.signal == old {
                p.signal = new.into();
            }
        }
        for row in self.board.table.iter_mut().chain(&mut self.board.diagram) {
            if row == old {
                *row = new.into();
            } else if let Some(mut parts) = word(row).filter(|w| w.iter().any(|p| p == old)) {
                parts
                    .iter_mut()
                    .filter(|p| *p == old)
                    .for_each(|p| *p = new.into());
                *row = parts.join(", ");
            }
        }
    }

    /// Takes a changed drawing. Elements that are new get an ID, and a leg
    /// whose signal has another name in the same place goes along.
    pub fn change(&mut self, mut board: Board) {
        if let Some(graph) = &self.graph {
            let made = graph.board();
            (board.elements, board.wires) = (made.elements, made.wires);
            (board.names, board.library) = (made.names, made.library);
        }
        let mut known = HashSet::new();
        for item in &mut board.elements {
            while item.id.is_empty() || !known.insert(item.id.clone()) {
                item.id = new_id();
            }
        }
        let mut taken: HashSet<String> = self.legs.iter().map(|l| l.name.clone()).collect();
        for leg in &mut self.legs {
            if self.graph.is_some() || board.names.iter().any(|n| n.name == leg.name) {
                continue;
            }
            let places = self.board.names.iter().filter(|n| n.name == leg.name);
            let now = places
                .filter_map(|old| board.names.iter().find(|n| n.at == old.at))
                .next();
            if let Some(now) = now
                && taken.insert(now.name.clone())
            {
                leg.name.clone_from(&now.name);
            }
        }
        // Only what the drawing uses stays in it.
        let used: HashSet<&str> = board.elements.iter().map(|e| e.part.as_str()).collect();
        board
            .library
            .retain(|o| !linked(&o.key) || used.contains(o.key.as_str()));
        board.library.iter_mut().for_each(bare);
        board.time = 0.0;
        if let Some(set) = self.sets.get_mut(self.current) {
            set.presses.clone_from(&board.presses);
        }
        self.board = board;
    }

    /// The legs in their order. One that is there keeps its ID. A new one gets it
    /// from its name: whoever takes this circuit for an element first, in this
    /// project or in a copy of it, gives the same IDs.
    pub fn put_face(&mut self, circuit: &str, face: Face) {
        self.title = face.title.filter(|t| *t != self.name);
        self.note = face.note.trim().into();
        self.folder = face.folder.iter().map(|f| f.trim().into()).collect();
        self.put_legs(circuit, face.legs);
    }

    pub(crate) fn put_legs(&mut self, circuit: &str, legs: Vec<(String, own::Look)>) {
        let old = std::mem::take(&mut self.legs);
        let elements = self.board.elements.iter().map(|e| e.id.clone());
        let mut taken: HashSet<String> = elements.chain(old.iter().map(|l| l.id.clone())).collect();
        let one = |(name, look): (String, own::Look)| {
            if let Some(Leg { id, name, .. }) = old.iter().find(|l| l.name == name).cloned() {
                return Leg { id, name, look };
            }
            let mut text = format!("{circuit} {name}");
            while !taken.insert(id_of(&text)) {
                text.push('+');
            }
            Leg {
                id: id_of(&text),
                name,
                look,
            }
        };
        self.legs = legs.into_iter().map(one).collect();
    }

    pub(crate) fn face(&self) -> Face {
        let legs = self.legs.iter().map(|l| (l.name.clone(), l.look.clone()));
        Face {
            title: self.title.clone(),
            note: self.note.clone(),
            folder: self.folder.clone(),
            legs: legs.collect(),
        }
    }

    /// Whether a program that does not know looks cannot read it.
    pub(crate) fn dressed(&self) -> bool {
        let sign = |l: &ShapeLeg| l.circle != 0 || l.slash != 0;
        let looks = self.board.library.iter().filter(|o| linked(&o.key));
        let told = |o: &Own| !o.note.is_empty() || !o.folder.is_empty();
        self.title.is_some()
            || !self.note.is_empty()
            || !self.folder.is_empty()
            || self.board.library.iter().any(told)
            || self.graph.is_some()
            || self.board.pulses
            || self.legs.iter().any(|l| !usual(&l.look))
            || looks.map(|o| (o, &o.shape)).any(|(o, s)| {
                o.name != s.title
                    || !s.left_lines.is_empty()
                    || !s.right_lines.is_empty()
                    || s.left.iter().chain(&s.right).any(sign)
            })
    }

    /// Whether a line of its graph begins at a corner of its own, or its
    /// flip-flops are RS.
    pub(crate) fn cornered(&self) -> bool {
        let of =
            |g: &Graph| g.trigger == Trigger::Rs || g.blocks.iter().any(|b| b.corners.is_some());
        self.graph.as_ref().is_some_and(of)
    }

    /// The text of the file: one element, wire or name on a line.
    pub fn write(&self) -> String {
        let mut out = String::from("{\n");
        let one = |name: &str, value: String| format!("  {}: {value}", json(&name));
        let list = |name: &str, lines: Vec<String>| {
            let lines = lines.join(",\n    ");
            one(name, format!("[\n    {lines}\n  ]"))
        };
        let mut fields = vec![one("name", json(&self.name))];
        if let Some(title) = &self.title {
            fields.push(one("title", json(title)));
        }
        if !self.note.is_empty() {
            fields.push(one("note", json(&self.note)));
        }
        if !self.folder.is_empty() {
            fields.push(one("folder", json(&self.folder)));
        }
        if let Some(graph) = &self.graph {
            let blocks: Vec<String> = graph.blocks.iter().map(json).collect();
            let blocks = blocks.join(",\n    ");
            // All the rest of it stands on the first line.
            let empty = Graph {
                blocks: vec![],
                ..graph.clone()
            };
            let head = json(&empty);
            let head = head.strip_suffix("[]}").expect("the blocks come last");
            fields.push(one("graph", format!("{head}[\n    {blocks}\n  ]}}")));
        }
        let mut add = |name: &str, lines: Vec<String>| {
            if !lines.is_empty() {
                fields.push(list(name, lines));
            }
        };
        // What is made of a graph is made again when the file is read.
        let nothing = Board::default();
        let drawn = match &self.graph {
            Some(_) => &nothing,
            None => &self.board,
        };
        let b = &self.board;
        add("legs", self.legs.iter().map(json).collect());
        add(
            "elements",
            drawn
                .elements
                .iter()
                .map(|e| json(&Placed::new(e)))
                .collect(),
        );
        add("wires", drawn.wires.iter().map(json).collect());
        add("names", drawn.names.iter().map(json).collect());
        let (looks, afdk): (Vec<&Own>, Vec<&Own>) =
            drawn.library.iter().partition(|o| linked(&o.key));
        add("looks", looks.iter().map(|o| json(&Look::new(o))).collect());
        add("afdk", afdk.iter().map(json).collect());
        let named = self.sets.iter().any(|s| !s.name.is_empty());
        if self.sets.len() > 1 || named || !b.presses.is_empty() {
            add("inputs", self.sets.iter().map(json).collect());
        }
        if self.current > 0 {
            fields.push(one("current", self.current.to_string()));
        }
        for (name, all) in [("table", &b.table), ("diagram", &b.diagram)] {
            if !all.is_empty() {
                fields.push(one(name, json(all)));
            }
        }
        if b.spread != 0.0 {
            fields.push(one("spread", json(&b.spread)));
        }
        if b.chance != 0 {
            fields.push(one("chance", json(&b.chance)));
        }
        if b.instant {
            fields.push(one("instant", json(&b.instant)));
        }
        if b.pulses {
            fields.push(one("pulses", json(&b.pulses)));
        }
        if b.load != 0 {
            fields.push(one("load", json(&b.load)));
        }
        out += &fields.join(",\n");
        out += "\n}\n";
        out
    }

    pub fn read(text: &str) -> Result<Self> {
        let damaged = |e: serde_json::Error| Diagnostic::new("project_damaged", e.to_string());
        let text: Text = serde_json::from_str(text).map_err(damaged)?;
        let elements: Result<Vec<Item>> = text.elements.into_iter().map(Placed::item).collect();
        let looks: Result<Vec<Own>> = text.looks.into_iter().map(Look::own).collect();
        let mut library = looks?;
        if text
            .afdk
            .iter()
            .any(|o| linked(&o.key) || o.folder.len() > FOLDERS)
        {
            return fail("project_damaged", "afdk");
        }
        library.extend(text.afdk);
        let mut sets = text.inputs;
        if sets.is_empty() {
            sets.push(InputSet::default());
        }
        let Some(now) = sets.get(text.current) else {
            return fail("project_damaged", "current");
        };
        let board = Board {
            elements: elements?,
            wires: text.wires,
            names: text.names,
            library,
            table: text.table,
            diagram: text.diagram,
            presses: now.presses.clone(),
            time: 0.0,
            spread: text.spread,
            chance: text.chance,
            instant: text.instant,
            pulses: text.pulses,
            load: text.load,
        };
        board.validate()?;
        let mut ids = HashSet::new();
        let legs = text.legs.iter().map(|l| &l.id);
        if !legs
            .chain(board.elements.iter().map(|e| &e.id))
            .all(|id| identifier(id) && ids.insert(id))
        {
            return fail("project_damaged", "id");
        }
        let graph = text.graph;
        if graph.as_ref().is_some_and(|g| !g.fits())
            || graph.is_some() && !(board.elements.is_empty() && board.names.is_empty())
        {
            return fail("project_damaged", "graph");
        }
        let mut circuit = Self {
            name: text.name,
            title: text.title,
            note: text.note,
            folder: text.folder,
            graph: None,
            legs: text.legs,
            board,
            sets,
            current: text.current,
        };
        let wrong = |_| Diagnostic::new("project_damaged", "legs");
        circuit.face().check().map_err(wrong)?;
        if let Some(graph) = graph {
            circuit.draw(graph);
        }
        Ok(circuit)
    }
}

/// What is inside of a circuit in use, and what is said of it, comes from the
/// project, always anew.
pub fn bare(own: &mut Own) {
    if linked(&own.key) {
        own.body = Body::Shape;
        own.note.clear();
        own.folder.clear();
    }
}

/// Small letters, digits and hyphens, 32 at most: safe in the name of a file.
pub fn identifier(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
