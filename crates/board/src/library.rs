//! What the elements look like: those of the standard library of AFDK and
//! those of any other size.
//!
//! The definitions are ours. The delays and the order of the gates inside of
//! an element follow what AFDK 2.0 shows, so that a circuit goes through the
//! same intermediate values there and here.
use crate::model::{
    self, FULL_ADDER, GATES, and_or, buffer, circuit, flip_flop, select, understand,
};
use compguru_afdk::file::{Element, Leg, Model, Part, Shape};
use std::sync::LazyLock;

/// `StandardEng.AFL`, which comes with the program.
pub const STANDARD: i32 = 0x13e9_0dbb;
/// Elements of other sizes have no number in AFDK.
pub const OURS: i32 = 0x4347;
/// More digits than this do not fit into one word.
const WIDEST: usize = 64;

#[derive(Debug)]
pub struct Standard {
    pub key: &'static str,
    pub group: &'static str,
    pub element: Element,
}

impl Standard {
    pub fn part(&self) -> Part {
        [STANDARD, self.element.id]
    }
}

pub fn standard() -> &'static [Standard] {
    static ALL: LazyLock<Vec<Standard>> = LazyLock::new(all);
    &ALL
}

pub fn by_key(key: &str) -> Option<&'static Standard> {
    standard().iter().find(|s| s.key == key)
}

pub fn by_part(part: Part) -> Option<&'static Standard> {
    standard().iter().find(|s| s.part() == part)
}

/// In AFDK two elements are switched on by 1 although there is a circle at
/// their CS. Ours do what is drawn. This is that leg, from 1.
pub(crate) fn contrary(part: Part) -> Option<usize> {
    let standard = by_part(part).filter(|s| matches!(s.key, "buffer8" | "ram256x8"))?;
    Some(standard.element.shape.left.len())
}

/// A side of an element: `R@1o C@4o/` is a leg R in the first row with a
/// circle and a leg C in the fourth one with a circle and a slash.
fn legs(text: &str) -> Vec<Leg> {
    let leg = |t: &str| {
        let (label, rest) = t.split_once('@').expect("a row");
        let row = rest.trim_end_matches(['o', '/']);
        Leg {
            label: label.into(),
            row: row.parse().expect("a number"),
            spare: 0,
            circle: rest.contains('o').into(),
            slash: rest.contains('/').into(),
        }
    };
    text.split_whitespace().map(leg).collect()
}

/// `D8@4 D7@5 ` and so on: digits `n` to `last` from a row down.
fn bits(name: &str, n: usize, last: usize, row: usize) -> String {
    let leg = |i: usize| format!("{name}{}@{} ", n - i, row + i);
    (0..=n - last).map(leg).collect()
}

/// `1@4 2@5 ` and so on up to `n`.
fn up(name: &str, n: usize, row: usize) -> String {
    (0..n)
        .map(|i| format!("{name}{}@{} ", i + 1, row + i))
        .collect()
}

/// The size is the width, the height, the number of the fields for labels
/// and the width of one field.
fn shape(title: &str, size: [usize; 4], lines: [&[usize]; 2], left: &str, right: &str) -> Shape {
    let [left_lines, right_lines] =
        lines.map(|l| l.iter().map(|&y| (String::new(), y as u8)).collect());
    Shape {
        left_lines,
        right_lines,
        left: legs(left),
        right: legs(right),
        fields: size[2] as u8,
        column: size[3] as i32,
        size: [size[0] as i32, size[1] as i32],
        title: title.into(),
        at: [1, 1],
        ..Default::default()
    }
}

/// Room for the labels of so many digits.
fn wide(n: usize) -> (usize, usize) {
    if n < 10 { (8, 3) } else { (10, 4) }
}

fn gate(name: &str, n: usize) -> Shape {
    let title = match name {
        "and" | "nand" => "&",
        "parity" | "xor" => "=1",
        _ => "1",
    };
    let inputs: String = (1..=n).map(|i| format!("@{i} ")).collect();
    let output = if name.starts_with('n') { "@1o" } else { "@1" };
    shape(title, [5, n + 1, 0, 3], [&[], &[]], &inputs, output)
}

fn sums_of_products(width: usize, count: usize) -> Shape {
    let leg = |i: usize| {
        let label = if i.is_multiple_of(width) { "&" } else { "" };
        format!("{label}@{} ", i + i / width + 1)
    };
    let left: String = (0..count * width).map(leg).collect();
    let lines: Vec<usize> = (1..count).map(|i| i * (width + 1)).collect();
    let size = match (width, count) {
        (2, ..=4) => [4, 2],
        (2, _) => [5, 2],
        _ => [6, 3],
    };
    let size = [size[0], count * (width + 1), 1, size[1]];
    shape("1", size, [&lines, &[]], &left, "@1")
}

/// All digits are inverted together while F is 1.
fn inverters(n: usize) -> Shape {
    let right: String = (1..=n).map(|i| format!("@{i} ")).collect();
    let left = format!("{}F@{}", up("", n, 1), n + 2);
    let column = if n < 10 { 2 } else { 3 };
    let size = [3 + column, n + 3, 1, column];
    shape("=1", size, [&[n + 1], &[]], &left, &right)
}

/// One of two words.
fn choice(n: usize) -> Shape {
    let [a, b] = [up("0.", n, 1), up("1.", n, n + 2)];
    let left = format!("{a}{b}S@{} V@{}", 2 * n + 3, 2 * n + 5);
    let (width, column) = wide(n);
    let lines: [&[usize]; 2] = [&[n + 1, 2 * n + 2, 2 * n + 4], &[]];
    let size = [width, 2 * n + 6, 2, column];
    shape("MS", size, lines, &left, &up("", n, 1))
}

/// One of `2^digits` signals.
fn multiplexer(digits: usize) -> Shape {
    let n = 1 << digits;
    let data: String = (0..n).map(|i| format!("{i}@{} ", i + 1)).collect();
    let first = n + 3;
    let address: String = (0..digits)
        .map(|d| format!("{}@{} ", 1 << (digits - 1 - d), first + d))
        .collect();
    let left = format!("{data}{address}V@{}", first + digits + 1);
    let size = [5, first + digits + 2, 1, 2];
    let lines: [&[usize]; 2] = [&[n + 1, first + digits], &[]];
    let mut shape = shape("MS", size, lines, &left, "@5");
    shape.right[0].row = 5.min(n as u8 + 1);
    shape.left_lines[0].0 = "S".into();
    shape
}

fn decoder(digits: usize, circle: &str) -> Shape {
    let n = 1 << digits;
    let right: String = (0..n).map(|i| format!("{i}@{}{circle} ", i + 1)).collect();
    let height = (n + 1).max(digits + 5);
    let address: String = (0..digits)
        .map(|d| format!("{}@{} ", 1 << (digits - 1 - d), d + 3))
        .collect();
    let left = format!("{address}V@{}", height - 1);
    let lines: [&[usize]; 2] = [&[height - 2], &[]];
    shape("DC", [6, height, 2, 2], lines, &left, &right)
}

fn counter(n: usize) -> Shape {
    let d = bits("D", n, 1, 4);
    let left = format!("R@1o {d}W@{}/ +1@{}/ -1@{}/", n + 5, n + 6, n + 7);
    let right = format!("P+@1o P-@2o {}", bits("Q", n, 1, 4));
    let lines: [&[usize]; 2] = [&[3, n + 4], &[3]];
    let (width, column) = wide(n);
    shape("RG", [width, n + 8, 2, column], lines, &left, &right)
}

/// The larger ones are labelled from 1 down, and still start with the
/// highest digit.
fn register(n: usize, shifts: bool) -> Shape {
    let from = if shifts { 6 } else { 4 };
    let side = |name| match n {
        ..=4 => bits(name, n, 1, from),
        _ => up(name, n, from),
    };
    let last = n + from;
    let (width, column) = wide(n);
    let (left, line, height) = if shifts {
        let d = side("D");
        let [l, w, r, s] = [1, 3, 4, 5].map(|k| last + k);
        let left = format!("R@1o S@2o DR@4 {d}DL@{l} W@{w}/ >@{r}/ <@{s}/");
        (left, last + 2, last + 6)
    } else {
        let left = format!("R@1o S@2o {}W@{}/", side("D"), last + 1);
        (left, last, last + 3)
    };
    let lines: [&[usize]; 2] = [&[3, line], &[]];
    shape("RG", [width, height, 2, column], lines, &left, &side("Q"))
}

/// The control legs that a register may have: a shift to the left and to the
/// right, a count up and down, a reset (zeros) and a set.
const CONTROLS: &str = "lrudzs";

/// A register with any of `CONTROLS`, laid out as the usual ones are.
fn controlled(n: usize, legs: &str) -> Shape {
    let has = |c: char| legs.contains(c);
    let side = |name, from| match n {
        ..=4 => bits(name, n, 1, from),
        _ => up(name, n, from),
    };
    let row = |on: bool, text: &str, y: &mut usize| match on {
        true => {
            *y += 1;
            format!("{} ", text.replacen('#', &(*y - 1).to_string(), 1))
        }
        false => String::new(),
    };
    let mut y = 1;
    let mut left = row(has('z'), "R@#o", &mut y) + &row(has('s'), "S@#o", &mut y);
    let mut p = 1;
    let mut right = row(has('u'), "P+@#o", &mut p) + &row(has('d'), "P-@#o", &mut p);
    // A line goes under what is above the digits, on the side that has it.
    let top = y.max(p);
    let above = |on: bool| on.then_some(top);
    let (over, over_right) = (above(y > 1), above(p > 1));
    y = if top > 1 { top + 1 } else { 1 };
    if has('r') {
        left += &row(true, "DR@#", &mut y);
        y += 1;
    }
    left += &side("D", y);
    right += &side("Q", y);
    y += n;
    if has('l') {
        y += 1;
        left += &row(true, "DL@#", &mut y);
    }
    let under = y;
    y += 1;
    left += &row(true, "W@#/", &mut y);
    for (c, text) in [('u', "+1@#/"), ('d', "-1@#/"), ('r', ">@#/"), ('l', "<@#/")] {
        left += &row(has(c), text, &mut y);
    }
    let left_lines: Vec<usize> = over.into_iter().chain([under]).collect();
    let right_lines: Vec<usize> = over_right.into_iter().collect();
    let (width, column) = wide(n);
    let size = [width, y, 2, column];
    shape("RG", size, [&left_lines, &right_lines], &left, &right)
}

/// A gate whose output is off while its CS is 0.
fn switched(name: &str, n: usize) -> Shape {
    let mut shape = gate(name, n);
    shape.left.extend(legs(&format!("CS@{}", n + 2)));
    shape.size = [6, n as i32 + 3];
    shape
}

fn adder(n: usize) -> Shape {
    let [a, b] = [bits("A", n, 1, 1), bits("B", n, 1, n + 2)];
    let left = format!("{a}{b}C@{}", 2 * n + 3);
    let from = if n == 4 { 4 } else { 3 };
    let right = format!("P@1 {}", bits("S", n, 1, from));
    let (width, column) = wide(n);
    let size = [width + 1, (2 * n + 4).max(n + from), 2, column];
    shape("SM", size, [&[n + 1, 2 * n + 2], &[2]], &left, &right)
}

fn lines(n: usize) -> Shape {
    let gap = if n == 4 { 1 } else { 2 };
    let (v, side) = (n + gap + 1, up("", n, 1));
    let left = format!("{side}V@{v} CS@{}o", v + 1);
    let (width, column) = wide(n);
    let size = [width, v + 2, 2, column];
    shape("BF", size, [&[v - 1], &[]], &left, &side)
}

fn matrix(n: usize, m: usize, select: bool) -> Shape {
    let (cs, more) = match select {
        true => (format!("CS@{}", n + 2), 2),
        false => (String::new(), 0),
    };
    let left = format!("{}{cs}", bits("X", n - 1, 0, 1));
    let size = [8, (n + 1 + more).max(m + 1), 2, 3];
    shape("PLM", size, [&[], &[]], &left, &bits("Y", m - 1, 0, 1))
}

/// The smaller ones count digits from 1, the larger ones from 0.
fn rom(address: usize, width: usize) -> Shape {
    let from = usize::from(address <= 4);
    let line = (address + 1).max(width.saturating_sub(1));
    let a = bits("A", address - 1 + from, from, 1);
    let left = format!("{a}CS@{}o", line + 1);
    let (w, column) = wide(width);
    let right = bits("D", width - 1 + from, from, 1);
    shape(
        "ROM",
        [w, line + 2, 2, column],
        [&[line], &[]],
        &left,
        &right,
    )
}

fn ram(address: usize, width: usize, shared: bool) -> Shape {
    let a = bits("A", address - 1, 0, 1);
    let name = if address <= 4 { "Q" } else { "D" };
    let name = if shared { name } else { "Q" };
    let right = bits(name, width - 1, 0, 1);
    let (w, column) = wide(width);
    if shared {
        let line = (address + 1).max(width.saturating_sub(3));
        let left = format!("{a}C@{}/ RD@{} CS@{}o", line + 1, line + 2, line + 3);
        return shape(
            "RAM",
            [w, line + 4, 2, column],
            [&[line], &[]],
            &left,
            &right,
        );
    }
    let line = address + width + 2;
    let d = bits("D", width - 1, 0, address + 2);
    let left = format!("{a}{d}C@{}/ RD@{} CS@{}o", line + 1, line + 2, line + 3);
    let lines: [&[usize]; 2] = [&[address + 1, line], &[]];
    shape("RAM", [w, line + 4, 2, column], lines, &left, &right)
}

/// A name with a number behind it.
fn numbered(key: &str) -> Option<(&str, usize)> {
    let name = key.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &key[name.len()..];
    let short = (1..=5).contains(&digits.len()) && !digits.starts_with('0');
    short.then(|| Some((name, digits.parse().ok()?)))?
}

/// `16x4` as the digits of an address and of a word.
fn words(size: &str) -> Option<(usize, usize)> {
    let (words, width) = size.split_once('x')?;
    let (_, words) = numbered(words).filter(|n| n.0.is_empty())?;
    let (_, width) = numbered(width).filter(|n| n.0.is_empty())?;
    let address = words.trailing_zeros() as usize;
    let fits = words.is_power_of_two() && (1..=12).contains(&address) && width <= 32;
    fits.then_some((address, width))
}

/// An element of any size: `nor5`, `or12`, `register16`, `rom64x12` and so
/// on. The ones of the standard library are found here under their names too.
pub fn make(key: &str) -> Option<Element> {
    if let Some(s) = by_key(key) {
        return Some(s.element.clone());
    }
    let (shape, model) = sized(key)?;
    let model = model.or_else(|| understand(&shape))?;
    Some(Element {
        id: number(key),
        params: model::params(&model),
        shape,
        model,
        ..Default::default()
    })
}

pub fn part(key: &str) -> Part {
    by_key(key).map_or_else(|| [OURS, number(key)], Standard::part)
}

fn number(key: &str) -> i32 {
    let step = |h: u32, b: u8| (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    key.bytes().fold(0x811c_9dc5, step) as i32
}

/// A number that stands for a content.
pub(crate) fn digest(content: &impl serde::Serialize) -> u32 {
    number(&serde_json::to_string(content).expect("numbers, texts and lists")) as u32
}

fn sized(key: &str) -> Option<(Shape, Option<Model>)> {
    if let Some(size) = key.strip_prefix("rom") {
        let (address, width) = words(size)?;
        return Some((rom(address, width), None));
    }
    if let Some(size) = key.strip_prefix("ram") {
        let shared = size.strip_suffix("-shared");
        // The standard library calls its shared one simply `ram256x8`.
        let size = size.strip_suffix("-separate").unwrap_or(size);
        let (address, width) = words(shared.unwrap_or(size))?;
        return Some((ram(address, width, shared.is_some()), None));
    }
    let pair = |size: &str| {
        let (a, b) = size.split_once('x')?;
        let [a, b] = [a, b].map(|n| numbered(n).filter(|n| n.0.is_empty()));
        Some((a?.1, b?.1))
    };
    if let Some(size) = key.strip_prefix("pla")
        && size.contains('x')
    {
        let always = size.strip_suffix("-always");
        let (n, m) = pair(always.unwrap_or(size))?;
        return (n <= 32 && m <= 32).then(|| (matrix(n, m, always.is_none()), None));
    }
    if let Some(size) = key.strip_prefix("rg") {
        let (size, legs) = size.split_once('-').unwrap_or((size, ""));
        let (_, n) = numbered(size).filter(|n| n.0.is_empty())?;
        // Each combination has one key: the letters go in their order, and
        // the usual ones have names of their own.
        let known: String = CONTROLS.chars().filter(|&c| legs.contains(c)).collect();
        let usual = matches!(legs, "zs" | "lrzs" | "udz");
        let one = known == legs && !usual && legs.is_empty() != key.contains('-');
        return ((2..=32).contains(&n) && one).then(|| (controlled(n, legs), None));
    }
    if let Some(gate) = key.strip_suffix("-cs") {
        let (name, n) = numbered(gate)?;
        let gates = ["and", "or", "nand", "nor", "parity"];
        let fits = gates.contains(&name) && (2..=WIDEST).contains(&n);
        return fits.then(|| (switched(name, n), None));
    }
    if let Some(size) = key.strip_prefix("and-or-") {
        let (width, count) = pair(size)?;
        let fits = (2..=8).contains(&width) && (2..=16).contains(&count);
        return fits.then(|| (sums_of_products(width, count), Some(and_or(count, width))));
    }
    if let Some(size) = key.strip_prefix("mux2x") {
        let (_, n) = numbered(size).filter(|n| n.0.is_empty())?;
        return (n <= 32).then(|| (choice(n), None));
    }
    let plain = key.strip_suffix("-inv").unwrap_or(key);
    let (name, n) = numbered(plain)?;
    if plain != key && name != "decoder" {
        return None;
    }
    let (from, to) = match name {
        "and" | "or" | "nand" | "nor" | "parity" => (2, WIDEST),
        "xor" => (3, 32),
        "mux" => (2, 64),
        "decoder" => (1, 6),
        "counter" | "register" | "store" => (2, 32),
        "adder" | "buffer" => (2, 32),
        "pla" => (1, 32),
        "generator" => (1, 8),
        _ => return None,
    };
    if !(from..=to).contains(&n) {
        return None;
    }
    Some(match name {
        "xor" => (inverters(n), None),
        "mux" => {
            let digits = n.is_power_of_two().then(|| n.trailing_zeros() as usize)?;
            let model = select(digits, false, false);
            (multiplexer(digits), Some(model))
        }
        "decoder" => {
            let inverted = plain != key;
            let circle = if inverted { "o" } else { "" };
            (decoder(n, circle), Some(select(n, true, inverted)))
        }
        "counter" => (counter(n), None),
        "register" => (register(n, true), None),
        "store" => (register(n, false), None),
        "adder" => (adder(n), None),
        "buffer" => (lines(n), Some(buffer(n, "!CS"))),
        "pla" => (matrix(n, n, true), None),
        "generator" => {
            let right: String = (1..=n).map(|i| format!("@{i} ")).collect();
            let size = [4, n + 1, 0, 3];
            (shape("G", size, [&[], &[]], "", &right), None)
        }
        _ => (gate(name, n), None),
    })
}

fn all() -> Vec<Standard> {
    let mut all = vec![];
    let mut add = |group, key, id: u32, shape: Shape, model: Option<Model>| {
        let model = model.or_else(|| understand(&shape)).expect("a known shape");
        let params = model::params(&model);
        all.push(Standard {
            key,
            group,
            element: Element {
                id: id as i32,
                shape,
                model,
                params,
                ..Default::default()
            },
        });
    };
    // The keys say everything about these.
    let sized = |key| sized(key).expect("a known size");

    for (key, id, n) in GATES {
        let shape = match key {
            "inverter" => shape("1", [4, 2, 0, 3], [&[], &[]], "@1", "@1o"),
            "repeater" => shape("1", [4, 4, 0, 3], [&[], &[]], "@1 CS@3o", "@1"),
            _ => gate(key.trim_end_matches(|c: char| c.is_ascii_digit()), n),
        };
        add("gates", key, id, shape, None);
    }
    let side = shape("G", [4, 3, 0, 3], [&[], &[]], "", "@1 @2o");
    add("gates", "generator", 0xac76_93ad, side, None);
    for (group, key, id) in [
        ("gates", "and-or-2x2", 0x4fb7_342e_u32),
        ("gates", "and-or-2x4", 0x7efa_c9f4),
        ("gates", "and-or-2x8", 0x4051_1e91),
        ("gates", "and-or-4x4", 0x0ac0_a5c6),
        ("gates", "xor4", 0xb94b_9401),
        ("gates", "xor8", 0xca8e_1ea4),
        ("select", "mux2x4", 0x149f_b832),
        ("select", "mux4", 0x4e36_70b6),
        ("select", "mux8", 0x565d_940c),
        ("select", "decoder3", 0xbfeb_7ca3),
        ("select", "decoder3-inv", 0x7b8f_248a),
    ] {
        let (shape, model) = sized(key);
        add(group, key, id, shape, model);
    }

    let small = |left, right| shape("T", [6, 7, 1, 2], [&[2, 5], &[]], left, right);
    let large = |left| shape("T", [6, 8, 1, 2], [&[2, 6], &[]], left, "@1 @7o");
    let model = flip_flop("R D C S > Q N", "N D", "Q !D");
    let side = small("R@1o D@3 C@4o/ S@6o", "@1 @6o");
    add("flip-flops", "d", 0xd43f_d923, side, Some(model));
    let model = flip_flop("R T C S > Q N", "N T", "Q T");
    let side = small("R@1o T@3 C@4o/ S@6o", "@1 @6o");
    add("flip-flops", "t", 0xa934_a185, side, Some(model));
    let model = flip_flop("R r C s S > Q N", "s s", "r r");
    let side = large("R@1o R@3 C@4o/ S@5 S@7o");
    add("flip-flops", "rs", 0xb99c_d5be, side, Some(model));
    let model = flip_flop("R J C K S > Q N", "N J", "Q K");
    let side = large("R@1o J@3 C@4o/ K@5 S@7o");
    add("flip-flops", "jk", 0x0e2c_d5b4, side, Some(model));
    let inner = [
        "nand2 C D > a",
        "nand2 !D C > b",
        "nand3 S a N > Q",
        "nand3 Q b R > N",
    ];
    let model = circuit("R D C S > Q N", &inner.map(String::from));
    let side = small("R@1o D@3 C@4 S@6o", "@1 @6");
    add("flip-flops", "d-latch", 0, side, Some(model));
    let inner = ["nand2~ S N > Q", "nand2 Q R > N"];
    let model = circuit("R S > Q N", &inner.map(String::from));
    let side = shape("T", [5, 3, 1, 2], [&[], &[]], "R@1o S@2o", "@1 @2o");
    add("flip-flops", "rs-latch", 0x6cf3_f4bc, side, Some(model));

    for (key, id) in [
        ("counter4", 0x299b_eace_u32),
        ("counter8", 0xe749_0557),
        ("register4", 0x348f_b302),
        ("register8", 0x733a_34e5),
    ] {
        add("registers", key, id, sized(key).0, None);
    }

    let side = shape("SM", [6, 4, 2, 2], [&[], &[]], "X@1 Y@3", "P@1 S@3");
    let inner = ["nor2 X Y > n", "and2 X Y > P", "nor2 n P > S"];
    let model = circuit("X Y > P S", &inner.map(String::from));
    add("adders", "half-adder", 0x4e69_63b1, side, Some(model));
    let side = shape("SM", [6, 4, 2, 2], [&[], &[]], "X@1 Y@2 C@3", "P@1 S@3");
    let inner = [
        "nand3 X Y C > a",
        "nand3 X !Y !C > b",
        "nand3 !X Y !C > c",
        "nand3 !X !Y C > d",
        "nand3 !X !Y !C > e",
        "nand4 a b c d > S",
        "nand4 b c d e > P",
    ];
    let model = circuit("X Y C > !P S", &inner.map(String::from));
    add("adders", "full-adder", FULL_ADDER, side, Some(model));
    add("adders", "adder4", 0x2bdb_5e2d, adder(4), None);
    add("adders", "adder8", 0x9b13_3310, adder(8), None);

    add(
        "buses",
        "buffer4",
        0xcdfc_f414,
        lines(4),
        Some(buffer(4, "!CS")),
    );
    // The circle at CS is only drawn: AFDK switches this one on by 1.
    add(
        "buses",
        "buffer8",
        0x332c_5604,
        lines(8),
        Some(buffer(8, "!CS")),
    );

    for (key, id) in [
        ("pla4", 0x6617_6fc1_u32),
        ("pla8", 0xa225_36ca),
        ("rom16x4", 0xb698_b817),
        ("rom16x8", 0xd0a7_f878),
        ("rom256x8", 0x3b2e_3e5d),
        ("ram16x4-shared", 0x7c61_4b33),
        ("ram16x4", 0x924d_4804),
    ] {
        add("memory", key, id, sized(key).0, None);
    }
    add("memory", "ram256x8", 0x1ccc_fc19, ram(8, 8, true), None);
    all
}
