//! The drawing of a circuit through the commands that a page sends.
use compguru_afdk::{Device, Storage};
use compguru_board::{
    afp,
    doc::{Board, Item, Name},
    own, run, write,
};
use compguru_net::{Network, Node, Wire};
use serde_json::{Value, json};

fn call(command: &str, body: &Value) -> Value {
    let done = compguru_editor::call(command, &body.to_string(), &|| false);
    serde_json::from_str(&done.unwrap_or_else(|e| panic!("{command}: {e:?}"))).unwrap()
}

/// The drawing as an element with these legs.
fn element(board: &Value, key: &str, name: &str, legs: &Value) -> Value {
    let board: Board = serde_json::from_value(board.clone()).unwrap();
    let legs: Vec<String> = serde_json::from_value(legs.clone()).unwrap();
    json!(own::element(&board, key, name, &legs))
}

fn code(command: &str, body: &Value) -> String {
    compguru_editor::call(command, &body.to_string(), &|| false)
        .unwrap_err()
        .code
        .into()
}

/// A gate with five inputs, which AFDK does not have.
fn five() -> Value {
    let name = |name: &str, x: i32, y: i32| json!({"name": name, "at": [x, y]});
    json!({
        "elements": [{"part": "and5", "at": [10, 10]}],
        "names": [name("a", 9, 11), name("b", 9, 12), name("c", 9, 13), name("d", 9, 14),
            name("e", 9, 15), name("y", 16, 11)],
        "presses": [{"at": 5.0, "signal": "c", "value": false}],
        "time": 10.0,
    })
}

#[test]
fn a_drawing_works_step_by_step() {
    let run = call("board", &json!({"board": five()}));
    let y = run["signals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "y")
        .unwrap();
    assert_eq!(y["changes"], json!([[0.0, "1"], [6.0, "0"]]));
    assert_eq!(
        (&run["quiet"], &run["problems"]),
        (&json!(true), &json!([]))
    );

    // A press at 5 has its answer at 6, and nothing happens later.
    let mut early = five();
    early["time"] = json!(5.0);
    let run = call("board", &json!({"board": early, "settle": true}));
    assert_eq!((&run["time"], &run["quiet"]), (&json!(6.0), &json!(true)));

    let table = call("board_table", &json!({"board": five()}));
    assert_eq!(table["rows"].as_array().unwrap().len(), 32);
    assert_eq!(table["rows"][30], "111100");
    assert_eq!(table["rows"][31], "111111");
}

#[test]
fn a_drawing_goes_to_afdk_and_comes_back() {
    let sent = call("board_export", &json!({"board": five()}));
    assert_eq!(
        (&sent["library"], &sent["split"]),
        (&Value::Null, &json!([0]))
    );
    let back = call("board_import", &json!({"data": sent["project"]}));
    let table = call("board_table", &json!({"board": back["board"]}));
    assert_eq!(table["rows"][30], "111100");

    let whole = call("board_export", &json!({"board": five(), "whole": true}));
    assert_eq!((&whole["split"], &whole["kept"]), (&json!([]), &json!([0])));
    let library = call("board_import", &json!({"data": whole["library"]}));
    assert_eq!(library["library"][0]["name"], "and5");
    assert_eq!(
        code("board_import", &json!({"data": "AAAA"})),
        "afdk_damaged"
    );
}

#[test]
fn a_circuit_becomes_an_element() {
    let gate = [("y", "AND", ["a", "b"].as_slice())];
    let board = &json!(drawing(&["a", "b"], &gate, &["y"], &[]));

    let signals = call("board_signals", &json!({"board": board}));
    let legs: Vec<&Value> = signals
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["leg"] == true)
        .map(|s| &s["name"])
        .collect();
    assert_eq!(legs, ["a", "y", "b"]);
    let own = element(board, "own1", "F", &json!(legs));
    assert_eq!(own["shape"]["left"].as_array().unwrap().len(), 2);

    let used = json!({
        "elements": [{"part": "own1", "at": [10, 10]}],
        "names": [{"name": "p", "at": [9, 11]}, {"name": "q", "at": [9, 12]},
            {"name": "r", "at": [11 + own["shape"]["size"][0].as_i64().unwrap(), 11]}],
        "library": [own],
    });
    let table = call("board_table", &json!({"board": used}));
    assert_eq!(table["rows"], json!(["000", "010", "100", "111"]));
    let setting = call("board_own", &json!({"board": used}));
    assert_eq!(setting["own1"], json!({"delays": ["scale"]}));
}

#[test]
fn elements_have_a_shape_and_settings() {
    let all = call("board_library", &json!({}));
    assert_eq!(all.as_array().unwrap().len(), 54);
    let some = call(
        "board_parts",
        &json!({"keys": ["nor5", "rom16x4", "generator3", "x"]}),
    );
    assert_eq!(some["nor5"]["shape"]["left"].as_array().unwrap().len(), 5);
    assert_eq!(some["rom16x4"]["setting"]["words"], 16);
    assert_eq!(some["generator3"]["setting"]["waves"], 3);
    assert_eq!(some["x"], Value::Null);
    let far = json!({"board": {"elements": [{"part": "and2", "at": [1_000_000, 0]}]}});
    assert_eq!(code("board", &far), "board_place");
}

/// A drawing of gates and flip-flops. A gate is its name, what it does and
/// what it reads.
fn drawing(
    inputs: &[&str],
    gates: &[(&str, &str, &[&str])],
    outputs: &[&str],
    storage: &[Storage],
) -> Board {
    let node = |id: &str, op: &str, fan_in: usize| Node {
        id: id.into(),
        op: op.into(),
        width: 1,
        fan_in: fan_in as i64,
        ..Default::default()
    };
    let mut nodes: Vec<Node> = inputs.iter().map(|id| node(id, "INPUT", 0)).collect();
    let mut wires = vec![];
    let mut wire = |from: &str, to: &str, pin: usize| {
        wires.push(Wire {
            from: format!("{from}.out"),
            to: format!("{to}.in{}", pin + 1),
            width: 1,
        });
    };
    for (id, op, reads) in gates {
        let mut gate = node(id, op, reads.len());
        gate.name = format!("g_{id}");
        nodes.push(gate);
        let pins = reads.iter().enumerate();
        pins.for_each(|(pin, from)| wire(from, id, pin));
    }
    for id in outputs {
        let mut output = node(&format!("{id}_out"), "OUTPUT", 1);
        output.name = (*id).into();
        nodes.push(output);
        wire(id, &format!("{id}_out"), 0);
    }
    let file = compguru_afdk::project(0.0, &Network::new(nodes, wires), storage).unwrap();
    afp::read(&file).unwrap()
}

/// Goes from 00 to 10 when x is 1, then to 01, and back to 00. y3 is 1 in the
/// last state while x is 1.
fn machine(kind: &str, edge: &str) -> Board {
    let inputs = ["x", "q1", "q2"];
    let mut gates: Vec<(&str, &str, &[&str])> = vec![
        ("n1", "NOT", &["q1"]),
        ("n2", "NOT", &["q2"]),
        ("d1", "AND", &["x", "n1", "n2"]),
        ("y1", "BUF", &["q1"]),
        ("y2", "BUF", &["q2"]),
        ("y3", "AND", &["q2", "x"]),
    ];
    let data: [&[&str]; 2] = match kind {
        "D" => [&["d1"], &["q1"]],
        "T" => {
            gates.push(("t1", "XOR", &["d1", "q1"]));
            gates.push(("t2", "XOR", &["q1", "q2"]));
            [&["t1"], &["t2"]]
        }
        _ => {
            gates.push(("nd1", "NOT", &["d1"]));
            match kind {
                "JK" => [&["d1", "nd1"], &["q1", "n1"]],
                _ => [&["nd1", "d1"], &["n1", "q1"]],
            }
        }
    };
    let storage = data.iter().zip(["q1", "q2"]).map(|(data, id)| Storage {
        id: id.into(),
        device: Device {
            kind: kind.into(),
            width: 1,
            initial: "0".into(),
            edge: edge.into(),
            ..Default::default()
        },
        data: data.iter().map(|d| (*d).into()).collect(),
        ..Default::default()
    });
    let storage: Vec<_> = storage.collect();
    drawing(&inputs, &gates, &["y1", "y2", "y3"], &storage)
}

/// Its clock and its reset come from the circuit around it.
#[test]
fn a_circuit_with_flip_flops_becomes_an_element() {
    let board = &json!(machine("JK", "falling"));
    let signals = call("board_signals", &json!({"board": board}));
    let signals = signals.as_array().unwrap();
    let inputs: Vec<&str> = signals
        .iter()
        .filter(|s| s["input"] == true && s["leg"] == true)
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    let mut sorted = inputs.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, ["CLK", "RST", "x"]);

    let generators = |board: &Value| {
        let all = board["elements"].as_array().unwrap().iter();
        all.filter(|e| e["part"].as_str().unwrap().starts_with("generator"))
            .count()
    };
    let element = |legs: Value| element(board, "own1", "A", &legs);
    // What the person does not take out stays inside.
    assert_eq!(generators(board), 2);
    let own = element(json!(["RST", "x", "y1", "y2"]));
    assert_eq!(generators(&own["body"]["board"]), 1);
    let own = element(json!(["CLK", "RST", "x", "y1", "y2"]));
    assert_eq!(generators(&own["body"]["board"]), 0);

    let right = 11 + own["shape"]["size"][0].as_i64().unwrap();
    let name = |name: &str, x: i64, y: i64| json!({"name": name, "at": [x, 10 + y]});
    let press =
        |at: f64, signal: &str, value: bool| json!({"at": at, "signal": signal, "value": value});
    let pulse = |at: f64| [press(at, "c", true), press(at + 20.0, "c", false)];
    let mut presses = vec![press(0.0, "c", false), press(0.0, "r", false)];
    presses.push(press(40.0, "r", true));
    presses.extend([100.0, 200.0, 300.0].into_iter().flat_map(pulse));
    let mut used = json!({
        "elements": [{"part": "own1", "at": [10, 10]}],
        "names": [name("c", 9, 1), name("r", 9, 2), name("x", 9, 3), name("p", right, 1),
            name("q", right, 2)],
        "library": [own],
        "presses": presses,
    });
    let mut states = vec![];
    for time in [90.0, 190.0, 290.0, 390.0] {
        used["time"] = json!(time);
        let run = call("board", &json!({"board": used}));
        assert_eq!(run["problems"], json!([]));
        let now = |name: &str| {
            let all = run["signals"].as_array().unwrap();
            let found = all.iter().find(|s| s["name"] == name).unwrap();
            found["value"].as_str().unwrap().to_string()
        };
        states.push(now("p") + &now("q"));
    }
    assert_eq!(states, ["00", "10", "01", "00"]);
}

#[test]
fn a_project_shows_what_an_element_is_made_of() {
    let kinds = [
        ("JK", "falling"),
        ("D", "falling"),
        ("T", "rising"),
        ("RS", "falling"),
    ];
    for (kind, front) in kinds {
        let inner = machine(kind, front);
        let legs = ["CLK", "RST", "x", "y1", "y2", "y3"].map(String::from);
        let own = own::element(&inner, "own1", "FSM", &legs);
        let mut board = Board {
            time: 330.0,
            ..Default::default()
        };
        // The second one is twice as slow and gives other signals.
        for (copy, delays) in [vec![], vec![2.0]].into_iter().enumerate() {
            let at = [30, 2 + 40 * copy as i32];
            let mut name = |name: String, at| {
                board.names.push(Name {
                    name,
                    at,
                    shift: [0, -1],
                });
            };
            for (i, leg) in own.shape.left.iter().enumerate() {
                name(leg.label.clone(), [at[0] - 1, at[1] + i32::from(leg.row)]);
                if copy == 0 {
                    let y = 2 + 4 * i as i32;
                    let wave = match leg.label.as_str() {
                        "CLK" if front == "rising" => [5.0, 35.0, 0.4],
                        "CLK" => [35.0, 5.0, 0.4],
                        "RST" => [5.0, 5000.0, 0.2],
                        "x" => [47.0, 93.0, 3.3],
                        _ => [61.0, 38.0, 7.7],
                    };
                    name(leg.label.clone(), [9, y + 1]);
                    board.elements.push(Item {
                        part: "generator".into(),
                        at: [4, y],
                        waves: vec![wave, [6.0, 14.0, 1.5]],
                        ..Default::default()
                    });
                }
            }
            for leg in &own.shape.right {
                let label = if copy == 0 {
                    leg.label.clone()
                } else {
                    format!("{}s", leg.label)
                };
                name(
                    label,
                    [at[0] + own.shape.size[0] + 1, at[1] + i32::from(leg.row)],
                );
            }
            board.elements.push(Item {
                part: "own1".into(),
                at,
                delays,
                ..Default::default()
            });
        }
        board.library.push(own);
        board.validate().unwrap();

        let export = write(&board, 46000.0, false).unwrap();
        assert!(export.library.is_none() && export.kept.is_empty(), "{kind}");
        let mut back = afp::read(&export.file).unwrap();
        back.time = board.time;
        let (want, got) = (
            run::run(&board, &|| false).unwrap(),
            run::run(&back, &|| false).unwrap(),
        );
        assert_eq!(
            (&want.problems[..], &got.problems[..]),
            (&[][..], &[][..]),
            "{kind}"
        );
        for s in &want.signals {
            let same = got.signals.iter().find(|o| o.name == s.name).unwrap();
            assert_eq!(s.changes, same.changes, "{kind} {}", s.name);
        }
        let output = want.signals.iter().find(|s| s.name == "y3").unwrap();
        assert!(output.changes.len() > 3, "{kind}");
    }
}
