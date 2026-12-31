//! Elements working in time, event by event.
//!
//! All events of one moment happen together, then the lines take their new
//! values, and then every element whose inputs have changed plans its next
//! events. This is the order in which AFDK does it.
use crate::model::OWN_MACHINE;
use compguru_afdk::file::{Bits, Element, Model, Params, Part, Pin};
use std::{cmp::Reverse, collections::BinaryHeap};

/// Circuits of circuits. A library may be damaged and hold itself.
const DEPTH: usize = 16;
const LEAVES: usize = 200_000;
/// Two gates with the same delay must not switch at the very same moment, or
/// a latch would swing for ever. Every gate is early by its own tiny share, so
/// that a pulse as long as the delay still gets through.
const SHARE: f64 = 1e-9;
/// Changes closer than this are one change for a person.
pub const TOGETHER: f64 = 0.01;

/// What ends a run before its time.
#[derive(Clone, Copy)]
pub struct Bounds<'a> {
    /// Events in all, and those that come without the time going on.
    pub events: usize,
    pub moment: usize,
    /// Changes that are kept for the diagram.
    pub changes: usize,
    /// Asked now and then: nobody waits for the answer any more.
    pub stop: &'a dyn Fn() -> bool,
}

impl Bounds<'_> {
    pub const NONE: Self = Self {
        events: usize::MAX,
        moment: usize::MAX,
        changes: usize::MAX,
        stop: &|| false,
    };
}

impl std::fmt::Debug for Bounds<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} events, {} changes", self.events, self.changes)
    }
}

/// Why a run has ended before its time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halt {
    Stopped,
    Events,
    Changes,
}

/// Events between two questions whether to stop.
const PATIENCE: usize = 4096;

/// An element on the sheet and the line at each of its legs.
#[derive(Clone, Debug)]
pub struct Placed<'a> {
    pub element: &'a Element,
    pub params: &'a Params,
    pub inverted: &'a [u8],
    pub legs: Vec<Option<usize>>,
}

/// The digits of a pin from the highest one: a line, or nothing, which reads
/// as 1, and whether it is inverted.
type Bus = Vec<(Option<usize>, bool)>;

#[derive(Debug)]
struct Port {
    bus: Bus,
    listens: bool,
    /// The first of its drivers.
    drives: Option<usize>,
    seen: Option<u64>,
}

#[derive(Debug, Default)]
struct Counter {
    flags: [bool; 6],
    width: u32,
    data: u64,
    right: u64,
    left: u64,
    reset: bool,
    set: bool,
    up: bool,
    down: bool,
    ready: bool,
    value: u64,
}

#[derive(Debug, Default)]
struct Store {
    rom: bool,
    shared: bool,
    words: Vec<u64>,
    selected: bool,
    reading: bool,
    address: usize,
    data: u64,
}

#[derive(Debug)]
struct Product {
    /// The inputs that matter and the values they must have.
    mask: u64,
    value: u64,
}

#[derive(Debug)]
struct Matrix {
    products: Vec<Product>,
    /// For each output from the lowest: its products and their inversions.
    sums: Vec<(Vec<(usize, bool)>, bool)>,
}

/// A state machine as AFDK has compiled it.
#[derive(Debug)]
struct Automaton {
    /// What the inputs must be for a transition.
    conditions: Vec<Product>,
    /// What the outputs can be.
    words: Vec<u64>,
    /// For each condition and each state in it: the next state and the word.
    steps: Vec<Option<(usize, usize)>>,
    states: usize,
    state: usize,
    clock: bool,
    reset: bool,
    value: u64,
    /// What the outputs are while R holds them, and after that.
    held: u64,
    next: u64,
    /// R leads to the first state. In AFDK it only holds the outputs.
    ours: bool,
    /// Each clock that it has answered: when, from which state and to which.
    went: Vec<Went>,
}

/// The moment of a clock, the state before it and the one after it.
pub type Went = (f64, usize, usize);

#[derive(Debug)]
enum Kind {
    Gate { function: u8, enable: bool },
    Automaton(Automaton),
    Register(Counter),
    Generator(Vec<[f64; 3]>),
    Memory(Store),
    Matrix(Matrix),
}

#[derive(Debug)]
struct Leaf {
    kind: Kind,
    delays: Vec<f64>,
    ports: Vec<Port>,
    /// Events of a gate older than these numbers do not count any more. The
    /// other elements carry out all that they have planned.
    valid: [u32; 2],
}

#[derive(Debug, Clone, Copy)]
struct Driver {
    net: Option<usize>,
    inverted: bool,
    on: bool,
    value: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Event {
    time: f64,
    order: u64,
    /// A leaf, or `usize::MAX` for a line set by a person.
    leaf: usize,
    slot: usize,
    value: u64,
    version: u32,
}

impl Eq for Event {}

impl PartialOrd for Event {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Event {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let time = self.time.total_cmp(&other.time);
        time.then(self.order.cmp(&other.order))
    }
}

#[derive(Debug, Default, Clone)]
struct Line {
    value: bool,
    drivers: Vec<usize>,
    readers: Vec<usize>,
    floating: bool,
    clash: Option<f64>,
    /// Somebody wants to see its history.
    watched: bool,
    /// The value at the start and every change after it.
    history: Vec<(f64, State)>,
}

/// What a line shows. A line that all its elements have let go keeps its
/// last value for those who read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Low,
    High,
    Free,
}

#[derive(Debug)]
pub struct Sim {
    leaves: Vec<Leaf>,
    lines: Vec<Line>,
    /// The line that a line of the sheet is a part of.
    roots: Vec<(usize, bool)>,
    drivers: Vec<Driver>,
    queue: BinaryHeap<Reverse<Event>>,
    /// Events that are not of generators, and which of them are a person's.
    waiting: usize,
    pressed: usize,
    order: u64,
    pub time: f64,
    pub events: usize,
    /// When the time last went on, and how many events there were by then.
    moment: (f64, usize),
    asked: usize,
    changes: usize,
    /// The leaf of each placed element that is not a circuit.
    direct: Vec<Option<usize>>,
    /// Elements inside of others that no library has.
    pub missing: Vec<Part>,
    /// Whether a gate lets a pulse through that is shorter than its delay.
    pub pulses: bool,
    /// The circuit has come to rest with its first inputs. What changes before
    /// that is no clock for our automata.
    started: bool,
}

struct Flat<'f, 'a> {
    find: &'f dyn Fn(Part) -> Option<&'a Element>,
    /// What a line is joined to, and whether the two are opposite.
    parent: Vec<(usize, bool)>,
    leaves: Vec<Leaf>,
    drivers: Vec<Driver>,
    missing: Vec<Part>,
}

impl<'a> Flat<'_, 'a> {
    fn line(&mut self) -> usize {
        self.parent.push((self.parent.len(), false));
        self.parent.len() - 1
    }

    fn root(&self, mut n: usize) -> (usize, bool) {
        let mut inverted = false;
        while self.parent[n].0 != n {
            inverted ^= self.parent[n].1;
            n = self.parent[n].0;
        }
        (n, inverted)
    }

    /// The outer line stays the root, because it is its value that is 1 while
    /// nothing drives it.
    fn join(&mut self, inner: usize, outer: usize, inverted: bool) {
        let (a, pa) = self.root(inner);
        let (b, pb) = self.root(outer);
        if a != b {
            self.parent[a] = (b, pa ^ pb ^ inverted);
        }
    }

    fn place(&mut self, p: &Placed<'a>, scale: f64, depth: usize) {
        let inverted = |leg: usize| p.inverted.get(leg).is_some_and(|&i| i != 0);
        let Model::Net {
            nets,
            elements,
            pins,
            ..
        } = &p.element.model
        else {
            self.leaf(p, scale);
            return;
        };
        if depth == 0 || self.leaves.len() > LEAVES {
            self.missing.push([0, p.element.id]);
            return;
        }
        let scale = match p.params {
            Params::Net(s) => scale * f64::from(*s),
            _ => scale,
        };
        let mut legs: Vec<Vec<Option<usize>>> = elements
            .iter()
            .map(|e| vec![None; e.inverted.len()])
            .collect();
        for net in nets {
            let line = self.line();
            if let Some(pin) = usize::from(net.pin)
                .checked_sub(1)
                .and_then(|i| pins.get(i))
            {
                let leg = usize::from(pin.leg) + usize::from(pin.width);
                let leg = leg.saturating_sub(2 + usize::from(net.inner));
                let outer = p.legs.get(leg).copied().flatten();
                let outer = outer.unwrap_or_else(|| self.line());
                self.join(line, outer, (pin.inverted != 0) ^ inverted(leg));
            }
            for &[chip, leg] in &net.ends {
                let chip = legs.get_mut((chip as usize & 0xffff).wrapping_sub(1));
                let leg = (leg as usize & 0xff).wrapping_sub(1);
                if let Some(end) = chip.and_then(|c| c.get_mut(leg)) {
                    *end = Some(line);
                }
            }
        }
        for (e, legs) in elements.iter().zip(legs) {
            let Some(element) = (self.find)(e.part) else {
                self.missing.push(e.part);
                continue;
            };
            let inner = Placed {
                element,
                params: &e.params,
                inverted: &e.inverted,
                legs,
            };
            self.place(&inner, scale, depth - 1);
        }
    }

    fn port(&mut self, p: &Placed, pin: &Pin) -> Port {
        let bus: Bus = (0..usize::from(pin.width))
            .map(|i| {
                let leg = usize::from(pin.leg) + i - 1;
                let person = p.inverted.get(leg).is_some_and(|&v| v != 0);
                let line = p.legs.get(leg).copied().flatten();
                (line, (pin.inverted != 0) ^ person)
            })
            .collect();
        // 4, 5, 6 and 7 can drive a line, and only 4 does it from the start.
        let drives = (pin.kind & 4 != 0).then_some(self.drivers.len());
        if drives.is_some() {
            self.drivers
                .extend(bus.iter().map(|&(net, inverted)| Driver {
                    net,
                    inverted,
                    on: pin.kind & 1 == 0,
                    // Before the first event everything is 1 where the element
                    // meets the line, unless a person has inverted the leg.
                    value: pin.inverted == 0,
                }));
        }
        Port {
            bus,
            listens: pin.kind & 3 == 2 && pin.kind & 1 == 0,
            drives,
            seen: None,
        }
    }

    fn leaf(&mut self, p: &Placed, scale: f64) {
        let time = |v: &[f32]| v.iter().map(|&v| f64::from(v.max(0.0)) * scale).collect();
        let (kind, pins, delays): (Kind, _, Vec<f64>) = match (&p.element.model, p.params) {
            (
                Model::Gate {
                    function,
                    enable,
                    pins,
                    ..
                },
                Params::Gate(d),
            ) => {
                let kind = Kind::Gate {
                    function: *function,
                    enable: *enable != 0,
                };
                (kind, pins, time(d))
            }
            (
                Model::Automaton {
                    flags,
                    tables,
                    size,
                    depth,
                    cube,
                    pins,
                    ..
                },
                Params::Automaton(d),
            ) if pins.len() == 4 && pins[..2].iter().all(|p| p.width <= 64) => {
                let steps = (*size, usize::from(*depth), &**cube);
                let width = u32::from(pins[1].width);
                let ours = flags[1] & OWN_MACHINE != 0;
                let held = match (ours, flags[0]) {
                    (true, _) => 0,
                    // Of Moore it is the word of the first state.
                    (false, 2) => row(&tables[0], 0).unwrap_or(ones(width)),
                    (false, _) => ones(width),
                };
                let machine = Automaton::new(tables, steps, held, ours);
                (Kind::Automaton(machine), pins, time(d))
            }
            (Model::Register { flags, pins }, Params::Register(d)) => {
                let width = u32::from(flags[6]).min(64);
                let counter = Counter {
                    flags: [0, 1, 2, 3, 4, 5].map(|i| flags[i] != 0),
                    width,
                    value: ones(width),
                    // What is 1 from the start has not become 1.
                    ready: true,
                    ..Default::default()
                };
                (Kind::Register(counter), pins, time(d))
            }
            (Model::Generator { pins, .. }, Params::Generator(waves)) => {
                let waves = waves.iter();
                let waves = waves.map(|w| w.map(|v| f64::from(v.max(0.0)))).collect();
                (Kind::Generator(waves), pins, vec![])
            }
            (Model::Memory { flags, pins }, Params::Memory(contents, d)) => {
                let width = usize::from(flags[2]).min(64);
                let mut words = vec![ones(width as u32); 1 << flags[1].min(16)];
                if let Some(bits) = contents {
                    let step = usize::from(bits.size[1]);
                    for (a, word) in words.iter_mut().enumerate() {
                        let first = a * step;
                        *word = (0..width.min(step)).fold(0, |w, i| {
                            let at = first + step - width.min(step) + i;
                            let byte = bits.bytes.get(at / 8).copied().unwrap_or(0xff);
                            w << 1 | u64::from(byte >> (7 - at % 8) & 1)
                        });
                    }
                }
                let store = Store {
                    rom: flags[0] != 0,
                    shared: flags[3] != 0,
                    data: ones(width as u32),
                    words,
                    ..Default::default()
                };
                (Kind::Memory(store), pins, time(d))
            }
            (
                Model::Matrix { pins, .. },
                Params::Matrix {
                    delays,
                    size,
                    links,
                },
            ) => (Kind::Matrix(matrix(*size, links)), pins, time(delays)),
            _ => {
                self.missing.push([0, p.element.id]);
                return;
            }
        };
        let ports = pins.iter().map(|pin| self.port(p, pin)).collect();
        self.leaves.push(Leaf {
            kind,
            delays,
            ports,
            valid: [0; 2],
        });
    }
}

/// The value of a generator at the start, and when it changes if it does.
fn phase(&[low, high, phase]: &[f64; 3]) -> (bool, Option<f64>) {
    let phase = phase.rem_euclid((low + high).max(f64::MIN_POSITIVE));
    let value = phase >= low && high > 0.0;
    let left = if value { low + high } else { low } - phase;
    (value, (low > 0.0 && high > 0.0).then_some(left))
}

fn ones(width: u32) -> u64 {
    u64::MAX.checked_shr(64 - width).unwrap_or(0)
}

fn matrix(size: [i32; 3], links: &[compguru_afdk::file::Set; 3]) -> Matrix {
    let [n, m, k] = size.map(|v| usize::try_from(v).unwrap_or(0).min(4096));
    let bit = |set: usize, i: usize| {
        let byte = links[set].bytes.get(i / 8);
        byte.is_some_and(|b| b >> (i % 8) & 1 != 0)
    };
    // Nothing, inverted, or direct.
    let link = |i: usize| match (bit(1, i), bit(2, i)) {
        (_, true) => Some(false),
        (true, false) => Some(true),
        _ => None,
    };
    let product = |p: usize| {
        let mut all = Product { mask: 0, value: 0 };
        for i in 0..n.min(64) {
            if let Some(inverted) = link((n + m) * p + i) {
                all.mask |= 1 << i;
                all.value |= u64::from(!inverted) << i;
            }
        }
        all
    };
    let sum = |j: usize| {
        let of = |p| Some((p, link((n + m) * p + n + j)?));
        ((0..k).filter_map(of).collect(), bit(0, j))
    };
    Matrix {
        products: (0..k).map(product).collect(),
        sums: (0..m.min(64)).map(sum).collect(),
    }
}

/// A row of a table as a number. Its bits go from the highest one of a byte.
fn row(table: &Bits, row: usize) -> Option<u64> {
    let [rows, width] = table.size.map(usize::from);
    let bit = |i: usize| {
        let byte = table.bytes.get(i / 8).copied().unwrap_or(0);
        u64::from(byte >> (7 - i % 8) & 1)
    };
    let all = row * width..(row + 1) * width;
    (row < rows && width <= 64).then(|| all.fold(0, |word, i| word << 1 | bit(i)))
}

impl Automaton {
    fn new(
        tables: &[Bits; 5],
        (size, depth, cube): ([u16; 2], usize, &[u8]),
        held: u64,
        ours: bool,
    ) -> Self {
        let [count, states] = size.map(usize::from);
        let condition = |i: usize| Product {
            mask: row(&tables[1], 2 * i).unwrap_or(0),
            value: row(&tables[1], 2 * i + 1).unwrap_or(0),
        };
        let words = (0..).map_while(|i| row(&tables[0], i)).take(256).collect();
        // The states are counted from 1, and 0 says that there is no way.
        let step = |i: usize| match cube.get(i * depth..i * depth + 2)? {
            &[next, word] => Some((usize::from(next).checked_sub(1)?, usize::from(word))),
            _ => None,
        };
        Self {
            conditions: (0..count).map(condition).collect(),
            words,
            steps: (0..cube.len() / depth.max(1)).map(step).collect(),
            states,
            state: 0,
            // What is 1 from the start has not become 1. AFDK sees a clock.
            clock: ours,
            reset: false,
            value: held,
            held,
            next: held,
            ours,
            went: vec![],
        }
    }

    /// The transition that fits the inputs, and the word that it gives.
    fn step(&mut self, input: u64) -> Option<u64> {
        let fits = |(i, c): (usize, &Product)| {
            let step = self.steps.get(i * self.states + self.state).copied()??;
            (input & c.mask == c.value).then_some(step)
        };
        let (next, word) = self.conditions.iter().enumerate().find_map(fits)?;
        self.state = next;
        self.words.get(word).copied()
    }

    /// What R has put to the outputs stays there until the next clock. Ours may
    /// have had one while the outputs were still held.
    fn happen(&mut self, slot: usize, value: u64) {
        match slot {
            0 => (self.value, self.next) = (value, value),
            _ => {
                if self.reset && value == 0 && self.ours {
                    self.value = self.next;
                }
                self.reset = value != 0;
            }
        }
        if self.reset {
            self.value = self.held;
        }
    }

    /// The pins are X, Y, C and R. The outputs take their word at the clock and
    /// keep it, whatever the inputs do after that. There is no `now` before the
    /// moment 0, when the inputs only get the values that they begin with.
    fn react(
        &mut self,
        is: &dyn Fn(usize) -> bool,
        seen: &dyn Fn(usize) -> Option<u64>,
        delays: &[f64],
        now: Option<f64>,
        plans: &mut Vec<(usize, u64, f64)>,
    ) {
        let reset = self.ours && seen(3) == Some(1);
        if reset {
            (self.state, self.next) = (0, 0);
        }
        if is(2) {
            let clock = seen(2) == Some(1);
            if clock && !self.clock && !reset && !(self.ours && now.is_none()) {
                let from = self.state;
                if let Some(word) = self.step(seen(0).unwrap_or(0)) {
                    plans.push((0, word, delays[1]));
                }
                self.went.extend(now.map(|now| (now, from, self.state)));
            }
            self.clock = clock;
        }
        if is(3) {
            plans.push((1, seen(3).unwrap_or(0), delays[0]));
        }
    }
}

impl Store {
    fn word(&self) -> u64 {
        self.words.get(self.address).copied().unwrap_or(0)
    }
}

impl Matrix {
    fn evaluate(&self, input: u64) -> u64 {
        let on = |p: &Product| input & p.mask == p.value;
        let products: Vec<bool> = self.products.iter().map(on).collect();
        self.sums.iter().rev().fold(0, |word, (terms, inverted)| {
            let sum = terms.iter().any(|&(p, i)| products[p] ^ i);
            word << 1 | u64::from(sum ^ inverted)
        })
    }
}

impl Sim {
    /// Makes the delays of every element longer or shorter by up to `percent`.
    /// The same `chance` always gives the same delays.
    pub fn spread(&mut self, percent: f64, chance: u32) {
        let mut seed = u64::from(chance).wrapping_add(1);
        for leaf in &mut self.leaves {
            // SplitMix64, so that neighbours have nothing in common.
            seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = seed;
            z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^= z >> 31;
            let share = (z >> 11) as f64 / (1u64 << 52) as f64 - 1.0;
            for delay in &mut leaf.delays {
                *delay *= 1.0 + share * percent / 100.0;
            }
        }
    }

    /// Elements answer at once. Each keeps a trace of its delay, so that they
    /// still go one after another and a flip-flop keeps its two steps. All of
    /// it is shorter than `TOGETHER`, which joins it into one moment.
    pub fn instant(&mut self) {
        const TRACE: f64 = 1e-5;
        // No two of them are equal, or a latch would swing between them.
        const GOLDEN: f64 = 0.618_033_988_749_895;
        for (i, leaf) in self.leaves.iter_mut().enumerate() {
            let own = 1.0 + 0.1 * (i as f64 * GOLDEN).fract();
            leaf.delays.fill(TRACE * own);
        }
    }

    /// `lines` are those of the sheet. Lines that nothing drives are 1 until
    /// a person sets them, as in AFDK.
    pub fn new<'a>(
        placed: &[Option<Placed<'a>>],
        lines: usize,
        find: &dyn Fn(Part) -> Option<&'a Element>,
    ) -> Self {
        let mut flat = Flat {
            find,
            parent: (0..lines).map(|n| (n, false)).collect(),
            leaves: vec![],
            drivers: vec![],
            missing: vec![],
        };
        let mut direct = vec![];
        for p in placed {
            let first = flat.leaves.len();
            if let Some(p) = p {
                flat.place(p, 1.0, DEPTH);
            }
            let circuit = p
                .as_ref()
                .is_some_and(|p| matches!(p.element.model, Model::Net { .. }));
            direct.push((!circuit && flat.leaves.len() > first).then_some(first));
        }
        let roots: Vec<_> = (0..flat.parent.len()).map(|n| flat.root(n)).collect();
        let mut all = vec![Line::default(); roots.len()];
        let Flat {
            mut leaves,
            mut drivers,
            missing,
            ..
        } = flat;
        for (i, leaf) in leaves.iter_mut().enumerate() {
            for port in &mut leaf.ports {
                for (net, inverted) in &mut port.bus {
                    if let Some(n) = net {
                        let (root, opposite) = roots[*n];
                        (*n, *inverted) = (root, *inverted ^ opposite);
                        all[root].readers.push(i);
                    }
                }
            }
        }
        for (i, d) in drivers.iter_mut().enumerate() {
            if let Some(n) = &mut d.net {
                let (root, opposite) = roots[*n];
                (*n, d.inverted) = (root, d.inverted ^ opposite);
                all[root].drivers.push(i);
            }
        }
        for line in &mut all {
            line.readers.dedup();
            line.value = true;
        }
        for &(root, _) in &roots[..lines] {
            all[root].watched = true;
        }
        let mut sim = Self {
            leaves,
            lines: all,
            roots,
            drivers,
            queue: BinaryHeap::new(),
            waiting: 0,
            pressed: 0,
            order: 0,
            time: 0.0,
            events: 0,
            moment: (0.0, 0),
            asked: 0,
            changes: 0,
            pulses: false,
            started: false,
            direct,
            missing,
        };
        for i in 0..sim.leaves.len() {
            sim.prepare(i);
        }
        for n in 0..sim.lines.len() {
            sim.settle(n);
            let state = sim.lines[n].state();
            sim.lines[n].history.push((0.0, state));
        }
        for i in 0..sim.leaves.len() {
            sim.react(i);
        }
        sim
    }

    /// Keeps the history of these lines only. Without this it is kept for every
    /// line of the sheet.
    pub fn watch(&mut self, lines: impl Iterator<Item = usize>) {
        self.lines.iter_mut().for_each(|l| l.watched = false);
        for line in lines {
            self.lines[self.roots[line].0].watched = true;
        }
    }

    /// Generators begin with the value they have at their phase, and our
    /// automata with zeros. The numbers of a generator are kept from the last
    /// output to the first one.
    fn prepare(&mut self, i: usize) {
        let leaf = &self.leaves[i];
        if let Kind::Automaton(a) = &leaf.kind
            && a.ours
            && let Some(first) = leaf.ports[1].drives
        {
            let count = leaf.ports[1].bus.len();
            for d in &mut self.drivers[first..first + count] {
                d.value = false;
            }
        }
        let Kind::Generator(waves) = &self.leaves[i].kind else {
            return;
        };
        let first = self.leaves[i].ports[0].drives.expect("an output");
        let last = first + waves.len() - 1;
        for (k, wave) in waves.iter().enumerate() {
            self.drivers[last - k].value = phase(wave).0;
        }
    }

    /// Starts the clock and the generators.
    pub fn start(&mut self) {
        self.started = true;
        for i in 0..self.leaves.len() {
            let Kind::Generator(waves) = &self.leaves[i].kind else {
                continue;
            };
            for (k, wave) in waves.clone().iter().enumerate() {
                if let (value, Some(left)) = phase(wave) {
                    self.plan(i, k, u64::from(!value), left);
                }
            }
        }
    }

    /// Lets the circuit come to rest while the generators stand still, and
    /// calls that moment zero. AFDK does it when it enters the Model mode. Says
    /// no and leaves everything as it is if the circuit swings by itself.
    pub fn begin(&mut self, until: f64, bounds: &Bounds<'_>) -> Result<bool, Halt> {
        if !self.rest(until, bounds)? {
            return Ok(false);
        }
        self.time = 0.0;
        self.events = 0;
        self.moment = (0.0, 0);
        self.asked = 0;
        self.changes = 0;
        for line in &mut self.lines {
            let on = line.drivers.iter().filter(|&&d| self.drivers[d].on);
            line.clash = (on.count() > 1).then_some(0.0);
            line.history = vec![(0.0, line.state())];
        }
        Ok(true)
    }

    fn plan(&mut self, leaf: usize, slot: usize, value: u64, after: f64) {
        let version = self.leaves[leaf].valid.get(slot).copied().unwrap_or(0);
        let generator = matches!(self.leaves[leaf].kind, Kind::Generator(_));
        let share = if generator {
            1.0
        } else {
            1.0 - SHARE * (leaf + 1) as f64
        };
        self.waiting += usize::from(!generator);
        self.push(Event {
            time: self.time + after * share,
            order: 0,
            leaf,
            slot,
            value,
            version,
        });
    }

    fn push(&mut self, mut event: Event) {
        self.order += 1;
        event.order = self.order;
        self.queue.push(Reverse(event));
    }

    /// A person gives a line without elements a value at a moment.
    pub fn press(&mut self, line: usize, value: bool, time: f64) {
        let (root, opposite) = self.roots[line];
        self.waiting += 1;
        self.pressed += 1;
        self.push(Event {
            time: time.max(self.time),
            order: 0,
            leaf: usize::MAX,
            slot: root,
            value: (value ^ opposite).into(),
            version: 0,
        });
    }

    /// Whether some element can drive the line.
    pub fn driven(&self, line: usize) -> bool {
        !self.lines[self.roots[line].0].drivers.is_empty()
    }

    pub fn state(&self, line: usize) -> State {
        let (root, opposite) = self.roots[line];
        self.lines[root].state().not(opposite)
    }

    /// What those read who are at the line.
    pub fn value(&self, line: usize) -> bool {
        let (root, opposite) = self.roots[line];
        self.lines[root].value ^ opposite
    }

    /// When two elements first drove the line together.
    pub fn clash(&self, line: usize) -> Option<f64> {
        self.lines[self.roots[line].0].clash
    }

    /// Changes of the line. Those closer than `TOGETHER` are joined.
    pub fn history(&self, line: usize) -> Vec<(f64, State)> {
        let (root, opposite) = self.roots[line];
        let mut all: Vec<(f64, State)> = vec![];
        for &(time, state) in &self.lines[root].history {
            let state = state.not(opposite);
            if all.last().is_some_and(|l| time - l.0 < TOGETHER) {
                all.last_mut().expect("a change").1 = state;
            } else {
                all.push((time, state));
            }
            if all.len() > 1 && all[all.len() - 2].1 == state {
                all.pop();
            }
        }
        all
    }

    /// The words that a memory on the sheet holds now, and which of them it
    /// gives.
    pub fn memory(&self, element: usize) -> Option<(&[u64], Option<usize>)> {
        match &self.leaves[self.direct[element]?].kind {
            Kind::Memory(m) => {
                let on = m.selected && (m.rom || m.reading);
                Some((&m.words, on.then_some(m.address)))
            }
            _ => None,
        }
    }

    /// The state of an automaton on the sheet, from 0.
    pub fn automaton(&self, element: usize) -> Option<usize> {
        match &self.leaves[self.direct[element]?].kind {
            Kind::Automaton(a) => Some(a.state),
            _ => None,
        }
    }

    /// The clocks that an automaton on the sheet has answered.
    pub fn went(&self, element: usize) -> Option<&[Went]> {
        match &self.leaves[self.direct[element]?].kind {
            Kind::Automaton(a) => Some(&a.went),
            _ => None,
        }
    }

    pub fn next(&self) -> Option<f64> {
        self.queue.peek().map(|e| e.0.time)
    }

    /// The next three changes of the first output of a generator on the sheet.
    /// Nothing if it is no generator, or one that stands still.
    pub fn beats(&self, element: usize) -> Option<[f64; 3]> {
        let leaf = (*self.direct.get(element)?)?;
        let Kind::Generator(waves) = &self.leaves[leaf].kind else {
            return None;
        };
        let [low, high, _] = *waves.first()?;
        let mut events = self.queue.iter().map(|e| &e.0);
        let next = events.find(|e| e.leaf == leaf && e.slot == 0)?;
        let after = if next.value != 0 { high } else { low };
        Some([next.time, next.time + after, next.time + low + high])
    }

    /// Nothing will change without a generator or a person.
    pub fn quiet(&self) -> bool {
        self.waiting == 0
    }

    /// Goes to a moment.
    pub fn run(&mut self, until: f64, bounds: &Bounds<'_>) -> Result<(), Halt> {
        while self.next().is_some_and(|t| t <= until + TOGETHER) {
            self.may(bounds)?;
            self.step();
        }
        self.time = self.time.max(until);
        Ok(())
    }

    /// Goes on until nothing changes, and says whether that has happened.
    pub fn rest(&mut self, until: f64, bounds: &Bounds<'_>) -> Result<bool, Halt> {
        while !self.quiet() && self.next().is_some_and(|t| t <= until) {
            self.may(bounds)?;
            self.step();
        }
        Ok(self.quiet())
    }

    /// Goes on until all elements have answered, whatever a person has drawn
    /// for later, and says whether that has happened.
    pub fn calm(&mut self, until: f64, bounds: &Bounds<'_>) -> Result<bool, Halt> {
        while self.waiting > self.pressed && self.next().is_some_and(|t| t <= until) {
            self.may(bounds)?;
            self.step();
        }
        Ok(self.waiting == self.pressed)
    }

    fn may(&mut self, bounds: &Bounds<'_>) -> Result<(), Halt> {
        if self.time > self.moment.0 + TOGETHER {
            self.moment = (self.time, self.events);
        }
        if self.events >= bounds.events || self.events - self.moment.1 >= bounds.moment {
            return Err(Halt::Events);
        }
        if self.changes >= bounds.changes {
            return Err(Halt::Changes);
        }
        if self.events >= self.asked {
            self.asked = self.events + PATIENCE;
            if (bounds.stop)() {
                return Err(Halt::Stopped);
            }
        }
        Ok(())
    }

    /// All events of the nearest moment.
    fn step(&mut self) {
        let Some(now) = self.next() else { return };
        self.time = self.time.max(now);
        let mut lines = vec![];
        let mut leaves = vec![];
        while let Some(Reverse(e)) = self.queue.peek().copied()
            && e.time <= now
        {
            self.queue.pop();
            self.events += 1;
            if e.leaf == usize::MAX {
                self.waiting -= 1;
                self.pressed -= 1;
                let line = &mut self.lines[e.slot];
                if line.drivers.is_empty() && line.value != (e.value != 0) {
                    line.value = e.value != 0;
                    self.changes += line.record(self.time);
                    leaves.extend(&line.readers);
                }
                continue;
            }
            self.happen(e, &mut lines);
            leaves.push(e.leaf);
        }
        lines.sort_unstable();
        lines.dedup();
        for n in lines {
            if self.settle(n) {
                leaves.extend(&self.lines[n].readers);
            }
            self.changes += self.lines[n].record(self.time);
        }
        leaves.sort_unstable();
        leaves.dedup();
        for i in leaves {
            self.react(i);
        }
    }

    /// The value of a line after its drivers have changed.
    fn settle(&mut self, n: usize) -> bool {
        let line = &mut self.lines[n];
        if line.drivers.is_empty() {
            return false;
        }
        let on = line.drivers.iter().map(|&d| &self.drivers[d]);
        let on = on.filter(|d| d.on);
        let count = on.clone().count();
        line.floating = count == 0;
        if count == 0 {
            return false;
        }
        if count > 1 {
            line.clash.get_or_insert(self.time);
        }
        let value = on.clone().all(|d| d.value ^ d.inverted);
        std::mem::replace(&mut line.value, value) != value
    }

    fn output(&mut self, leaf: usize, port: usize, value: u64, lines: &mut Vec<usize>) {
        let port = &self.leaves[leaf].ports[port];
        let Some(first) = port.drives else { return };
        let width = port.bus.len();
        for i in 0..width {
            let d = &mut self.drivers[first + i];
            let value = value >> (width - 1 - i) & 1 != 0;
            if d.value != value {
                d.value = value;
                lines.extend(d.net);
            }
        }
    }

    fn switch(&mut self, leaf: usize, port: usize, on: bool, lines: &mut Vec<usize>) {
        let port = &self.leaves[leaf].ports[port];
        let Some(first) = port.drives else { return };
        for d in &mut self.drivers[first..first + port.bus.len()] {
            if d.on != on {
                d.on = on;
                lines.extend(d.net);
            }
        }
    }

    fn listen(&mut self, leaf: usize, port: usize, on: bool) {
        let port = &mut self.leaves[leaf].ports[port];
        if port.listens != on {
            port.listens = on;
            port.seen = None;
        }
    }

    fn happen(&mut self, e: Event, lines: &mut Vec<usize>) {
        let i = e.leaf;
        let on = e.value != 0;
        let leaf = &mut self.leaves[i];
        if !matches!(leaf.kind, Kind::Generator(_)) {
            self.waiting -= 1;
        }
        match &mut leaf.kind {
            Kind::Gate { .. } | Kind::Matrix(_) => {
                if e.version != leaf.valid[e.slot] {
                    return;
                }
                if e.slot == 0 {
                    self.output(i, 1, e.value, lines);
                } else {
                    self.listen(i, 0, on);
                    self.switch(i, 1, on, lines);
                }
            }
            Kind::Generator(waves) => {
                let [low, high, _] = waves[e.slot];
                let first = leaf.ports[0].drives.expect("an output");
                let d = &mut self.drivers[first + waves.len() - 1 - e.slot];
                d.value = on;
                lines.extend(d.net);
                let after = if on { high } else { low };
                self.plan(i, e.slot, u64::from(!on), after);
            }
            Kind::Automaton(a) => {
                if e.version != leaf.valid[e.slot] {
                    return;
                }
                a.happen(e.slot, e.value);
                let value = a.value;
                self.output(i, 1, value, lines);
            }
            Kind::Register(r) => {
                r.happen(e.slot, e.value);
                let value = r.value;
                let full = value == ones(r.width) && !r.up;
                let empty = value == 0 && !r.down;
                let [_, _, up, down, ..] = r.flags;
                self.output(i, 1, value, lines);
                let first =
                    2 + 2 * usize::from(self.shifts(i, 0)) + 2 * usize::from(self.shifts(i, 1));
                if up {
                    self.output(i, first + 1, full.into(), lines);
                }
                if down {
                    let port = first + 1 + 2 * usize::from(up);
                    self.output(i, port, empty.into(), lines);
                }
            }
            Kind::Memory(m) => {
                match e.slot {
                    0 => m.selected = on,
                    1 => m.reading = on,
                    2 => m.address = e.value as usize,
                    3 => {
                        self.output(i, 1, e.value, lines);
                        return;
                    }
                    _ => {
                        m.data = e.value;
                        return;
                    }
                }
                if e.slot == 2 {
                    if m.rom {
                        let (word, after) = (m.word(), leaf.delays[3]);
                        self.plan(i, 3, word, after);
                    }
                    return;
                }
                let out = m.selected && (m.rom || m.reading);
                let write = m.selected && !m.rom && !m.reading;
                let input = if m.shared { 1 } else { 5 };
                let rom = m.rom;
                self.switch(i, 1, out, lines);
                if !rom {
                    self.listen(i, input, write);
                }
            }
        }
    }

    fn shifts(&self, leaf: usize, flag: usize) -> bool {
        match &self.leaves[leaf].kind {
            Kind::Register(r) => r.flags[flag],
            _ => false,
        }
    }

    /// Reads the inputs, and plans what follows from the changes.
    fn react(&mut self, i: usize) {
        let mut changed = 0u32;
        for (k, port) in self.leaves[i].ports.iter_mut().enumerate() {
            if !port.listens {
                continue;
            }
            let read = |word: u64, &(net, inverted): &(Option<usize>, bool)| {
                let bit = net.is_none_or(|n| self.lines[n].value);
                word << 1 | u64::from(bit ^ inverted)
            };
            let value = port.bus.iter().fold(0, read);
            if port.seen != Some(value) {
                port.seen = Some(value);
                changed |= 1 << k;
            }
        }
        if changed == 0 {
            return;
        }
        let is = |k: usize| changed >> k & 1 != 0;
        let leaf = &mut self.leaves[i];
        let seen = |k: usize| leaf.ports.get(k).and_then(|p| p.seen);
        let delays = leaf.delays.clone();
        // Slot, value and delay of each new event.
        let mut plans: Vec<(usize, u64, f64)> = vec![];
        match &mut leaf.kind {
            Kind::Gate { function, enable } => {
                if is(0) {
                    let value = seen(0).unwrap_or(0);
                    let count = value.count_ones();
                    let result = match function {
                        1 => count as usize == leaf.ports[0].bus.len(),
                        2 => count > 0,
                        _ => count % 2 == 1,
                    };
                    plans.push((0, result.into(), delays[0]));
                }
                if *enable && is(2) {
                    plans.push((1, seen(2).unwrap_or(0), delays[1]));
                }
            }
            Kind::Matrix(m) => {
                if is(0) {
                    let value = m.evaluate(seen(0).unwrap_or(0));
                    plans.push((0, value, delays[0]));
                }
                if is(2) {
                    plans.push((1, seen(2).unwrap_or(0), delays[1]));
                }
            }
            Kind::Generator(_) => {}
            Kind::Automaton(a) => {
                let now = self.started.then_some(self.time);
                a.react(&is, &seen, &delays, now, &mut plans);
                // A word from before the reset comes too late.
                if a.ours && is(3) && seen(3) == Some(1) {
                    leaf.valid[0] += 1;
                }
            }
            Kind::Register(r) => r.react(&is, &seen, &delays, &mut plans),
            Kind::Memory(m) => {
                if is(2) {
                    plans.push((0, seen(2).unwrap_or(0), delays[0]));
                }
                if is(0) {
                    plans.push((2, seen(0).unwrap_or(0), delays[2]));
                }
                if !m.rom {
                    if is(4) {
                        plans.push((1, seen(4).unwrap_or(0), delays[1]));
                    }
                    let input = if m.shared { 1 } else { 5 };
                    if is(input) {
                        plans.push((4, seen(input).unwrap_or(0), delays[4]));
                    }
                    if is(3) && seen(3) == Some(1) {
                        if m.reading {
                            plans.push((3, m.word(), delays[3]));
                        } else if m.selected
                            && let Some(word) = m.words.get_mut(m.address)
                        {
                            *word = m.data;
                        }
                    }
                }
            }
        }
        if !self.pulses && matches!(leaf.kind, Kind::Gate { .. }) {
            for (slot, ..) in &plans {
                leaf.valid[*slot] += 1;
            }
        }
        for (slot, value, after) in plans {
            self.plan(i, slot, value, after);
        }
    }
}

impl Counter {
    fn happen(&mut self, slot: usize, value: u64) {
        let on = value != 0;
        let all = ones(self.width);
        match slot {
            0 => self.data = value,
            1 => self.left = value,
            2 => self.right = value,
            3 => self.reset = on,
            4 => self.set = on,
            5 => self.up = on,
            6 => self.down = on,
            7 => self.value = value,
            8 => self.value = (self.value << 1 | value) & all,
            9 => self.value = self.value >> 1 | value << (self.width - 1),
            10 => self.value = self.value.wrapping_add(1) & all,
            _ => self.value = self.value.wrapping_sub(1) & all,
        }
        if self.reset {
            self.value = 0;
        } else if self.set {
            self.value = all;
        }
    }

    /// The pins are D and Q, then a clock and a second pin for each shift
    /// and count, then R, S and the clock of the parallel load.
    fn react(
        &mut self,
        is: &dyn Fn(usize) -> bool,
        seen: &dyn Fn(usize) -> Option<u64>,
        delays: &[f64],
        plans: &mut Vec<(usize, u64, f64)>,
    ) {
        let on = |k: usize| seen(k) == Some(1);
        if is(0) {
            plans.push((0, seen(0).unwrap_or(0), delays[0]));
        }
        let [right, left, up, down, set, reset] = self.flags;
        let mut port = 2;
        let mut clocks = vec![];
        for (there, latch, operation) in [(left, 1, 8), (right, 2, 9), (up, 5, 10), (down, 6, 11)] {
            if !there {
                continue;
            }
            if operation < 10 && is(port + 1) {
                plans.push((latch, on(port + 1).into(), delays[0]));
            }
            if operation >= 10 && is(port) {
                plans.push((latch, on(port).into(), delays[3]));
            }
            clocks.push((port, operation));
            port += 2;
        }
        let mut latches = vec![];
        for (there, latch) in [(reset, 3), (set, 4)] {
            if there {
                if is(port) {
                    latches.push((latch, on(port).into(), delays[2]));
                }
                port += 1;
            }
        }
        clocks.push((port, 7));
        // A clock works only while all the others are 1.
        let ready = clocks.iter().all(|&(k, _)| on(k));
        if ready && !self.ready {
            for (k, operation) in clocks {
                if is(k) {
                    let value = match operation {
                        7 => self.data,
                        8 => self.left,
                        9 => self.right,
                        _ => 1,
                    };
                    plans.push((operation, value, delays[1]));
                }
            }
        }
        self.ready = ready;
        // After the clock: a reset that leaves at the same moment still holds.
        plans.extend(latches);
    }
}

impl Line {
    fn state(&self) -> State {
        match (self.floating, self.value) {
            (true, _) => State::Free,
            (_, false) => State::Low,
            (_, true) => State::High,
        }
    }

    /// How many changes were added.
    fn record(&mut self, time: f64) -> usize {
        let state = self.state();
        let new = self.watched && self.history.last().is_none_or(|l| l.1 != state);
        if new {
            self.history.push((time, state));
        }
        new.into()
    }
}

impl State {
    fn not(self, inverted: bool) -> Self {
        match (self, inverted) {
            (Self::Low, true) => Self::High,
            (Self::High, true) => Self::Low,
            _ => self,
        }
    }
}
