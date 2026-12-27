//! Elements with their signals, and the drawing of them: lines the way a
//! person would draw them in the program.
//!
//! Signals known by name (inputs, states, the clock) are written at the legs.
//! Every other signal is a line. It leaves its element to the right, turns
//! once in the space between two columns, and passes columns it does not need.
use crate::{
    Result, fail,
    file::{Column, Content, Element, File, Item, Model, Net, Pin, Placed, Symbol, Views, Wire},
    parts::Kind,
    place::{Line, place},
};
use std::collections::{BTreeMap, BTreeSet};

const EDGE: [i32; 2] = [3, 3];
/// Cells of the sheet that a usual screen shows.
const SCREEN: [i32; 2] = [120, 62];
/// AFDK numbers named signals and legs with one byte.
const MAX_NAMES: usize = 250;

#[derive(Clone, Debug)]
pub struct Chip {
    pub kind: Kind,
    /// Signals by leg, the inputs first.
    pub legs: Vec<Option<usize>>,
    pub inverted: Vec<bool>,
}

#[derive(Clone, Debug, Default)]
pub struct Signal {
    pub name: String,
    /// The name stands at every leg and there is no line.
    pub apart: bool,
    /// The inverse of another signal: a leg that reads this one takes the
    /// other with a circle.
    pub not: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub chips: Vec<Chip>,
    pub signals: Vec<Signal>,
}

/// One signal between two neighbouring columns.
#[derive(Debug)]
struct Run {
    signal: usize,
    from: i32,
    to: BTreeSet<i32>,
    track: Option<usize>,
}

impl Run {
    /// Turns of `other` that this line would lie on if it turned first, and
    /// the lines it would cross.
    fn before(&self, other: &Self) -> (bool, usize) {
        let within = |y: &&i32, r: &Self| r.span().0 < **y && **y < r.span().1;
        let crossed = self.to.iter().filter(|y| within(y, other)).count()
            + usize::from(within(&&other.from, self));
        (self.to.contains(&other.from), crossed)
    }

    fn span(&self) -> (i32, i32) {
        let all = || self.to.iter().copied().chain([self.from]);
        (all().min().expect("an end"), all().max().expect("an end"))
    }
}

/// Give every line between two columns its own vertical, so that lines of
/// different signals never lie on each other and cross as little as possible.
fn tracks(all: &BTreeMap<usize, (i32, BTreeSet<i32>)>) -> std::result::Result<Vec<Run>, usize> {
    let runs = all.iter().map(|(&signal, (from, to))| Run {
        signal,
        from: *from,
        to: to.clone(),
        track: None,
    });
    let (mut turning, straight): (Vec<Run>, Vec<Run>) =
        runs.partition(|r| r.span().0 != r.span().1);
    // Start from the heights, then move each line to its best place.
    turning.sort_by_key(|r| r.from);
    let cost = |a: &Run, b: &Run| {
        let (lies, crossed) = a.before(b);
        crossed + if lies { 1000 } else { 0 }
    };
    let n = turning.len();
    let price: Vec<Vec<usize>> = turning
        .iter()
        .map(|a| turning.iter().map(|b| cost(a, b)).collect())
        .collect();
    let mut order: Vec<usize> = (0..n).collect();
    for _ in 0..n {
        let mut moved = false;
        for (i, own) in price.iter().enumerate() {
            let from = order.iter().position(|&x| x == i).expect("a line");
            order.remove(from);
            // The price of standing at each place among the others.
            let mut now: usize = order.iter().map(|&j| own[j]).sum();
            let mut costs = vec![now];
            for &j in &order {
                now = now - own[j] + price[j][i];
                costs.push(now);
            }
            let least = *costs.iter().min().expect("a place");
            let to = match costs[from] == least {
                true => from,
                false => costs.iter().position(|&c| c == least).expect("a place"),
            };
            moved |= to != from;
            order.insert(to, i);
        }
        if !moved {
            break;
        }
    }
    for (k, &j) in order.iter().enumerate() {
        if order[..k].iter().any(|&i| price[i][j] >= 1000) {
            return Err(turning[j].signal);
        }
        let (top, bottom) = turning[j].span();
        let after = order[..k].iter().filter(|&&i| {
            let (a, b) = turning[i].span();
            top <= b && a <= bottom
        });
        let track = after.filter_map(|&i| turning[i].track).max();
        turning[j].track = Some(track.map_or(0, |t| t + 1));
    }
    turning.extend(straight);
    Ok(turning)
}

/// The name is centred on a point this far from the leg.
fn aside(name: &str) -> i32 {
    (name.chars().count() as i32 + 1) / 2
}
/// Cells taken by a name next to a leg.
fn room(name: &str) -> i32 {
    let n = name.chars().count() as i32;
    if n == 0 { 0 } else { aside(name) + n / 2 + 1 }
}

impl Sheet {
    pub fn signal(&mut self, name: &str, apart: bool) -> usize {
        self.signals.push(Signal {
            name: name.into(),
            apart,
            not: None,
        });
        self.signals.len() - 1
    }

    /// The inverse of a signal without an element for it.
    pub fn not(&mut self, signal: usize) -> usize {
        let s = self.signal("", true);
        self.signals[s].not = Some(signal);
        s
    }

    /// Put an element on the sheet and return its first output.
    pub fn chip(&mut self, kind: Kind, inputs: &[(usize, usize)], output: usize) -> usize {
        let legs = kind.inputs() + kind.shape().right.len();
        let mut chip = Chip {
            legs: vec![None; legs],
            inverted: vec![false; legs],
            kind,
        };
        for &(leg, signal) in inputs {
            let not = self.signals[signal].not;
            chip.legs[leg] = Some(not.unwrap_or(signal));
            chip.inverted[leg] = not.is_some();
        }
        let first = chip.kind.output(0);
        chip.legs[first] = Some(output);
        self.chips.push(chip);
        self.chips.len() - 1
    }

    fn driver(&self, signal: usize) -> Option<(usize, usize)> {
        self.chips.iter().enumerate().find_map(|(i, c)| {
            let first = c.kind.inputs();
            let leg = c.legs[first..].iter().position(|&s| s == Some(signal))?;
            Some((i, first + leg))
        })
    }

    /// Signals drawn as lines with the elements they join.
    fn lines(&self) -> Vec<Line> {
        let mut to = vec![vec![]; self.signals.len()];
        let mut from = vec![None; self.signals.len()];
        for (i, c) in self.chips.iter().enumerate() {
            let (inputs, outputs) = c.legs.split_at(c.kind.inputs());
            for &s in inputs.iter().flatten() {
                if to[s].last() != Some(&i) {
                    to[s].push(i);
                }
            }
            for &s in outputs.iter().flatten() {
                from[s] = Some(i);
            }
        }
        let all = to.into_iter().zip(from).enumerate();
        all.filter(|(s, (to, _))| !self.signals[*s].apart && !to.is_empty())
            .filter_map(|(signal, (to, from))| {
                Some(Line {
                    signal,
                    from: from?,
                    to,
                })
            })
            .collect()
    }

    /// Elements joined by lines, group by group. Sources come first.
    fn groups(&self) -> Vec<Vec<usize>> {
        let mut group: Vec<usize> = (0..self.chips.len()).collect();
        for line in self.lines() {
            for &t in &line.to {
                let (a, b) = (group[line.from], group[t]);
                for g in group.iter_mut().filter(|g| **g == a) {
                    *g = b;
                }
            }
        }
        let mut all: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (i, g) in group.into_iter().enumerate() {
            all.entry(g).or_default().push(i);
        }
        let mut all: Vec<_> = all.into_values().collect();
        all.sort_by_key(|g| (!self.is_source(g), g[0]));
        all
    }

    /// Clocks and inverted inputs that everything else reads by name.
    fn is_source(&self, group: &[usize]) -> bool {
        let chip = &self.chips[group[0]];
        let inverse = chip.legs[chip.kind.output(0)].is_some_and(|s| {
            let s = &self.signals[s];
            s.apart && s.name.starts_with('!') && !chip.kind.memory()
        });
        group.len() == 1 && (inverse || matches!(chip.kind, Kind::Generator(_)))
    }

    /// Write inverted inputs that several elements read by name, as the
    /// inputs themselves are.
    fn name_inverses(&mut self) -> bool {
        let mut any = false;
        for Line { signal, from, to } in self.lines() {
            let chip = &self.chips[from];
            let inverts = match chip.kind {
                Kind::Inverter => true,
                Kind::Gate { inverted, .. } => inverted,
                _ => false,
            };
            let mut legs = chip.legs[..chip.kind.inputs()].iter().flatten();
            let Some(&input) = legs.next() else { continue };
            let plain = !chip.inverted.contains(&true) && legs.all(|&s| s == input);
            let name = format!("!{}", self.signals[input].name);
            let free =
                self.signals[signal].name.is_empty() && self.signals.iter().all(|s| s.name != name);
            if to.len() > 2 && inverts && plain && self.signals[input].apart && free {
                self.signals[signal].name = name;
                self.signals[signal].apart = true;
                any = true;
            }
        }
        any
    }

    /// The whole drawing. Groups stand under each other, or side by side when
    /// the sheet would not fit on the screen otherwise.
    fn draw(&mut self) -> (f64, Vec<Symbol>, Vec<Wire>) {
        let mut spare = 0;
        let mut symbols = vec![Symbol::default(); self.chips.len()];
        let mut parts = vec![];
        for group in self.groups() {
            let mut part = Sheet {
                chips: group.iter().map(|&i| self.chips[i].clone()).collect(),
                signals: std::mem::take(&mut self.signals),
            };
            let (drawn, wires) = part.draw_group(&mut spare);
            self.signals = part.signals;
            for (&i, chip) in group.iter().zip(part.chips) {
                self.chips[i] = chip;
            }
            let ends = drawn.iter().map(|s| [s.frame[2] + 1, s.frame[3]]);
            let marks = wires.iter().map(|w| {
                let name = aside(&w.signal.name) + w.name[0].max(0);
                [w.at[0] + w.by[0].max(0) + name, w.at[1] + w.by[1].max(0)]
            });
            let size = ends
                .chain(marks)
                .fold([0, 0], |a, b| [a[0].max(b[0]), a[1].max(b[1])]);
            parts.push((group, drawn, wires, size));
        }
        // Sources stand in a row of their own at the top.
        let sources = parts.iter().filter(|p| self.is_source(&p.0)).count();
        let sizes: Vec<_> = parts.iter().map(|p| p.3).collect();
        let (row, rest) = sizes.split_at(sources);
        let mut places = vec![];
        let mut end = [0, 0];
        for size in row {
            places.push([end[0], 0]);
            end = [end[0] + size[0], end[1].max(size[1])];
        }
        let head = (sources > 0).then_some(end);
        let rest: Vec<_> = head.into_iter().chain(rest.iter().copied()).collect();
        let (taken, packed) = pack(&rest);
        places.extend(packed.into_iter().skip(usize::from(sources > 0)));
        let mut all = vec![];
        for (at, (group, drawn, wires, _)) in places.into_iter().zip(parts) {
            for (i, mut s) in group.into_iter().zip(drawn) {
                s.at = [s.at[0] + at[0], s.at[1] + at[1]];
                s.back = [-s.at[0], -s.at[1]];
                for (k, f) in s.frame.iter_mut().enumerate() {
                    *f += at[k % 2];
                }
                symbols[i] = s;
            }
            all.extend(wires.into_iter().map(|mut w| {
                w.at = [w.at[0] + at[0], w.at[1] + at[1]];
                w
            }));
        }
        (taken, symbols, all)
    }

    /// One group from the edges of the sheet. Signals that cannot be drawn as
    /// lines without touching others get a name instead.
    fn draw_group(&mut self, spare: &mut usize) -> (Vec<Symbol>, Vec<Wire>) {
        let (lines, place, runs) = loop {
            let lines = self.lines();
            let done = place(self, &lines).and_then(|place| {
                let runs: std::result::Result<Vec<_>, _> = place.runs.iter().map(tracks).collect();
                Ok((place, runs?))
            });
            match done {
                Ok((place, runs)) => break (lines, place, runs),
                Err(s) => {
                    self.signals[s].apart = true;
                    while self.signals[s].name.is_empty() {
                        *spare += 1;
                        let name = format!("p{spare}");
                        if self
                            .signals
                            .iter()
                            .all(|s| !s.name.eq_ignore_ascii_case(&name))
                        {
                            self.signals[s].name = name;
                        }
                    }
                }
            }
        };
        let wired: BTreeSet<usize> = lines.iter().map(|l| l.signal).collect();
        let up = place.tops.iter().min().copied().unwrap_or(0) - EDGE[1];
        let mut symbols = vec![Symbol::default(); self.chips.len()];
        let mut names = vec![];
        let mut wires = vec![];
        let mut x = EDGE[0];
        // Where the lines that go on to the right have come to.
        let mut reached: BTreeMap<usize, i32> = BTreeMap::new();
        for (l, cells) in place.columns.iter().enumerate() {
            let chips = || {
                let all = cells.iter();
                all.map(|&i| (i, &self.chips[i], place.tops[i] - up))
            };
            let written = |c: &Chip, side: std::ops::Range<usize>| {
                c.legs[side]
                    .iter()
                    .flatten()
                    .filter(|&&s| !wired.contains(&s))
                    .map(|&s| room(&self.signals[s].name))
                    .max()
                    .unwrap_or(0)
            };
            x += chips()
                .map(|(_, c, _)| written(c, 0..c.kind.inputs()))
                .max()
                .unwrap_or(0)
                + 1;
            let mut wide = 0;
            for (i, c, top) in chips() {
                let shape = c.kind.shape();
                let [w, h] = shape.size;
                wide = wide.max(w);
                let circle = |legs: &[crate::file::Leg], from: usize| {
                    let flags = legs.iter().zip(&c.inverted[from..]);
                    flags.map(|(l, &i)| l.circle ^ u8::from(i)).collect()
                };
                symbols[i] = Symbol {
                    frame: [x, top, x + w, top + h],
                    back: [-x, -top],
                    at: [x, top],
                    left: circle(&shape.left, 0),
                    right: circle(&shape.right, shape.left.len()),
                    part: c.kind.part(),
                    shape,
                };
                let shape = &symbols[i].shape;
                for (leg, &s) in c.legs.iter().enumerate() {
                    let Some(s) = s else { continue };
                    let name = &self.signals[s].name;
                    let input = leg < shape.left.len();
                    if wired.contains(&s) || name.is_empty() {
                        continue;
                    }
                    let (row, at, side) = match input {
                        true => (shape.left[leg].row, x - 1, -1),
                        false => (shape.right[leg - shape.left.len()].row, x + w + 1, 1),
                    };
                    names.push(written_at(
                        name,
                        [at, top + i32::from(row)],
                        [side * aside(name), 0],
                    ));
                }
            }
            // The space to the right: names of outputs first, then verticals.
            let mut start = x + wide + 2;
            for (_, c, _) in chips() {
                let w = c.kind.shape().size[0];
                let right = c.kind.inputs()..c.legs.len();
                start = start.max(x + w + 2 + written(c, right.clone()));
                // Its value stands beside a name on a line: no vertical there.
                for &s in c.legs[right].iter().flatten() {
                    if wired.contains(&s) && !self.signals[s].name.is_empty() {
                        start = start.max(x + w + 3 + aside(&self.signals[s].name));
                    }
                }
            }
            let tracks = runs[l]
                .iter()
                .filter_map(|r| r.track)
                .max()
                .map_or(0, |t| t + 1) as i32;
            // The next column starts after its own names, see above.
            let next = place.columns.get(l + 1).into_iter().flatten();
            let ahead = next
                .map(|&i| &self.chips[i])
                .map(|c| written(c, 0..c.kind.inputs()))
                .max()
                .unwrap_or(0);
            let end = start + tracks + ahead;
            for run in &runs[l] {
                let from = run.from - up;
                let mut at = reached.get(&run.signal).copied().unwrap_or_else(|| {
                    let (chip, _) = self.driver(run.signal).expect("a line has a source");
                    symbols[chip].frame[2] + 1
                });
                let name = &self.signals[run.signal].name;
                if !name.is_empty() && !reached.contains_key(&run.signal) {
                    let point = at + aside(name);
                    wires.push(line([at, from], [point, from]));
                    names.push(written_at(name, [point, from], [0, -1]));
                    at = point;
                }
                if let Some(track) = run.track {
                    let t = start + track as i32;
                    wires.push(line([at, from], [t, from]));
                    let mut ys: BTreeSet<i32> = run.to.iter().map(|y| y - up).collect();
                    ys.insert(from);
                    let ys: Vec<i32> = ys.into_iter().collect();
                    wires.extend(ys.windows(2).map(|y| line([t, y[0]], [t, y[1]])));
                    at = t;
                }
                let to: BTreeSet<i32> = run.to.iter().map(|y| y - up).collect();
                wires.extend(to.into_iter().map(|y| line([at, y], [end, y])));
                reached.insert(run.signal, end);
            }
            x = start + tracks;
        }
        names.extend(wires);
        (symbols, names)
    }

    /// Make a project of the sheet. Columns of the table are found by name.
    pub fn file(mut self, date: f64, mut views: Views) -> Result<File> {
        let mut names = self.clone();
        let (taken, mut symbols, mut wires) = self.draw();
        if taken > 1.0 && names.name_inverses() {
            // Too large for a screen: names instead of long lines cut it up.
            let done = names.draw();
            if done.0 < taken * 0.8 {
                (_, symbols, wires) = done;
                self = names;
            }
        }

        let mut pins: Vec<Pin> = vec![];
        for w in &wires {
            if !w.signal.name.is_empty() && pins.iter().all(|p| p.name != w.signal.name) {
                pins.push(w.signal.clone());
            }
        }
        if pins.len() > MAX_NAMES {
            return fail("afdk_size", "");
        }
        let mut nets = vec![Net::default(); pins.len()];
        for (i, net) in nets.iter_mut().enumerate() {
            net.pin = i as u8 + 1;
        }
        for (s, signal) in self.signals.iter().enumerate() {
            let ends: Vec<[i32; 2]> = self
                .chips
                .iter()
                .enumerate()
                .flat_map(|(i, c)| {
                    let mine = move |(_, x): &(usize, &Option<usize>)| **x == Some(s);
                    let legs = c.legs.iter().enumerate().filter(mine);
                    legs.map(move |(leg, _)| [i as i32 + 1, leg as i32 + 1])
                })
                .collect();
            let driven = self.driver(s).is_some();
            match pins.iter().position(|p| p.name == signal.name) {
                Some(i) => {
                    pins[i].kind = if driven { 4 } else { 2 };
                    nets[i].ends.extend(ends);
                }
                None if ends.len() > 1 => nets.push(Net {
                    ends,
                    pin: 0,
                    inner: 1,
                }),
                None => {}
            }
        }
        for c in &mut views.columns {
            let at = pins.iter().position(|p| p.name == c.name);
            c.pin = at.map_or(0, |i| i as i32 + 1);
        }
        // A signal nothing reads is not on the sheet.
        let drawn: Vec<bool> = views.columns.iter().map(|c| c.pin > 0).collect();
        views.columns.retain(|c| c.pin > 0);
        for row in &mut views.rows {
            let mut keep = drawn.iter();
            row.retain(|_| *keep.next().expect("a column"));
        }
        let elements = self
            .chips
            .iter()
            .map(|c| Placed {
                part: c.kind.part(),
                inverted: c.inverted.iter().map(|&i| i.into()).collect(),
                params: c.kind.params(),
            })
            .collect();
        let mut shape = Kind::Inverter.shape();
        shape.size = [5, 2];
        shape.title.clear();
        shape.right[0].circle = 0;
        let element = Element {
            shape,
            model: Model::Net {
                nets,
                elements,
                pins,
                spare: 1,
            },
            symbols,
            wires,
            ..Default::default()
        };
        Ok(File {
            item: Item {
                date,
                content: Content::Element(Box::new(element)),
                ..Default::default()
            },
            views: Some(views),
        })
    }
}

/// Move groups of these sizes so that the drawing takes the least of a screen.
/// The first number tells how many times larger than the screen it is.
fn pack(sizes: &[[i32; 2]]) -> (f64, Vec<[i32; 2]>) {
    let [wide, high] = SCREEN;
    let stacked = |limit: i32| {
        let mut places = vec![];
        let (mut left, mut top, mut right, mut bottom) = (0, 0, 0, 0);
        for &[w, h] in sizes {
            if top > 0 && top + h > limit {
                (left, top) = (right, 0);
            }
            places.push([left, top]);
            right = right.max(left + w);
            // The next group brings the free cells of its own edge.
            top += h - 1;
            bottom = bottom.max(top);
        }
        let taken = f64::from(right) / f64::from(wide);
        let taken = taken.max(f64::from(bottom) / f64::from(high));
        // Whatever fits stays in one stack.
        (taken.max(1.0), places)
    };
    let mut limits: Vec<i32> = vec![i32::MAX];
    for i in 0..sizes.len() {
        for j in i..sizes.len().min(i + 40) {
            limits.push(sizes[i..=j].iter().map(|s| s[1] - 1).sum::<i32>() + 1);
        }
    }
    limits.sort_unstable_by_key(|&l| std::cmp::Reverse(l));
    limits.dedup();
    limits.truncate(400);
    let all = limits.into_iter().map(stacked);
    let best = all.reduce(|a, b| if b.0 < a.0 { b } else { a });
    best.unwrap_or_default()
}

fn line([x, y]: [i32; 2], [to, down]: [i32; 2]) -> Wire {
    Wire {
        signal: Pin {
            width: 1,
            kind: 1,
            ..Default::default()
        },
        at: [x, y],
        by: [to - x, down - y],
        name: [0, -1],
    }
}

fn written_at(name: &str, at: [i32; 2], aside: [i32; 2]) -> Wire {
    Wire {
        signal: Pin {
            width: 1,
            kind: 1,
            name: name.into(),
            ..Default::default()
        },
        at,
        by: [0, 0],
        name: aside,
    }
}

/// A column of the table that shows one signal.
pub fn column(name: &str, listed: bool) -> Column {
    Column {
        listed: listed.into(),
        width: 1,
        checked: listed.into(),
        name: name.into(),
        ..Default::default()
    }
}
