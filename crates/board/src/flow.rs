//! The lines of a graph as AFDK keeps them.
//!
//! AFDK learns what leads where from straight pieces that meet at their ends.
//! What it makes of an end on the middle of a piece is not known, so there is
//! none here: a piece is cut at every joint, nothing is drawn twice, and lines
//! to different blocks only cross.
use compguru_afdk::file::{Block, Wire};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};

type Point = [i64; 2];

const WIDE: i64 = 8;
const HIGH: i64 = 4;
/// Nothing is left of this cell or above it.
const EDGE: i64 = 2;

/// Beyond these a graph is laid in a column, without a search.
const BLOCKS: usize = 500;
const FAR: i64 = 1_000_000;
/// The cells of a sheet, some thirty bytes each.
const CELLS: usize = 600_000;
/// Steps of the search, for each distance between the blocks and for all.
const PART: usize = 3_000_000;
const WORK: usize = 8_000_000;
/// How often the lines are laid anew in another order.
const ORDERS: usize = 12;
/// How far apart the blocks go, in halves of their distances.
const SCALES: [i64; 5] = [2, 3, 4, 6, 8];

/// What a corner costs, a crossing, and a cell before somebody's exit. A cell
/// of the way costs 1.
const BEND: u32 = 4;
const CROSS: u32 = 6;
const NEAR: u32 = 3;

/// Lines for the links of the blocks. If there is no room for them the blocks
/// go apart.
pub(crate) fn wires(blocks: &mut [Block]) -> Vec<Wire> {
    let pieces = search(blocks).unwrap_or_else(|| column(blocks));
    inside(blocks, pieces)
}

/// For each block the ones that its lines lead to, numbered from 1.
///
/// Where lines meet is all that counts, not which way a piece was drawn. An
/// exit is no way in, so a net leads only to the entry it has; of several the
/// one of the first block.
// Graphs that come from AFDK are not read yet.
pub(crate) fn links(blocks: &[Block], wires: &[Wire]) -> Vec<[i32; 2]> {
    let mut nets = Nets::default();
    let ends = |w: &Wire| {
        let [a, by] = [w.at, w.by].map(|p| p.map(i64::from));
        [a, [a[0] + by[0], a[1] + by[1]]]
    };
    let pieces = wires.iter().map(ends).filter(|[a, b]| a != b);
    let pieces: Vec<[usize; 2]> = pieces.map(|p| p.map(|p| nets.point(p))).collect();
    let entries: Vec<_> = blocks.iter().map(|b| Some(nets.point(entry(b)?))).collect();
    let exits: Vec<_> = blocks
        .iter()
        .map(|b| exits(b).map(|p| p.map(|p| nets.point(p))))
        .collect();
    for [a, b] in &pieces {
        nets.join(*a, *b);
    }
    nets.touch(&pieces, 0);
    nets.touch(&pieces, 1);
    let mut leads = HashMap::new();
    for (i, entry) in entries.iter().enumerate() {
        if let Some(entry) = entry {
            leads.entry(nets.root(*entry)).or_insert(number(i));
        }
    }
    let begin = blocks.iter().position(|b| b.kind == 1).map_or(0, number);
    let of = |(b, exits): (&Block, [Option<usize>; 2])| match b.kind {
        2 => [begin, 0],
        _ => exits.map(|e| {
            let net = e.map(|e| nets.root(e));
            net.and_then(|n| leads.get(&n)).copied().unwrap_or(0)
        }),
    };
    blocks.iter().zip(exits).map(of).collect()
}

fn number(block: usize) -> i32 {
    i32::try_from(block + 1).unwrap_or(0)
}

fn corner(b: &Block) -> Point {
    b.at.map(i64::from)
}

/// Where lines come into a block. None come into a begin.
fn entry(b: &Block) -> Option<Point> {
    let [x, y] = corner(b);
    matches!(b.kind, 2..=4).then_some([x + WIDE / 2, y - 1])
}

/// Where lines leave a block, in the order of its links.
fn exits(b: &Block) -> [Option<Point>; 2] {
    let [x, y] = corner(b);
    match b.kind {
        1 | 3 => [Some([x + WIDE / 2, y + HIGH + 1]), None],
        4 => [
            Some([x + WIDE + 1, y + HIGH / 2]),
            Some([x - 1, y + HIGH / 2]),
        ],
        _ => [None; 2],
    }
}

/// Points that belong together because lines join them.
#[derive(Default)]
struct Nets {
    known: HashMap<Point, usize>,
    points: Vec<Point>,
    up: Vec<usize>,
}

impl Nets {
    fn point(&mut self, p: Point) -> usize {
        *self.known.entry(p).or_insert_with(|| {
            self.points.push(p);
            self.up.push(self.up.len());
            self.up.len() - 1
        })
    }

    /// The point that stands for all that are joined to this one. Its way there
    /// becomes shorter, or long chains would take long.
    fn root(&mut self, mut i: usize) -> usize {
        while self.up[i] != i {
            self.up[i] = self.up[self.up[i]];
            i = self.up[i];
        }
        i
    }

    fn join(&mut self, a: usize, b: usize) {
        let [a, b] = [self.root(a), self.root(b)];
        self.up[a] = b;
    }

    /// Joins what lies on the pieces along one axis. In the order of the
    /// points a piece covers a run of them, so neighbours are enough.
    fn touch(&mut self, pieces: &[[usize; 2]], axis: usize) {
        let mut order: Vec<usize> = (0..self.points.len()).collect();
        order.sort_unstable_by_key(|i| (self.points[*i][1 - axis], self.points[*i][axis]));
        let mut place = vec![0; order.len()];
        for (at, i) in order.iter().enumerate() {
            place[*i] = at;
        }
        let mut covers = vec![0i64; order.len()];
        for [a, b] in pieces {
            if self.points[*a][1 - axis] == self.points[*b][1 - axis] {
                let [a, b] = [place[*a], place[*b]];
                covers[a.min(b)] += 1;
                covers[a.max(b)] -= 1;
            }
        }
        let mut open = 0;
        for (pair, cover) in order.windows(2).zip(covers) {
            open += cover;
            if open > 0 {
                self.join(pair[0], pair[1]);
            }
        }
    }
}

/// A link that needs a line.
#[derive(Clone, Copy)]
struct Line {
    from: usize,
    side: usize,
    to: usize,
}

/// Links to nowhere and to a begin have no line, nor have those of an end.
fn lines(blocks: &[Block]) -> Vec<Line> {
    let mut all = vec![];
    for (from, b) in blocks.iter().enumerate() {
        for (side, exit) in exits(b).iter().enumerate() {
            let to = usize::try_from(i64::from(b.links[side]) - 1).ok();
            let to = to.filter(|to| blocks.get(*to).and_then(entry).is_some());
            if let (Some(_), Some(to)) = (exit, to) {
                all.push(Line { from, side, to });
            }
        }
    }
    all
}

/// A straight piece from one point to another.
type Piece = [Point; 2];

/// Shifts everything to where AFDK's sheet begins.
fn inside(blocks: &mut [Block], pieces: Vec<Piece>) -> Vec<Wire> {
    let ends = pieces.iter().flatten().copied();
    let least = ends
        .chain(blocks.iter().map(corner))
        .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1])]);
    let by = least.unwrap_or_default().map(|v| (EDGE - v).max(0));
    let cell = |p: Point| [0, 1].map(|k| (p[k] + by[k]) as i32);
    for b in blocks {
        b.at = cell(corner(b));
    }
    let wire = |[a, b]: Piece| {
        let [at, to] = [a, b].map(cell);
        Wire {
            at,
            by: [to[0] - at[0], to[1] - at[1]],
            ..Default::default()
        }
    };
    pieces.into_iter().map(wire).collect()
}

/// Lines round the blocks, which go apart until all of them have room. Nothing
/// if that takes too long.
fn search(blocks: &mut [Block]) -> Option<Vec<Piece>> {
    let far = |b: &Block| corner(b).iter().any(|v| v.abs() > FAR);
    if blocks.len() > BLOCKS || blocks.iter().any(far) {
        return None;
    }
    let lines = lines(blocks);
    let mut work = WORK;
    for scale in SCALES {
        let places = apart(blocks, scale);
        let mut moved = blocks.to_vec();
        for (b, at) in moved.iter_mut().zip(&places) {
            b.at = at.map(|v| v as i32);
        }
        let mut part = work.min(PART);
        work -= part;
        let found = Sheet::new(&moved, lines.len()).and_then(|s| s.lay(&moved, &lines, &mut part));
        work += part;
        if found.is_some() {
            blocks.clone_from_slice(&moved);
            return found;
        }
    }
    None
}

/// Whether two blocks are in each other's way: one on another, or an exit or
/// entry where the other block or one of its own is. Only an exit may be right
/// at the entry it leads to.
fn clash(blocks: [(usize, &Block); 2]) -> bool {
    let [[ax, ay], [bx, by]] = blocks.map(|(_, b)| corner(b));
    let [dx, dy] = [(ax - bx).abs(), (ay - by).abs()];
    if dx > WIDE + 2 || dy > HIGH + 2 {
        return false;
    }
    if dx < WIDE && dy < HIGH {
        return true;
    }
    let one = |(_, a): (usize, &Block), (i, b): (usize, &Block)| {
        let on = |p: Point| {
            let [x, y] = corner(b);
            (x..=x + WIDE).contains(&p[0]) && (y..=y + HIGH).contains(&p[1])
        };
        let shared = |(side, p): (usize, &Option<Point>)| {
            p.is_some() && (exits(b).contains(p) || entry(b) == *p && a.links[side] != number(i))
        };
        exits(a).into_iter().chain([entry(a)]).flatten().any(on)
            || exits(a).iter().enumerate().any(shared)
    };
    one(blocks[0], blocks[1]) || one(blocks[1], blocks[0])
}

/// Places with the distances so many halves as long. A block that is still in
/// the way of another goes down with all below it, which keeps their order.
fn apart(blocks: &[Block], halves: i64) -> Vec<Point> {
    let least = |k: usize| blocks.iter().map(|b| corner(b)[k]).min().unwrap_or(0);
    let from = [least(0), least(1)];
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    order.sort_by_key(|i| (blocks[*i].at[1], blocks[*i].at[0]));
    let mut moved = blocks.to_vec();
    let mut down = 0;
    for (n, &i) in order.iter().enumerate() {
        let at = corner(&blocks[i]);
        let place = [0, 1].map(|k| from[k] + (at[k] - from[k]) * halves / 2);
        loop {
            moved[i].at = [place[0] as i32, (place[1] + down) as i32];
            let mut before = order[..n].iter().rev();
            if !before.any(|&j| clash([(i, &moved[i]), (j, &moved[j])])) {
                break;
            }
            down += 1;
        }
    }
    moved.iter().map(corner).collect()
}

/// The columns or rows near the blocks that begin at `starts`. Of a wide empty
/// space between them there is only as much as lines may need.
fn axis(mut starts: Vec<i64>, size: i64, room: i64) -> Vec<i64> {
    starts.sort_unstable();
    let mut all: Vec<i64> = vec![];
    for start in starts {
        let [from, to] = [start - 1, start + size + 1];
        let next = all.last().map_or(from - room, |last| last + 1);
        if from - next > room {
            all.extend(next..next + room / 2);
            all.extend(from - (room - room / 2)..=to);
        } else {
            all.extend(next..=to);
        }
    }
    let last = all.last().map_or(0, |last| last + 1);
    all.extend(last..last + room);
    all
}

const WALL: u8 = 1;
/// An exit or an entry: only its own line comes here.
const PORT: u8 = 2;
/// Beside an exit or an entry.
const DOOR: u8 = 4;

/// The four ways, level and upright by turns.
const WAYS: [Point; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];

/// The cells round the blocks and the lines on them.
///
/// A net is all that leads to one block, by its number. Where a line of it
/// goes level or upright the cell has the net in that half of `nets`. An end,
/// a corner or a joint has it in both, so nobody else can pass there.
struct Sheet {
    xs: Vec<i64>,
    ys: Vec<i64>,
    flags: Vec<u8>,
    nets: Vec<[u16; 2]>,
    /// For each net the cell of its entry.
    doors: Vec<usize>,
    /// For each net the cells between which all of it is.
    span: Vec<[[usize; 2]; 2]>,
    /// The search: when a state was reached last, for how much and from where.
    /// A state is a cell and whether the way to it was level or upright.
    round: u32,
    seen: Vec<u32>,
    cost: Vec<u32>,
    back: Vec<u32>,
}

impl Sheet {
    fn new(blocks: &[Block], lines: usize) -> Option<Self> {
        let along = |k: usize, size, room| {
            let starts = blocks.iter().map(|b| corner(b)[k]).collect();
            axis(starts, size, room)
        };
        let most = 6 + (lines as i64 / 4).min(34);
        let mut rooms = [most, most / 2, 6].into_iter();
        let [xs, ys] = rooms.find_map(|room| {
            let all = [along(0, WIDE, room), along(1, HIGH, room)];
            (all[0].len() * all[1].len() <= CELLS).then_some(all)
        })?;
        let cells = xs.len() * ys.len();
        let mut sheet = Self {
            xs,
            ys,
            flags: vec![0; cells],
            nets: vec![],
            doors: vec![],
            span: vec![],
            round: 0,
            seen: vec![0; cells * 2],
            cost: vec![0; cells * 2],
            back: vec![0; cells * 2],
        };
        for b in blocks {
            sheet.stand(b)?;
        }
        Some(sheet)
    }

    fn cell(&self, [x, y]: Point) -> Option<usize> {
        let [x, y] = [self.xs.binary_search(&x), self.ys.binary_search(&y)];
        Some(y.ok()? * self.xs.len() + x.ok()?)
    }

    fn place(&self, cell: usize) -> [usize; 2] {
        [cell % self.xs.len(), cell / self.xs.len()]
    }

    fn point(&self, cell: usize) -> Point {
        let [x, y] = self.place(cell);
        [self.xs[x], self.ys[y]]
    }

    /// The cell beside one, and how far it is.
    fn beside(&self, cell: usize, way: usize) -> Option<(usize, u32)> {
        let [x, y] = self.place(cell);
        let nx = x.checked_add_signed(WAYS[way][0] as isize)?;
        let ny = y.checked_add_signed(WAYS[way][1] as isize)?;
        let far = self.xs.get(nx)?.abs_diff(self.xs[x]) + self.ys.get(ny)?.abs_diff(self.ys[y]);
        Some((ny * self.xs.len() + nx, far as u32))
    }

    fn stand(&mut self, b: &Block) -> Option<()> {
        let [x, y] = corner(b);
        for dx in 0..=WIDE {
            for dy in 0..=HIGH {
                let cell = self.cell([x + dx, y + dy])?;
                self.flags[cell] |= WALL;
            }
        }
        for port in exits(b).into_iter().chain([entry(b)]).flatten() {
            let cell = self.cell(port)?;
            self.flags[cell] |= PORT;
            for way in 0..4 {
                if let Some((beside, _)) = self.beside(cell, way) {
                    self.flags[beside] |= DOOR;
                }
            }
        }
        Some(())
    }

    /// All lines, short ones first. One that finds no way becomes the first of
    /// all, and everything is laid anew.
    fn lay(mut self, blocks: &[Block], lines: &[Line], work: &mut usize) -> Option<Vec<Piece>> {
        let far = |l: &Line| {
            let ends = [exits(&blocks[l.from])[l.side], entry(&blocks[l.to])];
            let [a, b] = ends.map(Option::unwrap_or_default);
            a[0].abs_diff(b[0]) + a[1].abs_diff(b[1])
        };
        let mut order: Vec<usize> = (0..lines.len()).collect();
        order.sort_by_key(|i| far(&lines[*i]));
        for _ in 0..ORDERS {
            match self.pass(blocks, lines, &order, work) {
                Ok(paths) => return Some(self.pieces(&paths)),
                // The first one is shut in by the blocks alone.
                Err(shut) if shut == 0 || *work == 0 => return None,
                Err(shut) => order[..=shut].rotate_right(1),
            }
        }
        None
    }

    /// The cells of every line, or the first in the order that has no way.
    fn pass(
        &mut self,
        blocks: &[Block],
        lines: &[Line],
        order: &[usize],
        work: &mut usize,
    ) -> Result<Vec<Vec<usize>>, usize> {
        self.nets = vec![[0; 2]; self.flags.len()];
        self.span = vec![[[0; 2]; 2]; blocks.len() + 1];
        self.doors = vec![0; blocks.len() + 1];
        for (i, b) in blocks.iter().enumerate() {
            if let Some(cell) = entry(b).and_then(|p| self.cell(p)) {
                self.nets[cell] = [i as u16 + 1; 2];
                self.span[i + 1] = [self.place(cell); 2];
                self.doors[i + 1] = cell;
            }
        }
        let mut paths = vec![vec![]; lines.len()];
        for (turn, &i) in order.iter().enumerate() {
            let Line { from, side, to } = lines[i];
            let start = exits(&blocks[from])[side].and_then(|p| self.cell(p));
            // Upright out of an operation, level out of a condition.
            let upright = usize::from(blocks[from].kind != 4);
            let net = to as u16 + 1;
            let path = start.and_then(|s| self.way(s, upright, net, work));
            paths[i] = path.ok_or(turn)?;
            self.take(&paths[i], net);
        }
        Ok(paths)
    }

    /// At least so far to a net.
    fn guess(&self, cell: usize, net: u16) -> u32 {
        let [x, y] = self.place(cell);
        let [least, most] = self.span[usize::from(net)];
        let off = |all: &[i64], at: usize, least: usize, most: usize| {
            all[at].abs_diff(all[at.clamp(least, most)]) as u32
        };
        off(&self.xs, x, least[0], most[0]) + off(&self.ys, y, least[1], most[1])
    }

    /// The cheapest way from an exit to the entry of a net or to a line that
    /// already leads there.
    fn way(
        &mut self,
        start: usize,
        upright: usize,
        net: u16,
        work: &mut usize,
    ) -> Option<Vec<usize>> {
        self.round += 1;
        let first = start * 2 + upright;
        self.seen[first] = self.round;
        self.cost[first] = 0;
        let mut heap = BinaryHeap::new();
        let guess = self.guess(start, net);
        heap.push(Reverse((guess, guess, first)));
        while let Some(Reverse((sum, guess, state))) = heap.pop() {
            let (cell, axis) = (state / 2, state % 2);
            if self.cost[state] < sum - guess {
                continue;
            }
            if self.nets[cell].contains(&net) {
                return Some(self.trace(first, state));
            }
            *work = work.checked_sub(1)?;
            for way in 0..4 {
                let Some((next, price)) = self.step(cell, axis, way, net) else {
                    continue;
                };
                let price = self.cost[state] + price;
                let to = next * 2 + way % 2;
                if self.seen[to] == self.round && self.cost[to] <= price {
                    continue;
                }
                self.seen[to] = self.round;
                self.cost[to] = price;
                self.back[to] = state as u32;
                let guess = self.guess(next, net);
                heap.push(Reverse((price + guess, guess, to)));
            }
        }
        None
    }

    /// The next cell and what it costs, if a line of this net may go there.
    fn step(&self, cell: usize, axis: usize, way: usize, net: u16) -> Option<(usize, u32)> {
        let turn = way % 2 != axis;
        // On the line of another net there is no place for a corner.
        if turn && self.nets[cell] != [0; 2] {
            return None;
        }
        let (next, far) = self.beside(cell, way)?;
        let flags = self.flags[next];
        let there = self.nets[next];
        let ours = there.contains(&net);
        let entry = next == self.doors[usize::from(net)];
        if flags & WALL != 0 || flags & PORT != 0 && !entry {
            return None;
        }
        let mut price = far + if turn { BEND } else { 0 };
        if ours {
            // Where another line crosses ours nobody gets: the cells before it
            // are on one of the two.
            // From above it is no corner.
            return Some((next, price + if entry && way != 1 { BEND } else { 0 }));
        }
        if there[way % 2] != 0 {
            return None;
        }
        if there != [0; 2] {
            price += CROSS;
        }
        if flags & DOOR != 0 {
            price += NEAR;
        }
        Some((next, price))
    }

    fn trace(&self, first: usize, mut state: usize) -> Vec<usize> {
        let mut path = vec![state / 2];
        while state != first {
            state = self.back[state] as usize;
            path.push(state / 2);
        }
        path.reverse();
        path
    }

    /// Marks the cells of a path as of a net.
    fn take(&mut self, path: &[usize], net: u16) {
        let axis = |a: usize, b: usize| usize::from(a.abs_diff(b) != 1);
        for (i, &cell) in path.iter().enumerate() {
            let before = i.checked_sub(1).map(|i| axis(path[i], cell));
            let after = path.get(i + 1).map(|next| axis(cell, *next));
            match (before, after) {
                (Some(a), Some(b)) if a == b => self.nets[cell][a] = net,
                _ => self.nets[cell] = [net; 2],
            }
            let [x, y] = self.place(cell);
            let [least, most] = &mut self.span[usize::from(net)];
            *least = [least[0].min(x), least[1].min(y)];
            *most = [most[0].max(x), most[1].max(y)];
        }
    }

    /// The lines cut at every corner and joint.
    fn pieces(&self, paths: &[Vec<usize>]) -> Vec<Piece> {
        let mut all = vec![];
        for path in paths {
            let knots = path.iter().filter(|c| {
                let [level, upright] = self.nets[**c];
                level == upright
            });
            let knots: Vec<Point> = knots.map(|c| self.point(*c)).collect();
            all.extend(knots.windows(2).map(|p| [p[0], p[1]]));
        }
        all
    }
}

/// From the corner of a block in the column to that of the next. Between them
/// are a row for the line below the one and a row for that into the other.
const PITCH: i64 = HIGH + 4;

/// All blocks one below another and the lines to the right of them. It is not
/// pretty and always works: every row belongs to one net, so in the lanes the
/// rows can only cross.
fn column(blocks: &mut [Block]) -> Vec<Piece> {
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    order.sort_by_key(|i| (blocks[*i].at[1], blocks[*i].at[0]));
    let left = EDGE + WIDE;
    for (row, i) in order.into_iter().enumerate() {
        blocks[i].at = [left as i32, (EDGE + row as i64 * PITCH) as i32];
    }
    let mut pieces = vec![];
    // For each block the points from which a row goes to its lane.
    let mut rows: Vec<Vec<Point>> = vec![vec![]; blocks.len()];
    for Line { from, side, to } in lines(blocks) {
        let b = &blocks[from];
        let (Some(exit), Some(entry)) = (exits(b)[side], entry(&blocks[to])) else {
            continue;
        };
        // Down to the next block, or from the left side to below the block.
        let next = entry[1] == corner(b)[1] + PITCH - 1;
        let right = exit[0] > left + WIDE;
        if next && !right {
            let turn = [exit[0], entry[1]];
            pieces.extend([[exit, turn], [turn, entry]]);
            continue;
        }
        let below = if right {
            exit[1]
        } else {
            corner(b)[1] + HIGH + 1
        };
        let turn = [exit[0], below];
        pieces.push([exit, turn]);
        rows[to].push(turn);
    }
    for (b, rows) in blocks.iter().zip(&mut rows) {
        if !rows.is_empty() {
            rows.extend(entry(b));
            rows.sort_unstable_by_key(|p| p[1]);
        }
    }
    for (rows, lane) in rows.iter().zip(lanes(&rows)) {
        let lane = left + WIDE + 2 + lane as i64;
        let joints = rows.iter().map(|p| [*p, [lane, p[1]]]);
        pieces.extend(joints);
        pieces.extend(rows.windows(2).map(|p| [[lane, p[0][1]], [lane, p[1][1]]]));
    }
    pieces.retain(|[a, b]| a != b);
    pieces
}

/// A lane for each net, the short ones near the blocks. Nets that are not
/// beside one another share it.
fn lanes(rows: &[Vec<Point>]) -> Vec<usize> {
    let span = |i: usize| Some([rows[i].first()?[1], rows[i].last()?[1]]);
    let mut order: Vec<_> = (0..rows.len())
        .filter_map(|i| Some((span(i)?, i)))
        .collect();
    order.sort_unstable_by_key(|([from, to], i)| (to - from, *i));
    let mut taken: Vec<Vec<[i64; 2]>> = vec![];
    let mut lanes = vec![0; rows.len()];
    for ([from, to], i) in order {
        let free = |lane: &Vec<[i64; 2]>| lane.iter().all(|[a, b]| to < *a || *b < from);
        let lane = taken.iter().position(free).unwrap_or_else(|| {
            taken.push(vec![]);
            taken.len() - 1
        });
        taken[lane].push([from, to]);
        lanes[i] = lane;
    }
    lanes
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::HashSet,
        time::{Duration, Instant},
    };

    fn block(at: [i32; 2], kind: u8, links: [i32; 2]) -> Block {
        Block {
            at,
            kind,
            links,
            ..Default::default()
        }
    }

    fn drawn(pieces: &[[i32; 4]]) -> Vec<Wire> {
        let wire = |[x, y, dx, dy]: &[i32; 4]| Wire {
            at: [*x, *y],
            by: [*dx, *dy],
            ..Default::default()
        };
        pieces.iter().map(wire).collect()
    }

    /// Two graphs with the links that AFDK itself found in their lines.
    fn samples() -> [(Vec<Block>, Vec<Wire>); 2] {
        let small = vec![
            block([10, 2], 1, [2, 0]),
            block([10, 8], 3, [3, 0]),
            block([10, 14], 4, [4, 5]),
            block([15, 18], 3, [5, 0]),
            block([10, 26], 2, [1, 0]),
        ];
        let lines = [
            [19, 16, 0, 1],
            [19, 23, 0, 2],
            [19, 25, -5, 0],
            [9, 16, 0, 9],
            [9, 25, 5, 0],
        ];
        let round = vec![
            block([10, 2], 1, [2, 0]),
            block([10, 9], 3, [3, 0]),
            block([10, 16], 4, [4, 2]),
            block([20, 21], 4, [6, 5]),
            block([10, 26], 3, [7, 0]),
            block([30, 26], 3, [7, 0]),
            block([20, 34], 2, [1, 0]),
        ];
        let more = [
            [14, 7, 0, 1],
            [14, 14, 0, 1],
            [9, 18, -3, 0],
            [6, 18, 0, -11],
            [6, 7, 8, 0],
            [19, 18, 5, 0],
            [24, 18, 0, 2],
            [19, 23, -5, 0],
            [14, 23, 0, 2],
            [29, 23, 5, 0],
            [34, 23, 0, 2],
            [14, 31, 0, 2],
            [14, 33, 10, 0],
            [34, 31, 0, 2],
            [34, 33, -10, 0],
        ];
        [(small, drawn(&lines)), (round, drawn(&more))]
    }

    fn led(blocks: &[Block]) -> Vec<[i32; 2]> {
        blocks.iter().map(|b| b.links).collect()
    }

    /// What of the links has lines, which is all that can be read again.
    fn wanted(blocks: &[Block]) -> Vec<[i32; 2]> {
        let mut all = vec![[0; 2]; blocks.len()];
        for l in lines(blocks) {
            all[l.from][l.side] = number(l.to);
        }
        let begin = blocks.iter().position(|b| b.kind == 1).map_or(0, number);
        for (b, links) in blocks.iter().zip(&mut all) {
            if b.kind == 2 {
                *links = [begin, 0];
            }
        }
        all
    }

    /// What passes through a point.
    #[derive(Clone, Default)]
    struct Spot {
        /// The wires that end here.
        ends: Vec<usize>,
        /// Those that go on, level and upright.
        through: [Option<usize>; 2],
    }

    fn walk(w: &Wire) -> (usize, Vec<Point>) {
        let axis = usize::from(w.by[0] == 0);
        assert!(w.by[axis] != 0 && w.by[1 - axis] == 0, "not straight {w:?}");
        let step = i64::from(w.by[axis].signum());
        let points = (0..=i64::from(w.by[axis].abs())).map(|i| {
            let mut p = w.at.map(i64::from);
            p[axis] += i * step;
            p
        });
        (axis, points.collect())
    }

    /// Proves the rules of the lines point by point, with nothing of the way
    /// they were found.
    fn check(blocks: &[Block], wires: &[Wire]) {
        let mut spots: HashMap<Point, Spot> = HashMap::new();
        for (i, w) in wires.iter().enumerate() {
            assert_eq!((&w.signal, w.name), (&Default::default(), [0; 2]));
            let (axis, points) = walk(w);
            for p in [points[0], points[points.len() - 1]] {
                spots.entry(p).or_default().ends.push(i);
            }
            for p in &points[1..points.len() - 1] {
                let through = &mut spots.entry(*p).or_default().through[axis];
                assert_eq!(through.replace(i), None, "one on another at {p:?}");
            }
        }
        let mut nets: Vec<usize> = (0..wires.len()).collect();
        fn root(nets: &[usize], i: usize) -> usize {
            if nets[i] == i { i } else { root(nets, nets[i]) }
        }
        for (p, spot) in &spots {
            let through = spot.through.iter().flatten().count();
            assert!(spot.ends.is_empty() || through == 0, "an end on {p:?}");
            // Two pieces that leave a point the same way lie on one another.
            let ways = spot.ends.iter().map(|&i| {
                let (at, by) = (wires[i].at.map(i64::from), wires[i].by.map(i32::signum));
                if at == *p { by } else { by.map(|v| -v) }
            });
            let ways: HashSet<_> = ways.collect();
            assert_eq!(ways.len(), spot.ends.len(), "one on another at {p:?}");
            for pair in spot.ends.windows(2) {
                let [a, b] = [root(&nets, pair[0]), root(&nets, pair[1])];
                nets[a] = b;
            }
        }
        // A net without a circle has one point more than it has pieces.
        let mut size: HashMap<usize, i64> = HashMap::new();
        for i in 0..wires.len() {
            *size.entry(root(&nets, i)).or_default() += 1;
        }
        for spot in spots.values().filter(|s| !s.ends.is_empty()) {
            *size.entry(root(&nets, spot.ends[0])).or_default() -= 1;
        }
        assert!(size.values().all(|v| *v == -1), "a circle");
        for spot in spots.values() {
            if let [Some(a), Some(b)] = spot.through {
                assert_ne!(root(&nets, a), root(&nets, b), "crosses itself");
            }
        }

        let mut entries: HashMap<Point, usize> = HashMap::new();
        let mut out: HashMap<Point, i32> = HashMap::new();
        for (i, b) in blocks.iter().enumerate() {
            let [x, y] = corner(b);
            assert!(x >= EDGE && y >= EDGE);
            for x in x..=x + WIDE {
                for y in y..=y + HIGH {
                    assert!(!spots.contains_key(&[x, y]), "through a block");
                }
            }
            if let Some(p) = entry(b) {
                assert_eq!(entries.insert(p, i), None);
            }
            for (side, p) in exits(b).into_iter().enumerate() {
                if let Some(p) = p {
                    assert_eq!(out.insert(p, b.links[side]), None);
                }
            }
        }
        for (a, one) in blocks.iter().enumerate() {
            for (b, other) in blocks.iter().enumerate().skip(a + 1) {
                assert!(!clash([(a, one), (b, other)]), "{a} is on {b}");
            }
        }
        // Each net has one entry, and only exits that lead there.
        let mut leads: HashMap<usize, usize> = HashMap::new();
        for (p, i) in &entries {
            let Some(spot) = spots.get(p) else { continue };
            assert_eq!(spot.through, [None; 2], "through an entry");
            let known = leads.insert(root(&nets, spot.ends[0]), *i);
            assert_eq!(known, None, "a net with two entries");
        }
        for (p, link) in &out {
            if let Some(i) = entries.get(p) {
                assert_eq!(number(*i), *link, "right at another entry");
                continue;
            }
            let Some(spot) = spots.get(p) else { continue };
            assert_eq!(spot.through, [None; 2], "through an exit");
            assert_eq!(spot.ends.len(), 1, "a joint at an exit");
            let to = leads.get(&root(&nets, spot.ends[0]));
            assert_eq!(to.map(|i| number(*i)), Some(*link));
        }
        for (p, spot) in &spots {
            let loose = spot.ends.len() == 1;
            assert!(!loose || entries.contains_key(p) || out.contains_key(p));
            assert!(p.iter().all(|v| *v >= EDGE));
        }
    }

    /// Lines for a graph: checked, and read again.
    fn there_and_back(mut blocks: Vec<Block>) -> (Vec<Block>, Vec<Wire>) {
        let before = blocks.clone();
        let all = wires(&mut blocks);
        check(&blocks, &all);
        assert_eq!(led(&blocks), led(&before));
        assert_eq!(links(&blocks, &all), wanted(&blocks));
        // Below stays below, or at least beside.
        for (a, old) in blocks.iter().zip(&before) {
            for (b, new) in blocks.iter().zip(&before) {
                assert!(old.at[1] >= new.at[1] || a.at[1] <= b.at[1]);
            }
        }
        (blocks, all)
    }

    /// The same for the last way, which others reach only by chance.
    fn in_column(blocks: &[Block]) {
        let mut blocks = blocks.to_vec();
        let pieces = column(&mut blocks);
        let all = inside(&mut blocks, pieces);
        check(&blocks, &all);
        assert_eq!(links(&blocks, &all), wanted(&blocks));
    }

    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, sides: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 20) as usize % sides
        }
    }

    /// A begin, an end and what the dice say between them, in cells of `size`.
    /// Links lead at most `reach` blocks away.
    fn thrown(dice: &mut Dice, count: usize, size: [i32; 2], reach: usize) -> Vec<Block> {
        let wide = (count as f64).sqrt().ceil() as usize;
        let of = |i: usize| {
            let at = [i % wide, i / wide];
            let at = [at[0] as i32 * size[0], at[1] as i32 * size[1]];
            let kind = match i {
                0 => 1,
                _ if i + 1 == count => 2,
                _ => 3 + dice.roll(2) as u8,
            };
            let mut link = || {
                let to = (i + dice.roll(2 * reach + 1)).saturating_sub(reach);
                to.clamp(1, count - 1) as i32 + 1
            };
            block(at, kind, [link(), if kind == 4 { link() } else { 0 }])
        };
        (0..count).map(of).collect()
    }

    #[test]
    fn links_are_those_that_afdk_found() {
        for (blocks, wires) in samples() {
            assert_eq!(links(&blocks, &wires), led(&blocks));
            // The way in which a piece was drawn says nothing.
            let turned = wires.iter().map(|w| Wire {
                at: [w.at[0] + w.by[0], w.at[1] + w.by[1]],
                by: w.by.map(|v| -v),
                ..w.clone()
            });
            assert_eq!(links(&blocks, &turned.collect::<Vec<_>>()), led(&blocks));
        }
    }

    #[test]
    fn the_blocks_of_afdk_stay_where_they_are() {
        for (before, _) in samples() {
            let (after, _) = there_and_back(before.clone());
            assert_eq!(after, before);
        }
    }

    #[test]
    fn an_end_on_the_middle_of_a_piece_is_a_joint_and_a_crossing_is_none() {
        // Two operations to one end along a single piece, whose middle it is.
        let blocks = [
            block([0, 0], 3, [3, 0]),
            block([20, 0], 3, [3, 0]),
            block([10, 8], 2, [0, 0]),
        ];
        let wires = drawn(&[[4, 5, 0, 2], [24, 5, 0, 2], [4, 7, 20, 0]]);
        assert_eq!(links(&blocks, &wires), led(&blocks));
        let blocks = [
            block([0, 0], 3, [4, 0]),
            block([20, 0], 3, [3, 0]),
            block([0, 20], 3, [0, 0]),
            block([20, 20], 3, [0, 0]),
        ];
        let wires = drawn(&[
            [4, 5, 0, 5],
            [4, 10, 20, 0],
            [24, 10, 0, 9],
            [24, 5, 0, 1],
            [24, 6, -10, 0],
            [14, 6, 0, 13],
            [14, 19, -10, 0],
        ]);
        assert_eq!(links(&blocks, &wires), led(&blocks));
    }

    #[test]
    fn a_net_leads_to_the_first_of_its_entries_and_never_into_an_exit() {
        let mut blocks = vec![block([0, 0], 3, [0, 0]), block([20, 0], 3, [0, 0])];
        let wires = drawn(&[[4, 5, 20, 0]]);
        assert_eq!(links(&blocks, &wires), [[0, 0]; 2]);
        blocks.extend([block([40, 6], 3, [0, 0]), block([60, 6], 2, [0, 0])]);
        let wires = drawn(&[[4, 5, 20, 0], [24, 5, 20, 0], [44, 5, 20, 0]]);
        assert_eq!(links(&blocks, &wires), [[3, 0], [3, 0], [0, 0], [0, 0]]);
        assert_eq!(links(&[], &wires), [[0; 2]; 0]);
    }

    #[test]
    fn loops_and_both_exits_to_one_block() {
        let begin = || block([10, 2], 1, [2, 0]);
        let graphs = [
            vec![begin(), block([10, 8], 3, [2, 0])],
            vec![begin(), block([10, 8], 4, [2, 2])],
            vec![
                begin(),
                block([10, 8], 4, [3, 3]),
                block([10, 14], 2, [1, 0]),
            ],
            vec![begin(), block([10, 8], 2, [1, 0])],
            // Up and down between two, and past them.
            vec![
                begin(),
                block([10, 8], 4, [3, 2]),
                block([10, 14], 4, [2, 4]),
                block([10, 20], 4, [2, 5]),
                block([10, 26], 2, [1, 0]),
            ],
            // The end above all others.
            vec![
                block([10, 30], 1, [2, 0]),
                block([10, 20], 3, [3, 0]),
                block([10, 10], 2, [1, 0]),
            ],
            vec![],
            vec![begin()],
        ];
        for blocks in graphs {
            in_column(&blocks);
            there_and_back(blocks);
        }
    }

    #[test]
    fn blocks_in_the_way_of_one_another_go_apart() {
        let kinds = [1, 3, 4, 4, 3, 2];
        let links = [[2, 0], [3, 0], [4, 6], [2, 5], [6, 0], [1, 0]];
        for [dx, dy] in [
            [0, 0],
            [0, 4],
            [0, 5],
            [1, 1],
            [8, 0],
            [9, 0],
            [10, 0],
            [-3, 2],
        ] {
            let of = |i: usize| block([i as i32 * dx, i as i32 * dy], kinds[i], links[i]);
            there_and_back((0..6).map(of).collect());
        }
    }

    #[test]
    fn nonsense_has_no_lines() {
        let mut blocks = vec![
            block([0, 0], 0, [2, 2]),
            block([0, 9], 3, [-1, 7]),
            block([0, 18], 4, [i32::MAX, i32::MIN]),
            block([0, 27], 200, [1, 1]),
            block([0, 36], 3, [6, 6]),
            block([0, 45], 1, [6, 1]),
        ];
        let (_, wires) = there_and_back(blocks.clone());
        assert_eq!(wires, []);
        let ends = [i32::MIN, i32::MAX, 0, -1, 100_000];
        for (i, b) in blocks.iter_mut().enumerate() {
            b.at = [ends[i % 5], ends[(i + 1) % 5]];
            b.links = [i as i32, 5];
        }
        there_and_back(blocks.clone());
        let wild = |x: usize| {
            let [a, b, c, d] = [0, 1, 2, 3].map(|k| ends[((x >> k) ^ (x * (k + 1))) % 5]);
            [a, b, c, d]
        };
        let wires = drawn(&(0..200).map(wild).collect::<Vec<_>>());
        assert_eq!(links(&blocks, &wires).len(), blocks.len());
    }

    #[test]
    fn a_long_chain_of_pieces_is_followed_at_once() {
        let count = 200_000;
        let stairs = (0..count).rev().map(|i| match i % 2 {
            0 => [4 + i / 2, 5 + i / 2, 1, 0],
            _ => [5 + i / 2, 5 + i / 2, 0, 1],
        });
        let wires = drawn(&stairs.collect::<Vec<_>>());
        let mut blocks = vec![block([0, 0], 3, [0, 0]); 500];
        blocks[499].at = [count / 2, count / 2 + 6];
        let start = Instant::now();
        assert_eq!(links(&blocks, &wires)[0], [500, 0]);
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn many_graphs_of_the_dice() {
        let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
        for round in 0..400 {
            let count = 2 + dice.roll(39);
            let size = [[20, 12], [14, 8], [10, 6], [9, 5]][round % 4];
            let reach = if round % 3 == 0 { count } else { 4 };
            let mut blocks = thrown(&mut dice, count, size, reach);
            if round % 5 == 0 {
                // Anywhere, on one another too.
                let side = 10 + 4 * count;
                for b in &mut blocks {
                    b.at = [dice.roll(side) as i32 - 40, dice.roll(side) as i32 - 40];
                }
            }
            in_column(&blocks);
            there_and_back(blocks);
        }
    }

    #[test]
    fn far_apart_is_no_harder() {
        let mut dice = Dice(77);
        for _ in 0..4 {
            let blocks = thrown(&mut dice, 12, [9_000, 7_000], 3);
            let (after, _) = there_and_back(blocks.clone());
            let apart = |b: &[Block]| b[11].at[0] - b[0].at[0];
            assert_eq!(apart(&after), apart(&blocks));
        }
    }

    #[test]
    fn large_graphs_take_no_long_time() {
        let mut dice = Dice(5);
        let mut line = thrown(&mut dice, 500, [14, 8], 2);
        for (i, b) in line.iter_mut().enumerate() {
            b.at = [0, 6 * i as i32];
        }
        let mut wild = thrown(&mut dice, 500, [14, 8], 500);
        for b in &mut wild {
            b.at = [0, 1].map(|_| dice.roll(200_000) as i32 - 100_000);
        }
        let same = vec![block([0, 0], 4, [7, 9]); 500];
        let graphs = [
            ("near", thrown(&mut dice, 500, [20, 12], 3)),
            ("close", thrown(&mut dice, 500, [10, 6], 3)),
            ("tangle", thrown(&mut dice, 500, [20, 12], 500)),
            ("line", line),
            ("wild", wild),
            ("same", same),
        ];
        for (name, blocks) in graphs {
            let mut drawn = blocks.clone();
            let start = Instant::now();
            let all = wires(&mut drawn);
            let there = start.elapsed();
            let start = Instant::now();
            links(&drawn, &all);
            let back = start.elapsed();
            println!("{name}: {} pieces, {there:?}, {back:?}", all.len());
            // Release needs a part of it. This is a guard, not a measure.
            assert!(there < Duration::from_secs(10), "{name}: {there:?}");
            assert!(back < Duration::from_secs(1), "{name}: {back:?}");
            there_and_back(blocks);
        }
    }
}
