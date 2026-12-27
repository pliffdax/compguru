//! A drawn circuit: elements, lines and names on a sheet of cells.
use crate::{
    library::{self, STANDARD},
    model, sheet,
};
use compguru_afdk::file::{Bits, Element, Model, Params, Part, Set, Shape};
use compguru_net::Diagnostic;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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
    /// What a memory holds at the start. The rest of the words are 0.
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

/// An element that is not in the standard library.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Own {
    pub key: String,
    pub name: String,
    /// Its numbers in a library of AFDK.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<Part>,
    pub shape: Shape,
    pub body: Body,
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
    pub fn part(&self) -> Part {
        self.part.unwrap_or_else(|| library::part(&self.key))
    }
}

/// Far more than anybody draws. They keep a damaged file from taking all the
/// memory.
const ITEMS: usize = 20_000;
const FAR: i32 = 100_000;
/// Nobody looks at a circuit for longer.
pub const TIME: f64 = 1_000_000.0;

/// A delay stays longer than nothing.
const SPREAD: f64 = 90.0;

impl Board {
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
#[derive(Debug)]
pub struct Kit {
    keys: HashMap<String, Part>,
    parts: HashMap<Part, Element>,
}

/// Circuits inside of circuits.
const DEPTH: usize = 8;

impl Kit {
    pub fn new(board: &Board) -> Self {
        let mut kit = Self {
            keys: HashMap::new(),
            parts: HashMap::new(),
        };
        kit.add(board, DEPTH);
        kit
    }

    fn add(&mut self, board: &Board, depth: usize) {
        for own in &board.library {
            let part = own.part();
            self.keys.insert(own.key.clone(), part);
            if self.parts.contains_key(&part) {
                continue;
            }
            let (model, params) = match &own.body {
                Body::Shape => {
                    let Some(model) = model::understand(&own.shape) else {
                        continue;
                    };
                    let params = model::params(&model);
                    (model, params)
                }
                Body::Model(m) => (**m).clone(),
                Body::Board(inner) => {
                    if depth == 0 {
                        continue;
                    }
                    self.add(inner, depth - 1);
                    (sheet::element(inner, self, &own.shape), Params::Net(1.0))
                }
            };
            let element = Element {
                id: part[1],
                shape: own.shape.clone(),
                model,
                params,
                ..Default::default()
            };
            self.parts.insert(part, element);
        }
        for item in &board.elements {
            if self.keys.contains_key(&item.part) {
                continue;
            }
            if let Some(element) = library::make(&item.part) {
                let part = library::part(&item.part);
                self.keys.insert(item.part.clone(), part);
                self.parts.insert(part, element);
            }
        }
    }

    pub fn part(&self, key: &str) -> Option<Part> {
        self.keys.get(key).copied()
    }

    pub fn find(&self, part: Part) -> Option<&Element> {
        let standard = || library::by_part(part).filter(|_| part[0] == STANDARD);
        self.parts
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
                    && (contents.is_none() || !self.words.is_empty())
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
