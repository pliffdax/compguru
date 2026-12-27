//! The contents of `.AFP` projects and `.AFL` libraries.
//!
//! Field order follows the files. Fields whose purpose is unknown are kept as
//! they are, so a file that was read is written back byte for byte.
use crate::{
    Result, fail,
    stream::{Reader, Stream, Writer, hash},
};
use serde::{Deserialize, Serialize};

const PROJECT: u32 = 0xce81_b429;
const LIBRARY: u32 = 0x3fc2_1a9e;

/// Two numbers that name an element: its library and the element itself.
pub type Part = [i32; 2];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Leg {
    pub label: String,
    /// Cells below the top of the element.
    pub row: u8,
    pub spare: u8,
    /// A circle, as for an inverted signal. It does not invert by itself.
    pub circle: u8,
    /// A slash, as for an input that reacts to an edge.
    pub slash: u8,
}

/// How an element looks.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub notes: Vec<(String, u8, u8)>,
    pub left_lines: Vec<(String, u8)>,
    pub right_lines: Vec<(String, u8)>,
    pub left: Vec<Leg>,
    pub right: Vec<Leg>,
    /// 0 for one field, 1 for a column of labels on the left, 2 for both.
    pub fields: u8,
    pub captions: [String; 2],
    pub column: i32,
    pub size: [i32; 2],
    pub title: String,
    pub at: [i32; 2],
}

impl Shape {
    fn pass<S: Stream>(&mut self, s: &mut S) -> Result<()> {
        s.many(&mut self.notes, |s, (a, b, c)| {
            s.text(a)?;
            s.u8(b)?;
            s.u8(c)
        })?;
        for lines in [&mut self.left_lines, &mut self.right_lines] {
            s.many(lines, |s, (a, b)| {
                s.text(a)?;
                s.u8(b)
            })?;
        }
        for legs in [&mut self.left, &mut self.right] {
            s.many(legs, |s, l| {
                s.text(&mut l.label)?;
                for b in [&mut l.row, &mut l.spare, &mut l.circle, &mut l.slash] {
                    s.u8(b)?;
                }
                Ok(())
            })?;
        }
        s.u8(&mut self.fields)?;
        self.captions.iter_mut().try_for_each(|c| s.text(c))?;
        s.i32(&mut self.column)?;
        pair(s, &mut self.size)?;
        s.text(&mut self.title)?;
        pair(s, &mut self.at)
    }
}

/// A named signal of an element or of the drawing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pin {
    pub width: u8,
    /// 2 for an input, 4 for an output, 3, 5, 6 and 7 for shared lines.
    pub kind: u8,
    pub inverted: u8,
    pub shown: u8,
    /// The first of its legs. Legs are counted down the left side of an
    /// element and then down the right one.
    pub leg: u8,
    pub name: String,
}

impl Pin {
    fn pass<S: Stream>(&mut self, s: &mut S) -> Result<()> {
        for b in [
            &mut self.width,
            &mut self.kind,
            &mut self.inverted,
            &mut self.shown,
            &mut self.leg,
        ] {
            s.u8(b)?;
        }
        s.text(&mut self.name)
    }
}

/// Legs joined together.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Net {
    /// The number of an element from 1 and its leg. Only the low byte of the
    /// second number counts, the rest is what was in the memory of AFDK.
    pub ends: Vec<[i32; 2]>,
    /// The number of the pin from 1, or 0 for a line without a name.
    pub pin: u8,
    pub inner: u8,
}

/// An element inside of a circuit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    pub part: Part,
    /// Which legs the person has inverted.
    pub inverted: Vec<u8>,
    pub params: Params,
}

impl Placed {
    fn pass<S: Stream>(&mut self, s: &mut S) -> Result<()> {
        pair(s, &mut self.part)?;
        s.many(&mut self.inverted, |s, b| s.u8(b))?;
        let mut kind = self.params.kind();
        s.u8(&mut kind)?;
        self.params.pass(s, kind)
    }
}

/// Numbers a person changes for one element, such as its delays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Params {
    Net(f32),
    Gate([f32; 2]),
    Automaton([f32; 2]),
    Register([f32; 4]),
    /// For each output: how long it is 0, how long it is 1, and where in this
    /// period it starts. The last output comes first.
    Generator(Vec<[f32; 3]>),
    Memory(Option<Bits>, [f32; 5]),
    Matrix {
        delays: [f32; 2],
        size: [i32; 3],
        links: [Set; 3],
    },
}

impl Default for Params {
    fn default() -> Self {
        Self::Net(1.0)
    }
}

impl Params {
    fn kind(&self) -> u8 {
        match self {
            Self::Net(_) => 1,
            Self::Gate(_) => 2,
            Self::Automaton(_) => 3,
            Self::Register(_) => 4,
            Self::Generator(_) => 5,
            Self::Memory(..) => 6,
            Self::Matrix { .. } => 7,
        }
    }

    fn of(kind: u8) -> Result<Self> {
        Ok(match kind {
            1 => Self::Net(0.0),
            2 => Self::Gate([0.0; 2]),
            3 => Self::Automaton([0.0; 2]),
            4 => Self::Register([0.0; 4]),
            5 => Self::Generator(vec![]),
            6 => Self::Memory(None, [0.0; 5]),
            7 => Self::Matrix {
                delays: [0.0; 2],
                size: [0; 3],
                links: Default::default(),
            },
            _ => return fail("afdk_damaged", ""),
        })
    }

    fn pass<S: Stream>(&mut self, s: &mut S, kind: u8) -> Result<()> {
        if self.kind() != kind {
            *self = Self::of(kind)?;
        }
        match self {
            Self::Net(v) => s.f32(v),
            Self::Gate(v) | Self::Automaton(v) => v.iter_mut().try_for_each(|v| s.f32(v)),
            Self::Register(v) => v.iter_mut().try_for_each(|v| s.f32(v)),
            Self::Generator(v) => {
                let mut n = v.len() as u8;
                s.u8(&mut n)?;
                s.known(v, usize::from(n), |s, v| {
                    v.iter_mut().try_for_each(|v| s.f32(v))
                })
            }
            Self::Memory(contents, v) => {
                let mut filled = u8::from(contents.is_some());
                s.u8(&mut filled)?;
                if filled != 0 {
                    contents.get_or_insert_default().pass(s)?;
                }
                v.iter_mut().try_for_each(|v| s.f32(v))
            }
            Self::Matrix {
                delays,
                size,
                links,
            } => {
                delays.iter_mut().try_for_each(|v| s.f32(v))?;
                size.iter_mut().try_for_each(|v| s.i32(v))?;
                links.iter_mut().try_for_each(|v| v.pass(s))
            }
        }
    }
}

/// A table of bits: words by digits.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bits {
    pub size: [u16; 2],
    pub bytes: Vec<u8>,
}

impl Bits {
    fn pass<S: Stream>(&mut self, s: &mut S) -> Result<()> {
        let [a, b] = &mut self.size;
        s.u16(a)?;
        s.u16(b)?;
        s.bytes(
            &mut self.bytes,
            (usize::from(*a) * usize::from(*b)).div_ceil(8),
        )
    }
}

/// A set of numbers below `len`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Set {
    pub len: i32,
    pub bytes: Vec<u8>,
}

impl Set {
    fn pass<S: Stream>(&mut self, s: &mut S) -> Result<()> {
        s.i32(&mut self.len)?;
        let Ok(len) = usize::try_from(self.len) else {
            return fail("afdk_damaged", "");
        };
        s.bytes(&mut self.bytes, len.div_ceil(32) * 4)
    }
}

/// What an element does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Model {
    /// A circuit of other elements.
    Net {
        nets: Vec<Net>,
        elements: Vec<Placed>,
        pins: Vec<Pin>,
        spare: u8,
    },
    Gate {
        enable: u8,
        /// 1 for AND, 2 for OR, 3 for XOR.
        function: u8,
        inputs: u8,
        pins: Vec<Pin>,
    },
    Automaton {
        flags: [u8; 4],
        nodes: Vec<Block>,
        wires: Vec<Wire>,
        tables: [Bits; 5],
        size: [u16; 2],
        depth: u8,
        cube: Vec<u8>,
        pins: Vec<Pin>,
    },
    /// Counts and shifts in both directions if the flags allow it.
    Register {
        flags: [u8; 7],
        pins: Vec<Pin>,
    },
    Generator {
        outputs: u8,
        pins: Vec<Pin>,
    },
    Memory {
        flags: [u8; 4],
        pins: Vec<Pin>,
    },
    Matrix {
        enable: u8,
        size: [i32; 2],
        pins: Vec<Pin>,
    },
}

impl Default for Model {
    fn default() -> Self {
        Self::Net {
            nets: vec![],
            elements: vec![],
            pins: vec![],
            spare: 1,
        }
    }
}

/// A block of the graph of an automaton.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub at: [i32; 2],
    pub kind: u8,
    pub text: String,
    pub links: [i32; 2],
}

impl Model {
    fn kind(&self) -> u8 {
        match self {
            Self::Net { .. } => 1,
            Self::Gate { .. } => 2,
            Self::Automaton { .. } => 3,
            Self::Register { .. } => 4,
            Self::Generator { .. } => 5,
            Self::Memory { .. } => 6,
            Self::Matrix { .. } => 7,
        }
    }

    fn of(kind: u8) -> Result<Self> {
        let pins = vec![];
        Ok(match kind {
            1 => Self::default(),
            2 => Self::Gate {
                enable: 0,
                function: 0,
                inputs: 0,
                pins,
            },
            3 => Self::Automaton {
                flags: [0; 4],
                nodes: vec![],
                wires: vec![],
                tables: Default::default(),
                size: [0; 2],
                depth: 0,
                cube: vec![],
                pins,
            },
            4 => Self::Register {
                flags: [0; 7],
                pins,
            },
            5 => Self::Generator { outputs: 0, pins },
            6 => Self::Memory {
                flags: [0; 4],
                pins,
            },
            7 => Self::Matrix {
                enable: 0,
                size: [0; 2],
                pins,
            },
            _ => return fail("afdk_damaged", ""),
        })
    }

    fn pass<S: Stream>(&mut self, s: &mut S, kind: u8) -> Result<()> {
        if self.kind() != kind {
            *self = Self::of(kind)?;
        }
        let (pins, count) = match self {
            Self::Net {
                nets,
                elements,
                pins,
                spare,
            } => {
                s.many(nets, |s, n| {
                    s.many(&mut n.ends, pair)?;
                    s.u8(&mut n.pin)?;
                    s.u8(&mut n.inner)
                })?;
                s.many(elements, |s, e| e.pass(s))?;
                s.many(pins, |s, p| p.pass(s))?;
                return s.u8(spare);
            }
            Self::Gate {
                enable,
                function,
                inputs,
                pins,
            } => {
                for b in [&mut *enable, function, inputs] {
                    s.u8(b)?;
                }
                (pins, 2 + usize::from(*enable != 0))
            }
            Self::Automaton {
                flags,
                nodes,
                wires,
                tables,
                size,
                depth,
                cube,
                pins,
            } => {
                flags.iter_mut().try_for_each(|b| s.u8(b))?;
                s.many(nodes, |s, n| {
                    pair(s, &mut n.at)?;
                    s.u8(&mut n.kind)?;
                    s.text(&mut n.text)?;
                    pair(s, &mut n.links)
                })?;
                s.many(wires, |s, w| w.pass(s))?;
                tables.iter_mut().try_for_each(|t| t.pass(s))?;
                size.iter_mut().try_for_each(|v| s.u16(v))?;
                s.u8(depth)?;
                let len = usize::from(size[0]) * usize::from(size[1]) * usize::from(*depth);
                s.bytes(cube, len)?;
                (pins, 4)
            }
            Self::Register { flags, pins } => {
                flags.iter_mut().try_for_each(|b| s.u8(b))?;
                let two = flags[..4].iter().filter(|&&f| f != 0).count();
                let one = flags[4..6].iter().filter(|&&f| f != 0).count();
                (pins, 3 + 2 * two + one)
            }
            Self::Generator { outputs, pins } => {
                s.u8(outputs)?;
                (pins, 1)
            }
            Self::Memory { flags, pins } => {
                flags.iter_mut().try_for_each(|b| s.u8(b))?;
                let count = match (flags[0], flags[3]) {
                    (0, 0) => 6,
                    (0, _) => 5,
                    _ => 3,
                };
                (pins, count)
            }
            Self::Matrix { enable, size, pins } => {
                s.u8(enable)?;
                pair(s, size)?;
                (pins, 2 + usize::from(*enable != 0))
            }
        };
        s.known(pins, count, |s, p| p.pass(s))
    }
}

/// An element on the sheet. Cells are counted to the right and down.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Symbol {
    /// Left, top, right and bottom.
    pub frame: [i32; 4],
    pub back: [i32; 2],
    pub at: [i32; 2],
    /// Which legs have a circle after the inversions of the person.
    pub left: Vec<u8>,
    pub right: Vec<u8>,
    pub part: Part,
    pub shape: Shape,
}

impl Symbol {
    fn pass<S: Stream>(&mut self, s: &mut S) -> Result<()> {
        self.frame.iter_mut().try_for_each(|v| s.i32(v))?;
        pair(s, &mut self.back)?;
        pair(s, &mut self.at)?;
        let left = s.count(self.left.len())?;
        let right = s.count(self.right.len())?;
        s.bytes(&mut self.left, left)?;
        s.bytes(&mut self.right, right)?;
        pair(s, &mut self.part)?;
        self.shape.pass(s)
    }
}

/// A straight line, or a name of a signal in one point when `by` is zero.
/// Lines meet only where their ends are.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wire {
    pub signal: Pin,
    pub at: [i32; 2],
    pub by: [i32; 2],
    /// Where the name stands: how far to the right and down.
    pub name: [i32; 2],
}

impl Wire {
    fn pass<S: Stream>(&mut self, s: &mut S) -> Result<()> {
        self.signal.pass(s)?;
        pair(s, &mut self.at)?;
        pair(s, &mut self.by)?;
        pair(s, &mut self.name)
    }
}

/// The circuit of a project, or one element of a library.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Element {
    pub id: i32,
    pub shape: Shape,
    pub model: Model,
    pub params: Params,
    /// The drawing of a circuit, in the order of its elements.
    pub symbols: Vec<Symbol>,
    pub wires: Vec<Wire>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Library { id: i32, spare: u8 },
    Folder,
    Element(Box<Element>),
}

/// A file is one item. Libraries keep folders with elements inside of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    /// Days since 30 December 1899.
    pub date: f64,
    pub note: String,
    pub content: Content,
    pub items: Vec<Item>,
}

impl Default for Item {
    fn default() -> Self {
        Self {
            name: String::new(),
            date: 0.0,
            note: String::new(),
            content: Content::Folder,
            items: vec![],
        }
    }
}

/// Folders inside of folders. A damaged file must not exhaust the stack.
const DEPTH: usize = 32;

impl Item {
    fn pass<S: Stream>(&mut self, s: &mut S, depth: usize) -> Result<()> {
        if depth == 0 {
            return fail("afdk_damaged", "");
        }
        s.text(&mut self.name)?;
        s.f64(&mut self.date)?;
        s.text(&mut self.note)?;
        let kind = match self.content {
            Content::Library { .. } => 2,
            Content::Folder => 3,
            Content::Element(_) => 4,
        };
        let mut next = kind;
        s.u8(&mut next)?;
        if next != kind {
            self.content = match next {
                2 => Content::Library { id: 0, spare: 0 },
                3 => Content::Folder,
                4 => Content::Element(Box::default()),
                _ => return fail("afdk_damaged", ""),
            };
        }
        match &mut self.content {
            Content::Library { id, spare } => {
                s.i32(id)?;
                s.u8(spare)?;
            }
            Content::Folder => {}
            Content::Element(e) => {
                s.i32(&mut e.id)?;
                let mut kind = e.model.kind();
                s.u8(&mut kind)?;
                e.shape.pass(s)?;
                e.model.pass(s, kind)?;
                e.params.pass(s, kind)?;
                if kind == 1 {
                    s.many(&mut e.symbols, |s, v| v.pass(s))?;
                    s.many(&mut e.wires, |s, v| v.pass(s))?;
                }
            }
        }
        s.many(&mut self.items, |s, v| v.pass(s, depth - 1))
    }
}

/// A column of the table of signals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Column {
    /// Whether the truth table goes through its values or shows them.
    pub listed: u8,
    pub spare: u8,
    /// The number of the pin from 1.
    pub pin: i32,
    pub first: i32,
    pub width: i32,
    pub checked: u8,
    pub name: String,
}

/// What a project keeps next to its circuit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Views {
    /// Rows of the timing diagram: a pin from 1, or 0 for an empty one.
    pub diagram: Vec<[u8; 2]>,
    pub columns: Vec<Column>,
    /// Values that the program does not look at, and then the rows of the truth
    /// table.
    pub rows: Vec<Vec<i32>>,
}

impl Views {
    fn pass<S: Stream>(&mut self, s: &mut S) -> Result<()> {
        s.many(&mut self.diagram, |s, v| s.raw(v))?;
        s.many(&mut self.columns, |s, c| {
            s.u8(&mut c.listed)?;
            s.u8(&mut c.spare)?;
            for v in [&mut c.pin, &mut c.first, &mut c.width] {
                s.i32(v)?;
            }
            s.u8(&mut c.checked)?;
            s.text(&mut c.name)
        })?;
        let rows = s.count(self.rows.len())?;
        let width = s.count(self.rows.first().map_or(0, Vec::len))?;
        if s.left().is_some_and(|left| left / 4 < rows * width) {
            return fail("afdk_damaged", "");
        }
        s.known(&mut self.rows, rows, |s, row| {
            s.known(row, width, |s, v| s.i32(v))
        })
    }
}

/// A whole file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    pub item: Item,
    /// Projects have it, libraries do not.
    pub views: Option<Views>,
}

impl File {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let Some((body, sum)) = bytes.split_last_chunk::<4>() else {
            return fail("afdk_damaged", "");
        };
        let views = match u32::from_le_bytes(*sum) ^ hash(body) {
            PROJECT => Some(Views::default()),
            LIBRARY => None,
            _ => return fail("afdk_damaged", ""),
        };
        let mut file = Self {
            item: Item::default(),
            views,
        };
        let mut s = Reader(body);
        file.pass(&mut s)?;
        if !s.0.is_empty() {
            return fail("afdk_damaged", "");
        }
        Ok(file)
    }

    pub fn write(&self) -> Result<Vec<u8>> {
        let mut s = Writer::default();
        // One pass serves both directions and so borrows as if it were reading.
        self.clone().pass(&mut s)?;
        let key = if self.views.is_some() {
            PROJECT
        } else {
            LIBRARY
        };
        let sum = hash(&s.0) ^ key;
        s.0.extend(sum.to_le_bytes());
        Ok(s.0)
    }

    fn pass<S: Stream>(&mut self, s: &mut S) -> Result<()> {
        self.item.pass(s, DEPTH)?;
        self.views.as_mut().map_or(Ok(()), |v| v.pass(s))
    }
}

fn pair<S: Stream>(s: &mut S, v: &mut [i32; 2]) -> Result<()> {
    v.iter_mut().try_for_each(|v| s.i32(v))
}
