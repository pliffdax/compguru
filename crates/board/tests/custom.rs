//! Elements of any size and own ones: what they compute, and what is left of
//! them in a project of AFDK, which has only a few sizes.
use compguru_afdk::file::{Content, Element, Item as Entry, Model, Params};
use compguru_board::{
    afp,
    doc::{Board, Body, Item, Kit, Name, Own, Press, Products},
    library::{self, STANDARD},
    own, run, sheet, write,
};
use std::collections::{HashMap, HashSet};

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// An element alone, with a signal `i1`, `i2` … or `o1`, `o2` … at each leg.
fn alone(item: Item, library: Vec<Own>) -> (Board, Vec<String>, Vec<String>) {
    let mut board = Board {
        elements: vec![item],
        library,
        ..Default::default()
    };
    let kit = Kit::new(&board);
    let item = &board.elements[0];
    let shape = &kit.get(&item.part).expect("a known element").shape;
    let left = shape.left.len();
    let name = |i: usize| match i < left {
        true => format!("i{}", i + 1),
        false => format!("o{}", i - left + 1),
    };
    let all: Vec<Name> = sheet::ends(shape, item.at)
        .enumerate()
        .map(|(i, at)| Name {
            name: name(i),
            at,
            shift: [0, -1],
        })
        .collect();
    let names: Vec<String> = all.iter().map(|n| n.name.clone()).collect();
    board.names = all;
    let (inputs, outputs) = names.split_at(left);
    (board, inputs.to_vec(), outputs.to_vec())
}

fn part(key: &str) -> Item {
    Item {
        part: key.into(),
        at: [10, 10],
        ..Default::default()
    }
}

/// The values of the signals after the inputs have been like this for long.
fn values(board: &mut Board, inputs: &[String], word: &str) -> HashMap<String, char> {
    board.presses = inputs
        .iter()
        .zip(word.chars())
        .map(|(name, c)| Press {
            at: 0.0,
            signal: name.clone(),
            value: c == '1',
        })
        .collect();
    board.time = 1000.0;
    let run = run::run(board, &|| false).unwrap();
    assert!(run.quiet && run.problems.is_empty(), "{:?}", run.problems);
    run.signals.into_iter().map(|s| (s.name, s.value)).collect()
}

fn word(values: &HashMap<String, char>, names: &[String]) -> String {
    names.iter().map(|n| values[n]).collect()
}

fn digits(value: u64, width: usize) -> String {
    (0..width)
        .rev()
        .map(|i| if value >> i & 1 != 0 { '1' } else { '0' })
        .collect()
}

fn number(word: &str) -> u64 {
    word.chars().fold(0, |n, c| n << 1 | u64::from(c == '1'))
}

/// The outputs for a word at the inputs, both digits of the highest first.
fn answer(key: &str, n: usize, input: &str) -> Option<String> {
    let bit = |b: bool| Some(if b { "1" } else { "0" }.to_string());
    let ones = input.matches('1').count();
    let name = key.trim_end_matches(|c: char| c.is_ascii_digit());
    match name {
        "and" => bit(ones == n),
        "nand" => bit(ones != n),
        "or" => bit(ones > 0),
        "nor" => bit(ones == 0),
        "parity" => bit(ones % 2 == 1),
        "xor" => {
            let (data, f) = input.split_at(n);
            let flip = |c| if (c == '1') ^ (f == "1") { '1' } else { '0' };
            Some(data.chars().map(flip).collect())
        }
        "adder" => {
            let [a, b, c] = [&input[..n], &input[n..2 * n], &input[2 * n..]].map(number);
            Some(digits(a + b + c, n + 1))
        }
        "mux" => {
            let d = n.trailing_zeros() as usize;
            let chosen = number(&input[n..n + d]) as usize;
            bit(input.ends_with('1') && input.as_bytes()[chosen] == b'1')
        }
        "decoder" => {
            let chosen = number(&input[..n]) as usize;
            let on = input.ends_with('1');
            let out = |i| if on && i == chosen { '1' } else { '0' };
            Some((0..1 << n).map(out).collect())
        }
        _ => None,
    }
}

fn check(key: &str, n: usize, random: &mut Random, split: bool) {
    let (mut board, inputs, outputs) = alone(part(key), vec![]);
    let mut exported = None;
    if split {
        let e = write(&board, 46000.0, false).unwrap();
        assert!(e.library.is_none() && e.kept.is_empty(), "{key}");
        let read = compguru_afdk::File::read(&e.file.write().unwrap()).unwrap();
        let back = afp::read(&read).unwrap();
        assert!(
            back.library.is_empty(),
            "{key} is made of standard elements"
        );
        assert_eq!(e.split.is_empty(), library::by_key(key).is_some(), "{key}");
        exported = Some(back);
    }
    for k in 0..12 {
        let rare = random.next() & random.next() & random.next();
        let input = match k {
            0 => 0,
            1 => u64::MAX,
            2..=5 => rare,
            6..=8 => !rare,
            _ => random.next(),
        };
        let long = digits(input, 64) + &digits(random.next(), 64);
        let input = &long[128 - inputs.len()..];
        let want = answer(key, n, input).unwrap();
        let got = word(&values(&mut board, &inputs, input), &outputs);
        assert_eq!(got, want, "{key} for {input}");
        if let Some(b) = &mut exported {
            let got = word(&values(b, &inputs, input), &outputs);
            assert_eq!(got, want, "{key} of gates for {input}");
        }
    }
}

#[test]
fn elements_of_any_size_compute_what_they_say() {
    let mut random = Random(88172645463325252);
    for name in ["and", "or", "nand", "nor", "parity"] {
        for n in (2..=13).chain([16, 17, 31, 64]) {
            check(&format!("{name}{n}"), n, &mut random, true);
        }
    }
    for n in [3, 5, 12, 32] {
        check(&format!("xor{n}"), n, &mut random, true);
    }
    for n in [2, 3, 4, 5, 6, 8, 12, 16] {
        check(&format!("adder{n}"), n, &mut random, true);
    }
    check("adder32", 32, &mut random, false);
    for d in 1..=5 {
        check(&format!("mux{}", 1 << d), 1 << d, &mut random, true);
        check(&format!("decoder{d}"), d, &mut random, true);
    }
}

/// Presses one after another, and the outputs after each of them.
fn play(board: &mut Board, steps: &[&[(&str, char)]], outputs: &[String]) -> Vec<String> {
    board.presses.clear();
    let mut all = vec![];
    for (i, step) in steps.iter().enumerate() {
        let at = i as f64 * 100.0;
        board.presses.extend(step.iter().map(|(name, c)| Press {
            at,
            signal: (*name).into(),
            value: *c == '1',
        }));
        board.time = at + 99.0;
        let run = run::run(board, &|| false).unwrap();
        let values = run.signals.into_iter().map(|s| (s.name, s.value)).collect();
        all.push(word(&values, outputs));
    }
    all
}

#[test]
fn registers_and_counters_have_any_width() {
    for n in [2, 3, 5, 12, 16, 32] {
        let key = format!("store{n}");
        let (mut board, inputs, outputs) = alone(part(&key), vec![]);
        // R, S, the digits and W.
        let w = inputs.last().unwrap().as_str();
        let first = inputs[2].as_str();
        let got = play(
            &mut board,
            &[
                &[("i1", '0')],
                &[("i1", '1')],
                &[(w, '0')],
                &[(w, '1')],
                &[(w, '0'), (first, '0')],
                &[(w, '1')],
                &[("i2", '0')],
            ],
            &outputs,
        );
        let all = "1".repeat(n);
        let but = format!("0{}", &all[1..]);
        let none = "0".repeat(n);
        let want = [&none, &none, &none, &all, &all, &but, &all];
        assert_eq!(got.iter().collect::<Vec<_>>(), want, "{key}");

        let key = format!("counter{n}");
        let (mut board, inputs, outputs) = alone(part(&key), vec![]);
        let plus = inputs[n + 2].as_str();
        let minus = inputs[n + 3].as_str();
        let got = play(
            &mut board,
            &[
                &[("i1", '0')],
                &[("i1", '1'), (plus, '0')],
                &[(plus, '1')],
                &[(plus, '0')],
                &[(plus, '1')],
                &[(minus, '0')],
                &[(minus, '1')],
            ],
            &outputs[2..],
        );
        let want = [0, 0, 1, 1, 2, 2, 1].map(|v| digits(v, n));
        assert_eq!(got, want, "{key}");
    }
}

#[test]
fn memories_and_arrays_have_any_size() {
    let mut rom = part("rom64x12");
    rom.words = (0..64).map(|i| i * 61 % 4096).collect();
    let (mut board, inputs, outputs) = alone(rom, vec![]);
    for a in [0u64, 1, 37, 63] {
        let word_at = digits(a, 6) + "0";
        let got = word(&values(&mut board, &inputs, &word_at), &outputs);
        assert_eq!(number(&got), a * 61 % 4096);
        // It says which word it gives, and to whom.
        let memory = &run::run(&board, &|| false).unwrap().memories[0];
        assert_eq!(memory.reads, Some(a as usize));
        assert_eq!(memory.names, outputs);
    }
    let _ = values(&mut board, &inputs, &(digits(5, 6) + "1"));
    let off = &run::run(&board, &|| false).unwrap().memories[0];
    assert_eq!(off.reads, None);

    let mut pla = part("pla3x2");
    pla.products = Some(Products {
        rows: vec!["1-0 01".into(), "011 11".into()],
        inverted: "10".into(),
    });
    let (mut board, inputs, outputs) = alone(pla, vec![]);
    for x in 0..8u64 {
        let got = word(
            &values(&mut board, &inputs, &(digits(x, 3) + "1")),
            &outputs,
        );
        let [a, b] = [x & 5 == 4, x == 3];
        assert_eq!(number(&got), u64::from(!b) << 1 | u64::from(a || b), "{x}");
    }
}

#[test]
fn a_gate_with_cs_is_off_without_it() {
    for (key, all, some) in [
        ("and3-cs", '1', '0'),
        ("nor2-cs", '0', '0'),
        ("nand2-cs", '0', '1'),
        ("or5-cs", '1', '1'),
        ("parity2-cs", '0', '1'),
    ] {
        let (mut board, inputs, outputs) = alone(part(key), vec![]);
        let n = inputs.len() - 1;
        let ones = "1".repeat(n);
        let mut get = |word: &str| values(&mut board, &inputs, word)[&outputs[0]];
        assert_eq!(get(&format!("{ones}1")), all, "{key}");
        assert_eq!(get(&format!("0{}1", &ones[1..])), some, "{key}");
        assert_eq!(get(&format!("{ones}0")), 'z', "{key}");
    }
    let (mut board, inputs, outputs) = alone(part("pla2x1-always"), vec![]);
    assert_eq!(inputs.len(), 2);
    board.elements[0].products = Some(Products {
        rows: vec!["10 1".into()],
        inverted: "0".into(),
    });
    for (x, want) in [("10", "1"), ("11", "0")] {
        assert_eq!(word(&values(&mut board, &inputs, x), &outputs), want);
    }
}

#[test]
fn a_register_has_the_control_legs_that_were_chosen() {
    // The legs from the top: reset, set, DR, the digits, DL, W, +1, -1, > and <.
    let (mut board, inputs, outputs) = alone(part("rg4-lrudzs"), vec![]);
    assert_eq!(inputs.len(), 13);
    let [reset, dr, dl, w, up, down, right, left] =
        [0, 2, 7, 8, 9, 10, 11, 12].map(|i| &*inputs[i]);
    let got = play(
        &mut board,
        &[
            &[(reset, '0')],
            &[(reset, '1'), (up, '0')],
            &[(up, '1')],
            &[(right, '0')],
            &[(right, '1')],
            &[(left, '0'), (dl, '0'), (dr, '0')],
            &[(left, '1')],
            &[(down, '0')],
            &[(down, '1')],
            &[(w, '0')],
            &[(w, '1')],
        ],
        &outputs[2..],
    );
    let want = [0, 0, 1, 1, 8, 8, 0, 0, 15, 15, 15].map(|v| digits(v, 4));
    assert_eq!(got, want);

    // Only what was asked for is there, and each set of legs has one name.
    let legs = |key: &str| {
        let shape = library::make(key).unwrap().shape;
        let left: Vec<String> = shape.left.into_iter().map(|l| l.label).collect();
        (left.join(" "), shape.right.len())
    };
    assert_eq!(legs("rg2"), ("D2 D1 W".into(), 2));
    assert_eq!(legs("rg2-u"), ("D2 D1 W +1".into(), 3));
    assert_eq!(legs("rg3-lz"), ("R D3 D2 D1 DL W <".into(), 3));
    for key in [
        "rg4-zs", "rg4-lrzs", "rg4-udz", "rg4-zl", "rg4-", "rg4-x", "rg1", "rg33-l",
    ] {
        assert!(library::make(key).is_none(), "{key}");
    }
}

/// AFDK has these elements as well, but not in its library.
#[test]
fn afdk_gets_them_with_a_library() {
    for key in ["and3-cs", "rg8-u", "rg4-lrudzs", "pla4x4-always"] {
        let (board, ..) = alone(part(key), vec![]);
        for whole in [false, true] {
            let export = write(&board, 46000.0, whole).unwrap();
            assert_eq!(export.kept, [0], "{key}");
            let bytes = export.library.unwrap().write().unwrap();
            let own = afp::library(&compguru_afdk::File::read(&bytes).unwrap()).unwrap();
            assert_eq!(own.len(), 1, "{key}");
            assert_eq!(own[0].shape, library::make(key).unwrap().shape, "{key}");
        }
    }
}

/// AFDK fills a RAM that nobody has written with ones, and so do we. Zeros
/// that a person has written are something else.
#[test]
fn an_unwritten_memory_is_told_from_one_with_zeros() {
    let held = |board: &Board| {
        run::run(board, &|| false).unwrap().memories[0]
            .words
            .clone()
    };
    let (mut new, ..) = alone(part("ram16x4"), vec![]);
    assert_eq!(held(&new), vec![15; 16]);
    let (rom, ..) = alone(part("rom16x4"), vec![]);
    assert_eq!(held(&rom), vec![0; 16]);

    new.elements[0].words = vec![0];
    assert_eq!(held(&new), vec![0; 16]);
    let mut file = write(&new, 46000.0, false).unwrap().file;
    assert_eq!(held(&afp::read(&file).unwrap()), vec![0; 16]);
    let Content::Element(sheet) = &mut file.item.content else {
        unreachable!()
    };
    let Model::Net { elements, .. } = &mut sheet.model else {
        unreachable!()
    };
    let Params::Memory(contents, _) = &mut elements[0].params else {
        unreachable!()
    };
    assert!(contents.take().is_some());
    let old = afp::read(&file).unwrap();
    assert_eq!(held(&old), vec![15; 16]);
    let again = write(&old, 46000.0, false).unwrap().file;
    assert_eq!(held(&afp::read(&again).unwrap()), vec![15; 16]);
}

/// `1` is a half adder and a full adder is made of two of them.
fn own_adder() -> Vec<Own> {
    let shape = |left: usize| {
        let key = if left == 2 {
            "half-adder"
        } else {
            "full-adder"
        };
        library::by_key(key).unwrap().element.shape.clone()
    };
    let name = |name: &str, x: i32, y: i32| Name {
        name: name.into(),
        at: [x, y],
        shift: [0, -1],
    };
    let item = |part: &str, x: i32, y: i32| Item {
        part: part.into(),
        at: [x, y],
        ..Default::default()
    };
    let half = Board {
        elements: vec![item("parity2", 10, 10), item("and2", 10, 20)],
        names: vec![
            name("X", 9, 11),
            name("Y", 9, 12),
            name("S", 16, 11),
            name("X", 9, 21),
            name("Y", 9, 22),
            name("P", 16, 21),
        ],
        ..Default::default()
    };
    let half = Own {
        key: "half".into(),
        name: "HA".into(),
        shape: shape(2),
        body: Body::Board(Box::new(half)),
        ..Default::default()
    };
    let full = Board {
        elements: vec![
            item("half", 10, 10),
            item("half", 30, 10),
            item("or2", 50, 10),
        ],
        names: vec![
            name("X", 9, 11),
            name("Y", 9, 13),
            name("p", 17, 11),
            name("s", 17, 13),
            name("s", 29, 11),
            name("C", 29, 13),
            name("q", 37, 11),
            name("S", 37, 13),
            name("p", 49, 11),
            name("q", 49, 12),
            name("P", 56, 11),
        ],
        library: vec![half],
        ..Default::default()
    };
    vec![Own {
        key: "full".into(),
        name: "FA".into(),
        shape: shape(3),
        body: Body::Board(Box::new(full)),
        ..Default::default()
    }]
}

/// An output on the left and an input on the right are still what they are, in
/// our program and in the files for AFDK.
#[test]
fn a_leg_does_the_same_on_the_other_side() {
    let full = own_adder().remove(0);
    let Body::Board(inner) = &full.body else {
        panic!("a drawn one")
    };
    let to = |side| own::Look {
        side: Some(side),
        circle: true,
        ..Default::default()
    };
    let legs = [
        ("P", to(own::Side::Left)),
        ("X", own::Look::default()),
        ("Y", own::Look::default()),
        ("S", own::Look::default()),
        ("C", to(own::Side::Right)),
    ];
    let legs = legs.map(|(name, look)| (name.to_owned(), look));
    let own = own::drawn(inner, "full", "FA", "SM", &legs);
    assert_eq!(own.shape.left.len(), 3);
    let at = [10, 10];
    let ends: Vec<_> = sheet::ends(&own.shape, at).collect();
    let names = ["p", "x", "y", "s", "c"].into_iter().zip(ends);
    let board = Board {
        elements: vec![part("full")],
        names: names
            .map(|(name, at)| Name {
                name: name.into(),
                at,
                shift: [0, -1],
            })
            .collect(),
        library: vec![own],
        table: ["x", "y", "c", "p", "s"].map(String::from).into(),
        ..Default::default()
    };
    let rows = |board: &Board| {
        let table = run::table(board, &|| false).unwrap();
        assert_eq!(table.inputs, ["x", "y", "c"]);
        table.rows
    };
    assert_eq!(rows(&board), SUM);
    for whole in [false, true] {
        let files = write(&board, 46000.0, whole).unwrap();
        let mut back = afp::read(&files.file).unwrap();
        if let Some(library) = &files.library {
            back.library.extend(afp::library(library).unwrap());
        }
        back.table.clone_from(&board.table);
        assert_eq!(rows(&back), SUM, "whole: {whole}");
    }
}

fn elements<'a>(item: &'a Entry, to: &mut Vec<(&'a str, &'a Element)>) {
    if let Content::Element(e) = &item.content {
        to.push((&item.name, e));
    }
    item.items.iter().for_each(|i| elements(i, to));
}

#[test]
fn a_drawn_circuit_is_an_element() {
    let (board, inputs, outputs) = alone(part("full"), own_adder());
    let table = run::table(&board, &|| false).unwrap();
    assert_eq!([&table.inputs, &table.outputs], [&inputs, &outputs]);
    let want = [
        "00000", "00101", "01001", "01110", "10001", "10110", "11010", "11111",
    ];
    assert_eq!(table.rows, want);

    // In a project it is the gates that it is made of.
    let split = write(&board, 46000.0, false).unwrap();
    assert!(split.library.is_none());
    let back = afp::read(&split.file).unwrap();
    assert!(back.library.is_empty());
    assert_eq!(run::table(&back, &|| false).unwrap().rows, want);

    // Or it stays whole, and a library brings everything it needs.
    let whole = write(&board, 46000.0, true).unwrap();
    let library = whole.library.unwrap();
    let mut all = vec![];
    elements(&library.item, &mut all);
    let names: Vec<_> = all.iter().map(|e| e.0).collect();
    assert_eq!(names, ["FA", "HA", "parity2"]);
    let Content::Library { id, .. } = library.item.content else {
        panic!("a library")
    };
    let ids: Vec<i32> = all.iter().map(|e| e.1.id).collect();
    for (name, e) in &all {
        if let Model::Net { elements, .. } = &e.model {
            assert!(!elements.is_empty() && !e.symbols.is_empty(), "{name}");
            for p in elements {
                assert!(p.part[0] == STANDARD || (p.part[0] == id && ids.contains(&p.part[1])));
            }
        }
    }
}

#[test]
fn a_circuit_begins_at_rest() {
    // The output of a gate is right from the very start.
    let (mut board, ..) = alone(part("nor2"), vec![]);
    let run = run::run(&board, &|| false).unwrap();
    let output = run.signals.iter().find(|s| s.name == "o1").unwrap();
    assert_eq!(output.changes, [(0.0, '0')]);

    // A ring has no rest, so it swings from the start.
    board.elements[0].inverted.clear();
    board.names[1].name = "o1".into();
    board.presses = vec![Press {
        at: 0.0,
        signal: "i1".into(),
        value: false,
    }];
    board.time = 10.0;
    let run = run::run(&board, &|| false).unwrap();
    let output = run.signals.iter().find(|s| s.name == "o1").unwrap();
    assert!(output.changes.len() > 8, "{:?}", output.changes);
    assert_eq!(run::table(&board, &|| false).unwrap().rows, ["0?", "10"]);
}

/// An inverter behind a gate, so that a falling input gives a short pulse.
fn race() -> Board {
    let named = |name: &str, at| Name {
        name: name.into(),
        at,
        ..Default::default()
    };
    let at = |key: &str, at| Item { at, ..part(key) };
    Board {
        elements: vec![at("inverter", [6, 3]), at("or2", [16, 3])],
        wires: vec![[11, 4, 15, 4]],
        names: vec![named("a", [5, 4]), named("a", [15, 5]), named("y", [22, 4])],
        presses: vec![Press {
            at: 10.0,
            signal: "a".into(),
            value: false,
        }],
        time: 30.0,
        ..Default::default()
    }
}

fn changes(board: &Board, name: &str) -> Vec<(f64, char)> {
    let mut run = run::run(board, &|| false).unwrap();
    assert_eq!(run.problems, []);
    let at = run.signals.iter().position(|s| s.name == name).unwrap();
    run.signals.swap_remove(at).changes
}

#[test]
fn delays_differ_by_no_more_than_the_spread() {
    let mut board = race();
    let exact = changes(&board, "y");
    assert_eq!(exact, [(0.0, '1'), (11.0, '0'), (12.0, '1')]);
    board.spread = 20.0;
    let mut seen = vec![];
    let mut lost = 0;
    for chance in 0..60 {
        board.chance = chance;
        let now = changes(&board, "y");
        assert_eq!(now, changes(&board, "y"));
        // An inverter faster than the gate leaves no pulse at all.
        match now[..] {
            [(0.0, '1')] => lost += 1,
            [_, (fall, '0'), (rise, '1')] => {
                assert!((10.8..=11.2).contains(&fall) && (11.6..=12.4).contains(&rise));
                if !seen.contains(&fall) {
                    seen.push(fall);
                }
            }
            _ => panic!("{now:?}"),
        }
    }
    assert!(seen.len() > 10 && lost > 10, "{} {lost}", seen.len());
    board.spread = 91.0;
    assert_eq!(board.validate().unwrap_err().code, "board_time");
}

#[test]
fn an_output_feeds_only_so_many_inputs() {
    let mut board = race();
    board.elements.push(Item {
        at: [16, 8],
        ..part("nand3")
    });
    // The output of the inverter goes to one leg of the gate and three more.
    let names = [[13, 4], [15, 9], [15, 10], [15, 11]];
    board.wires = vec![[11, 4, 13, 4], [13, 4, 15, 4]];
    board.names.extend(names.map(|at| Name {
        name: "n".into(),
        at,
        ..Default::default()
    }));
    let found = |board: &Board| -> Vec<_> {
        let all = run::run(board, &|| false).unwrap().problems.into_iter();
        all.map(|p| (p.code, p.element, p.name)).collect()
    };
    assert_eq!(found(&board), []);
    board.load = 4;
    assert_eq!(found(&board), []);
    board.load = 3;
    assert_eq!(found(&board), [("overload", Some(0), "n".to_string())]);
}

/// Both elements are called `own-1`, as the page calls the first one of each
/// drawing.
fn same_keys() -> Own {
    let mut adder = own_adder().remove(0);
    adder.key = "own-1".into();
    let full = drawn(&mut adder);
    full.library[0].key = "own-1".into();
    for item in &mut full.elements {
        if item.part == "half" {
            item.part = "own-1".into();
        }
    }
    adder
}

fn drawn(own: &mut Own) -> &mut Board {
    let Body::Board(board) = &mut own.body else {
        panic!("{} is not drawn", own.key)
    };
    board
}

/// The same adder with OR in its half adders where the first one has AND.
fn other_inside() -> Own {
    let mut adder = same_keys();
    let half = drawn(&mut drawn(&mut adder).library[0]);
    half.elements[1].part = "or2".into();
    adder
}

fn keyed(own: Own, key: &str) -> Own {
    Own {
        key: key.into(),
        ..own
    }
}

const SUM: [&str; 8] = [
    "00000", "00101", "01001", "01110", "10001", "10110", "11010", "11111",
];
const WITH_OR: [&str; 8] = [
    "00000", "00111", "01011", "01110", "10011", "10110", "11010", "11111",
];

#[test]
fn an_element_holds_another_of_its_own_key() {
    let (board, ..) = alone(part("own-1"), vec![same_keys()]);
    let table = run::table(&board, &|| false).unwrap();
    assert_eq!(table.problems, []);
    assert_eq!(table.rows, SUM);
}

#[test]
fn two_elements_hold_different_ones_of_one_key() {
    let library = vec![keyed(same_keys(), "own-3"), keyed(other_inside(), "own-2")];
    for library in [library.clone(), library.into_iter().rev().collect()] {
        for (key, want) in [("own-3", SUM), ("own-2", WITH_OR)] {
            let (board, ..) = alone(part(key), library.clone());
            let table = run::table(&board, &|| false).unwrap();
            assert_eq!(table.problems, []);
            assert_eq!(table.rows, want, "{key}");
        }
    }
}

#[test]
fn equal_elements_are_one_part_and_different_ones_never() {
    let library = vec![
        keyed(same_keys(), "a"),
        keyed(same_keys(), "b"),
        keyed(other_inside(), "c"),
    ];
    let board = Board {
        library,
        ..Default::default()
    };
    let kit = Kit::new(&board);
    assert_eq!(kit.part("a"), kit.part("b"));
    assert_ne!(kit.part("a"), kit.part("c"));

    // The numbers have 32 bits, and among so many elements some fall on one.
    let mut random = Random(88172645463325252);
    let mut board = Board::default();
    for i in 0..200_000 {
        board.library.push(Own {
            key: format!("own-{i}"),
            name: random.next().to_string(),
            ..Default::default()
        });
    }
    let kit = Kit::new(&board);
    let parts = board.library.iter().map(|o| kit.part(&o.key).unwrap());
    let parts: HashSet<_> = parts.collect();
    assert_eq!(parts.len(), board.library.len());
}

/// What a person sees of the elements that are not there.
fn missing(board: &Board) -> Vec<(&'static str, Option<usize>, String)> {
    let all = run::run(board, &|| false).unwrap().problems;
    assert_eq!(run::table(board, &|| false).unwrap().problems, all);
    all.into_iter()
        .map(|p| (p.code, p.element, p.name))
        .collect()
}

/// It is not itself that is inside: nobody has brought that one.
#[test]
fn an_element_that_names_itself_misses_a_part() {
    let mut adder = same_keys();
    drawn(&mut adder).library.clear();
    let (board, ..) = alone(part("own-1"), vec![adder]);
    assert_eq!(
        missing(&board),
        [("unknown_inside", Some(0), "own-1".to_string())]
    );
}

#[test]
fn a_missing_element_is_reported_at_any_depth() {
    // On the sheet itself.
    let (mut board, ..) = alone(part("own-1"), vec![same_keys()]);
    board.elements.push(part("gone"));
    let on_sheet = ("unknown_element", Some(1), "gone".to_string());
    assert_eq!(missing(&board), [on_sheet]);

    // Inside of an element, and inside of one that is inside of it.
    let mut one = same_keys();
    drawn(&mut one).elements[2].part = "gone".into();
    let mut two = same_keys();
    drawn(&mut drawn(&mut two).library[0]).elements[1].part = "gone".into();
    for adder in [one, two] {
        let mut board = alone(part("own-1"), vec![adder]).0;
        board.elements.insert(0, part("and2"));
        let inside = ("unknown_inside", Some(1), "gone".to_string());
        assert_eq!(missing(&board), [inside]);
        for whole in [false, true] {
            let e = write(&board, 46000.0, whole).unwrap_err();
            assert_eq!((e.code, &*e.field), ("board_unknown_element", "gone"));
        }
    }
}

/// A project of AFDK with one element that its library does not have.
fn foreign(key: &str) -> Board {
    let (board, ..) = alone(part(key), vec![]);
    let project = write(&board, 46000.0, true).unwrap().file;
    let board = afp::read(&project).unwrap();
    assert_eq!(board.library[0].key, "own1");
    assert!(board.library[0].part.is_some());
    board
}

#[test]
fn two_projects_of_afdk_call_their_elements_alike() {
    let legs = ["i1", "i2", "i3", "i4", "i5", "o1"].map(String::from);
    let inner = own::element(&foreign("or5"), "own-1", "F", &legs);
    let mut board = foreign("and5");
    board.library.push(inner);
    let row = |key: &str, input: &str| {
        let (mut board, inputs, outputs) = alone(part(key), board.library.clone());
        word(&values(&mut board, &inputs, input), &outputs)
    };
    assert_eq!(row("own1", "01111"), "0");
    assert_eq!(row("own-1", "01111"), "1");
    assert_eq!(row("own-1", "00000"), "0");
}

/// The adder comes back from AFDK, where nobody knows what it does without
/// its library.
#[test]
fn a_library_opened_later_reaches_the_inside_of_an_element() {
    let mut adder = same_keys();
    adder.shape.title = "F".into();
    drawn(&mut adder).library[0].shape.title = "H".into();
    let (board, ..) = alone(part("own-1"), vec![adder]);
    let files = write(&board, 46000.0, true).unwrap();
    let project = afp::read(&files.file).unwrap();
    let legs = ["i1", "i2", "i3", "o1", "o2"].map(String::from);
    let mut outer = own::element(&project, "own-1", "E", &legs);
    let title = "F".to_string();
    // The signals of a project whose element is unknown have no direction.
    outer.shape = board.library[0].shape.clone();
    for (leg, name) in outer.shape.left.iter_mut().zip(&legs) {
        leg.label.clone_from(name);
    }
    for (leg, name) in outer.shape.right.iter_mut().zip(&legs[3..]) {
        leg.label.clone_from(name);
    }
    let (mut board, ..) = alone(part("own-1"), vec![outer]);
    assert_eq!(missing(&board), [("unknown_inside", Some(0), title)]);
    let library = afp::library(&files.library.unwrap()).unwrap();
    board.library.extend(library);
    assert_eq!(missing(&board), []);
    assert_eq!(run::table(&board, &|| false).unwrap().rows, SUM);
}

/// Every part that the project or the library names is in the library, once.
#[test]
fn a_library_for_afdk_has_each_element_once() {
    let mut adders = [same_keys(), other_inside()];
    for adder in &mut adders {
        adder.shape.title = "F".into();
        drawn(adder).library[0].shape.title = "H".into();
    }
    let [first, second] = adders;
    let library = vec![keyed(first, "own-3"), keyed(second, "own-2")];
    let (mut board, ..) = alone(part("own-3"), library);
    let low = Item {
        at: [10, 30],
        ..part("own-2")
    };
    let (other, ..) = alone(low.clone(), board.library.clone());
    board.elements.push(low);
    board.names.extend(other.names.into_iter().map(|n| Name {
        name: n.name.replace('i', "j").replace('o', "p"),
        ..n
    }));
    let files = write(&board, 46000.0, true).unwrap();
    let file = files.library.unwrap();
    let mut all = vec![];
    elements(&file.item, &mut all);
    let names: HashSet<_> = all.iter().map(|e| e.0).collect();
    let ids: HashSet<_> = all.iter().map(|e| e.1.id).collect();
    // Two full adders, two half adders and the parity gate of both.
    assert_eq!([all.len(), names.len(), ids.len()], [5; 3]);
    elements(&files.file.item, &mut all);
    for (name, e) in &all {
        let Model::Net { elements, .. } = &e.model else {
            continue;
        };
        let placed: Vec<_> = elements.iter().map(|p| p.part).collect();
        let drawn: Vec<_> = e.symbols.iter().map(|s| s.part).collect();
        assert_eq!(placed, drawn, "{name}");
        let known = |p: &[i32; 2]| p[0] == STANDARD || ids.contains(&p[1]);
        assert!(placed.iter().all(known), "{name}");
    }

    // Both files opened again are the same circuit.
    let mut back = afp::read(&files.file).unwrap();
    back.library.extend(afp::library(&file).unwrap());
    for (table, want) in [
        (["i1", "i2", "i3", "o1", "o2"], SUM),
        (["j1", "j2", "j3", "p1", "p2"], WITH_OR),
    ] {
        for board in [&mut board, &mut back] {
            let mut one = board.clone();
            one.names.retain(|n| table.contains(&n.name.as_str()));
            one.table = table.map(String::from).into();
            assert_eq!(run::table(&one, &|| false).unwrap().rows, want);
        }
    }
}
