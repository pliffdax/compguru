//! Pulses that come only from the delays of the elements.
use compguru_board::{
    doc::{Board, Item, Name, Press},
    run::{self, Signal},
};

/// `s = (a ⊕ b) ⊕ c`, where c has a shorter way than a and b.
fn parity() -> Board {
    let gate = |at| Item {
        part: "xor2".into(),
        at,
        ..Default::default()
    };
    let name = |name: &str, at| Name {
        name: name.into(),
        at,
        ..Default::default()
    };
    Board {
        elements: vec![gate([0, 0]), gate([20, 0])],
        names: vec![
            name("a", [-1, 1]),
            name("b", [-1, 2]),
            name("ab", [6, 1]),
            name("ab", [19, 1]),
            name("c", [19, 2]),
            name("s", [26, 1]),
        ],
        ..Default::default()
    }
}

fn press(at: f64, signal: &str, value: bool) -> Press {
    Press {
        at,
        signal: signal.into(),
        value,
    }
}

fn signal(board: &Board, name: &str) -> Signal {
    let run = run::run(board, &|| false).unwrap();
    run.signals.into_iter().find(|s| s.name == name).unwrap()
}

#[test]
fn a_pulse_between_two_rests_is_told_from_a_change() {
    let mut board = parity();
    board.presses = vec![
        press(0.0, "a", false),
        press(0.0, "b", false),
        // Both at once: s should stay 1.
        press(10.0, "b", true),
        press(10.0, "c", false),
        press(20.0, "c", true),
    ];
    board.time = 30.0;
    let s = signal(&board, "s");
    assert_eq!(
        s.changes,
        [(0.0, '1'), (11.0, '0'), (12.0, '1'), (21.0, '0')]
    );
    assert_eq!(s.settled.unwrap(), [(0.0, '1'), (21.0, '0')]);
    // What a person or one element does has no such pulses.
    assert!(signal(&board, "c").settled.is_none());
    assert!(signal(&board, "ab").settled.is_none());
}

#[test]
fn a_pulse_that_has_not_ended_is_shown() {
    let mut board = parity();
    board.presses = vec![
        press(0.0, "a", false),
        press(0.0, "b", false),
        press(10.0, "b", true),
        press(10.0, "c", false),
    ];
    board.time = 11.0;
    let s = signal(&board, "s");
    assert_eq!((s.value, s.settled), ('0', None));
}

#[test]
fn a_circuit_that_never_rests_keeps_all_its_changes() {
    let mut board = parity();
    // The first gate reads itself: with b = 1 it swings.
    board.names[0].name = "ab".into();
    board.time = 50.0;
    let s = signal(&board, "s");
    assert!(s.changes.len() > 40 && s.settled.is_none(), "{s:?}");
}
