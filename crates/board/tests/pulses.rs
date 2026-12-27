//! False pulses that come only from the delays, and the way to be rid of them.
use compguru_board::{
    doc::{Board, Item, Name, Press},
    run,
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
