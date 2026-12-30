//! Sums of products, as short as they can be.
//!
//! A function of few digits is solved to the end: all products that cannot lose
//! a digit, and the cheapest choice of them. One of many digits gets products
//! that are widened one by one, which is short but seldom proven. All of it
//! stops when its work is spent, and what is there by then is still correct.
use std::{
    cmp::{Ordering, Reverse},
    collections::{BinaryHeap, HashSet},
};

/// A product of digits: those in `mask` have the value that `value` says, and
/// the others are anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cube {
    pub mask: u128,
    pub value: u128,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sum {
    pub terms: Vec<Cube>,
    /// Whether nobody can write it shorter.
    pub exact: bool,
}

/// So many digits have a table of all their products, which are 3 to this power.
const FEW: usize = 12;
/// Steps of about a nanosecond for one function. A graph may have 80 of them.
const WORK: u64 = 10_000_000;
/// One product more is worse than any number of digits.
const TERM: u64 = 1 << 20;

/// The shortest sum of `width` digits that is 1 wherever `on` is and 0 wherever
/// `off` is. What neither of them says may be anything.
pub fn least(width: usize, on: &[Cube], off: &[Cube]) -> Sum {
    let mut work = Work(WORK);
    let all = u32::try_from(width).ok().and_then(|w| 1u128.checked_shl(w));
    let all = all.map_or(u128::MAX, |end| end - 1);
    let [on, off] = [on, off].map(|cubes| merged(cubes, all, &mut work));
    if on.is_empty() || off.is_empty() {
        let one = Cube { mask: 0, value: 0 };
        let terms = on.first().map(|_| one).into_iter().collect();
        return Sum { terms, exact: true };
    }
    // A digit that nobody mentions is in no shortest sum.
    let used = on.iter().chain(&off).fold(0, |all, c| all | c.mask);
    let digits: Vec<u128> = bits(used).collect();
    let [on, off] = [on, off].map(|cubes| packed(&cubes, &digits));
    let mut sum = if digits.len() <= FEW {
        few(digits.len(), &on, &off, &mut work)
    } else {
        many(&on, &off, &mut work)
    };
    if !sum.exact {
        thin(&mut sum.terms, &on, &mut work);
        sum.exact = proven(&sum.terms, &on, &off, &mut work);
    }
    sum.terms = sum.terms.iter().map(|c| c.unpacked(&digits)).collect();
    sum.terms.sort_by(Cube::reading);
    sum
}

/// What may still be done.
struct Work(u64);

impl Work {
    /// Whether there was enough. If not, nothing more is begun.
    fn spend(&mut self, steps: usize) -> bool {
        self.0 = self.0.saturating_sub(steps as u64);
        self.0 > 0
    }

    fn over(&self) -> bool {
        self.0 == 0
    }
}

/// The digits of a number, each as a number of its own, the lowest first.
fn bits(mut mask: u128) -> impl Iterator<Item = u128> {
    std::iter::from_fn(move || {
        let bit = mask.isolate_lowest_one();
        mask ^= bit;
        (bit != 0).then_some(bit)
    })
}

impl Cube {
    /// The digits where the two say opposite things. Without any they meet.
    fn against(self, other: Cube) -> u128 {
        self.mask & other.mask & (self.value ^ other.value)
    }

    fn holds(self, other: Cube) -> bool {
        self.mask & !other.mask == 0 && self.against(other) == 0
    }

    /// Where both are 1, if they meet.
    fn and(self, other: Cube) -> Cube {
        Cube {
            mask: self.mask | other.mask,
            value: self.value | other.value,
        }
    }

    /// The smallest product that holds both.
    fn around(self, other: Cube) -> Cube {
        self.only(self.mask & other.mask & !(self.value ^ other.value))
    }

    fn only(self, mask: u128) -> Cube {
        Cube {
            mask: self.mask & mask,
            value: self.value & mask,
        }
    }

    fn with(self, bit: u128, one: bool) -> Cube {
        Cube {
            mask: self.mask | bit,
            value: if one {
                self.value | bit
            } else {
                self.value & !bit
            },
        }
    }

    fn cost(self) -> u64 {
        TERM + u64::from(self.mask.count_ones())
    }

    fn unpacked(self, digits: &[u128]) -> Cube {
        let one = |of: u128| {
            let all = digits.iter().enumerate();
            all.fold(0, |sum, (i, d)| sum | if of >> i & 1 != 0 { *d } else { 0 })
        };
        Cube {
            mask: one(self.mask),
            value: one(self.value),
        }
    }

    /// As a person looks for a product: by the highest digit, first where it is
    /// 1, then where it is 0, then without it.
    fn reading(&self, other: &Cube) -> Ordering {
        let differ = (self.mask ^ other.mask) | (self.value ^ other.value);
        let Some(top) = differ.checked_ilog2() else {
            return Ordering::Equal;
        };
        let turn = |c: &Cube| (c.mask >> top & 1 == 0, c.value >> top & 1 == 0);
        turn(self).cmp(&turn(other))
    }
}

/// The same set with fewer products: two that differ in one digit are one
/// without it.
fn merged(cubes: &[Cube], all: u128, work: &mut Work) -> Vec<Cube> {
    let clean = cubes.iter().map(|c| Cube {
        mask: c.mask & all,
        value: c.value & c.mask & all,
    });
    let mut known: HashSet<Cube> = clean.collect();
    let mut open: Vec<Cube> = known.iter().copied().collect();
    open.sort_unstable();
    while let Some(cube) = open.pop() {
        if !work.spend(20 * cube.mask.count_ones() as usize) {
            break;
        }
        if !known.contains(&cube) {
            continue;
        }
        let twin = |bit: u128| Cube {
            value: cube.value ^ bit,
            ..cube
        };
        if let Some(bit) = bits(cube.mask).find(|bit| known.contains(&twin(*bit))) {
            known.remove(&cube);
            known.remove(&twin(bit));
            let both = cube.only(!bit);
            if known.insert(both) {
                open.push(both);
            }
        }
    }
    let mut left: Vec<Cube> = known.into_iter().collect();
    left.sort_unstable();
    left
}

/// The cubes with nothing but these digits, one after another.
fn packed(cubes: &[Cube], digits: &[u128]) -> Vec<Cube> {
    let one = |of: u128| {
        let all = digits.iter().enumerate();
        all.fold(0, |sum, (i, d)| sum | u128::from(of & d != 0) << i)
    };
    let pack = |c: &Cube| Cube {
        mask: one(c.mask),
        value: one(c.value),
    };
    cubes.iter().map(pack).collect()
}

/// The whole answer for a small number of digits.
fn few(width: usize, on: &[Cube], off: &[Cube], work: &mut Work) -> Sum {
    let mut points = vec![0u8; 1 << width];
    // Nobody is in both. If somebody is, it stays 1.
    for (cubes, kind) in [(off, OFF), (on, ON)] {
        for cube in cubes {
            each_point(*cube, width, |p| points[p] = kind);
        }
    }
    let terms = primes(width, &points, work);
    let mut place = vec![0; points.len()];
    let mut rows = 0;
    for p in (0..points.len()).filter(|p| points[*p] == ON) {
        place[p] = rows;
        rows += 1;
    }
    let mut cover = Cover::new(rows, terms.iter().map(|t| t.cost()).collect());
    for (c, term) in terms.iter().enumerate() {
        each_point(*term, width, |p| {
            if points[p] == ON {
                cover.join(place[p], c);
            }
        });
    }
    let (picked, exact) = cover.cheapest(work);
    let terms = picked.into_iter().map(|c| terms[c]).collect();
    Sum { terms, exact }
}

const ON: u8 = 1;
const OFF: u8 = 2;
const WIDER: u8 = 4;

fn each_point(cube: Cube, width: usize, mut see: impl FnMut(usize)) {
    let free = !cube.mask as usize & ((1 << width) - 1);
    let mut part = free;
    loop {
        see(cube.value as usize | part);
        if part == 0 {
            break;
        }
        part = (part - 1) & free;
    }
}

/// All products that are nowhere 0, somewhere needed, and cannot lose a digit.
fn primes(width: usize, points: &[u8], work: &mut Work) -> Vec<Cube> {
    let mut table = vec![0u8; 3usize.pow(width as u32)];
    work.spend(4 * table.len());
    fill(&mut table, points);
    mark(&mut table);
    let cube = |at: usize| {
        let empty = Cube { mask: 0, value: 0 };
        let digits = (0..width).scan(at, |left, i| {
            let digit = *left % 3;
            *left /= 3;
            Some((i, digit))
        });
        let known = digits.filter(|(_, digit)| *digit != 2);
        known.fold(empty, |c, (i, digit)| c.with(1 << i, digit == 1))
    };
    let all = table.iter().enumerate();
    all.filter(|(_, kind)| **kind == ON)
        .map(|(at, _)| cube(at))
        .collect()
}

/// A table with a place for each product: a number whose digits are 0, 1, and 2
/// for one that may be anything. Its thirds are the products with the highest
/// digit at 0, those with it at 1, and those without it, which see what both see.
fn fill(table: &mut [u8], points: &[u8]) {
    if let [one] = table {
        *one = points[0];
        return;
    }
    let (halves, whole) = table.split_at_mut(table.len() / 3 * 2);
    let (low, high) = halves.split_at_mut(whole.len());
    let (zeros, ones) = points.split_at(points.len() / 2);
    fill(low, zeros);
    fill(high, ones);
    for (whole, (low, high)) in whole.iter_mut().zip(low.iter().zip(high.iter())) {
        *whole = low | high;
    }
}

/// Marks the products that may lose a digit.
fn mark(table: &mut [u8]) {
    if table.len() < 3 {
        return;
    }
    let (halves, whole) = table.split_at_mut(table.len() / 3 * 2);
    let (low, high) = halves.split_at_mut(whole.len());
    for (whole, (low, high)) in whole.iter().zip(low.iter_mut().zip(high.iter_mut())) {
        let wider = if whole & OFF == 0 { WIDER } else { 0 };
        *low |= wider;
        *high |= wider;
    }
    [low, high, whole].into_iter().for_each(mark);
}

/// A set of small numbers.
type Set = Vec<u64>;

fn set(size: usize, full: bool) -> Set {
    let mut set = vec![if full { u64::MAX } else { 0 }; size.div_ceil(64)];
    if let Some(last) = set.last_mut()
        && full
        && !size.is_multiple_of(64)
    {
        *last = (1 << (size % 64)) - 1;
    }
    set
}

fn has(set: &Set, i: usize) -> bool {
    set[i / 64] >> (i % 64) & 1 != 0
}

fn add(set: &mut Set, i: usize) {
    set[i / 64] |= 1 << (i % 64);
}

fn cut(set: &mut Set, i: usize) {
    set[i / 64] &= !(1 << (i % 64));
}

/// The members of `a` that are in `b` too.
fn common<'a>(a: &'a Set, b: &'a Set) -> impl Iterator<Item = usize> + 'a {
    a.iter().zip(b).enumerate().flat_map(|(i, (a, b))| {
        bits(u128::from(a & b)).map(move |bit| i * 64 + bit.ilog2() as usize)
    })
}

/// All members, as they are now.
fn members(a: &Set) -> Vec<usize> {
    common(a, a).collect()
}

fn count(a: &Set, b: &Set) -> usize {
    let words = a.iter().zip(b);
    words.map(|(a, b)| (a & b).count_ones() as usize).sum()
}

/// Which of these sets has the fewest members among some.
fn rarest(
    of: impl Iterator<Item = usize>,
    sets: &[Set],
    among: &Set,
    work: &mut Work,
) -> Option<usize> {
    of.min_by_key(|i| {
        work.spend(among.len() + 2);
        count(&sets[*i], among)
    })
}

/// Whether all that `a` has of `among` is in `b`.
fn within(a: &Set, b: &Set, among: &Set) -> bool {
    let mut words = a.iter().zip(b).zip(among);
    words.all(|((a, b), among)| a & among & !b == 0)
}

/// Rows that must be covered, and columns that cover them at a price.
struct Cover {
    cost: Vec<u64>,
    /// For each row its columns, and for each column its rows.
    rows: Vec<Set>,
    cols: Vec<Set>,
}

/// What is left to cover, with what, and what is taken already.
#[derive(Clone)]
struct Node {
    rows: Set,
    cols: Set,
    picked: Vec<usize>,
    cost: u64,
}

impl Cover {
    fn new(rows: usize, cost: Vec<u64>) -> Self {
        Self {
            rows: vec![set(cost.len(), false); rows],
            cols: vec![set(rows, false); cost.len()],
            cost,
        }
    }

    fn join(&mut self, row: usize, col: usize) {
        add(&mut self.rows[row], col);
        add(&mut self.cols[col], row);
    }

    /// The columns that cover all rows for the least price, and whether that is
    /// sure.
    fn cheapest(&self, work: &mut Work) -> (Vec<usize>, bool) {
        let mut root = Node {
            rows: set(self.rows.len(), true),
            cols: set(self.cols.len(), true),
            picked: vec![],
            cost: 0,
        };
        self.reduce(&mut root, work);
        let mut best = self.quick(root.clone());
        self.search(root, &mut best, work);
        (best.picked, !work.over())
    }

    fn pick(&self, node: &mut Node, col: usize) {
        for (left, covered) in node.rows.iter_mut().zip(&self.cols[col]) {
            *left &= !covered;
        }
        cut(&mut node.cols, col);
        node.picked.push(col);
        node.cost += self.cost[col];
    }

    /// Always the column that covers most.
    fn quick(&self, mut node: Node) -> Node {
        let gain = |rows: &Set, c| {
            (
                count(&self.cols[c], rows),
                Reverse(self.cost[c]),
                Reverse(c),
            )
        };
        let all = members(&node.cols).into_iter();
        let mut heap: BinaryHeap<_> = all.map(|c| gain(&node.rows, c)).collect();
        while let Some(old) = heap.pop() {
            let col = old.2.0;
            let new = gain(&node.rows, col);
            if new.0 == 0 {
                continue;
            }
            // It covers less than when it was put here, so others may be better.
            if heap.peek().is_some_and(|next| *next > new) {
                heap.push(new);
                continue;
            }
            self.pick(&mut node, col);
        }
        node
    }

    /// Takes what must be taken and drops what is of no use. Says no if a row
    /// has no column left.
    fn reduce(&self, node: &mut Node, work: &mut Work) -> bool {
        loop {
            let mut changed = false;
            for row in members(&node.rows) {
                if !has(&node.rows, row) {
                    continue;
                }
                let only = {
                    let mut own = common(&self.rows[row], &node.cols);
                    match (own.next(), own.next()) {
                        (None, _) => return false,
                        (only, None) => only,
                        _ => None,
                    }
                };
                if let Some(col) = only {
                    self.pick(node, col);
                    changed = true;
                }
            }
            changed |= self.drop_rows(node, work);
            changed |= self.drop_cols(node, work);
            if !changed || work.over() {
                return true;
            }
        }
    }

    /// Who covers a row with few columns covers one that has them all too.
    fn drop_rows(&self, node: &mut Node, work: &mut Work) -> bool {
        let mut changed = false;
        for row in members(&node.rows) {
            if !has(&node.rows, row) {
                continue;
            }
            let own = common(&self.rows[row], &node.cols);
            let Some(rare) = rarest(own, &self.cols, &node.rows, work) else {
                continue;
            };
            let near: Vec<usize> = common(&self.cols[rare], &node.rows).collect();
            if !work.spend((near.len() + 4) * (node.cols.len() + 2)) {
                break;
            }
            for other in near {
                if other != row && within(&self.rows[row], &self.rows[other], &node.cols) {
                    cut(&mut node.rows, other);
                    changed = true;
                }
            }
        }
        changed
    }

    /// A column that covers no more than another and is no cheaper is not
    /// needed.
    fn drop_cols(&self, node: &mut Node, work: &mut Work) -> bool {
        let mut changed = false;
        for col in members(&node.cols) {
            let own = common(&self.cols[col], &node.rows);
            let rare = rarest(own, &self.rows, &node.cols, work);
            let useless = rare.is_none_or(|rare| {
                let mut near = common(&self.rows[rare], &node.cols);
                near.any(|other| {
                    work.spend(node.rows.len() + 2);
                    other != col
                        && self.cost[other] <= self.cost[col]
                        && within(&self.cols[col], &self.cols[other], &node.rows)
                })
            });
            if useless {
                cut(&mut node.cols, col);
                changed = true;
            }
            if !work.spend(4 * node.rows.len() + 8) {
                break;
            }
        }
        changed
    }

    /// The least that the rest can cost: rows without a common column need one
    /// each.
    fn bound(&self, node: &Node) -> u64 {
        let mut rows: Vec<(usize, usize)> = members(&node.rows)
            .into_iter()
            .map(|r| (count(&self.rows[r], &node.cols), r))
            .collect();
        rows.sort_unstable();
        let mut taken = set(self.cols.len(), false);
        let mut sum = 0;
        for (_, row) in rows {
            let own = &self.rows[row];
            if count(own, &taken) == 0 {
                sum += common(own, &node.cols)
                    .map(|c| self.cost[c])
                    .min()
                    .unwrap_or(0);
                for (t, (own, left)) in taken.iter_mut().zip(own.iter().zip(&node.cols)) {
                    *t |= own & left;
                }
            }
        }
        sum
    }

    fn search(&self, mut node: Node, best: &mut Node, work: &mut Work) {
        if work.over() || !self.reduce(&mut node, work) {
            return;
        }
        let left = members(&node.rows);
        work.spend(50 + 6 * left.len() * (node.cols.len() + 4));
        let Some(row) = rarest(left.into_iter(), &self.rows, &node.cols, work) else {
            if node.cost < best.cost {
                *best = node;
            }
            return;
        };
        let bound = self.bound(&node);
        let mut cols: Vec<usize> = common(&self.rows[row], &node.cols).collect();
        cols.sort_by_key(|c| (Reverse(count(&self.cols[*c], &node.rows)), self.cost[*c]));
        for col in cols {
            if node.cost + bound >= best.cost {
                return;
            }
            let mut next = node.clone();
            self.pick(&mut next, col);
            self.search(next, best, work);
            // From here on without it: all with it is seen.
            cut(&mut node.cols, col);
        }
    }
}

/// How to choose among the digits that a product may keep.
#[derive(Clone, Copy)]
enum Taste {
    /// Those that keep it from most zeros, for a short product.
    Short,
    /// Those that most of the ones agree with, for a product that serves many.
    Wide,
}

/// The products that stand in the way, and how many of the ones have each digit
/// at 0 and at 1.
struct Field<'a> {
    off: &'a [Cube],
    ones: [Vec<u32>; 2],
}

impl Field<'_> {
    /// The product with as few of its digits as the zeros allow, and whether each
    /// of them is needed however one chooses.
    fn widened(&self, cube: Cube, taste: Taste, work: &mut Work) -> (Cube, bool) {
        if !work.spend(3 * self.off.len()) {
            return (cube, false);
        }
        let all = self.off.iter().map(|o| cube.against(*o));
        let mut open: Vec<u128> = all.filter(|a| *a != 0).collect();
        let single = open.iter().filter(|a| a.is_power_of_two());
        let mut keep = single.fold(0, |all, a| all | a);
        open.retain(|a| a & keep == 0);
        if open.is_empty() {
            return (cube.only(keep), true);
        }
        let rest = open.clone();
        let mut chosen = vec![];
        while !open.is_empty() {
            let size: u32 = open.iter().map(|a| a.count_ones()).sum();
            if !work.spend(size as usize) {
                return (cube, false);
            }
            let Some(bit) = self.favourite(cube, &open, taste) else {
                break;
            };
            chosen.push(bit);
            keep |= bit;
            open.retain(|a| a & bit == 0);
        }
        // A later one may do the work of an earlier one.
        for bit in chosen {
            work.spend(rest.len());
            if rest.iter().all(|a| a & keep & !bit != 0) {
                keep &= !bit;
            }
        }
        (cube.only(keep), false)
    }

    fn favourite(&self, cube: Cube, open: &[u128], taste: Taste) -> Option<u128> {
        let mut hits = [0u32; 128];
        for bit in open.iter().flat_map(|a| bits(*a)) {
            hits[bit.ilog2() as usize] += 1;
        }
        let any = open.iter().fold(0, |all, a| all | a);
        bits(any).max_by_key(|bit| {
            let i = bit.ilog2() as usize;
            let opposite = usize::from(cube.value & bit == 0);
            let lost = self.ones[opposite].get(i).copied().unwrap_or(0);
            let (hits, few) = (hits[i], u32::MAX - lost);
            match taste {
                Taste::Short => (hits, few),
                Taste::Wide => (few, hits),
            }
        })
    }
}

/// A short sum for many digits.
fn many(on: &[Cube], off: &[Cube], work: &mut Work) -> Sum {
    let count = |value: bool| {
        let mut sums = vec![0u32; 128];
        for c in on {
            let those = if value { c.value } else { c.mask & !c.value };
            bits(those).for_each(|bit| sums[bit.ilog2() as usize] += 1);
        }
        sums
    };
    let field = Field {
        off,
        ones: [count(false), count(true)],
    };
    // One product that holds everything is the best there is, and it has all
    // digits that keep the whole from the zeros.
    let whole = on.iter().copied().reduce(Cube::around);
    if let Some(whole) = whole.filter(|w| off.iter().all(|o| w.against(*o) != 0)) {
        let (term, exact) = field.widened(whole, Taste::Short, work);
        let terms = vec![term];
        return Sum { terms, exact };
    }
    let mut order: Vec<Cube> = on.to_vec();
    order.sort_by_key(|c| (c.mask.count_ones(), *c));
    let half = work.0 / 2;
    let mut terms: Vec<Cube> = vec![];
    let mut known = HashSet::new();
    for cube in order {
        // While there is much work left all products get a chance.
        let hurry = work.0 < half;
        if hurry && work.spend(terms.len()) && terms.iter().any(|t| t.holds(cube)) {
            continue;
        }
        for taste in [Taste::Wide, Taste::Short] {
            let (term, _) = field.widened(cube, taste, work);
            if known.insert(term) {
                terms.push(term);
            }
            if hurry {
                break;
            }
        }
    }
    if work.spend(on.len() * terms.len()) {
        let mut cover = Cover::new(on.len(), terms.iter().map(|t| t.cost()).collect());
        for (c, term) in terms.iter().enumerate() {
            for (r, _) in on.iter().enumerate().filter(|(_, o)| term.holds(**o)) {
                cover.join(r, c);
            }
        }
        let (picked, _) = cover.cheapest(&mut Work(work.0 / 2));
        work.0 /= 2;
        terms = picked.into_iter().map(|c| terms[c]).collect();
    }
    Sum {
        terms,
        exact: false,
    }
}

/// Without the products whose ones the others have together.
fn thin(terms: &mut Vec<Cube>, on: &[Cube], work: &mut Work) {
    terms.sort_by(|a, b| b.cost().cmp(&a.cost()).then(a.reading(b)));
    let mut i = 0;
    while i < terms.len() {
        let term = terms.remove(i);
        let own = on.iter().filter(|c| c.against(term) == 0);
        let needless = work.spend(on.len()) && {
            let mut own = own.map(|c| c.and(term));
            own.all(|part| covered(part, terms, work))
        };
        if !needless {
            terms.insert(i, term);
            i += 1;
        }
    }
}

/// Whether these products have all of a cube. Says no if there is no work left.
fn covered(cube: Cube, terms: &[Cube], work: &mut Work) -> bool {
    if !work.spend(2 * terms.len()) {
        return false;
    }
    let near = terms.iter().copied().filter(|t| t.against(cube) == 0);
    let near: Vec<Cube> = near.collect();
    if near.iter().any(|t| t.holds(cube)) {
        return true;
    }
    let free = near.iter().fold(0, |all, t| all | t.mask) & !cube.mask;
    let often = |bit: &u128| near.iter().filter(|t| t.mask & bit != 0).count();
    work.spend(near.len() * free.count_ones() as usize);
    let split = bits(free).max_by_key(often);
    split.is_some_and(|bit| {
        [false, true]
            .map(|v| cube.with(bit, v))
            .iter()
            .all(|c| covered(*c, &near, work))
    })
}

/// Whether each product is one that nobody can do without: it has a place that
/// no other one has, and there the zeros around ask for all its digits.
fn proven(terms: &[Cube], on: &[Cube], off: &[Cube], work: &mut Work) -> bool {
    (0..terms.len()).all(|i| {
        let near = on.iter().filter(|c| c.against(terms[i]) == 0);
        near.copied().any(|c| own_place(i, terms, c, off, work))
    })
}

fn own_place(i: usize, terms: &[Cube], cube: Cube, off: &[Cube], work: &mut Work) -> bool {
    let mut at = cube.and(terms[i]);
    for bit in bits(terms[i].mask) {
        // A zero on the other side of this digit only.
        if !work.spend(off.len()) {
            return false;
        }
        let Some(zero) = off.iter().find(|o| at.against(**o) == bit) else {
            return false;
        };
        at = at.and(zero.only(!bit));
    }
    let mut others = terms.iter().enumerate().filter(|(j, _)| *j != i);
    work.spend(terms.len())
        && others.all(|(_, other)| {
            if at.against(*other) != 0 {
                return true;
            }
            let free = bits(other.mask & !at.mask).next();
            free.is_some_and(|bit| {
                at = at.with(bit, other.value & bit == 0);
                true
            })
        })
}
