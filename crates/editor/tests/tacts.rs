//! A circuit with a memory, gone through tact by tact.
use compguru_editor::Store;
use serde_json::{Value, json};

fn ask(store: &Store, command: &str, body: &Value) -> Result<Value, String> {
    let done = compguru_editor::ask(store, command, &body.to_string(), &|| false);
    done.map(|text| serde_json::from_str(&text).unwrap())
        .map_err(|e| e.code.into())
}

/// The automaton of the examples without what is drawn for its inputs.
fn automaton(store: &Store) -> (Value, usize) {
    let body = json!({"name": "automaton", "language": "en"});
    let id = ask(store, "example", &body).unwrap();
    let project = ask(store, "project", &json!({"project": id})).unwrap();
    let body = json!({"project": id, "circuit": project["main"]});
    let board = ask(store, "circuit", &body).unwrap()["board"].clone();
    let elements = board["elements"].as_array().unwrap();
    let clock = elements.iter().position(|e| e["part"] == "generator1");
    (board, clock.unwrap())
}

fn tact(store: &Store, board: &Value, generator: usize) -> Result<(f64, bool), String> {
    let body = json!({"board": board, "generator": generator});
    let tact = ask(store, "board_tact", &body)?;
    Ok((
        tact["time"].as_f64().unwrap(),
        tact["short"].as_bool().unwrap(),
    ))
}

/// The values of these signals at the moment of the board.
fn values(store: &Store, board: &Value, names: &[&str]) -> String {
    let run = ask(store, "board", &json!({"board": board})).unwrap();
    let signals = run["signals"].as_array().unwrap();
    let value =
        |name: &&str| signals.iter().find(|s| s["name"] == **name).unwrap()["value"].clone();
    names
        .iter()
        .map(|n| value(n).as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn an_automaton_gives_the_table_worked_out_by_hand() {
    let store = Store::default();
    let (mut board, clock) = automaton(&store);
    let press = |at: f64, signal: &str, on: bool| json!({"at": at, "signal": signal, "value": on});
    board["presses"] = json!([press(0.0, "r", false), press(5.0, "r", true)]);
    let mut time = 0.0;
    let mut ends = vec![];
    // The input before each tact, and then `q1 q0 y` after it: 01 has seen 1,
    // 10 has seen 10, 11 has seen 101.
    let table = [
        (1, "010"),
        (0, "100"),
        (1, "111"),
        (1, "010"),
        (0, "100"),
        (0, "000"),
        (1, "010"),
        (0, "100"),
        (1, "111"),
        (0, "100"),
        (1, "111"),
    ];
    for (x, wanted) in table {
        let presses = board["presses"].as_array_mut().unwrap();
        presses.push(press(time, "x", x == 1));
        board["time"] = json!(time);
        let (end, short) = tact(&store, &board, clock).unwrap();
        assert!(end > time && !short);
        time = end;
        ends.push(end);
        board["time"] = json!(time);
        assert_eq!(values(&store, &board, &["q1", "q0", "y"]), wanted);
    }
    // All of it was drawn ahead now, and the way through it is the same.
    let mut time = 0.0;
    for end in ends {
        board["time"] = json!(time);
        time = tact(&store, &board, clock).unwrap().0;
        assert!((time - end).abs() < 1e-9, "{time} {end}");
    }
}

/// The same table with a clock that would be far too fast for the delays.
#[test]
fn without_delays_no_clock_is_too_fast() {
    let store = Store::default();
    let (mut board, clock) = automaton(&store);
    board["elements"][clock]["waves"] = json!([[1.0, 1.0, 0.0]]);
    board["instant"] = json!(true);
    let press = |at: f64, signal: &str, on: bool| json!({"at": at, "signal": signal, "value": on});
    board["presses"] = json!([press(0.0, "r", false), press(0.5, "r", true)]);
    let mut time = 0.0;
    for (x, wanted) in [(1, "010"), (0, "100"), (1, "111"), (0, "100"), (0, "000")] {
        let presses = board["presses"].as_array_mut().unwrap();
        presses.push(press(time, "x", x == 1));
        board["time"] = json!(time);
        let (end, short) = tact(&store, &board, clock).unwrap();
        assert!(!short, "{time}");
        time = end;
        board["time"] = json!(time);
        assert_eq!(values(&store, &board, &["q1", "q0", "y"]), wanted);
    }
}

#[test]
fn what_cannot_be_a_tact_is_said() {
    let store = Store::default();
    let (mut board, clock) = automaton(&store);
    assert_eq!(tact(&store, &board, 0).unwrap_err(), "generator_stands");
    assert_eq!(tact(&store, &board, 999).unwrap_err(), "generator_stands");
    // Faster than the elements answer.
    board["elements"][clock]["waves"] = json!([[1.0, 1.0, 0.0]]);
    let (time, short) = tact(&store, &board, clock).unwrap();
    assert!(short && time > 2.0 && time < 3.0, "{time}");
    // They come to rest, but new inputs would be late.
    board["elements"][clock]["waves"] = json!([[10.0, 10.0, 0.0]]);
    assert!(tact(&store, &board, clock).unwrap().1);
    board["elements"][clock]["waves"] = json!([[0.0, 10.0, 0.0]]);
    assert_eq!(tact(&store, &board, clock).unwrap_err(), "generator_stands");
}
