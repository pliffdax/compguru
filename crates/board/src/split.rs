//! Elements of other sizes made of the gates that AFDK has.
use crate::{doc::Kit, model::OUT, sheet::kind};
use compguru_afdk::file::{Element, Model};
use compguru_net::{Network, Node, Wire};
use std::collections::HashMap;

/// The gates of the library have no more inputs.
const WIDE: usize = 8;

/// Gates and the lines between them. Each line has one source.
#[derive(Default)]
struct Flat {
    /// The operation, the lines at its inputs and the one at its output.
    gates: Vec<(&'static str, Vec<usize>, usize)>,
    lines: usize,
    inverse: HashMap<usize, usize>,
}

impl Flat {
    fn line(&mut self) -> usize {
        self.lines += 1;
        self.lines - 1
    }

    fn gate(&mut self, op: &'static str, inputs: Vec<usize>) -> usize {
        let line = self.line();
        self.gates.push((op, inputs, line));
        line
    }

    fn not(&mut self, line: usize, inverted: bool) -> usize {
        if !inverted {
            return line;
        }
        if let Some(&l) = self.inverse.get(&line) {
            return l;
        }
        let l = self.gate("NOT", vec![line]);
        self.inverse.insert(line, l);
        l
    }

    /// A free input reads as 1.
    fn read(&mut self, line: Option<usize>, inverted: bool) -> usize {
        match line {
            Some(line) => self.not(line, inverted),
            None => self.gate(if inverted { "0" } else { "1" }, vec![]),
        }
    }

    /// Leaves only the gates that these lines depend on.
    fn keep(&mut self, mut lines: Vec<usize>) {
        let mut source: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, gate) in self.gates.iter().enumerate() {
            source.entry(gate.2).or_default().push(i);
        }
        let mut needed = vec![false; self.gates.len()];
        while let Some(line) = lines.pop() {
            for i in source.remove(&line).unwrap_or_default() {
                needed[i] = true;
                lines.extend(&self.gates[i].1);
            }
        }
        let mut needed = needed.into_iter();
        self.gates.retain(|_| needed.next() == Some(true));
    }

    /// Says no if there is something else than gates inside.
    fn add(&mut self, kit: &Kit, e: &Element, flags: &[u8], legs: &[Option<usize>]) -> Option<()> {
        let flag = |leg: usize| flags.get(leg).is_some_and(|&f| f != 0);
        match &e.model {
            Model::Gate {
                enable: 0,
                function,
                inputs,
                pins,
            } => {
                let n = usize::from(*inputs);
                let mut all: Vec<usize> = (0..n).map(|i| self.read(legs[i], flag(i))).collect();
                let (plain, inverse) = match (function, n) {
                    (_, 1) => ("BUF", "NOT"),
                    (1, _) => ("AND", "NAND"),
                    (2, _) => ("OR", "NOR"),
                    _ => ("XOR", "XNOR"),
                };
                // XOR has two inputs in the library, so it goes in pairs.
                let most = if plain == "XOR" { 2 } else { WIDE };
                while all.len() > most {
                    let mut next = vec![];
                    for part in all.chunks(most) {
                        next.push(match part {
                            [one] => *one,
                            _ => self.gate(plain, part.to_vec()),
                        });
                    }
                    all = next;
                }
                let inverted = (pins[1].inverted != 0) ^ flag(n);
                let output = legs[n].unwrap_or_else(|| self.line());
                let op = if inverted { inverse } else { plain };
                self.gates.push((op, all, output));
                Some(())
            }
            Model::Net {
                nets,
                elements,
                pins,
                ..
            } => {
                let mut inner: Vec<Vec<Option<usize>>> = elements
                    .iter()
                    .map(|e| vec![None; e.inverted.len()])
                    .collect();
                for net in nets {
                    let line = match usize::from(net.pin).checked_sub(1) {
                        None => self.line(),
                        Some(i) => {
                            let p = &pins[i];
                            let leg = usize::from(p.leg + p.width - 1 - net.inner) - 1;
                            let inverted = (p.inverted != 0) ^ flag(leg);
                            match p.kind {
                                2 => self.read(legs[leg], inverted),
                                4 => {
                                    let outer = legs[leg].unwrap_or_else(|| self.line());
                                    if inverted {
                                        let line = self.line();
                                        self.gates.push(("NOT", vec![line], outer));
                                        line
                                    } else {
                                        outer
                                    }
                                }
                                _ => return None,
                            }
                        }
                    };
                    for &[e, leg] in &net.ends {
                        inner[(e & 0xffff) as usize - 1][(leg & 0xff) as usize - 1] = Some(line);
                    }
                }
                for (placed, legs) in elements.iter().zip(inner) {
                    self.add(kit, kit.find(placed.part)?, &placed.inverted, &legs)?;
                }
                Some(())
            }
            _ => None,
        }
    }
}

/// The element as a circuit of gates, if it is one. `names` are the signals
/// at its legs, with nothing at a free leg. Lines inside get names with the
/// prefix.
pub fn network(
    kit: &Kit,
    e: &Element,
    flags: &[u8],
    names: &[Option<String>],
    prefix: &str,
) -> Option<Network> {
    let output = |leg: usize| kind(&e.model, leg + 1) & OUT != 0;
    let mut flat = Flat {
        lines: names.len(),
        ..Default::default()
    };
    // Legs with the same signal are one line.
    let line = |i: usize| {
        let name = names[i].as_ref()?;
        names.iter().position(|n| n.as_ref() == Some(name))
    };
    let legs: Vec<Option<usize>> = (0..names.len()).map(line).collect();
    flat.add(kit, e, flags, &legs)?;
    let driven = (0..legs.len()).filter(|&leg| output(leg));
    flat.keep(driven.filter_map(|leg| legs[leg]).collect());

    let mut nodes: Vec<Node> = vec![];
    let mut add = |op: &str, name: &str, inputs: usize, value: &str| {
        nodes.push(Node {
            id: format!("{prefix}{}", nodes.len() + 1),
            name: name.into(),
            op: op.into(),
            width: 1,
            fan_in: if inputs > 1 { inputs as i64 } else { 0 },
            value: value.into(),
        });
        nodes.len() - 1
    };
    let mut source: HashMap<usize, usize> = HashMap::new();
    for leg in (0..names.len()).filter(|&leg| !output(leg)) {
        if let (Some(line), Some(name)) = (legs[leg], &names[leg])
            && line == leg
        {
            source.insert(line, add("INPUT", name, 0, ""));
        }
    }
    let mut gates = vec![];
    for (op, inputs, output) in &flat.gates {
        let node = match *op {
            "0" | "1" => add("CONST", "", 0, op),
            _ => add(op, "", inputs.len(), ""),
        };
        gates.push(node);
        // An output joined to an input, or to another output.
        if source.insert(*output, node).is_some() {
            return None;
        }
    }
    let mut joints = vec![];
    for ((_, inputs, _), &node) in flat.gates.iter().zip(&gates) {
        for (i, line) in inputs.iter().enumerate() {
            joints.push((*source.get(line)?, node, i));
        }
    }
    for leg in (0..names.len()).filter(|&leg| output(leg)) {
        if let (Some(line), Some(name)) = (legs[leg], &names[leg]) {
            let node = add("OUTPUT", name, 0, "");
            joints.push((*source.get(&line)?, node, 0));
        }
    }
    let wires = joints.into_iter().map(|(from, to, pin)| Wire {
        from: nodes[from].out(),
        to: nodes[to].port(pin),
        width: 1,
    });
    let wires = wires.collect();
    Some(Network::new(nodes, wires))
}
