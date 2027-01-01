//! Where elements stand on the sheet.
//!
//! The drawing reads like a drafted one: elements fed by inputs stand in the
//! first column, everything that joins them one column further, the last
//! element on the right. A line runs straight wherever it can and turns once
//! where it cannot.
use crate::{parts::Kind, sheet::Sheet};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Free cells between two elements of a column, enough for a name.
const GAP: i32 = 2;
/// The cost of a turn in cells of line.
const TURN: i32 = 12;
/// A line is worth more than a place closer to the top.
const PULL: i64 = 1024;
/// Comparisons spent on the order. Only huge circuits need more.
const PATIENCE: usize = 60_000_000;
/// Cells and lines looked at for the heights, and then for the turns: a second or two each.
/// An ordinary circuit of 250 gates needs half of it.
const LABOUR: [usize; 2] = [3_000_000, 250_000_000];

/// A signal drawn as a line.
#[derive(Clone, Debug)]
pub struct Line {
    pub signal: usize,
    pub from: usize,
    pub to: Vec<usize>,
}

/// An element by its number, or after them a line that passes whole columns.
type Cell = usize;

/// A part of a line between two neighbouring columns: cells and the rows below
/// their tops where it starts and ends.
#[derive(Clone, Copy, Debug)]
struct Part {
    signal: usize,
    column: usize,
    from: (Cell, i32),
    to: (Cell, i32),
}

/// Heights of everything by column.
#[derive(Debug, Default)]
pub struct Place {
    pub columns: Vec<Vec<usize>>,
    pub tops: Vec<i32>,
    /// By column: signals with the heights where they leave it and where they
    /// reach the next one.
    pub runs: Vec<BTreeMap<usize, (i32, BTreeSet<i32>)>>,
}

struct Placing<'a> {
    sheet: &'a mut Sheet,
    lines: &'a [Line],
    level: Vec<usize>,
    /// Lines that pass columns, by signal.
    long: BTreeMap<usize, Cell>,
    columns: Vec<Vec<Cell>>,
    parts: Vec<Part>,
    /// Everything from the top to the bottom.
    order: Vec<Cell>,
}

/// Choose the places. Inputs of gates change legs where that saves a crossing.
/// A signal in a ring comes back as an error.
pub fn place(sheet: &mut Sheet, lines: &[Line]) -> Result<Place, usize> {
    let level = levels(sheet, lines)?;
    let count = level.iter().copied().max().map_or(0, |l| l + 1);
    let mut columns = vec![vec![]; count];
    for (i, &l) in level.iter().enumerate() {
        columns[l].push(i);
    }
    let mut long = BTreeMap::new();
    for line in lines {
        let last = line.to.iter().map(|&t| level[t]).max().expect("a reader");
        let passed = level[line.from] + 1..last;
        if !passed.is_empty() {
            let cell = level.len() + long.len();
            long.insert(line.signal, cell);
            for cells in &mut columns[passed] {
                cells.push(cell);
            }
        }
    }
    let mut p = Placing {
        sheet,
        lines,
        level,
        long,
        columns,
        parts: vec![],
        order: vec![],
    };
    p.follow();
    p.sort();
    let mut tops = p.heights();
    // Now the heights tell which leg is closer to its line.
    p.swap_legs(&tops);
    p.join();
    tops = p.heights();
    Ok(p.finish(tops))
}

/// Columns as far to the left as the inputs allow. Flip-flops close the sheet.
fn levels(sheet: &Sheet, lines: &[Line]) -> Result<Vec<usize>, usize> {
    let mut level = vec![0; sheet.chips.len()];
    for round in 0.. {
        let mut late = None;
        for Line { signal, from, to } in lines {
            for &t in to {
                if level[t] <= level[*from] {
                    level[t] = level[*from] + 1;
                    late = Some(*signal);
                }
            }
        }
        match late {
            None => break,
            // A ring: one of its signals has to be written by name.
            Some(s) if round > sheet.chips.len() => return Err(s),
            _ => {}
        }
    }
    let last = level.iter().copied().max().unwrap_or(0);
    for (l, chip) in level.iter_mut().zip(&sheet.chips) {
        if chip.kind.memory() {
            *l = last.max(1);
        }
    }
    Ok(level)
}

impl Placing<'_> {
    fn is_line(&self, cell: Cell) -> bool {
        cell >= self.level.len()
    }

    fn height(&self, cell: Cell) -> i32 {
        match self.sheet.chips.get(cell) {
            Some(c) => c.kind.shape().size[1],
            None => 0,
        }
    }

    /// How far below the top of `a` the next cell of the column may start.
    fn step(&self, a: Cell, b: Cell) -> i32 {
        let apart = if self.is_line(a) || self.is_line(b) {
            1
        } else {
            GAP
        };
        self.height(a) + apart
    }

    /// Cut the lines into parts between the columns.
    fn join(&mut self) {
        self.parts.clear();
        for Line { signal, from, to } in self.lines {
            let source = &self.sheet.chips[*from];
            let shape = source.kind.shape();
            let left = shape.left.len();
            let leg = source.legs[left..].iter().position(|&s| s == Some(*signal));
            let start = (*from, i32::from(shape.right[leg.expect("a source")].row));
            let first = self.level[*from];
            let long = self.long.get(signal).map(|&cell| (cell, 0));
            let part = |column, from, to| Part {
                signal: *signal,
                column,
                from,
                to,
            };
            let mut last = first;
            for &t in to {
                let chip = &self.sheet.chips[t];
                let column = self.level[t] - 1;
                last = last.max(column);
                let from = if column == first {
                    start
                } else {
                    long.expect("a long line")
                };
                for (l, s) in chip.kind.shape().left.iter().zip(&chip.legs) {
                    if *s == Some(*signal) {
                        self.parts.push(part(column, from, (t, l.row.into())));
                    }
                }
            }
            if let Some(line) = long {
                self.parts.push(part(first, start, line));
                self.parts
                    .extend((first + 1..last).map(|c| part(c, line, line)));
            }
        }
    }

    /// The first order: from each output back to the inputs, so that what
    /// meets in one element starts side by side.
    fn follow(&mut self) {
        let mut source = vec![None; self.sheet.signals.len()];
        for line in self.lines {
            source[line.signal] = Some(line.from);
        }
        let read: BTreeSet<usize> = self.lines.iter().map(|l| l.from).collect();
        let all = 0..self.level.len();
        let ends = all.clone().filter(|i| !read.contains(i));
        let mut seen = vec![false; self.level.len() + self.long.len()];
        // An element comes after everything it reads.
        for end in ends.chain(all) {
            let mut stack = vec![(end, false)];
            while let Some((i, done)) = stack.pop() {
                if done {
                    self.order.push(i);
                    continue;
                }
                if std::mem::replace(&mut seen[i], true) {
                    continue;
                }
                stack.push((i, true));
                let chip = &self.sheet.chips[i];
                for s in chip.legs[..chip.kind.inputs()].iter().rev().flatten() {
                    let Some(from) = source[*s] else { continue };
                    let passes = self.long.get(s).filter(|&&c| !seen[c]);
                    if let Some(&cell) = passes {
                        seen[cell] = true;
                        stack.push((cell, true));
                    }
                    stack.push((from, false));
                }
            }
        }
    }

    /// Change the order until lines cross as little as they can.
    fn sort(&mut self) {
        self.join();
        let mut left = PATIENCE;
        let mut best = (self.crossings(), self.order.clone(), self.legs());
        for _ in 0..12 {
            let moved = self.sift(&mut left);
            let at = self.places();
            let ranks: Vec<i32> = at.iter().map(|&p| p as i32 * 100).collect();
            self.swap_legs(&ranks);
            self.join();
            let now = self.crossings();
            if now < best.0 {
                best = (now, self.order.clone(), self.legs());
            }
            if !moved || left == 0 {
                break;
            }
        }
        self.order = best.1;
        for (chip, (legs, inverted)) in self.sheet.chips.iter_mut().zip(best.2) {
            chip.legs = legs;
            chip.inverted = inverted;
        }
        self.join();
    }

    fn legs(&self) -> Vec<(Vec<Option<usize>>, Vec<bool>)> {
        let chips = self.sheet.chips.iter();
        chips
            .map(|c| (c.legs.clone(), c.inverted.clone()))
            .collect()
    }

    fn places(&self) -> Vec<usize> {
        let mut at = vec![0; self.order.len()];
        for (i, &cell) in self.order.iter().enumerate() {
            at[cell] = i;
        }
        at
    }

    fn by_column(&self) -> Vec<Vec<Part>> {
        let mut all = vec![vec![]; self.columns.len()];
        for p in &self.parts {
            all[p.column].push(*p);
        }
        all
    }

    fn crossings(&self) -> usize {
        let at = self.places();
        let mut sum = 0;
        for parts in self.by_column() {
            for (i, a) in parts.iter().enumerate() {
                sum += parts[..i].iter().filter(|b| cross(a, b, &at)).count();
            }
        }
        sum
    }

    /// Give each cell in turn the best place among the others.
    fn sift(&mut self, left: &mut usize) -> bool {
        let columns = self.by_column();
        let mut mine = vec![vec![]; self.order.len()];
        for p in &self.parts {
            mine[p.from.0].push(*p);
            if p.to.0 != p.from.0 {
                mine[p.to.0].push(*p);
            }
        }
        let mut moved = false;
        for cell in 0..self.order.len() {
            let others: Vec<Part> = mine[cell]
                .iter()
                .map(|p| p.column)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .flat_map(|c| &columns[c])
                .filter(|p| p.from.0 != cell && p.to.0 != cell)
                .copied()
                .collect();
            let work = self.order.len() * mine[cell].len() * others.len();
            if work > *left {
                *left = 0;
                return moved;
            }
            *left -= work;
            // Odd places are free for this cell.
            let mut at: Vec<usize> = self.places().iter().map(|p| p * 2 + 2).collect();
            let was = at[cell];
            let mut best = (usize::MAX, usize::MAX, was);
            for place in std::iter::once(was).chain((0..=self.order.len()).map(|p| p * 2 + 1)) {
                at[cell] = place;
                let crossed = |a: &Part| {
                    let near = usize::from(a.from.0 != cell) + usize::from(a.to.0 != cell);
                    others.iter().filter(|b| cross(a, b, &at)).count() * near.max(1)
                };
                let crossings = mine[cell].iter().map(crossed).sum();
                // Of equal places the one with shorter lines.
                let away = |p: &Part| at[p.from.0].abs_diff(at[p.to.0]);
                let length = mine[cell].iter().map(away).sum();
                best = best.min((crossings, length, place));
                if place == was {
                    best.2 = was;
                }
            }
            if best.2 != was {
                moved = true;
                self.order.retain(|&c| c != cell);
                let before = (best.2 - 1) / 2;
                let before = before - usize::from(before > was / 2 - 1);
                self.order.insert(before, cell);
            }
        }
        moved
    }

    /// Inputs of a gate are equal, so each takes the leg closest to it.
    fn swap_legs(&mut self, tops: &[i32]) {
        let mut source = vec![None; self.sheet.signals.len()];
        for Line { signal, from, .. } in self.lines {
            source[*signal] = Some(*from);
        }
        for i in 0..self.sheet.chips.len() {
            if !matches!(self.sheet.chips[i].kind, Kind::Gate { .. }) {
                continue;
            }
            let height = |s: usize| match (source[s], self.long.get(&s)) {
                (Some(from), Some(_)) if self.level[from] + 1 == self.level[i] => tops[from],
                (_, Some(&line)) => tops[line],
                (Some(from), None) => tops[from],
                // Names stay between the lines from above and from below.
                _ => tops[i],
            };
            let chip = &self.sheet.chips[i];
            let n = chip.kind.inputs();
            let used = chip.legs[..n].iter().zip(&chip.inverted);
            let mut legs: Vec<_> = used.map(|(&s, &x)| (s, x)).collect();
            legs.sort_by_key(|(s, _)| s.map_or(i32::MAX, height));
            let chip = &mut self.sheet.chips[i];
            for (k, (s, x)) in legs.into_iter().enumerate() {
                chip.legs[k] = s;
                chip.inverted[k] = x;
            }
        }
    }

    /// Heights with the shortest lines for the order.
    fn heights(&self) -> Vec<i32> {
        let mut limits = vec![];
        let at = self.places();
        for cells in &self.columns {
            let mut cells = cells.clone();
            cells.sort_by_key(|&c| at[c]);
            limits.extend(
                cells
                    .windows(2)
                    .map(|c| (c[0], c[1], self.step(c[0], c[1]))),
            );
        }
        let mut tops = vec![0; self.order.len()];
        let mut below = vec![vec![]; tops.len()];
        for &(a, b, step) in &limits {
            below[a].push((b, step));
        }
        for &a in &self.order {
            for &(b, step) in &below[a] {
                tops[b] = tops[b].max(tops[a] + step);
            }
        }
        let parts: Vec<&Part> = self.parts.iter().filter(|p| p.from.0 != p.to.0).collect();
        // Each step leaves heights that can be drawn, so it may end after any of them.
        let round = tops.len() + parts.len() + limits.len();
        for _ in 0..LABOUR[0] / round.max(1) {
            let mut ways = [1, -1].into_iter();
            if !ways.any(|way| shift(&mut tops, &parts, &limits, way)) {
                break;
            }
        }
        straighten(&mut tops, &parts, &limits);
        while tighten(&mut tops, |c| self.height(c)) {}
        tops
    }

    fn finish(mut self, tops: Vec<i32>) -> Place {
        let mut runs = vec![BTreeMap::new(); self.columns.len()];
        for p in &self.parts {
            let from = tops[p.from.0] + p.from.1;
            let run: &mut (i32, BTreeSet<i32>) = runs[p.column]
                .entry(p.signal)
                .or_insert((from, BTreeSet::new()));
            run.1.insert(tops[p.to.0] + p.to.1);
        }
        let chips = self.level.len();
        for cells in &mut self.columns {
            cells.retain(|&c| c < chips);
        }
        Place {
            columns: self.columns,
            tops,
            runs,
        }
    }
}

/// Whether two parts between the same columns cross.
fn cross(a: &Part, b: &Part, at: &[usize]) -> bool {
    if a.signal == b.signal {
        return false;
    }
    let key = |(cell, row): (Cell, i32)| (at[cell], row);
    let start = key(a.from).cmp(&key(b.from));
    let end = key(a.to).cmp(&key(b.to));
    start != end && start.is_ne() && end.is_ne()
}

/// How much lower a part ends than it starts.
fn drop(tops: &[i32], p: &Part) -> i32 {
    tops[p.to.0] + p.to.1 - tops[p.from.0] - p.from.1
}

/// Move the set of cells that shortens the lines most, all by the same number
/// of rows. The best set is a minimum cut, so repeating this ends at the
/// shortest lines there are.
fn shift(tops: &mut [i32], parts: &[&Part], limits: &[(Cell, Cell, i32)], way: i32) -> bool {
    let count = tops.len();
    let (source, sink) = (count, count + 1);
    let mut cut = Cut::new(count + 2);
    let mut gain = vec![i64::from(way); count];
    for p in parts {
        let (a, b) = (p.from.0, p.to.0);
        match drop(tops, p).signum() * way {
            0 => cut.join(a, b, PULL, PULL),
            sign => {
                gain[b] += i64::from(sign) * PULL;
                gain[a] -= i64::from(sign) * PULL;
            }
        }
    }
    for &(a, b, step) in limits {
        if tops[a] + step == tops[b] {
            let (first, second) = if way > 0 { (a, b) } else { (b, a) };
            cut.join(first, second, Cut::NEVER, 0);
        }
    }
    let mut most = 0;
    for (i, &cost) in gain.iter().enumerate() {
        if way < 0 && tops[i] == 0 {
            cut.join(i, sink, Cut::NEVER, 0);
        }
        if cost < 0 {
            cut.join(source, i, -cost, 0);
            most -= cost;
        } else {
            cut.join(i, sink, cost, 0);
        }
    }
    if cut.flow(source, sink) >= most {
        return false;
    }
    let moves = cut.reached(source);
    let mut far = i32::MAX;
    for p in parts {
        let d = drop(tops, p) * way;
        match (moves[p.from.0], moves[p.to.0]) {
            (true, false) if d > 0 => far = far.min(d),
            (false, true) if d < 0 => far = far.min(-d),
            _ => {}
        }
    }
    for &(a, b, step) in limits {
        let (first, second) = if way > 0 { (a, b) } else { (b, a) };
        if moves[first] && !moves[second] {
            far = far.min(tops[b] - tops[a] - step);
        }
    }
    for i in (0..count).filter(|&i| moves[i]) {
        if way < 0 {
            far = far.min(tops[i]);
        }
    }
    for i in (0..count).filter(|&i| moves[i]) {
        tops[i] += way * far;
    }
    true
}

/// Equal lengths hide turns: a line of one turn is as long as one of two. Move
/// everything that already stands in line together if that takes turns away.
fn straighten(tops: &mut [i32], parts: &[&Part], limits: &[(Cell, Cell, i32)]) {
    let count = tops.len();
    let mut near = vec![vec![]; count];
    for (i, p) in parts.iter().enumerate() {
        near[p.from.0].push(i);
        near[p.to.0].push(i);
    }
    let mut held = vec![vec![]; count];
    for (i, l) in limits.iter().enumerate() {
        held[l.0].push(i);
        held[l.1].push(i);
    }
    let cost = |d: i32| if d == 0 { 0 } else { TURN + d.abs() };
    let mut left = LABOUR[1];
    for _ in 0..8 {
        let mut moved = false;
        for p in parts {
            if left == 0 {
                return;
            }
            for (cell, other) in [(p.from.0, p.to.0), (p.to.0, p.from.0)] {
                let d = drop(tops, p);
                if d == 0 {
                    break;
                }
                let by = if cell == p.from.0 { d } else { -d };
                // The cell alone, or with all that stands in line with it.
                for whole in [false, true] {
                    let mut set = BTreeSet::from([cell]);
                    let mut queue = VecDeque::from([cell]);
                    while let Some(c) = queue.pop_front() {
                        left = left.saturating_sub(held[c].len() + near[c].len());
                        // What is in the way moves too.
                        for &l in &held[c] {
                            let (a, b, step) = limits[l];
                            let next = if by > 0 { b } else { a };
                            let hit = if by > 0 { a == c } else { b == c };
                            if hit && tops[b] - tops[a] - step < by.abs() && set.insert(next) {
                                queue.push_back(next);
                            }
                        }
                        for &i in near[c].iter().filter(|_| whole) {
                            let q = parts[i];
                            let next = if q.from.0 == c { q.to.0 } else { q.from.0 };
                            if drop(tops, q) == 0 && set.insert(next) {
                                queue.push_back(next);
                            }
                        }
                    }
                    if set.contains(&other) || set.iter().any(|&c| tops[c] + by < 0) {
                        continue;
                    }
                    let touched: BTreeSet<usize> =
                        set.iter().flat_map(|&c| &near[c]).copied().collect();
                    let sum = |tops: &[i32]| -> i32 {
                        touched.iter().map(|&i| cost(drop(tops, parts[i]))).sum()
                    };
                    let before = sum(tops);
                    for &c in &set {
                        tops[c] += by;
                    }
                    if sum(tops) < before {
                        moved = true;
                        break;
                    }
                    for &c in &set {
                        tops[c] -= by;
                    }
                }
            }
        }
        if !moved {
            break;
        }
    }
}

/// Take out heights where no column has anything.
fn tighten(tops: &mut [i32], height: impl Fn(Cell) -> i32) -> bool {
    let mut all: Vec<Cell> = (0..tops.len()).collect();
    all.sort_by_key(|&c| tops[c]);
    let mut bottom = -GAP;
    let mut cut = 0;
    for c in all {
        let was = tops[c];
        cut += (was - bottom - GAP).max(0);
        bottom = bottom.max(was + height(c));
        tops[c] = was - cut;
    }
    cut > 0
}

/// A minimum cut by blocking flows.
struct Cut {
    next: Vec<Vec<usize>>,
    to: Vec<usize>,
    room: Vec<i64>,
}
impl Cut {
    const NEVER: i64 = i64::MAX / 4;

    fn new(count: usize) -> Self {
        Self {
            next: vec![vec![]; count],
            to: vec![],
            room: vec![],
        }
    }

    fn join(&mut self, a: usize, b: usize, there: i64, back: i64) {
        self.next[a].push(self.to.len());
        self.next[b].push(self.to.len() + 1);
        self.to.extend([b, a]);
        self.room.extend([there, back]);
    }

    fn far(&self, source: usize) -> Vec<usize> {
        let mut far = vec![usize::MAX; self.next.len()];
        far[source] = 0;
        let mut queue = VecDeque::from([source]);
        while let Some(a) = queue.pop_front() {
            for &e in &self.next[a] {
                let b = self.to[e];
                if self.room[e] > 0 && far[b] == usize::MAX {
                    far[b] = far[a] + 1;
                    queue.push_back(b);
                }
            }
        }
        far
    }

    fn reached(&self, source: usize) -> Vec<bool> {
        self.far(source).iter().map(|&d| d != usize::MAX).collect()
    }

    fn flow(&mut self, source: usize, sink: usize) -> i64 {
        let mut sum = 0;
        loop {
            let far = self.far(source);
            if far[sink] == usize::MAX {
                return sum;
            }
            let mut tried = vec![0; self.next.len()];
            let mut path: Vec<usize> = vec![];
            let mut at = source;
            loop {
                if at == sink {
                    let least = path.iter().map(|&e| self.room[e]).min();
                    let least = least.expect("a path");
                    for &e in &path {
                        self.room[e] -= least;
                        self.room[e ^ 1] += least;
                    }
                    sum += least;
                    path.clear();
                    at = source;
                    continue;
                }
                let Some(&e) = self.next[at].get(tried[at]) else {
                    let Some(back) = path.pop() else { break };
                    at = self.to[back ^ 1];
                    tried[at] += 1;
                    continue;
                };
                let b = self.to[e];
                if self.room[e] > 0 && far[b] == far[at] + 1 {
                    path.push(e);
                    at = b;
                } else {
                    tried[at] += 1;
                }
            }
        }
    }
}
