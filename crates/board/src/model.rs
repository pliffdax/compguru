//! What elements do: circuits of gates, and the behaviour that the names of
//! the legs tell about.
use crate::library::STANDARD;
use compguru_afdk::file::{Bits, Leg, Model, Net, Params, Pin, Placed, Set, Shape};
use std::collections::HashMap;

/// The gate that is a little slower loses the race when a circuit starts, so
/// a latch without a reset always starts in the same state.
const SLOW: f32 = 1.000_001;

/// Kinds of pins. The last three work only while the element is selected.
pub const IN: u8 = 2;
pub const OUT: u8 = 4;
pub const IN_IF: u8 = 3;
pub const OUT_IF: u8 = 5;
pub const BOTH: u8 = 7;

/// Beside the trigger of an automaton: it was drawn here and not in AFDK. R
/// leads it to the first state then, and an output that no operation sets is 0.
pub const OWN_MACHINE: u8 = 0x80;

fn pin(name: &str, width: usize, kind: u8, inverted: bool, leg: usize) -> Pin {
    Pin {
        width: width as u8,
        kind,
        inverted: inverted.into(),
        shown: 1,
        leg: leg as u8,
        name: name.into(),
    }
}

/// Every gate of the library: its key, the number and the count of inputs.
pub const GATES: [(&str, u32, usize); 18] = [
    ("and2", 0x7d2e_7d0d, 2),
    ("and3", 0x73a2_ea63, 3),
    ("and4", 0x7b6d_4ef2, 4),
    ("and8", 0x8bea_31c0, 8),
    ("or2", 0xbed2_87de, 2),
    ("or3", 0xd6cd_a0cc, 3),
    ("or4", 0x581e_400a, 4),
    ("or8", 0xbd55_7d18, 8),
    ("nand2", 0xf53b_b0ea, 2),
    ("nand3", 0x69d1_93b8, 3),
    ("nand4", 0xaec8_826b, 4),
    ("nor2", 0x3102_ebb3, 2),
    ("nor3", 0x9891_d916, 3),
    ("nor4", 0x529a_2091, 4),
    ("nor8", 0xefc6_8247, 8),
    ("xor2", 0x1bae_bf5b, 2),
    ("inverter", 0x1b17_97c6, 1),
    ("repeater", 0x0a90_6e74, 2),
];
pub const FULL_ADDER: u32 = 0x5496_3b75;

/// A circuit of other elements. The legs are named from the top of the left
/// side to the bottom of the right one: `!` inverts a leg and `=` makes it
/// work in both directions. A line of the circuit is an element, its inputs,
/// `>` and its outputs. `!` inverts an input and `~` makes the gate slower.
pub fn circuit(names: &str, inner: &[String]) -> Model {
    let mut out = false;
    let mut pins = vec![];
    let mut nets = vec![];
    let mut known: HashMap<&str, usize> = HashMap::new();
    for name in names.split_whitespace() {
        if name == ">" {
            out = true;
            continue;
        }
        let plain = name.trim_start_matches(['!', '=']);
        let kind = match name.starts_with('=') {
            true => BOTH,
            false if out => OUT,
            false => IN,
        };
        pins.push(pin(plain, 1, kind, name.starts_with('!'), pins.len() + 1));
        known.insert(plain, nets.len());
        nets.push(Net {
            ends: vec![],
            pin: pins.len() as u8,
            inner: 0,
        });
    }
    let mut elements = vec![];
    for (k, line) in inner.iter().enumerate() {
        let mut words = line.split_whitespace();
        let key = words.next().expect("an element");
        let plain = key.trim_end_matches('~');
        let gate = GATES.iter().find(|g| g.0 == plain);
        let mut inverted = vec![];
        for name in words {
            if name == ">" {
                // Inputs that the line does not name stay free.
                inverted.resize(gate.map_or(inverted.len(), |g| g.2), 0);
                continue;
            }
            let signal = name.trim_start_matches('!');
            inverted.push(u8::from(signal != name));
            let net = *known.entry(signal).or_insert_with(|| {
                nets.push(Net::default());
                nets.len() - 1
            });
            let leg = inverted.len() as i32;
            nets[net].ends.push([k as i32 + 1, leg]);
        }
        let slow = if plain == key { 1.0 } else { SLOW };
        elements.push(Placed {
            part: [STANDARD, gate.map_or(FULL_ADDER, |g| g.1) as i32],
            inverted,
            params: match gate {
                Some(_) => Params::Gate([slow, 1.0]),
                None => Params::Net(1.0),
            },
        });
    }
    Model::Net {
        nets,
        elements,
        pins,
        spare: 0,
    }
}

/// The smallest gate of the library with room for `n` inputs.
fn least(name: &str, n: usize) -> String {
    let n = [2, 3, 4, 8].into_iter().find(|&k| k >= n).unwrap_or(8);
    format!("{name}{n}")
}

/// One OR of `p0`, `p1` and so on, or several of them one after another. A
/// spare input repeats the last signal, because nothing reads as 1.
fn join(inner: &mut Vec<String>, count: usize) {
    let mut names: Vec<String> = (0..count).map(|p| format!("p{p}")).collect();
    let mut level = 0;
    while level == 0 || names.len() > 1 {
        let last = names.len() <= 8;
        let part = |(i, part): (usize, &[String])| {
            let to = if last {
                "F".into()
            } else {
                format!("q{level}_{i}")
            };
            let key = least("or", part.len());
            let size: usize = key[2..].parse().expect("a number");
            let all = part.iter().chain(std::iter::repeat(&part[part.len() - 1]));
            let all: Vec<&str> = all.take(size).map(String::as_str).collect();
            inner.push(format!("{key} {} > {to}", all.join(" ")));
            to
        };
        names = names.chunks(8).enumerate().map(part).collect();
        level += 1;
    }
}

/// Products of `width` factors each, joined by one OR.
pub fn and_or(count: usize, width: usize) -> Model {
    let name = |i: usize| format!("i{i} ");
    let mut inner: Vec<String> = (0..count)
        .map(|p| {
            let factors: String = (p * width..(p + 1) * width).map(name).collect();
            format!("{} {factors}> p{p}", least("and", width))
        })
        .collect();
    join(&mut inner, count);
    let names: String = (0..count * width).map(name).collect();
    circuit(&format!("{names}> F"), &inner)
}

/// One of `2^digits` inputs goes to the output, or every output gets its own
/// combination of the inputs.
pub fn select(digits: usize, decoder: bool, inverted: bool) -> Model {
    let count = 1 << digits;
    let digit = |i: usize, d: usize| match i >> (digits - 1 - d) & 1 {
        0 => format!("!s{d} "),
        _ => format!("s{d} "),
    };
    let selected = |i: usize| (0..digits).map(|d| digit(i, d)).collect::<String>();
    let address: String = (0..digits).map(|d| format!("s{d} ")).collect();
    let all = |name: &str| {
        (0..count)
            .map(|i| format!("{name}{i} "))
            .collect::<String>()
    };
    if decoder {
        let gate = least("and", digits + 1);
        let inner = |i| format!("{gate} {}V > o{i}", selected(i));
        let inner: Vec<String> = (0..count).map(inner).collect();
        let outputs = all(if inverted { "!o" } else { "o" });
        return circuit(&format!("{address}V > {outputs}"), &inner);
    }
    let gate = least("and", digits + 2);
    let inner = |i| format!("{gate} i{i} {}V > p{i}", selected(i));
    let mut inner: Vec<String> = (0..count).map(inner).collect();
    join(&mut inner, count);
    circuit(&format!("{}{address}V > F", all("i")), &inner)
}

/// Two latches: the first one follows the inputs while C is 1, the second one
/// takes its value when C falls.
pub fn flip_flop(names: &str, set: &str, reset: &str) -> Model {
    let inner = [
        format!("nand3 {set} C > a"),
        format!("nand3 {reset} C > b"),
        "nand3~ S a y > x".into(),
        "nand3 x b R > y".into(),
        "nand2 x c > e".into(),
        "nand2 y c > f".into(),
        "nand3~ S e N > Q".into(),
        "nand3 Q f R > N".into(),
        "inverter C > c".into(),
    ];
    circuit(names, &inner)
}

/// Every line has one repeater for each direction. V chooses the direction,
/// and CS switches both off.
pub fn buffer(width: usize, select: &str) -> Model {
    let mut inner = vec!["nand2 V CS > r".into(), "nand2 CS !V > l".into()];
    for i in 0..width {
        inner.push(format!("repeater L{i} r > R{i}"));
        inner.push(format!("repeater R{i} l > L{i}"));
    }
    let side = |name| {
        (0..width)
            .map(|i| format!("={name}{i} "))
            .collect::<String>()
    };
    circuit(&format!("{}V {select} > {}", side("L"), side("R")), &inner)
}

/// Labels of legs from the top of the left side to the bottom of the right one.
struct Labels<'a>(&'a Shape);

impl Labels<'_> {
    fn leg(&self, n: usize) -> &Leg {
        let left = &self.0.left;
        left.get(n - 1)
            .unwrap_or_else(|| &self.0.right[n - 1 - left.len()])
    }

    fn at(&self, label: &str) -> Option<usize> {
        let all = 1..=self.0.left.len() + self.0.right.len();
        all.clone().find(|&n| self.leg(n).label == label)
    }

    fn circle(&self, n: usize) -> bool {
        self.leg(n).circle != 0
    }

    /// Legs of one side named with this letter and a number: the first one
    /// and how many there are.
    fn group(&self, right: bool, letter: &str) -> Option<[usize; 2]> {
        let (side, before) = match right {
            true => (&self.0.right, self.0.left.len()),
            false => (&self.0.left, 0),
        };
        let mine = |l: &&Leg| {
            let digits = l.label.strip_prefix(letter);
            digits.is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
        };
        let first = side.iter().position(|l| mine(&l))?;
        let count = side.iter().filter(mine).count();
        let together = side[first..].iter().take_while(mine).count() == count;
        together.then_some([before + first + 1, count])
    }
}

/// What an element does, judged by its title and the names of its legs. Other
/// editions of the library have wider registers, adders and multiplexers,
/// which differ from the usual ones only in the number of digits.
pub fn understand(shape: &Shape) -> Option<Model> {
    let l = Labels(shape);
    let (inputs, outputs) = (shape.left.len(), shape.right.len());
    let last = shape.left.last().map(|l| l.label.as_str());
    Some(match shape.title.as_str() {
        "=1" if last == Some("F") && inputs == outputs + 1 => {
            let side = |name: &str| (0..outputs).map(|i| format!("{name}{i} ")).collect();
            let [a, b]: [String; 2] = [side("i"), side("o")];
            let gate = |i| format!("xor2 i{i} F > o{i}");
            let inner: Vec<String> = (0..outputs).map(gate).collect();
            circuit(&format!("{a}F > {b}"), &inner)
        }
        title @ ("&" | "1" | "=1") if outputs == 1 && inputs > 0 => {
            let plain = shape.left.iter().filter(|l| l.label.is_empty()).count();
            let selected = l.at("CS");
            if plain + usize::from(selected.is_some()) != inputs {
                return None;
            }
            let [input, output] = match selected {
                Some(_) => [IN_IF, OUT_IF],
                None => [IN, OUT],
            };
            let mut pins = vec![
                pin("IN", plain, input, false, 1),
                pin("OUT", 1, output, l.circle(inputs + 1), inputs + 1),
            ];
            pins.extend(selected.map(|n| pin("CS", 1, IN, l.circle(n), n)));
            Model::Gate {
                enable: selected.is_some().into(),
                function: match title {
                    "=1" => 3,
                    "1" if plain > 1 => 2,
                    _ => 1,
                },
                inputs: plain as u8,
                pins,
            }
        }
        "G" if inputs == 0 && outputs > 0 => Model::Generator {
            outputs: outputs as u8,
            pins: vec![pin("G", outputs, OUT, false, 1)],
        },
        "RG" => register(&l)?,
        "SM" => {
            let ([_, a], [_, b]) = (l.group(false, "A")?, l.group(false, "B")?);
            let [_, s] = l.group(true, "S")?;
            if a != b || a != s || inputs != 2 * a + 1 || outputs != a + 1 || last != Some("C") {
                return None;
            }
            let side = |name: &str| (0..a).map(|i| format!("{name}{i} ")).collect();
            let [x, y, sum]: [String; 3] = [side("a"), side("b"), side("s")];
            let digit = |i: usize| {
                let from = if i + 1 == a {
                    "C".into()
                } else {
                    format!("c{}", i + 1)
                };
                format!("full-adder a{i} b{i} {from} > c{i} s{i}")
            };
            let inner: Vec<String> = (0..a).map(digit).collect();
            circuit(&format!("{x}{y}C > c0 {sum}"), &inner)
        }
        "MS" if inputs == 2 * outputs + 2 && last == Some("V") => {
            l.at("S").filter(|&n| n == inputs - 1)?;
            let side = |name: &str| (0..outputs).map(|i| format!("{name}{i} ")).collect();
            let [a, b, o]: [String; 3] = [side("a"), side("b"), side("o")];
            let digit = |i| {
                [
                    format!("and3 a{i} !S V > p{i}"),
                    format!("and3 b{i} S V > q{i}"),
                    format!("or2 p{i} q{i} > o{i}"),
                ]
            };
            let inner: Vec<String> = (0..outputs).flat_map(digit).collect();
            circuit(&format!("{a}{b}S V > {o}"), &inner)
        }
        "ROM" | "RAM" => memory(&l, shape.title == "ROM")?,
        "PLM" => {
            let ([x, n], [y, m]) = (l.group(false, "X")?, l.group(true, "Y")?);
            let select = l.at("CS");
            let [input, output] = match select {
                Some(_) => [IN_IF, OUT_IF],
                None => [IN, OUT],
            };
            let mut pins = vec![
                pin("IN", n, input, false, x),
                pin("OUT", m, output, false, y),
            ];
            pins.extend(select.map(|n| pin("CS", 1, IN, l.circle(n), n)));
            Model::Matrix {
                enable: select.is_some().into(),
                size: [n as i32, m as i32],
                pins,
            }
        }
        _ => return None,
    })
}

fn register(l: &Labels) -> Option<Model> {
    let ([d, width], [q, same]) = (l.group(false, "D")?, l.group(true, "Q")?);
    if width != same {
        return None;
    }
    let mut pins = vec![
        pin("D", width, IN, false, d),
        pin("Q", width, OUT, false, q),
    ];
    let mut flags = [0; 7];
    for (flag, clock, other, name) in [
        (1, "<", "DL", "D<"),
        (0, ">", "DR", "D>"),
        (2, "+1", "P+", "P+"),
        (3, "-1", "P-", "P-"),
    ] {
        let Some(at) = l.at(clock) else { continue };
        pins.push(pin(clock, 1, IN, false, at));
        let carry = flag > 1;
        let kind = if carry { OUT } else { IN };
        pins.push(pin(name, 1, kind, carry, l.at(other)?));
        flags[flag] = 1;
    }
    for (flag, name) in [(5, "R"), (4, "S")] {
        let Some(at) = l.at(name) else { continue };
        pins.push(pin(name, 1, IN, true, at));
        flags[flag] = 1;
    }
    pins.push(pin("C", 1, IN, false, l.at("W")?));
    flags[6] = width as u8;
    Some(Model::Register { flags, pins })
}

fn memory(l: &Labels, rom: bool) -> Option<Model> {
    let [a, address] = l.group(false, "A")?;
    let [q, width] = l.group(true, "Q").or_else(|| l.group(true, "D"))?;
    let input = l.group(false, "D");
    let kind = match input {
        None if !rom => BOTH,
        _ => OUT_IF,
    };
    let select = l.at("CS")?;
    let mut pins = vec![
        pin("A", address, IN, false, a),
        pin("D", width, kind, false, q),
        pin("CS", 1, IN, l.circle(select), select),
    ];
    if !rom {
        pins.push(pin("C", 1, IN, false, l.at("C")?));
        pins.push(pin("RD", 1, IN, false, l.at("RD")?));
        pins.extend(input.map(|[d, n]| pin("DIn", n, IN_IF, false, d)));
    }
    let shared = u8::from(!rom && input.is_none());
    Some(Model::Memory {
        flags: [rom.into(), address as u8, width as u8, shared],
        pins,
    })
}

/// Delays of one step, empty memory and no products.
pub fn params(model: &Model) -> Params {
    match model {
        Model::Net { .. } => Params::Net(1.0),
        Model::Gate { .. } => Params::Gate([1.0; 2]),
        Model::Automaton { .. } => Params::Automaton([1.0; 2]),
        Model::Register { .. } => Params::Register([1.0; 4]),
        Model::Generator { outputs, .. } => Params::Generator(
            (0..*outputs)
                .map(|i| [1.0, 1.0, f32::from(i % 2)])
                .collect(),
        ),
        Model::Memory { flags, .. } => {
            let size = [1 << flags[1].min(15), u16::from(flags[2])];
            let bytes = (usize::from(size[0]) * usize::from(size[1])).div_ceil(8);
            let contents = (flags[0] != 0).then(|| Bits {
                size,
                bytes: vec![0; bytes],
            });
            Params::Memory(contents, [1.0; 5])
        }
        Model::Matrix { size: [n, m], .. } => {
            let set = |len: i32| Set {
                len,
                bytes: vec![0; (len as usize).div_ceil(32) * 4],
            };
            Params::Matrix {
                delays: [1.0; 2],
                size: [*n, *m, 1],
                links: [set(*m), set(n + m), set(n + m)],
            }
        }
    }
}
