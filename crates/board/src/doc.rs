//! A drawn circuit: elements, lines and names on a sheet of cells.
use crate::{
    library::{self, STANDARD},
    model, sheet,
};
use compguru_afdk::file::{Bits, Element, Model, Params, Part, Set, Shape};
use compguru_net::Diagnostic;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Board {
    pub elements: Vec<Item>,
    /// `[x, y, x, y]`. Lines meet only where their ends are.
    pub wires: Vec<[i32; 4]>,
    /// Points with the same name are one signal.
    pub names: Vec<Name>,
    /// Elements that this circuit brings along.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub library: Vec<Own>,
    /// Signals of the truth table. Nothing means all of them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub table: Vec<String>,
    /// Signals of the timing diagram from the top. An empty name is a gap.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diagram: Vec<String>,
    /// What a person did to the inputs while the circuit was working.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub presses: Vec<Press>,
    /// The moment that is shown.
    pub time: f64,
    /// By how many percent a delay may differ from what is written.
    #[serde(skip_serializing_if = "none")]
    pub spread: f64,
    /// Which of the possible deviations are taken.
    #[serde(skip_serializing_if = "none")]
    pub chance: u32,
    /// Elements answer at once, whatever their delays are.
    #[serde(skip_serializing_if = "none")]
    pub instant: bool,
    /// A gate lets a pulse through that is shorter than its delay.
    #[serde(skip_serializing_if = "none")]
    pub pulses: bool,
    /// How many inputs one output may feed. 0 is any number.
    #[serde(skip_serializing_if = "none")]
    pub load: usize,
}

fn none<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Item {
    /// Tells it from the others while they come and go.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// `nand3`, `register8`, `or12`, or the key of an element in `library`.
    pub part: String,
    /// The left top corner of the frame.
    pub at: [i32; 2],
    /// Legs with an inverter, from 1: down the left side, then the right one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inverted: Vec<usize>,
    /// Only if they are not 1. A circuit has one number for all its parts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub delays: Vec<f64>,
    /// For each output of a generator: the time at 0, at 1, and the phase.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub waves: Vec<[f64; 3]>,
    /// What a memory holds at the start. The rest of the words are 0. Without
    /// any, a ROM holds zeros and a RAM ones, as one that nobody has written.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub products: Option<Products>,
}

/// The programming of a logic array.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Products {
    /// `1-0 01`: a product takes an input as it is, not at all or inverted,
    /// and an output takes the product (1), its inverse (i) or nothing (0).
    pub rows: Vec<String>,
    /// Outputs that are inverted: `01`.
    pub inverted: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Name {
    pub name: String,
    pub at: [i32; 2],
    /// Where the text stands: how far to the right and down.
    #[serde(skip_serializing_if = "nowhere")]
    pub shift: [i32; 2],
}

fn nowhere(shift: &[i32; 2]) -> bool {
    *shift == [0, 0]
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Press {
    pub at: f64,
    pub signal: String,
    pub value: bool,
}

/// Several signals that are shown as one number, the highest digit first:
/// `RG[7..0]` is RG7 down to RG0, and `a, b, c` is what it says. Nothing for a
/// single signal.
pub fn word(text: &str) -> Option<Vec<String>> {
    const MOST: u32 = 64;
    if let Some((name, range)) = text
        .trim()
        .strip_suffix(']')
        .and_then(|t| t.split_once('['))
    {
        let (from, to) = range.split_once("..")?;
        let [from, to]: [u32; 2] = [from.trim().parse().ok()?, to.trim().parse().ok()?];
        if name.is_empty() || from.abs_diff(to) >= MOST {
            return None;
        }
        let one = |i: u32| format!("{name}{i}");
        return Some(match from >= to {
            true => (to..=from).rev().map(one).collect(),
            false => (from..=to).map(one).collect(),
        });
    }
    let all: Vec<String> = text.split(',').map(|n| n.trim().to_owned()).collect();
    let fits = (2..=MOST as usize).contains(&all.len()) && all.iter().all(|n| !n.is_empty());
    fits.then_some(all)
}

impl Board {
    /// The signals behind the rows of the diagram or the columns of the table.
    /// A signal of the very name comes before a word.
    pub(crate) fn singles(&self, shown: &[String]) -> Vec<String> {
        let there = |n: &String| self.names.iter().any(|s| s.name == *n);
        let one = |n: &String| match word(n).filter(|_| !there(n)) {
            Some(all) => all,
            None => vec![n.clone()],
        };
        shown.iter().flat_map(one).collect()
    }
}

/// An element that is not in the standard library.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Own {
    pub key: String,
    pub name: String,
    /// Its numbers in a library of AFDK.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<Part>,
    /// Which edition of that library it came from. Two of them give the same
    /// numbers to different elements.
    #[serde(skip_serializing_if = "none")]
    pub edition: u32,
    /// What its author says of it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The folder of the library where it lies, from the outermost one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub folder: Vec<String>,
    pub shape: Shape,
    pub body: Body,
    /// What the legs are called for ever, down the left side and then the
    /// right one. Their names may change.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub legs: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Body {
    /// The title and the names of the legs say what it does.
    #[default]
    Shape,
    /// A circuit whose names are those of the legs.
    Board(Box<Board>),
    /// From a library of AFDK.
    Model(Box<(Model, Params)>),
}

impl Own {
    /// All that makes it this element and no other one. Its key does not: every
    /// drawing gives keys of its own.
    fn content(&self) -> String {
        // Of an element that nobody has brought yet only its numbers are known.
        let number = self.part.filter(|_| matches!(self.body, Body::Shape));
        let all = (&self.name, &self.shape, &self.body, self.edition, number);
        serde_json::to_string(&all).expect("numbers, texts and lists")
    }

    /// The model, unless it is drawn or nobody knows it.
    fn model(&self) -> Option<(Model, Params)> {
        match &self.body {
            // A circuit that is gone is not the element whose name it has.
            Body::Shape if !self.legs.is_empty() => None,
            Body::Shape => {
                let model = model::understand(&self.shape)?;
                let params = model::params(&model);
                Some((model, params))
            }
            Body::Model(m) => Some((**m).clone()),
            Body::Board(_) => None,
        }
    }

    fn element(&self, part: Part, (model, params): (Model, Params)) -> Element {
        Element {
            id: part[1],
            shape: self.shape.clone(),
            model,
            params,
            ..Default::default()
        }
    }
}

/// Far more than anybody draws. They keep a damaged file from taking all the
/// memory.
const ITEMS: usize = 20_000;
pub(crate) const FAR: i32 = 100_000;
/// Nobody looks at a circuit for longer.
pub const TIME: f64 = 1_000_000.0;

/// A delay stays longer than nothing.
const SPREAD: f64 = 90.0;

impl Board {
    /// The name of an element for a person.
    pub(crate) fn called(&self, key: &str) -> String {
        let own = self.library.iter().find(|o| o.key == key);
        let name = own.map_or(key, |o| match o.name.as_str() {
            "" => &o.shape.title,
            _ => &o.name,
        });
        name.into()
    }

    pub fn validate(&self) -> Result<(), Diagnostic> {
        self.check(DEPTH)
    }

    fn check(&self, depth: usize) -> Result<(), Diagnostic> {
        let bad = |code, field: &str| Err(Diagnostic::new(code, format!("input.{field}")));
        let parts = [
            (self.elements.len(), "elements"),
            (self.wires.len(), "wires"),
            (self.names.len(), "names"),
            (self.presses.len(), "presses"),
            (self.library.len(), "library"),
            (self.table.len() + self.diagram.len(), "table"),
        ];
        if let Some((_, field)) = parts.iter().find(|p| p.0 > ITEMS) {
            return bad("board_size", field);
        }
        let near = |v: &[i32]| v.iter().all(|v| (-FAR..=FAR).contains(v));
        if !self.elements.iter().all(|e| near(&e.at)) {
            return bad("board_place", "elements");
        }
        if !self.wires.iter().all(|w| near(w)) {
            return bad("board_place", "wires");
        }
        if !self.names.iter().all(|n| near(&n.at) && near(&n.shift)) {
            return bad("board_place", "names");
        }
        let past = |t: f64| (0.0..=TIME).contains(&t);
        if !past(self.time) || !self.presses.iter().all(|p| past(p.at)) {
            return bad("board_time", "time");
        }
        if !(0.0..=SPREAD).contains(&self.spread) {
            return bad("board_time", "spread");
        }
        let numbers = |e: &Item| {
            let mut all = e.delays.iter().chain(e.waves.iter().flatten());
            all.all(|&d| past(d))
        };
        if !self.elements.iter().all(numbers) {
            return bad("board_time", "elements");
        }
        for own in &self.library {
            if library::by_key(&own.key).is_some() || own.key.is_empty() {
                return bad("board_library_key", "library");
            }
            let Body::Board(inner) = &own.body else {
                continue;
            };
            if depth == 0 {
                return bad("board_depth", "library");
            }
            inner.check(depth - 1)?;
        }
        Ok(())
    }
}

/// Every element that a circuit needs, those inside of others included.
///
/// A key says something only in its own drawing: the first element that a
/// person makes is `own-1` in each of them. What the elements are is kept by
/// their numbers, which are the same everywhere.
#[derive(Debug)]
pub struct Kit {
    /// The keys of one drawing.
    keys: HashMap<String, Part>,
    all: Rc<All>,
}

#[derive(Debug, Default)]
struct All {
    parts: HashMap<Part, Element>,
    /// The drawings inside of elements.
    inside: HashMap<Part, Inside>,
    /// The numbers given to elements that have none from AFDK.
    given: HashMap<String, Part>,
    taken: HashSet<Part>,
    /// Elements that came with their library.
    brought: Vec<Brought>,
    /// The numbers in AFDK of all that belong to a library there.
    theirs: HashMap<Part, Part>,
}

#[derive(Debug)]
struct Brought {
    part: Part,
    edition: u32,
    shape: Shape,
    is: Part,
}

#[derive(Debug)]
struct Inside {
    keys: HashMap<String, Part>,
    missing: Vec<String>,
}

/// Circuits inside of circuits.
const DEPTH: usize = 8;

impl All {
    /// Finds the elements of AFDK's libraries. A person may open a library after
    /// an element that needs it inside, so all drawings are looked through.
    fn collect(&mut self, board: &Board, depth: usize) {
        for own in &board.library {
            if let Body::Board(inner) = &own.body
                && depth > 0
            {
                self.collect(inner, depth - 1);
            }
            let (Some(part), Body::Model(m)) = (own.part, &own.body) else {
                continue;
            };
            let is = self.number(own.content());
            if self.theirs.insert(is, part).is_none() {
                self.parts.insert(is, own.element(is, (**m).clone()));
                self.brought.push(Brought {
                    part,
                    edition: own.edition,
                    shape: own.shape.clone(),
                    is,
                });
            }
        }
    }

    /// What they have inside is of the same edition.
    fn connect(&mut self) {
        for b in &self.brought {
            let element = self.parts.get_mut(&b.is).expect("collected");
            let Model::Net { elements, .. } = &mut element.model else {
                continue;
            };
            for e in elements {
                let same = |o: &&Brought| o.part == e.part && o.edition == b.edition;
                if let Some(o) = self.brought.iter().find(same) {
                    e.part = o.is;
                }
            }
        }
    }

    /// The number of an element, whose library may be there by now.
    fn part(&mut self, own: &Own) -> Part {
        if let (Some(part), Body::Shape) = (own.part, &own.body) {
            let real = |b: &&Brought| b.part == part && sheet::alike(&b.shape, &own.shape);
            if let Some(b) = self.brought.iter().find(real) {
                return b.is;
            }
            let is = self.number(own.content());
            self.theirs.insert(is, part);
            return is;
        }
        self.number(own.content())
    }

    /// The same numbers for the same content. They have 32 bits, so another
    /// content may fall on them, and then it takes the next ones.
    fn number(&mut self, content: String) -> Part {
        if let Some(&part) = self.given.get(&content) {
            return part;
        }
        let mut part = library::part(&content);
        while !self.taken.insert(part) {
            part[1] = part[1].wrapping_add(1);
        }
        self.given.insert(content, part);
        part
    }
}

impl Kit {
    pub fn new(board: &Board) -> Self {
        let mut all = All::default();
        all.collect(board, DEPTH);
        all.connect();
        let mut kit = Self {
            keys: HashMap::new(),
            all: Rc::new(all),
        };
        kit.add(board, DEPTH);
        kit
    }

    fn all(&mut self) -> &mut All {
        Rc::get_mut(&mut self.all).expect("nobody else has it until it is full")
    }

    /// The keys of the drawing, and the elements behind them.
    fn add(&mut self, board: &Board, depth: usize) {
        for own in &board.library {
            let part = self.all().part(own);
            self.keys.entry(own.key.clone()).or_insert(part);
            if self.all.parts.contains_key(&part) {
                continue;
            }
            let model = match &own.body {
                Body::Board(_) if depth == 0 => continue,
                Body::Board(inner) => {
                    let outside = std::mem::take(&mut self.keys);
                    self.add(inner, depth - 1);
                    let model = sheet::element(inner, self, &own.shape);
                    let missing = self.absent(inner);
                    let keys = std::mem::replace(&mut self.keys, outside);
                    self.all().inside.insert(part, Inside { keys, missing });
                    (model, Params::Net(1.0))
                }
                _ => match own.model() {
                    Some(model) => model,
                    None => continue,
                },
            };
            self.all().parts.insert(part, own.element(part, model));
        }
        for item in &board.elements {
            if self.keys.contains_key(&item.part) {
                continue;
            }
            let Some(element) = library::make(&item.part) else {
                continue;
            };
            let part = match library::by_key(&item.part) {
                Some(standard) => standard.part(),
                None => self.all().number(item.part.clone()),
            };
            self.keys.insert(item.part.clone(), part);
            let element = Element {
                id: part[1],
                ..element
            };
            self.all().parts.insert(part, element);
        }
    }

    /// The elements of a drawing that nobody knows, those inside of others
    /// included.
    fn absent(&self, board: &Board) -> Vec<String> {
        let mut all: Vec<String> = vec![];
        for item in &board.elements {
            let names = match self.get(&item.part) {
                Some(_) => self.missing(&item.part),
                None => &[board.called(&item.part)],
            };
            for name in names {
                if !all.contains(name) {
                    all.push(name.clone());
                }
            }
        }
        all
    }

    /// The names of the elements that an element should have inside and that
    /// nobody knows.
    pub fn missing(&self, key: &str) -> &[String] {
        let inside = self.part(key).and_then(|part| self.all.inside.get(&part));
        inside.map_or(&[], |i| &i.missing)
    }

    /// The same elements by the keys of the drawing inside of one of them.
    pub fn inside(&self, key: &str) -> Option<Self> {
        let inside = self.all.inside.get(&self.part(key)?)?;
        Some(Self {
            keys: inside.keys.clone(),
            all: self.all.clone(),
        })
    }

    /// The numbers in AFDK of an element that belongs to somebody else's
    /// library.
    pub fn theirs(&self, part: Part) -> Option<Part> {
        self.all.theirs.get(&part).copied()
    }

    pub fn part(&self, key: &str) -> Option<Part> {
        self.keys.get(key).copied()
    }

    pub fn find(&self, part: Part) -> Option<&Element> {
        let standard = || library::by_part(part).filter(|_| part[0] == STANDARD);
        self.all
            .parts
            .get(&part)
            .or_else(|| standard().map(|s| &s.element))
    }

    pub fn get(&self, key: &str) -> Option<&Element> {
        self.find(self.part(key)?)
    }
}

impl Item {
    pub fn flags(&self, element: &Element) -> Vec<u8> {
        let legs = element.shape.left.len() + element.shape.right.len();
        let inverted = |leg| u8::from(self.inverted.contains(&leg));
        (1..=legs).map(inverted).collect()
    }

    /// The numbers of the element with those that the person has changed.
    pub fn params(&self, element: &Element) -> Params {
        let mut params = element.params.clone();
        let put = |to: &mut [f32]| {
            for (to, &d) in to.iter_mut().zip(&self.delays) {
                *to = d as f32;
            }
        };
        match &mut params {
            Params::Net(scale) => put(std::slice::from_mut(scale)),
            Params::Gate(d) | Params::Automaton(d) => put(d),
            Params::Register(d) => put(d),
            Params::Generator(waves) => {
                // A project keeps them from the last output.
                for (to, wave) in waves.iter_mut().rev().zip(&self.waves) {
                    *to = wave.map(|v| v as f32);
                }
            }
            Params::Memory(contents, d) => {
                put(d);
                // A ROM of a library may come with words of its own.
                if let Model::Memory { flags, .. } = &element.model
                    && (!self.words.is_empty() || contents.is_none() && flags[0] != 0)
                {
                    let size = [1 << flags[1].min(15), u16::from(flags[2])];
                    *contents = Some(pack(size, &self.words));
                }
            }
            Params::Matrix {
                delays,
                size,
                links,
            } => {
                put(delays);
                if let Some(p) = &self.products {
                    size[2] = p.rows.len().max(1) as i32;
                    *links = p.links(size[0] as usize, size[1] as usize);
                }
            }
        }
        params
    }
}

fn pack(size: [u16; 2], words: &[u32]) -> Bits {
    let [count, width] = size.map(usize::from);
    let mut bytes = vec![0; (count * width).div_ceil(8)];
    for (a, word) in words.iter().take(count).enumerate() {
        for i in 0..width {
            if width - 1 - i < 32 && word >> (width - 1 - i) & 1 != 0 {
                let at = a * width + i;
                bytes[at / 8] |= 0x80 >> (at % 8);
            }
        }
    }
    Bits { size, bytes }
}

/// The words from the first one. Zeros at the end are left out.
pub fn unpack(bits: &Bits) -> Vec<u32> {
    let [count, width] = bits.size.map(usize::from);
    let bit = |at: usize| {
        let byte = bits.bytes.get(at / 8).copied().unwrap_or(0);
        u32::from(byte >> (7 - at % 8) & 1)
    };
    let word = |a| (0..width).fold(0u32, |w, i| w << 1 | bit(a * width + i));
    let mut words: Vec<u32> = (0..count).map(word).collect();
    while words.last() == Some(&0) {
        words.pop();
    }
    words
}

impl Products {
    fn links(&self, n: usize, m: usize) -> [Set; 3] {
        let rows = self.rows.len().max(1);
        let set = |len: usize| Set {
            len: len as i32,
            bytes: vec![0; len.div_ceil(32) * 4],
        };
        let mut links = [set(m), set((n + m) * rows), set((n + m) * rows)];
        let mut put = |k: usize, i: usize| links[k].bytes[i / 8] |= 1 << (i % 8);
        for (i, c) in self.inverted.chars().rev().take(m).enumerate() {
            if c == '1' {
                put(0, i);
            }
        }
        for (p, row) in self.rows.iter().enumerate() {
            let (inputs, outputs) = row.split_once(' ').unwrap_or((row, ""));
            for (i, c) in inputs.chars().rev().take(n).enumerate() {
                match c {
                    '0' => put(1, (n + m) * p + i),
                    '1' => put(2, (n + m) * p + i),
                    _ => {}
                }
            }
            for (j, c) in outputs.chars().rev().take(m).enumerate() {
                match c {
                    'i' => put(1, (n + m) * p + n + j),
                    '1' => put(2, (n + m) * p + n + j),
                    _ => {}
                }
            }
        }
        links
    }

    pub fn read(size: [i32; 3], links: &[Set; 3]) -> Self {
        let [n, m, k] = size.map(|v| usize::try_from(v).unwrap_or(0).min(4096));
        let bit = |set: usize, i: usize| {
            let byte = links[set].bytes.get(i / 8);
            byte.is_some_and(|b| b >> (i % 8) & 1 != 0)
        };
        let code = |i: usize, [none, inverted, direct]: [char; 3]| match (bit(1, i), bit(2, i)) {
            (_, true) => direct,
            (true, _) => inverted,
            _ => none,
        };
        let row = |p: usize| {
            let first = (n + m) * p;
            let inputs: String = (0..n)
                .rev()
                .map(|i| code(first + i, ['-', '0', '1']))
                .collect();
            let outputs = (0..m).rev().map(|j| code(first + n + j, ['0', 'i', '1']));
            format!("{inputs} {}", outputs.collect::<String>())
        };
        let inverted = (0..m).rev().map(|j| if bit(0, j) { '1' } else { '0' });
        Self {
            rows: (0..k).map(row).collect(),
            inverted: inverted.collect(),
        }
    }
}
