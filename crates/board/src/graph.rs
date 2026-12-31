//! A state machine drawn as a flowchart, and what is made of it.
//!
//! The circuit goes through the blocks tact by tact. At each clock it follows
//! the conditions and carries out one operation, whose signals are 1 until the
//! next clock.
use crate::doc::{Board, Body, Item, Name, Own, TIME};
use compguru_afdk::file::{self, Bits, Leg, Model, Params, Pin, Shape};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Far more than anybody draws.
const BLOCKS: usize = 500;
/// A run keeps the inputs in one number, and the outputs in another.
const SIGNALS: usize = 64;
/// AFDK counts states and words with one byte.
const STATES: usize = 255;
/// Ways through conditions. Twenty of them in a row have a million.
const STEPS: usize = 4000;
const LONG: usize = 100;
/// Letters in the text of a block: all signals may be set at once.
const TEXT: usize = 1000;
pub const CLOCK: &str = "C";
pub const RESET: &str = "R";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Begin,
    End,
    #[default]
    Operation,
    Condition,
}

/// The corner of a condition where a line leaves it. The upper one is its door.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Corner {
    Left,
    Right,
    Down,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Block {
    pub id: String,
    pub is: Kind,
    /// The left top corner. A block is as large as one of AFDK.
    pub at: [i32; 2],
    /// The signals of an operation, or the input of a condition.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// The block after it. Of a condition, that at 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    /// That of a condition at 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other: Option<String>,
    /// Where the lines of a condition begin, that at 1 and that at 0. On the
    /// right and on the left if nothing is said.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corners: Option<[Corner; 2]>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Type {
    /// The states stand between the operations.
    #[default]
    Mealy,
    /// The operations are the states.
    Moore,
}

/// The flip-flops that would keep the state if the machine were built of gates.
/// They change the formulas and nothing else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Trigger {
    #[default]
    D,
    T,
    Jk,
    Rs,
}

/// One step, as of any element.
const DELAYS: [f64; 2] = [1.0; 2];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Graph {
    #[serde(rename = "type")]
    pub kind: Type,
    #[serde(skip_serializing_if = "Trigger::usual")]
    pub trigger: Trigger,
    /// From R to the outputs, and from C to them.
    #[serde(skip_serializing_if = "usual")]
    pub delays: [f64; 2],
    pub blocks: Vec<Block>,
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            kind: Type::default(),
            trigger: Trigger::default(),
            delays: DELAYS,
            blocks: vec![],
        }
    }
}

impl Trigger {
    fn usual(&self) -> bool {
        *self == Self::D
    }

    /// The names of the inputs of all flip-flops, the highest digit first. A
    /// signal that is called so keeps its name, and they get `DD1`.
    pub fn inputs<'a>(
        self,
        digits: usize,
        signals: impl Iterator<Item = &'a String> + Clone,
    ) -> Vec<String> {
        let of = |letter: &str| {
            let mut letters = letter.to_owned();
            while signals.clone().any(|s| numbered(s, &letters)) {
                letters += letter;
            }
            let all = (1..=digits).rev().map(move |i| format!("{letters}{i}"));
            all.collect::<Vec<_>>()
        };
        match self {
            Self::D => of("D"),
            Self::T => of("T"),
            Self::Jk => [of("J"), of("K")].concat(),
            Self::Rs => [of("S"), of("R")].concat(),
        }
    }

    /// What these inputs must be for a transition from one code to another. A
    /// JK and an RS do not ask for both.
    pub fn sets(self, digits: usize, from: usize, to: usize) -> Vec<Option<bool>> {
        let bits = |word: usize| (0..digits).rev().map(move |i| word >> i & 1 != 0);
        let pairs = || bits(from).zip(bits(to));
        match self {
            Self::D => bits(to).map(Some).collect(),
            Self::T => pairs().map(|(a, b)| Some(a != b)).collect(),
            Self::Jk => {
                let j = pairs().map(|(a, b)| (!a).then_some(b));
                j.chain(pairs().map(|(a, b)| a.then_some(!b))).collect()
            }
            // What is 1 may be set again, and what is 0 may be reset again.
            Self::Rs => {
                let s = pairs().map(|(a, b)| (!a || !b).then_some(b));
                s.chain(pairs().map(|(a, b)| (a || b).then_some(!b)))
                    .collect()
            }
        }
    }
}

/// `Q12` is `Q` with a number.
pub(crate) fn numbered(name: &str, letters: &str) -> bool {
    let number = name.strip_prefix(letters);
    number.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn usual(delays: &[f64; 2]) -> bool {
    *delays == DELAYS
}

/// What is wrong with a graph, and where.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Fault {
    pub code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block: Option<String>,
    /// The name that it is about, or the exit of a condition: `1` or `0`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The machine works all the same.
    pub mild: bool,
}

/// The exit of a block. Only a condition has the second one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Exit {
    Next,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Step {
    pub from: usize,
    pub to: usize,
    /// For each input what it must be: `1`, `0` or `-`.
    pub when: String,
    /// The outputs that are 1 after it.
    pub out: Vec<String>,
    /// The inputs of the flip-flops that must be 1 for it.
    pub set: Vec<String>,
    /// The lines of the graph that it goes along, one after another.
    pub way: Vec<(String, Exit)>,
}

/// The machine behind a graph.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Machine {
    pub faults: Vec<Fault>,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    /// For each state the block where it is: the one that comes next for a
    /// machine of Mealy, its operation for one of Moore.
    pub states: Vec<String>,
    /// The code of each state, the highest digit first.
    pub codes: Vec<String>,
    pub steps: Vec<Step>,
}

/// The names in the text of a block.
pub(crate) fn names(text: &str) -> Vec<&str> {
    let all = text.split(|c: char| c == ',' || c.is_whitespace());
    let mut seen = HashSet::new();
    all.filter(|n| !n.is_empty() && seen.insert(*n)).collect()
}

/// A way from a state: what the inputs must be, and where it ends.
struct Way<'a> {
    /// The operation on it, if there is one.
    operation: Option<&'a Block>,
    /// The state where it ends. Nothing for a circle of conditions, which waits.
    to: Option<usize>,
    when: Vec<char>,
    lines: Vec<(&'a str, Exit)>,
}

struct Walk<'a> {
    graph: &'a Graph,
    by: HashMap<&'a str, &'a Block>,
    inputs: &'a [String],
    states: Vec<&'a str>,
}

impl<'a> Walk<'a> {
    fn block(&self, id: &Option<String>) -> Option<&'a Block> {
        self.by.get(id.as_deref()?).copied()
    }

    /// The state that begins at a block. The end leads to the begin.
    fn state(&self, block: &Block) -> Option<usize> {
        match block.is {
            Kind::Begin | Kind::End => Some(0),
            _ => self.states.iter().position(|s| *s == block.id),
        }
    }

    /// All ways to the next state from a block that is reached along `before`.
    /// Says no if there are too many.
    fn ways(
        &self,
        start: &'a Block,
        before: Vec<(&'a str, Exit)>,
        room: &mut usize,
    ) -> Option<Vec<Way<'a>>> {
        let mut done = vec![];
        let when = vec!['-'; self.inputs.len()];
        let mut open = vec![(start, when, before)];
        while let Some((at, when, lines)) = open.pop() {
            *room = room.checked_sub(1)?;
            let end = |operation, to, when, lines| Way {
                operation,
                to,
                when,
                lines,
            };
            if at.is != Kind::Condition {
                done.push(match (at.is, self.graph.kind) {
                    (Kind::Operation, Type::Mealy) => {
                        let next = self.block(&at.next)?;
                        let mut lines = lines;
                        lines.push((&at.id, Exit::Next));
                        end(Some(at), self.state(next), when, lines)
                    }
                    (Kind::Operation, Type::Moore) => end(Some(at), self.state(at), when, lines),
                    _ => end(None, Some(0), when, lines),
                });
                continue;
            }
            let input = names(&at.text).first().copied()?;
            let i = self.inputs.iter().position(|n| n == input)?;
            for (value, exit, line) in [('0', &at.other, Exit::Other), ('1', &at.next, Exit::Next)]
            {
                if when[i] != '-' && when[i] != value {
                    continue;
                }
                let next = self.block(exit)?;
                let mut when = when.clone();
                when[i] = value;
                let mut lines = lines.clone();
                lines.push((&at.id, line));
                // Between two operations a machine of Mealy stops where a state
                // stands, and nothing is done in this tact.
                if self.graph.kind == Type::Mealy
                    && let Some(to) = self.state(next)
                {
                    done.push(end(None, Some(to), when, lines));
                    continue;
                }
                // The conditions of this way are those that a line leaves. The
                // block before the first of them is none.
                let here = lines.iter().any(|(id, _)| *id == next.id);
                if next.is == Kind::Condition && here {
                    done.push(end(None, None, when, lines));
                    continue;
                }
                open.push((next, when, lines));
            }
        }
        Some(done)
    }
}

impl Graph {
    /// With a begin that leads to the end. All others come between them.
    pub fn new([begin, end]: [String; 2]) -> Self {
        let block = |id: String, is, y, next| Block {
            id,
            is,
            at: [0, y],
            next,
            ..Default::default()
        };
        let next = Some(end.clone());
        Self {
            blocks: vec![
                block(begin, Kind::Begin, 0, next),
                block(end, Kind::End, 6, None),
            ],
            ..Default::default()
        }
    }

    /// Whether a file can hold it.
    pub fn fits(&self) -> bool {
        let ids: HashSet<&str> = self.blocks.iter().map(|b| b.id.as_str()).collect();
        let one = |b: &Block| {
            let near = |v: &i32| (-100_000..=100_000).contains(v);
            let short = |t: &str, most: usize| t.chars().nth(most).is_none();
            let plain = |c: u8| c.is_ascii_alphanumeric() || c == b'-';
            let id = !b.id.is_empty() && b.id.bytes().all(plain) && short(&b.id, LONG);
            let apart = |[a, b]: [Corner; 2]| a != b;
            let corners = b
                .corners
                .is_none_or(|c| b.is == Kind::Condition && apart(c));
            id && b.at.iter().all(near) && short(&b.text, TEXT) && corners
        };
        let past = |d: &f64| (0.0..=TIME).contains(d);
        self.delays.iter().all(past)
            && self.blocks.len() <= BLOCKS
            && ids.len() == self.blocks.len()
            && self.blocks.iter().all(one)
    }

    /// The names of the inputs and of the outputs in the order of the blocks on
    /// the sheet.
    fn signals(&self) -> [Vec<String>; 2] {
        let mut blocks: Vec<&Block> = self.blocks.iter().collect();
        blocks.sort_by_key(|b| (b.at[1], b.at[0]));
        [Kind::Condition, Kind::Operation].map(|kind| {
            let mut seen = HashSet::new();
            let all = blocks.iter().filter(|b| b.is == kind);
            let all = all.flat_map(|b| match kind {
                Kind::Condition => names(&b.text).into_iter().take(1).collect(),
                _ => names(&b.text),
            });
            let all = all.filter(|n| ![CLOCK, RESET].contains(n) && seen.insert(*n));
            let mut all: Vec<String> = all.map(Into::into).collect();
            all.sort_by_key(|n| natural(n));
            // One more than fits is as wrong as a thousand.
            all.truncate(SIGNALS + 1);
            all
        })
    }

    /// The states, the transitions and all that is wrong.
    pub fn machine(&self) -> Machine {
        let [inputs, outputs] = self.signals();
        let mut faults = self.faults(&inputs, &outputs);
        let wrong = |faults, inputs, outputs| Machine {
            faults,
            inputs,
            outputs,
            ..Default::default()
        };
        if faults.iter().any(|f| !f.mild) {
            return wrong(faults, inputs, outputs);
        }
        let walk = self.walk(&inputs);
        let states: Vec<String> = walk.states.iter().map(|s| (*s).into()).collect();
        let digits = digits(states.len());
        let code = |i: usize| format!("{i:0digits$b}");
        let codes: Vec<String> = (0..states.len()).map(code).collect();
        let signals = inputs.iter().chain(&outputs);
        let triggers = self.trigger.inputs(digits, signals);
        let mut steps = vec![];
        let mut room = STEPS;
        let mut large = states.len() > STATES;
        for (from, id) in walk.states.iter().enumerate() {
            let Some(block) = walk.by.get(id).copied() else {
                continue;
            };
            // Of a machine of Moore the state is behind us already.
            let (start, before) = match (self.kind, block.is) {
                (Type::Moore, _) | (_, Kind::Begin) => {
                    (walk.block(&block.next), vec![(*id, Exit::Next)])
                }
                _ => (Some(block), vec![]),
            };
            let ways = start.and_then(|start| walk.ways(start, before, &mut room));
            let Some(ways) = ways else {
                large = true;
                break;
            };
            steps.extend(ways.into_iter().map(|way| {
                let to = way.to.unwrap_or(from);
                let operation = match (self.kind, way.to) {
                    // Waiting is staying in the same operation.
                    (Type::Moore, None) => Some(block).filter(|b| b.is == Kind::Operation),
                    _ => way.operation,
                };
                let text = operation.map_or("", |b| &b.text);
                let set = self.trigger.sets(digits, from, to).into_iter();
                let set = triggers.iter().zip(set).filter(|(_, v)| *v == Some(true));
                let lines = way.lines.into_iter();
                Step {
                    from,
                    to,
                    when: way.when.into_iter().collect(),
                    out: names(text).into_iter().map(Into::into).collect(),
                    set: set.map(|(name, _)| name.clone()).collect(),
                    way: lines.map(|(id, exit)| (id.into(), exit)).collect(),
                }
            }));
        }
        // From one state first where an input is 1, then where it is 0.
        let turn = |c: char| "10-".find(c);
        steps.sort_by_cached_key(|s: &Step| (s.from, s.when.chars().map(turn).collect::<Vec<_>>()));
        // AFDK counts the words with one byte as well.
        let words: HashSet<&Vec<String>> = steps.iter().map(|s: &Step| &s.out).collect();
        if large || words.len() > STATES {
            faults.push(Fault {
                code: "graph_large",
                block: None,
                name: String::new(),
                mild: false,
            });
            return wrong(faults, inputs, outputs);
        }
        Machine {
            faults,
            inputs,
            outputs,
            states,
            codes,
            steps,
        }
    }

    fn walk<'a>(&'a self, inputs: &'a [String]) -> Walk<'a> {
        let by: HashMap<&str, &Block> = self.blocks.iter().map(|b| (b.id.as_str(), b)).collect();
        let of = |id: &Option<String>| by.get(id.as_deref()?).copied();
        let begin = self.blocks.iter().find(|b| b.is == Kind::Begin);
        // The first one is the begin itself, or what it leads to.
        let mut states: Vec<&str> = vec![];
        let first = begin.map(|b| match self.kind {
            Type::Moore => b,
            Type::Mealy => of(&b.next).filter(|n| n.is != Kind::End).unwrap_or(b),
        });
        states.extend(first.map(|b| b.id.as_str()));
        let reached = self.reached();
        let here = |b: &&Block| b.is == Kind::Operation && reached.contains(b.id.as_str());
        let mut order: Vec<&Block> = self.blocks.iter().filter(here).collect();
        order.sort_by_key(|b| (b.at[1], b.at[0]));
        for b in order {
            let state = match self.kind {
                Type::Moore => Some(b),
                Type::Mealy => of(&b.next).filter(|n| !matches!(n.is, Kind::Begin | Kind::End)),
            };
            if let Some(s) = state
                && !states.contains(&s.id.as_str())
            {
                states.push(&s.id);
            }
        }
        Walk {
            graph: self,
            by,
            inputs,
            states,
        }
    }

    fn faults(&self, inputs: &[String], outputs: &[String]) -> Vec<Fault> {
        let mut all = vec![];
        let mut add = |code, block: Option<&Block>, name: &str, mild| {
            all.push(Fault {
                code,
                block: block.map(|b| b.id.clone()),
                name: name.into(),
                mild,
            });
        };
        let begins: Vec<&Block> = self.of(Kind::Begin).collect();
        match begins[..] {
            [] => add("graph_no_begin", None, "", false),
            [_] => {}
            [_, second, ..] => add("graph_two_begins", Some(second), "", false),
        }
        let known: HashMap<&str, &Block> = self.blocks.iter().map(|b| (b.id.as_str(), b)).collect();
        let leads = |to: &Option<String>| {
            let to = to.as_deref().and_then(|id| known.get(id));
            to.is_some_and(|b| b.is != Kind::Begin)
        };
        for b in &self.blocks {
            let open = match b.is {
                Kind::End => continue,
                Kind::Condition => match (leads(&b.next), leads(&b.other)) {
                    (true, true) => None,
                    (false, _) => Some("1"),
                    _ => Some("0"),
                },
                _ => (!leads(&b.next)).then_some(""),
            };
            if let Some(exit) = open {
                add("graph_open", Some(b), exit, false);
            }
            let here = match b.is {
                Kind::Begin => vec![],
                _ => names(&b.text),
            };
            match (b.is, here.len()) {
                (Kind::Condition, 0) => add("graph_no_input", Some(b), "", false),
                (Kind::Condition, 2..) => add("graph_inputs", Some(b), &b.text, false),
                _ => {}
            }
            for name in here {
                if [CLOCK, RESET].contains(&name) {
                    add("graph_name", Some(b), name, false);
                } else if b.is == Kind::Operation && inputs.iter().any(|i| i == name) {
                    add("graph_both", Some(b), name, false);
                }
            }
        }
        if inputs.len() > SIGNALS || outputs.len() > SIGNALS {
            add("graph_large", None, "", false);
        }
        let seen = self.reached();
        for b in &self.blocks {
            if !seen.contains(b.id.as_str()) && b.is != Kind::Begin {
                add("graph_alone", Some(b), "", true);
            }
        }
        all
    }

    /// The blocks that some way from a begin leads to.
    fn reached(&self) -> HashSet<&str> {
        let by: HashMap<&str, &Block> = self.blocks.iter().map(|b| (b.id.as_str(), b)).collect();
        let mut seen = HashSet::new();
        let mut open: Vec<&Block> = self.of(Kind::Begin).collect();
        while let Some(b) = open.pop() {
            if seen.insert(b.id.as_str()) {
                let next = [&b.next, &b.other].into_iter().flatten();
                open.extend(next.filter_map(|id| by.get(id.as_str()).copied()));
            }
        }
        seen
    }

    fn of(&self, kind: Kind) -> impl Iterator<Item = &Block> {
        self.blocks.iter().filter(move |b| b.is == kind)
    }

    /// The circuit that does what the graph says: one element with a name at
    /// each of its legs. If something is wrong the element stands still, but
    /// it has the same legs.
    pub fn board(&self) -> Board {
        let mut machine = self.machine();
        // The fault is told already, and nobody waits for a thousand legs.
        machine.inputs.truncate(SIGNALS);
        machine.outputs.truncate(SIGNALS);
        let inputs = machine.inputs.iter().map(String::as_str);
        let left: Vec<&str> = inputs.chain([CLOCK, RESET]).collect();
        let right: Vec<&str> = machine.outputs.iter().map(String::as_str).collect();
        let side = |names: &[&str]| -> Vec<Leg> {
            let leg = |(i, name): (usize, &&str)| Leg {
                label: (*name).into(),
                row: i as u8 + 1,
                spare: 0,
                circle: u8::from(*name == RESET),
                slash: u8::from(*name == CLOCK),
            };
            names.iter().enumerate().map(leg).collect()
        };
        let most = left.len().max(right.len()) as i32;
        let shape = Shape {
            left: side(&left),
            right: side(&right),
            fields: 2,
            column: 3,
            size: [10, most + 1],
            at: [1, 1],
            ..Default::default()
        };
        let place = |x: i32| {
            move |(i, name): (usize, &&str)| Name {
                name: (*name).into(),
                at: [x, i as i32 + 1],
                shift: [if x < 0 { -2 } else { 2 }, 0],
            }
        };
        let names = left.iter().enumerate().map(place(-1));
        let names = names.chain(right.iter().enumerate().map(place(shape.size[0] + 1)));
        Board {
            names: names.collect(),
            elements: vec![Item {
                id: "machine".into(),
                part: "machine".into(),
                ..Default::default()
            }],
            library: vec![Own {
                key: "machine".into(),
                name: "FSM".into(),
                shape,
                body: Body::Model(Box::new((
                    machine.model(self),
                    Params::Automaton(self.delays.map(|d| d as f32)),
                ))),
                ..Default::default()
            }],
            ..Default::default()
        }
    }
}

/// So many digits has the code of a state.
pub(crate) fn digits(states: usize) -> usize {
    (usize::BITS - states.saturating_sub(1).leading_zeros()).max(1) as usize
}

/// `x2` comes before `x10`.
fn natural(name: &str) -> (String, u64, String) {
    let digits = name.trim_start_matches(|c: char| !c.is_ascii_digit());
    let head = &name[..name.len() - digits.len()];
    let number: String = digits.chars().take_while(char::is_ascii_digit).collect();
    let value = number.parse().unwrap_or(u64::MAX);
    (head.into(), value, name.into())
}

/// A table of AFDK: its bits go from the highest one of a byte.
fn table(rows: &[u64], width: usize) -> Bits {
    let mut bytes = vec![0u8; (rows.len() * width).div_ceil(8)];
    let bits = rows
        .iter()
        .flat_map(|row| (0..width).rev().map(move |i| row >> i & 1 != 0));
    for (at, _) in bits.enumerate().filter(|b| b.1) {
        bytes[at / 8] |= 0x80 >> (at % 8);
    }
    Bits {
        size: [rows.len() as u16, width as u16],
        bytes,
    }
}

impl Machine {
    pub fn names(self) -> [Vec<String>; 2] {
        [self.inputs, self.outputs]
    }

    /// The tables of AFDK, and the blocks of the graph with the names that they
    /// have there: X1, X2 … and Y1, Y2 …, the first leg with the highest number.
    fn model(&self, graph: &Graph) -> Model {
        let (n, m) = (self.inputs.len(), self.outputs.len());
        let word = |out: &[String]| {
            let on = self.outputs.iter().map(|o| u64::from(out.contains(o)));
            on.fold(0, |word, bit| word << 1 | bit)
        };
        // The first word is that of no operation.
        let mut words = vec![0u64];
        let mut conditions: Vec<[u64; 2]> = vec![];
        let mut cells = HashMap::new();
        for s in &self.steps {
            let bits = |of: &dyn Fn(char) -> bool| {
                s.when.chars().fold(0u64, |w, c| w << 1 | u64::from(of(c)))
            };
            let condition = [bits(&|c| c != '-'), bits(&|c| c == '1')];
            let place = |all: &mut Vec<u64>, value| {
                let known = all.iter().position(|v| *v == value);
                known.unwrap_or_else(|| {
                    all.push(value);
                    all.len() - 1
                })
            };
            let out = place(&mut words, word(&s.out));
            let known = conditions.iter().position(|c| *c == condition);
            let row = known.unwrap_or_else(|| {
                conditions.push(condition);
                conditions.len() - 1
            });
            cells.insert((row, s.from), (s.to, out));
        }
        let states = self.states.len();
        let digits = digits(states);
        let mut triggers: Vec<u64> = vec![];
        let mut cube = vec![0u8; conditions.len() * states * 3];
        let mut order: Vec<_> = cells.into_iter().collect();
        order.sort_unstable();
        for ((row, from), (to, out)) in order {
            let code = to as u64;
            let at = triggers.iter().position(|t| *t == code);
            let trigger = at.unwrap_or_else(|| {
                triggers.push(code);
                triggers.len() - 1
            });
            let cell = (row * states + from) * 3;
            cube[cell..cell + 3].copy_from_slice(&[to as u8 + 1, out as u8, trigger as u8]);
        }
        let all = (1u64 << digits) - 1;
        let triggers: Vec<u64> = triggers.into_iter().flat_map(|t| [all, t]).collect();
        let codes: Vec<u64> = (0..states as u64).collect();
        let pin = |name: &str, kind, width: usize, leg: usize, inverted| Pin {
            width: width as u8,
            kind,
            inverted,
            shown: 1,
            leg: leg as u8,
            name: name.into(),
        };
        Model::Automaton {
            flags: [
                1 + u8::from(graph.kind == Type::Moore),
                crate::model::OWN_MACHINE | (1 + graph.trigger as u8),
                n as u8,
                m as u8,
            ],
            nodes: self.nodes(graph),
            // Nobody sees them before AFDK does, and `write` lays them.
            wires: vec![],
            tables: [
                table(&words, m),
                table(&conditions.concat(), n),
                table(&codes, digits),
                table(&triggers, digits),
                Bits::default(),
            ],
            size: [conditions.len() as u16, states as u16],
            depth: 3,
            cube,
            pins: vec![
                pin("X", 2, n, 1, 0),
                pin("Y", 4, m, n + 3, 0),
                pin("C", 2, 1, n + 1, 0),
                pin("R", 2, 1, n + 2, 1),
            ],
        }
    }

    fn nodes(&self, graph: &Graph) -> Vec<file::Block> {
        let place = |id: &Option<String>| {
            let at = |id: &String| graph.blocks.iter().position(|b| b.id == *id);
            id.as_ref().and_then(at).map_or(0, |i| i as i32 + 1)
        };
        let begin = graph.of(Kind::Begin).next().map(|b| b.id.clone());
        let block = |b: &Block| {
            let (kind, letter, all) = match b.is {
                Kind::Begin => (1, "", &self.outputs),
                Kind::End => (2, "", &self.outputs),
                Kind::Operation => (3, "Y", &self.outputs),
                Kind::Condition => (4, "X", &self.inputs),
            };
            let number = |name: &&str| all.iter().position(|n| n == name);
            let names = names(&b.text).into_iter();
            let names = names.filter_map(|n| Some(format!("{letter}{}", all.len() - number(&n)?)));
            let text = names.collect::<Vec<_>>().join(",");
            file::Block {
                at: b.at,
                kind,
                text: if letter.is_empty() {
                    String::new()
                } else {
                    text
                },
                links: match b.is {
                    Kind::End => [place(&begin), 0],
                    _ => [place(&b.next), place(&b.other)],
                },
            }
        };
        graph.blocks.iter().map(block).collect()
    }
}
