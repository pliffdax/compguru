//! Build a project from a circuit of gates and its flip-flops.
use crate::{
    File, Result, fail,
    file::Views,
    parts::{Function, Kind, flip},
    sheet::{Chip, Sheet, column},
    storage::{self, Storage},
    stream::encode,
};
use compguru_net::{Network, Node, Plan};
use std::collections::HashMap;

/// Truth tables above this size open slowly in the program.
const MAX_ROWS: usize = 256;
/// Long enough for a value that does not change.
const FOREVER: f32 = 1_000_000.0;
/// The reset at the start lasts longer than a flip-flop needs.
const RESET: f32 = 5.0;
/// A flip-flop is two latches. The first one is open this long before the edge
/// and remembers every 1 it sees, so its data must have settled by then.
const OPEN: usize = 5;
/// From the fall of the clock to the outputs of a flip-flop, with a margin.
const SETTLE: usize = 8;

type Bits = Vec<usize>;

struct Builder<'a> {
    plan: &'a Plan<'a>,
    storage: Vec<Option<&'a Storage>>,
    sheet: Sheet,
    /// Signals of each node, the highest digit first.
    bits: Vec<Bits>,
    /// Inverted outputs of the flip-flops.
    inverse: HashMap<usize, usize>,
    constants: [Option<usize>; 2],
}

/// A drawing of the network, whose inputs named in `storage` are flip-flops.
/// `date` counts days since 30 December 1899.
pub fn project(date: f64, network: &Network, storage: &[Storage]) -> Result<File> {
    storage::check(network, storage)?;
    let plan = network.compile_with_loads(&storage::loads(storage))?;
    let nodes = network.nodes();
    let cell = |n: &Node| storage.iter().find(|s| s.id == n.id);
    let mut b = Builder {
        plan: &plan,
        storage: nodes.iter().map(cell).collect(),
        sheet: Sheet::default(),
        bits: vec![vec![]; nodes.len()],
        inverse: HashMap::new(),
        constants: [None; 2],
    };
    for &i in plan.inputs().iter().chain(plan.order()) {
        if b.bits[i].is_empty() {
            b.node(i);
        }
    }
    let states: Vec<usize> = (0..nodes.len())
        .filter(|&i| b.storage[i].is_some())
        .collect();
    if !states.is_empty() {
        b.memory(&states)?;
    }
    let shown = |of: &dyn Fn(usize) -> bool| -> Vec<String> {
        let all = (0..nodes.len()).filter(|&i| of(i));
        all.flat_map(|i| b.bits[i].iter().map(|&s| b.sheet.signals[s].name.clone()))
            .collect()
    };
    let inputs = shown(&|i| nodes[i].op == "INPUT" && b.storage[i].is_none());
    let memory = shown(&|i| b.storage[i].is_some());
    let outputs = shown(&|i| nodes[i].op == "OUTPUT");
    let table = storage.is_empty() && 1 << plan.input_bits().min(20) <= MAX_ROWS;
    let clock = (!storage.is_empty()).then(|| {
        CLOCKS
            .into_iter()
            .chain([START])
            .map(String::from)
            .collect::<Vec<_>>()
    });
    let columns = clock
        .iter()
        .flatten()
        .chain(&inputs)
        .chain(&memory)
        .chain(&outputs)
        .map(|n| column(n, table));
    let mut views = Views {
        columns: columns.collect(),
        ..Default::default()
    };
    views.rows = match table {
        true => rows(&plan, nodes)?,
        false => vec![vec![0; views.columns.len()]],
    };
    File::diagrammed(
        b.sheet.file(date, views)?,
        &[clock.unwrap_or_default(), inputs, memory, outputs],
    )
}

const CLOCKS: [&str; 2] = ["CLK", "CLK2"];
const START: &str = "RST";

/// The truth table, with its first row repeated as the values of the moment.
fn rows(plan: &Plan<'_>, nodes: &[Node]) -> Result<Vec<Vec<i32>>> {
    let mut rows = vec![];
    for r in 0..1usize << plan.input_bits() {
        let values = plan.evaluate_row(r)?;
        let digits = |op: &str| -> Vec<i32> {
            let mine = nodes.iter().enumerate().filter(|(_, n)| n.op == op);
            mine.flat_map(|(i, n)| {
                let v = values[i];
                (0..n.width).rev().map(move |k| i32::from(v >> k & 1))
            })
            .collect()
        };
        let mut row = digits("INPUT");
        row.extend(digits("OUTPUT"));
        rows.push(row);
    }
    rows.insert(0, rows[0].clone());
    Ok(rows)
}

impl File {
    /// Rows of the timing diagram, with an empty one between the groups.
    fn diagrammed(mut self, groups: &[Vec<String>]) -> Result<Self> {
        let Some(views) = &mut self.views else {
            return fail("afdk_size", "");
        };
        for group in groups {
            let known = |n: &String| views.columns.iter().find(|c| &c.name == n);
            let pins: Vec<_> = group
                .iter()
                .filter_map(known)
                .map(|c| c.pin as u8)
                .collect();
            if !pins.is_empty() {
                views.diagram.extend(pins.into_iter().map(|p| [p, 0]));
                views.diagram.push([0, 0]);
            }
        }
        Ok(self)
    }
}

impl Builder<'_> {
    /// A name the program can store and tell from the others.
    fn free_name(&self, name: &str) -> String {
        let clean: String = name
            .chars()
            .map(|c| match c {
                '₀'..='₉' => char::from(b'0' + (c as u32 - '₀' as u32) as u8),
                // Commas join names, brackets mark digits of a bus.
                ',' | '[' | ']' => '_',
                c if encode(c).is_none() || c.is_control() => '_',
                c => c,
            })
            .take(32)
            .collect();
        let taken = |n: &str| {
            let same = |s: &crate::sheet::Signal| s.name.to_lowercase() == n.to_lowercase();
            [CLOCKS[0], CLOCKS[1], START, "0", "1"].contains(&n)
                || self.sheet.signals.iter().any(same)
        };
        let mut all = std::iter::once(clean.clone())
            .chain((2..).map(|i| format!("{clean}_{i}")))
            .filter(|n| !taken(n));
        all.next().expect("numbers do not end")
    }

    fn names(&self, n: &Node) -> Vec<String> {
        if n.width == 1 {
            return vec![n.label().into()];
        }
        let dot = if n.label().ends_with(|c: char| c.is_ascii_digit()) {
            "."
        } else {
            ""
        };
        (0..n.width)
            .rev()
            .map(|k| format!("{}{dot}{k}", n.label()))
            .collect()
    }

    fn named(&mut self, name: &str, apart: bool) -> usize {
        let name = self.free_name(name);
        self.sheet.signal(&name, apart)
    }

    fn node(&mut self, i: usize) {
        let nodes = self.plan.network().nodes();
        let n = &nodes[i];
        let drivers = &self.plan.drivers()[i];
        let input = |b: &Self, pin: usize, k: usize| b.bits[drivers[pin]][k];
        let width = n.width as usize;
        self.bits[i] = match n.op.as_str() {
            "INPUT" => {
                let names = self.names(n);
                names.iter().map(|name| self.named(name, true)).collect()
            }
            "CONST" => {
                let digits = n.value.bytes().map(|d| self.constant(d == b'1'));
                digits.collect()
            }
            "OUTPUT" => {
                let names = self.names(n);
                (0..width)
                    .map(|k| {
                        let from = input(self, 0, k);
                        let name = self.free_name(&names[k]);
                        if let Some(of) = self.sheet.signals[from].not {
                            let to = self.single(Kind::Inverter, of);
                            self.sheet.signals[to].name = name;
                            return to;
                        }
                        if self.sheet.signals[from].name.is_empty() {
                            self.sheet.signals[from].name = name;
                            return from;
                        }
                        // One line has one name.
                        let to = self.single(Kind::Repeater, from);
                        self.sheet.signals[to].name = name;
                        to
                    })
                    .collect()
            }
            "INV_INPUT" if self.storage[drivers[0]].is_some() => (0..width)
                .map(|k| {
                    let of = input(self, 0, k);
                    self.inverse(of)
                })
                .collect(),
            // A buffer that only feeds flip-flops is the name of a line and no
            // element.
            "BUF" if self.excites(i) => {
                let names = self.names(n);
                (0..width)
                    .map(|k| {
                        let from = input(self, 0, k);
                        let s = &self.sheet.signals[from];
                        if s.name.is_empty() && s.not.is_none() {
                            self.sheet.signals[from].name = self.free_name(&names[k]);
                        }
                        from
                    })
                    .collect()
            }
            // An input that comes inverted as well needs no element.
            "INV_INPUT" => (0..width)
                .map(|k| {
                    let of = input(self, 0, k);
                    self.sheet.not(of)
                })
                .collect(),
            op => (0..width)
                .map(|k| {
                    let inputs: Bits = (0..drivers.len()).map(|p| input(self, p, k)).collect();
                    match op {
                        "NOT" => self.single(Kind::Inverter, inputs[0]),
                        "BUF" => self.single(Kind::Repeater, inputs[0]),
                        "AND" => self.gate(Function::And, false, &inputs),
                        "NAND" => self.gate(Function::And, true, &inputs),
                        "OR" => self.gate(Function::Or, false, &inputs),
                        "NOR" => self.gate(Function::Or, true, &inputs),
                        "XOR" => self.gate(Function::Xor, false, &inputs),
                        _ => self.gate(Function::Xor, true, &inputs),
                    }
                })
                .collect(),
        };
    }

    /// Whether only flip-flops read this node.
    fn excites(&self, i: usize) -> bool {
        let id = &self.plan.network().nodes()[i].id;
        self.storage.iter().flatten().any(|s| s.data.contains(id))
            && self.plan.drivers().iter().all(|d| !d.contains(&i))
    }

    fn constant(&mut self, one: bool) -> usize {
        let known = self.constants[usize::from(one)];
        known.unwrap_or_else(|| {
            let s = self.sheet.signal(if one { "1" } else { "0" }, true);
            let time = match one {
                true => [0.0, FOREVER, 0.0],
                false => [FOREVER, 1.0, 0.0],
            };
            self.sheet.chip(Kind::Generator([time; 2]), &[], s);
            self.constants[usize::from(one)] = Some(s);
            s
        })
    }

    fn inverse(&mut self, of: usize) -> usize {
        if let Some(&s) = self.inverse.get(&of) {
            return s;
        }
        let name = format!("!{}", self.sheet.signals[of].name);
        let s = self.named(&name, true);
        self.inverse.insert(of, s);
        s
    }

    fn single(&mut self, kind: Kind, input: usize) -> usize {
        let s = self.sheet.signal("", false);
        let i = self.sheet.chip(kind, &[(0, input)], s);
        // A free leg reads as 1, which would switch a repeater off.
        let chip = &mut self.sheet.chips[i];
        let free = 1..chip.kind.inputs();
        chip.inverted[free].fill(true);
        s
    }

    /// Wider gates than the library has become a tree of its gates.
    fn gate(&mut self, function: Function, inverted: bool, inputs: &[usize]) -> usize {
        let most = if function == Function::Xor { 2 } else { 8 };
        let mut inputs = inputs.to_vec();
        while inputs.len() > most {
            inputs = inputs
                .chunks(most)
                .map(|part| match part {
                    [one] => *one,
                    _ => self.gate(function, false, part),
                })
                .collect();
        }
        let (kind, by_hand) = Kind::gate(function, inverted, inputs.len());
        let s = self.sheet.signal("", false);
        let output = kind.output(0);
        if function == Function::Or {
            // A free leg reads as 1, so it repeats the last input instead.
            let last = *inputs.last().expect("inputs");
            inputs.resize(kind.inputs(), last);
        }
        let inputs: Vec<_> = inputs.into_iter().enumerate().collect();
        let i = self.sheet.chip(kind, &inputs, s);
        self.sheet.chips[i].inverted[output] = by_hand;
        s
    }

    /// Flip-flops of all states with their clock and reset.
    fn memory(&mut self, states: &[usize]) -> Result<()> {
        let network = self.plan.network();
        let index: HashMap<&str, usize> = network
            .nodes()
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id.as_str(), i))
            .collect();
        let rising = |i: usize| {
            let cell = self.storage[i].expect("a state");
            cell.device.edge == "rising"
        };
        // Each edge has a clock of its own with a short pulse before it.
        let edges: Vec<bool> = [false, true]
            .into_iter()
            .filter(|&edge| states.iter().any(|&i| rising(i) == edge))
            .collect();
        let clocks: Vec<(bool, usize)> = edges
            .into_iter()
            .zip(CLOCKS)
            .map(|(edge, name)| (edge, self.sheet.signal(name, true)))
            .collect();
        let start = self.sheet.signal(START, true);
        for &i in states {
            let cell = self.storage[i].expect("a state");
            let rising = cell.device.edge == "rising";
            let own = |&&(edge, _): &&(bool, usize)| edge == rising;
            let &(_, clock) = clocks.iter().find(own).expect("a clock for each edge");
            let q = self.bits[i].clone();
            let data: Vec<Bits> = cell
                .data
                .iter()
                .map(|id| index.get(id.as_str()).map(|&d| self.bits[d].clone()))
                .collect::<Option<_>>()
                .ok_or_else(|| crate::Diagnostic::new("invalid_storage_data", &cell.id))?;
            let one = |pin: usize| data[pin][0];
            let (kind, excitation): (Kind, Vec<Bits>) = match cell.device.kind.as_str() {
                "D" => (Kind::D, vec![vec![one(0)]]),
                "T" => (Kind::T, vec![vec![one(0)]]),
                "RS" => (Kind::Rs, vec![vec![one(0), one(1)]]),
                "JK" => (Kind::Jk, vec![vec![one(0), one(1)]]),
                _ => {
                    let next = match cell.action.as_str() {
                        "load" => data[0].clone(),
                        "left" => q[1..].iter().copied().chain([one(0)]).collect(),
                        "right" => std::iter::once(one(0))
                            .chain(q[..q.len() - 1].iter().copied())
                            .collect(),
                        "up" => self.count(&q, true, cell.device.modulus),
                        "down" => self.count(&q, false, cell.device.modulus),
                        _ => q.clone(),
                    };
                    (Kind::D, next.into_iter().map(|s| vec![s]).collect())
                }
            };
            for (k, pins) in excitation.into_iter().enumerate() {
                let set = cell.device.initial.as_bytes()[k] == b'1';
                let mut inputs = vec![
                    (kind.clock(), clock),
                    (if set { kind.set() } else { flip::RESET }, start),
                ];
                inputs.extend(kind.data().iter().copied().zip(pins));
                let at = self.sheet.chip(kind.clone(), &inputs, q[k]);
                let chip: &mut Chip = &mut self.sheet.chips[at];
                chip.inverted[kind.clock()] = rising;
                let inverse = self.inverse.get(&q[k]).copied();
                chip.legs[kind.output(1)] = inverse;
            }
        }
        let half = ((SETTLE + OPEN + self.depth()).div_ceil(5) * 5).max(20);
        let period = half * clocks.len();
        for (edge, clock) in clocks {
            // A falling edge ends the period, a rising one comes half of it
            // earlier if there are both.
            let time = match edge {
                false => [period - OPEN, OPEN, 0],
                true => [OPEN, period - OPEN, period - half + OPEN],
            };
            self.sheet
                .chip(Kind::Generator([time.map(|t| t as f32); 2]), &[], clock);
        }
        let reset = [RESET, FOREVER, 0.0];
        self.sheet.chip(Kind::Generator([reset; 2]), &[], start);
        Ok(())
    }

    /// The next word of a counter, digit by digit.
    fn count(&mut self, q: &[usize], up: bool, modulus: i64) -> Bits {
        let digits = q.len();
        let whole = modulus == 0 || modulus == 1 << digits;
        // Counting down is counting up over inverted digits.
        let signs: Bits = match up {
            true => q.to_vec(),
            false => q.iter().map(|&s| self.inverse(s)).collect(),
        };
        // The word after which a short counter starts again.
        let turn = (!whole).then(|| {
            let last = if up { modulus - 1 } else { 0 };
            let word: Bits = (0..digits)
                .map(|k| match last >> (digits - 1 - k) & 1 {
                    1 => q[k],
                    _ => self.inverse(q[k]),
                })
                .collect();
            self.gate(Function::And, false, &word)
        });
        let other = turn.map(|turn| self.single(Kind::Inverter, turn));
        let first = if up { 0 } else { modulus - 1 };
        (0..digits)
            .map(|k| {
                let lower = &signs[k + 1..];
                let next = match lower {
                    [] => self.inverse(q[k]),
                    _ => {
                        let carry = match lower {
                            [one] => *one,
                            _ => self.gate(Function::And, false, lower),
                        };
                        self.gate(Function::Xor, false, &[q[k], carry])
                    }
                };
                let (Some(turn), Some(other)) = (turn, other) else {
                    return next;
                };
                if first >> (digits - 1 - k) & 1 == 1 {
                    return self.gate(Function::Or, false, &[next, turn]);
                }
                self.gate(Function::And, false, &[next, other])
            })
            .collect()
    }

    /// The longest way through the gates.
    fn depth(&self) -> usize {
        let mut depth = vec![0; self.sheet.signals.len()];
        for _ in 0..self.sheet.chips.len() {
            let mut grown = false;
            for c in &self.sheet.chips {
                let (inputs, outputs) = c.legs.split_at(c.kind.inputs());
                if c.kind.memory() {
                    continue;
                }
                let d = inputs.iter().flatten().map(|&s| depth[s]).max();
                let d = d.map_or(0, |d| d + 1);
                for &s in outputs.iter().flatten() {
                    grown |= depth[s] < d;
                    depth[s] = depth[s].max(d);
                }
            }
            if !grown {
                break;
            }
        }
        depth.into_iter().max().unwrap_or(0)
    }
}
