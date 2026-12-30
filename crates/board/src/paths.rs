//! The ways through a whole graph: from its begin to an end, and round in a
//! circle.
use crate::graph::{Block, Exit, Graph, Kind, Type, names};
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};

/// Nobody goes through more of them with the eyes.
const MOST: usize = 200;
/// Ten circles in a row are gone through again and again.
const WORK: usize = 200_000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Paths {
    /// From the begin to an end, no block twice.
    pub whole: Vec<Vec<Line>>,
    /// Back to the block where they begin.
    pub circles: Vec<Vec<Line>>,
    /// There are others.
    pub more: bool,
}

/// A line of the graph: the block that it leaves, and by which exit.
pub type Line = (String, Exit);
type Lines<'a> = Vec<(&'a Block, Exit)>;

struct Walk<'a> {
    by: HashMap<&'a str, &'a Block>,
    /// The blocks where a tact ends, so that the inputs may change.
    rests: HashSet<&'a str>,
    lines: Lines<'a>,
    work: usize,
    found: Paths,
}

fn next<'a>(by: &HashMap<&str, &'a Block>, from: &Block) -> Vec<(Exit, &'a Block)> {
    let of = |id: &Option<String>| by.get(id.as_deref()?).copied();
    let both = [(Exit::Next, of(&from.next)), (Exit::Other, of(&from.other))];
    let there = both.into_iter().filter_map(|(exit, to)| Some((exit, to?)));
    there.collect()
}

impl<'a> Walk<'a> {
    fn full(&mut self) -> bool {
        let full = self.work == 0 || self.found.whole.len() + self.found.circles.len() >= MOST;
        self.found.more |= full;
        self.work = self.work.saturating_sub(1);
        full
    }

    /// In one tact an input has one value. `asked` is what the way has asked
    /// for since the last rest.
    fn asks(&self, asked: &mut Vec<(&'a str, Exit)>, from: &'a Block, exit: Exit) -> bool {
        if self.rests.contains(from.id.as_str()) {
            asked.clear();
        }
        if from.is != Kind::Condition {
            asked.clear();
            return true;
        }
        let input = names(&from.text).first().copied().unwrap_or_default();
        if asked.iter().any(|a| a.0 == input && a.1 != exit) {
            return false;
        }
        asked.push((input, exit));
        true
    }

    fn whole(&mut self, from: &'a Block, asked: &[(&'a str, Exit)]) {
        if self.full() {
            return;
        }
        if from.is == Kind::End {
            self.found.whole.push(owned(&self.lines));
            return;
        }
        for (exit, to) in next(&self.by, from) {
            let mut asked = asked.to_vec();
            let passed = self.lines.iter().any(|l| l.0.id == to.id) || to.id == from.id;
            if !passed && self.asks(&mut asked, from, exit) {
                self.lines.push((from, exit));
                self.whole(to, &asked);
                self.lines.pop();
            }
        }
    }

    /// All circles through `start` that stay in `room`.
    fn round(&mut self, start: &'a Block, from: &'a Block, room: &HashSet<&str>) {
        if self.full() {
            return;
        }
        for (exit, to) in next(&self.by, from) {
            self.lines.push((from, exit));
            if to.id == start.id {
                if self.can_go_round() {
                    self.found.circles.push(owned(&self.lines));
                }
            } else if room.contains(to.id.as_str()) && self.lines.iter().all(|l| l.0.id != to.id) {
                self.round(start, to, room);
            }
            self.lines.pop();
        }
    }

    /// Whether the inputs allow it. It is looked at from a rest on, and one of
    /// conditions alone has to be possible as a whole.
    fn can_go_round(&self) -> bool {
        let rest =
            |(b, _): &(&Block, Exit)| b.is != Kind::Condition || self.rests.contains(b.id.as_str());
        let first = self.lines.iter().position(rest).unwrap_or(0);
        let mut lines = self.lines.clone();
        lines.rotate_left(first);
        let mut asked = vec![];
        lines
            .into_iter()
            .all(|(b, exit)| self.asks(&mut asked, b, exit))
    }
}

fn owned(lines: &[(&Block, Exit)]) -> Vec<Line> {
    lines
        .iter()
        .map(|(b, exit)| (b.id.clone(), *exit))
        .collect()
}

/// Nothing for a graph with faults.
pub fn paths(graph: &Graph) -> Paths {
    let machine = graph.machine();
    let Some(begin) = graph.blocks.iter().find(|b| b.is == Kind::Begin) else {
        return Paths::default();
    };
    if machine.faults.iter().any(|f| !f.mild) {
        return Paths::default();
    }
    let by: HashMap<&str, &Block> = graph.blocks.iter().map(|b| (b.id.as_str(), b)).collect();
    // The states of Mealy stand before a block, and those of Moore are blocks
    // where a rest is anyhow.
    let states = match graph.kind {
        Type::Mealy => &machine.states[..],
        Type::Moore => &[],
    };
    let rests = states
        .iter()
        .filter_map(|s| Some(by.get(s.as_str())?.id.as_str()));
    let rests = rests.collect();
    // In the order in which one comes to them.
    let mut order = vec![begin];
    let mut seen = HashSet::from([begin.id.as_str()]);
    let mut open = VecDeque::from([begin]);
    let mut before: HashMap<&str, Vec<&Block>> = HashMap::new();
    while let Some(from) = open.pop_front() {
        for (_, to) in next(&by, from) {
            before.entry(&to.id).or_default().push(from);
            if seen.insert(&to.id) {
                order.push(to);
                open.push_back(to);
            }
        }
    }
    let mut walk = Walk {
        by,
        rests,
        lines: vec![],
        work: WORK,
        found: Paths::default(),
    };
    walk.whole(begin, &[]);
    walk.work = WORK;
    for (i, start) in order.iter().enumerate() {
        // Each circle is told from the first of its blocks, and only those from
        // which one comes back to it are worth going to.
        let later: HashSet<&str> = order[i..].iter().map(|b| b.id.as_str()).collect();
        let mut room = HashSet::new();
        let mut open = vec![*start];
        while let Some(b) = open.pop() {
            for from in before.get(b.id.as_str()).into_iter().flatten() {
                if later.contains(from.id.as_str()) && room.insert(from.id.as_str()) {
                    open.push(from);
                }
            }
        }
        if room.contains(start.id.as_str()) {
            walk.round(start, start, &room);
        }
    }
    walk.found
}
