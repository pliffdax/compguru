//! False pulses that come only from the delays, and the way to be rid of them.
use compguru_board::{
    doc::{Board, Item, Name, Press},
    library, run,
};

/// `s = (a ⊕ b) ⊕ c`, where c has a shorter way than a and b. Then s and the
/// same s after an element that does not invert go together into `last`.
fn filtered(last: &str, rest: bool) -> Board {
    let gate = |part: &str, at| Item {
        part: part.into(),
        at,
        ..Default::default()
    };
    let name = |name: &str, at| Name {
        name: name.into(),
        at,
        ..Default::default()
    };
    let press = |at: f64, signal: &str, value| Press {
        at,
        signal: signal.into(),
        value,
    };
    Board {
        elements: vec![
            gate("xor2", [0, 0]),
            gate("xor2", [20, 0]),
            gate("and2", [40, 0]),
            gate(last, [60, 0]),
        ],
        names: vec![
            name("a", [-1, 1]),
            name("b", [-1, 2]),
            name("ab", [6, 1]),
            name("ab", [19, 1]),
            name("c", [19, 2]),
            name("s", [26, 1]),
            name("s", [39, 1]),
            name("s", [39, 2]),
            name("late", [46, 1]),
            name("s", [59, 1]),
            name("late", [59, 2]),
            name("clean", [66, 1]),
        ],
        presses: vec![
            press(0.0, "a", false),
            press(0.0, "b", false),
            press(0.0, "c", rest),
            // Both at once: s should stay as it is.
            press(10.0, "b", true),
            press(10.0, "c", !rest),
            press(20.0, "c", rest),
        ],
        time: 30.0,
        ..Default::default()
    }
}

fn changes(board: &Board, name: &str) -> Vec<(f64, char)> {
    let run = run::run(board, &|| false).unwrap();
    let signal = run.signals.into_iter().find(|s| s.name == name);
    signal.unwrap().changes
}

#[test]
fn a_delay_and_an_and_take_away_a_false_one() {
    let board = filtered("and2", false);
    let s = [(0.0, '0'), (11.0, '1'), (12.0, '0'), (21.0, '1')];
    assert_eq!(changes(&board, "s"), s);
    assert_eq!(changes(&board, "clean"), [(0.0, '0'), (23.0, '1')]);
}

#[test]
fn a_delay_and_an_or_take_away_a_false_zero() {
    let board = filtered("or2", true);
    let s = [(0.0, '1'), (11.0, '0'), (12.0, '1'), (21.0, '0')];
    assert_eq!(changes(&board, "s"), s);
    assert_eq!(changes(&board, "clean"), [(0.0, '1'), (23.0, '0')]);
}

/// Without delays there is nothing that a false pulse could come from.
#[test]
fn elements_that_answer_at_once_give_no_false_pulses() {
    for (last, rest) in [("and2", false), ("or2", true)] {
        let mut board = filtered(last, rest);
        board.instant = true;
        let [low, high] = if rest { ['1', '0'] } else { ['0', '1'] };
        for name in ["s", "late", "clean"] {
            assert_eq!(changes(&board, name), [(0.0, low), (20.0, high)], "{name}");
        }
    }
}

/// One register clears, and two of its outputs fall together: one takes the
/// reset of the next register away, the other is its clock. AFDK lets the reset
/// win, whichever of the two outputs stands first.
#[test]
fn a_reset_that_leaves_with_the_clock_still_holds() {
    let kit = library::by_key("register8").unwrap();
    let shape = &kit.element.shape;
    let leg = |label: &str| shape.left.iter().position(|l| l.label == label).unwrap();
    let left = |label: &str| i32::from(shape.left[leg(label)].row);
    let right = |label: &str| {
        let leg = shape.right.iter().find(|l| l.label == label);
        i32::from(leg.unwrap().row)
    };
    let name = |name: &str, x, y| Name {
        name: name.into(),
        at: [x, y],
        ..Default::default()
    };
    let end = shape.size[0] + 1;
    for (reset, clock) in [("Q1", "Q2"), ("Q2", "Q1")] {
        let register = |x, inverted| Item {
            part: "register8".into(),
            at: [x, 0],
            inverted,
            ..Default::default()
        };
        let board = Board {
            elements: vec![
                register(0, vec![]),
                register(30, vec![leg("R") + 1, leg("W") + 1]),
            ],
            names: vec![
                name("clear", -1, left("R")),
                name("r", end, right(reset)),
                name("w", end, right(clock)),
                name("r", 29, left("R")),
                name("w", 29, left("W")),
                name("f", 30 + end, right("Q1")),
            ],
            presses: vec![Press {
                at: 10.0,
                signal: "clear".into(),
                value: false,
            }],
            time: 30.0,
            ..Default::default()
        };
        let run = run::run(&board, &|| false).unwrap();
        let value = |n: &str| run.signals.iter().find(|s| s.name == n).unwrap().value;
        assert_eq!([value("r"), value("w"), value("f")], ['0'; 3], "{reset}");
    }
}

/// Nothing has happened yet: a clock that is 1 from the start is no edge. AFDK
/// starts every register with ones.
#[test]
fn a_register_starts_with_ones() {
    let shape = &library::by_key("register8").unwrap().element.shape;
    let leg = shape.right.iter().find(|l| l.label == "Q1").unwrap();
    let board = Board {
        elements: vec![Item {
            part: "register8".into(),
            ..Default::default()
        }],
        names: vec![Name {
            name: "q".into(),
            at: [shape.size[0] + 1, i32::from(leg.row)],
            ..Default::default()
        }],
        time: 5.0,
        ..Default::default()
    };
    assert_eq!(changes(&board, "q"), [(0.0, '1')]);
}

/// A zero is at `d`, late but long before the clock comes, also when the clock comes at
/// the very start.
#[test]
fn a_press_at_the_start_finds_a_circuit_at_rest() {
    let shape = &library::by_key("register8").unwrap().element.shape;
    let leg = |label: &str| shape.left.iter().position(|l| l.label == label).unwrap();
    let left = |label: &str| i32::from(shape.left[leg(label)].row);
    let name = |name: &str, x, y| Name {
        name: name.into(),
        at: [x, y],
        ..Default::default()
    };
    let right = shape.right.iter().find(|l| l.label == "Q1").unwrap().row;
    let mut board = Board {
        elements: vec![
            Item {
                part: "register8".into(),
                at: [0, 30],
                ..Default::default()
            },
            Item {
                part: "register8".into(),
                at: [20, 0],
                inverted: vec![leg("W") + 1],
                ..Default::default()
            },
            Item {
                part: "inverter".into(),
                at: [0, 0],
                ..Default::default()
            },
        ],
        names: vec![
            name("d", 5, 1),
            name("d", 19, left("D1")),
            name("go", -1, 30 + left("R")),
            name("w", 1 + shape.size[0], 30 + i32::from(right)),
            name("w", 19, left("W")),
            name("q", 21 + shape.size[0], i32::from(right)),
        ],
        time: 30.0,
        ..Default::default()
    };
    for at in [10.0, 0.0] {
        board.presses = vec![Press {
            at,
            signal: "go".into(),
            value: false,
        }];
        assert_eq!(changes(&board, "q").last().unwrap().1, '0', "{at}");
    }
}

/// `x` falls and `¬x` rises one step later, so `x ∨ ¬x` is 0 for one step. An
/// element that needs three steps for its answer does not notice that, unless
/// short pulses pass. AFDK has the same choice.
#[test]
fn a_pulse_shorter_than_the_delay_passes_only_if_asked() {
    let gate = |part: &str, at, delays: &[f64]| Item {
        part: part.into(),
        at,
        delays: delays.into(),
        ..Default::default()
    };
    let name = |name: &str, x, y| Name {
        name: name.into(),
        at: [x, y],
        ..Default::default()
    };
    let press = |at, value| Press {
        at,
        signal: "x".into(),
        value,
    };
    let mut board = Board {
        elements: vec![
            gate("inverter", [0, 0], &[]),
            gate("or2", [20, 0], &[]),
            gate("and2", [40, 0], &[3.0, 3.0]),
        ],
        names: vec![
            name("x", -1, 1),
            name("n", 5, 1),
            name("x", 19, 1),
            name("n", 19, 2),
            name("g", 26, 1),
            name("g", 39, 1),
            name("h", 46, 1),
        ],
        presses: vec![press(0.0, true), press(20.0, false), press(40.0, true)],
        time: 60.0,
        ..Default::default()
    };
    assert_eq!(changes(&board, "g"), [(0.0, '1'), (21.0, '0'), (22.0, '1')]);
    assert_eq!(changes(&board, "h"), [(0.0, '1')]);
    board.pulses = true;
    assert_eq!(changes(&board, "h"), [(0.0, '1'), (24.0, '0'), (25.0, '1')]);
    // Without delays there is no pulse to pass.
    board.instant = true;
    assert_eq!(changes(&board, "h"), [(0.0, '1')]);
}
