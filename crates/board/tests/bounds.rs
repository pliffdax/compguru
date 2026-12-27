//! What ends a run that would never end, or that nobody waits for.
use compguru_board::{
    doc::{Board, Item, Name},
    run::{self, Stopped},
};
use std::cell::Cell;

fn item(part: &str, at: [i32; 2]) -> Item {
    Item {
        part: part.into(),
        at,
        ..Default::default()
    }
}

fn name(name: &str, at: [i32; 2]) -> Name {
    Name {
        name: name.into(),
        at,
        ..Default::default()
    }
}

/// An inverter that reads itself.
fn ring(delay: f64) -> Board {
    let mut inverter = item("inverter", [0, 0]);
    inverter.delays = vec![delay];
    Board {
        elements: vec![inverter],
        names: vec![name("x", [-1, 1]), name("x", [5, 1])],
        time: 100.0,
        ..Default::default()
    }
}

/// A generator and eight flip-flops that change at each of its periods.
fn clocked(half: f64, time: f64) -> Board {
    let mut generator = item("generator1", [0, 0]);
    generator.waves = vec![[half, half, 0.0]];
    let mut board = Board {
        elements: vec![generator],
        names: vec![name("clock", [5, 1])],
        time,
        ..Default::default()
    };
    for i in 0..8 {
        board.elements.push(item("t", [20, i * 20]));
        board.names.push(name("clock", [19, i * 20 + 4]));
    }
    board.names.push(name("q", [27, 1]));
    board
}

fn codes(board: &Board) -> Vec<&'static str> {
    let run = run::run(board, &|| false).unwrap();
    run.problems.iter().map(|p| p.code).collect()
}

#[test]
fn a_circle_without_delays_never_leaves_its_moment() {
    assert_eq!(codes(&ring(0.0)), ["too_many_events"]);
    let run = run::run(&ring(0.0), &|| false).unwrap();
    assert_eq!(run.problems[0].time, Some(0.0));
}

#[test]
fn a_circle_with_a_delay_swings() {
    let run = run::run(&ring(1.0), &|| false).unwrap();
    assert!(run.problems.is_empty());
    assert_eq!(run.signals[0].changes.len(), 101);
}

/// More than eight million events.
#[test]
fn a_long_run_goes_to_its_end() {
    let run = run::run(&clocked(5.0, 1_000_000.0), &|| false).unwrap();
    assert!(run.problems.is_empty(), "{:?}", run.problems);
    assert_eq!(run.time, 1_000_000.0);
    let q = run.signals.iter().find(|s| s.name == "q").unwrap();
    assert!(q.changes.len() > 99_000, "{}", q.changes.len());
}

#[test]
fn more_changes_than_anybody_looks_at_end_the_run() {
    assert_eq!(codes(&clocked(0.5, 1_000_000.0)), ["too_many_changes"]);
}

#[test]
fn a_run_stops_when_nobody_waits_for_it() {
    let asked = Cell::new(0);
    let stop = || {
        asked.set(asked.get() + 1);
        asked.get() > 5
    };
    assert_eq!(run::run(&clocked(5.0, 1e6), &stop).unwrap_err(), Stopped);
    assert_eq!(asked.get(), 6);
    assert_eq!(run::table(&ring(0.0), &|| true).unwrap_err(), Stopped);
}
