//! A circuit at work: its signals up to a moment, and its truth table.
use crate::{
    doc::{Board, Kit},
    sheet::{self, Lines, Numbers, numbers},
    sim::{Bounds, Halt, Placed, Sim, State},
};
use serde::Serialize;

/// Events before a run gives up by itself. A person stops it earlier.
const EVENTS: usize = 300_000_000;
/// Events of one moment: a circle without delays never leaves it.
const MOMENT: usize = 1_000_000;
/// Changes of the named signals, which the page has to draw.
const CHANGES: usize = 1_000_000;
/// Events before a circuit that swings by itself is let go.
const RESTING: usize = 3_000_000;
/// Inputs of a truth table.
pub const INPUTS: usize = 10;
/// A circuit that has not come to rest by then swings for ever.
const REST: f64 = 2_000.0;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Signal {
    pub name: String,
    /// Nothing drives it, so a person does.
    pub input: bool,
    pub value: char,
    /// The value at the start, and then every change.
    pub changes: Vec<(f64, char)>,
    /// The same without pulses that come only from the delays, if there are
    /// any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settled: Option<Vec<(f64, char)>>,
}

/// What a person has to know about a circuit. `code` says what it is.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<usize>,
    /// The name of a signal or of an element.
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub time: f64,
    pub signals: Vec<Signal>,
    /// The value of every wire and of every leg of every element. A free leg
    /// is a space.
    pub wires: String,
    pub legs: Vec<String>,
    /// Nothing changes any more unless a person or a generator does it.
    pub quiet: bool,
    /// When something changes next.
    pub next: Option<f64>,
    pub problems: Vec<Problem>,
    /// Memories on the sheet and what they hold now.
    pub memories: Vec<(usize, Vec<u32>)>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    /// The digits of the inputs, and then those of the outputs. `?` is a
    /// signal that does not come to rest.
    pub rows: Vec<String>,
    pub problems: Vec<Problem>,
}

fn letter(state: State) -> char {
    match state {
        State::Low => '0',
        State::High => '1',
        State::Free => 'z',
    }
}

fn round(time: f64) -> f64 {
    (time * 1e4).round() / 1e4
}

/// A circuit with everything that is needed to start it.
struct Ready<'a> {
    board: &'a Board,
    kit: &'a Kit,
    lines: Lines,
    numbers: Vec<Option<Numbers<'a>>>,
    signals: Vec<(&'a str, usize)>,
}

impl<'a> Ready<'a> {
    fn new(board: &'a Board, kit: &'a Kit) -> Self {
        let lines = Lines::new(board, kit);
        Self {
            board,
            kit,
            signals: lines.signals(board),
            numbers: numbers(board, kit),
            lines,
        }
    }

    /// Only signals with a name are seen later, so only they are kept.
    fn start(&self) -> Sim {
        let mut placed = vec![];
        for (n, legs) in self.numbers.iter().zip(&self.lines.legs) {
            placed.push(n.as_ref().map(|n| Placed {
                element: n.element,
                params: &n.params,
                inverted: &n.inverted,
                legs: legs.clone(),
            }));
        }
        let mut sim = Sim::new(&placed, self.lines.count, &|part| self.kit.find(part));
        if self.board.spread > 0.0 {
            sim.spread(self.board.spread, self.board.chance);
        }
        sim.watch(self.signals.iter().map(|s| s.1));
        sim
    }

    /// What is wrong with the drawing itself.
    fn problems(&self, sim: &Sim) -> Vec<Problem> {
        let missing = self.board.elements.iter().zip(&self.numbers).enumerate();
        let mut all: Vec<Problem> = missing
            .filter(|(_, (_, n))| n.is_none())
            .map(|(i, (item, _))| {
                let own = self.board.library.iter().find(|o| o.key == item.part);
                let name = own.map_or(&item.part, |o| match o.name.as_str() {
                    "" => &o.shape.title,
                    _ => &o.name,
                });
                Problem {
                    code: "unknown_element",
                    element: Some(i),
                    name: name.clone(),
                    time: None,
                }
            })
            .collect();
        if all.is_empty() && !sim.missing.is_empty() {
            all.push(Problem {
                code: "unknown_inside",
                element: None,
                name: String::new(),
                time: None,
            });
        }
        all.extend(self.overloads());
        all
    }

    /// Outputs that feed more inputs than they may.
    fn overloads(&self) -> Vec<Problem> {
        if self.board.load == 0 {
            return vec![];
        }
        let mut inputs = vec![0; self.lines.count];
        let mut output = vec![None; self.lines.count];
        for (i, (n, legs)) in self.numbers.iter().zip(&self.lines.legs).enumerate() {
            let Some(n) = n else { continue };
            for (leg, line) in legs.iter().enumerate() {
                let Some(line) = *line else { continue };
                if sheet::kind(&n.element.model, leg + 1) & 4 != 0 {
                    output[line].get_or_insert(i);
                } else {
                    inputs[line] += 1;
                }
            }
        }
        let over = inputs.into_iter().zip(output).enumerate();
        over.filter(|(_, (inputs, _))| *inputs > self.board.load)
            .filter_map(|(line, (_, output))| {
                Some(Problem {
                    code: "overload",
                    element: Some(output?),
                    name: self.name(line),
                    time: None,
                })
            })
            .collect()
    }

    fn name(&self, line: usize) -> String {
        let named = self.signals.iter().find(|s| s.1 == line);
        named.map_or(String::new(), |s| s.0.into())
    }

    /// Lines that several outputs have driven at once.
    fn clashes(&self, sim: &Sim) -> Vec<Problem> {
        let mut all = vec![];
        for line in 0..self.lines.count {
            let Some(time) = sim.clash(line) else {
                continue;
            };
            let at = self.lines.legs.iter().position(|l| l.contains(&Some(line)));
            all.push(Problem {
                code: "clash",
                element: at,
                name: self.name(line),
                time: Some(round(time)),
            });
        }
        all
    }
}

/// Asked now and then: is anybody still waiting for the answer?
pub type Stop<'a> = &'a dyn Fn() -> bool;

/// Nobody waits for the answer any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stopped;

fn bounds(events: usize, stop: Stop<'_>) -> Bounds<'_> {
    Bounds {
        events,
        moment: MOMENT,
        changes: CHANGES,
        stop,
    }
}

/// Whether the circuit has come to rest. One that swings too fast has not.
fn begin(sim: &mut Sim, stop: Stop<'_>) -> Result<bool, Stopped> {
    match sim.begin(REST, &bounds(RESTING, stop)) {
        Err(Halt::Stopped) => Err(Stopped),
        rested => Ok(rested == Ok(true)),
    }
}

/// Lets the circuit work from the start to the moment `board.time`.
pub fn run(board: &Board, stop: Stop<'_>) -> Result<Run, Stopped> {
    go(board, false, stop)
}

/// The same, and then on until only generators change anything.
pub fn settle(board: &Board, stop: Stop<'_>) -> Result<Run, Stopped> {
    go(board, true, stop)
}

fn go(board: &Board, on: bool, stop: Stop<'_>) -> Result<Run, Stopped> {
    let kit = Kit::new(board);
    let ready = Ready::new(board, &kit);
    let press = |sim: &mut Sim, first: bool| {
        for p in board.presses.iter().filter(|p| (p.at <= 0.0) == first) {
            if let Some((_, line)) = ready.signals.iter().find(|s| s.0 == p.signal)
                && !sim.driven(*line)
            {
                sim.press(*line, p.value, p.at.max(0.0));
            }
        }
    };
    let mut sim = ready.start();
    press(&mut sim, true);
    if !begin(&mut sim, stop)? {
        // A circuit that swings by itself does it from the very start.
        sim = ready.start();
        press(&mut sim, true);
    }
    sim.start();
    press(&mut sim, false);
    let mut problems = ready.problems(&sim);
    let until = board.time.max(0.0);
    let bounds = bounds(EVENTS, stop);
    let mut done = sim.run(until, &bounds);
    if on && done.is_ok() {
        done = sim.rest(until + REST, &bounds).map(|_| ());
    }
    let code = match done {
        Ok(()) => None,
        Err(Halt::Stopped) => return Err(Stopped),
        Err(Halt::Events) => Some("too_many_events"),
        Err(Halt::Changes) => Some("too_many_changes"),
    };
    problems.extend(code.map(|code| Problem {
        code,
        element: None,
        name: String::new(),
        time: Some(round(sim.time)),
    }));
    problems.extend(ready.clashes(&sim));
    let seen = |changes: Vec<(f64, State)>| -> Vec<_> {
        let all = changes.into_iter();
        all.map(|(t, s)| (round(t), letter(s))).collect()
    };
    let signal = |&(name, line): &(&str, usize)| Signal {
        name: name.into(),
        input: !sim.driven(line),
        value: letter(sim.state(line)),
        changes: seen(sim.history(line)),
        settled: sim.settled(line).map(seen),
    };
    let legs = |legs: &Vec<Option<usize>>| {
        let leg = |l: &Option<usize>| l.map_or(' ', |l| letter(sim.state(l)));
        legs.iter().map(leg).collect()
    };
    let words = |i: usize| {
        let words = sim.words(i)?.iter().map(|&w| w as u32).collect();
        Some((i, words))
    };
    Ok(Run {
        time: round(sim.time),
        signals: ready.signals.iter().map(signal).collect(),
        wires: ready
            .lines
            .wires
            .iter()
            .map(|&l| letter(sim.state(l)))
            .collect(),
        legs: ready.lines.legs.iter().map(legs).collect(),
        quiet: sim.quiet(),
        next: sim.next().map(round),
        problems,
        memories: (0..board.elements.len()).filter_map(words).collect(),
    })
}

/// Every combination of the inputs. The circuit starts anew for each of them
/// and runs until nothing changes.
pub fn table(board: &Board, stop: Stop<'_>) -> Result<Table, Stopped> {
    let kit = Kit::new(board);
    let ready = Ready::new(board, &kit);
    let sim = ready.start();
    let mut problems = ready.problems(&sim);
    let wanted = |name: &str| board.table.is_empty() || board.table.iter().any(|t| t == name);
    let place = |name: &str| board.table.iter().position(|t| t == name);
    let mut columns: Vec<_> = ready
        .signals
        .iter()
        .filter(|s| wanted(s.0))
        .copied()
        .collect();
    columns.sort_by_key(|s| place(s.0));
    let (inputs, outputs): (Vec<_>, Vec<_>) = columns.iter().partition(|s| !sim.driven(s.1));
    let names = |all: &[(&str, usize)]| all.iter().map(|s| s.0.to_string()).collect();
    let mut rows = vec![];
    if inputs.len() > INPUTS {
        problems.push(Problem {
            code: "too_many_inputs",
            element: None,
            name: inputs.len().to_string(),
            time: None,
        });
    } else {
        for n in 0..1usize << inputs.len() {
            let mut sim = ready.start();
            let digit = |i: usize| n >> (inputs.len() - 1 - i) & 1 != 0;
            for (i, (_, line)) in inputs.iter().enumerate() {
                sim.press(*line, digit(i), 0.0);
            }
            let rested = begin(&mut sim, stop)?;
            let mut row: String = (0..inputs.len())
                .map(|i| if digit(i) { '1' } else { '0' })
                .collect();
            row.extend(outputs.iter().map(|(_, line)| match rested {
                true => letter(sim.state(*line)),
                false if sim.history(*line).last().is_some_and(|h| h.0 > REST / 2.0) => '?',
                false => letter(sim.state(*line)),
            }));
            if n == 0 {
                problems.extend(ready.clashes(&sim));
            }
            rows.push(row);
        }
    }
    Ok(Table {
        inputs: names(&inputs),
        outputs: names(&outputs),
        rows,
        problems,
    })
}
