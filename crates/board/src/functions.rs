//! The formulas of a machine: what the flip-flops and the outputs get.
use crate::{
    graph::{Graph, Kind, Machine, Trigger, Type, digits, numbered},
    logic::{Cube, least},
};
use serde::Serialize;
use std::collections::HashSet;

/// A product: names of digits, each as it is or inverted.
pub type Term = Vec<(String, bool)>;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Function {
    pub name: String,
    /// One product for each transition that needs it. Nothing if it is longer
    /// than anybody reads.
    pub full: Option<Vec<Term>>,
    /// The same function, as short as it can be.
    pub least: Option<Vec<Term>>,
    /// Whether nobody can write it shorter.
    pub exact: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Functions {
    /// The inputs of the flip-flops.
    pub triggers: Vec<Function>,
    pub outputs: Vec<Function>,
    /// S and R of one flip-flop may be 1 together in the shortest form. That is
    /// only so for codes that no state has.
    pub clash: bool,
}

/// Digits in one formula. A page is full of them long before.
const LONG: usize = 5000;

/// Nothing for a graph with faults.
pub fn functions(graph: &Graph) -> Functions {
    let machine = graph.machine();
    if machine.steps.is_empty() {
        return Functions::default();
    }
    let digits = digits(machine.states.len());
    let state = state_names(&machine, graph.trigger, digits);
    let steps = Table::of_steps(&machine, &state);
    let triggers = triggers(graph.trigger, digits, &machine, &steps);
    Functions {
        clash: graph.trigger == Trigger::Rs && clash(&triggers, digits),
        triggers,
        outputs: match graph.kind {
            Type::Mealy => orders(&machine, &steps),
            Type::Moore => words(graph, &machine, state),
        },
    }
}

fn triggers(trigger: Trigger, digits: usize, machine: &Machine, steps: &Table) -> Vec<Function> {
    let steps_of = machine.steps.iter();
    let sets: Vec<_> = steps_of
        .map(|s| trigger.sets(digits, s.from, s.to))
        .collect();
    let names = trigger.inputs(digits, machine.inputs.iter().chain(&machine.outputs));
    let one = |(i, name): (usize, &String)| steps.function(name, sets.iter().map(|s| s[i]));
    names.iter().enumerate().map(one).collect()
}

/// Whether some product of an S and one of its R can be 1 at once. The first
/// half of the functions are those of S.
fn clash(triggers: &[Function], digits: usize) -> bool {
    let (s, r) = triggers.split_at(digits.min(triggers.len()));
    let terms = |f: &Function| f.least.clone().unwrap_or_default();
    let meet = |a: &Term, b: &Term| {
        let agrees =
            |(name, value): &(String, bool)| b.iter().all(|f| f.0 != *name || f.1 == *value);
        a.iter().all(agrees)
    };
    s.iter().zip(r).any(|(s, r)| {
        let r = terms(r);
        terms(s).iter().any(|a| r.iter().any(|b| meet(a, b)))
    })
}

/// The outputs of a machine of Mealy, as the clock writes them.
fn orders(machine: &Machine, steps: &Table) -> Vec<Function> {
    let one = |name: &String| {
        let has = machine.steps.iter().map(|s| Some(s.out.contains(name)));
        steps.function(name, has)
    };
    machine.outputs.iter().map(one).collect()
}

/// The outputs of a machine of Moore, which the state alone decides: they are
/// the signals of its operation.
fn words(graph: &Graph, machine: &Machine, state: Vec<String>) -> Vec<Function> {
    let block = |id: &String| {
        let mut all = graph.blocks.iter();
        all.find(|b| b.is == Kind::Operation && b.id == *id)
    };
    let texts: Vec<&str> = machine
        .states
        .iter()
        .map(|id| block(id).map_or("", |b| &b.text))
        .collect();
    let table = Table {
        rows: machine.codes.iter().map(|c| cube(c.chars())).collect(),
        names: state,
    };
    let has = |text: &str, name: &str| {
        let mut all = text.split(|c: char| c == ',' || c.is_whitespace());
        all.any(|n| n == name)
    };
    let one = |name: &String| table.function(name, texts.iter().map(|t| Some(has(t, name))));
    machine.outputs.iter().map(one).collect()
}

/// `Q3`, `Q2`, `Q1`, or with another letter if a signal is called like that, or
/// an input of the flip-flops.
fn state_names(machine: &Machine, trigger: Trigger, digits: usize) -> Vec<String> {
    let taken = |letter: &str| {
        let mut all = machine.inputs.iter().chain(&machine.outputs);
        all.any(|name| numbered(name, letter)) || trigger == Trigger::Rs && letter.contains('S')
    };
    // There are more letters than signals, so one of them is free.
    let letters = (1..).flat_map(|n| "QSZVWUPGABEFHILMNOXY".chars().map(move |c| (c, n)));
    let mut letters = letters.map(|(c, n)| c.to_string().repeat(n));
    let letter = letters.find(|l| !taken(l)).unwrap_or_default();
    (1..=digits).rev().map(|i| format!("{letter}{i}")).collect()
}

/// `1`, `0` and `-` of a row, the first one as the highest digit.
fn cube(row: impl Iterator<Item = char>) -> Cube {
    row.fold(Cube { mask: 0, value: 0 }, |c, digit| Cube {
        mask: c.mask << 1 | u128::from(digit != '-'),
        value: c.value << 1 | u128::from(digit == '1'),
    })
}

/// On what the functions depend: names of digits, and a product for each place
/// where they are asked for.
struct Table {
    names: Vec<String>,
    rows: Vec<Cube>,
}

impl Table {
    fn of_steps(machine: &Machine, state: &[String]) -> Self {
        let row = |s: &crate::graph::Step| {
            let code = machine.codes.get(s.from).map_or("", String::as_str);
            cube(code.chars().chain(s.when.chars()))
        };
        Self {
            names: state.iter().chain(&machine.inputs).cloned().collect(),
            rows: machine.steps.iter().map(row).collect(),
        }
    }

    /// The function with these values in the rows. None of them is any value.
    fn function(&self, name: &str, values: impl Iterator<Item = Option<bool>>) -> Function {
        let [mut on, mut off] = [vec![], vec![]];
        for (row, value) in self.rows.iter().zip(values) {
            match value {
                Some(true) => on.push(*row),
                Some(false) => off.push(*row),
                None => {}
            }
        }
        let mut seen = HashSet::new();
        on.retain(|row| seen.insert(*row));
        let sum = least(self.names.len(), &on, &off);
        Function {
            name: name.into(),
            full: self.terms(&on),
            least: self.terms(&sum.terms),
            exact: sum.exact,
        }
    }

    fn terms(&self, cubes: &[Cube]) -> Option<Vec<Term>> {
        let digits: usize = cubes.iter().map(|c| c.mask.count_ones() as usize).sum();
        if digits > LONG {
            return None;
        }
        let term = |cube: &Cube| -> Term {
            let places = self.names.iter().zip((0..self.names.len()).rev());
            let own = places.filter(|(_, i)| cube.mask >> i & 1 != 0);
            own.map(|(name, i)| (name.clone(), cube.value >> i & 1 != 0))
                .collect()
        };
        Some(cubes.iter().map(term).collect())
    }
}
