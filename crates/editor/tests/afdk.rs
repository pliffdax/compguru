//! Files of AFDK that hold more than our own elements: every one of these comes
//! over as it is, or a message names what did not.
use base64::prelude::{BASE64_STANDARD, Engine as _};
use compguru_afdk::{
    File,
    file::{Content, Element, Item, Model, Params},
};
use compguru_board::{library, own};
use serde_json::{Value, json};

fn ask(command: &str, body: &Value) -> Result<Value, Value> {
    match compguru_editor::call(command, &body.to_string(), &|| false) {
        Ok(text) => Ok(serde_json::from_str(&text).unwrap()),
        Err(refusal) => Err(serde_json::to_value(refusal).unwrap()),
    }
}

fn call(command: &str, body: &Value) -> Value {
    ask(command, body).unwrap_or_else(|e| panic!("{command}: {e}"))
}

/// A library of somebody else.
fn library_of(elements: Vec<(&str, Element)>) -> File {
    let items = elements.into_iter().enumerate().map(|(i, (name, e))| Item {
        name: name.into(),
        content: Content::Element(Box::new(Element {
            id: 100 + i as i32,
            ..e
        })),
        ..Default::default()
    });
    File {
        item: Item {
            name: "Theirs".into(),
            content: Content::Library {
                id: 0x0abc_def0,
                spare: 0,
            },
            items: items.collect(),
            ..Default::default()
        },
        views: None,
    }
}

fn import(file: &File) -> Value {
    let data = BASE64_STANDARD.encode(file.write().unwrap());
    call("board_import", &json!({"data": data}))
}

fn opened(data: &Value) -> File {
    File::read(&BASE64_STANDARD.decode(data.as_str().unwrap()).unwrap()).unwrap()
}

/// The element on a sheet with a name at each of its legs: `i1`, `i2` … on the
/// left and `o1` … on the right.
fn alone(key: &str, shape: &Value, library: Vec<Value>) -> Value {
    let mut names = vec![];
    let right = 11 + shape["size"][0].as_i64().unwrap();
    for (side, letter, x) in [("left", "i", 9), ("right", "o", right)] {
        for (n, leg) in shape[side].as_array().unwrap().iter().enumerate() {
            let at = [x, 10 + leg["row"].as_i64().unwrap()];
            names.push(json!({"name": format!("{letter}{}", n + 1), "at": at}));
        }
    }
    json!({"elements": [{"part": key, "at": [10, 10]}], "names": names, "library": library})
}

fn brought(file: &File) -> Vec<Value> {
    import(file)["library"].as_array().unwrap().clone()
}

/// The same element where nobody would take it for a standard one.
fn titled(key: &str, title: &str) -> Element {
    let mut e = library::make(key).unwrap();
    e.shape.title = title.into();
    e
}

fn rows(board: &Value) -> Value {
    let table = call("board_table", &json!({"board": board}));
    assert_eq!(table["problems"], json!([]));
    table["rows"].clone()
}

#[test]
fn a_memory_of_a_library_keeps_its_words_and_its_delays() {
    let mut rom = library::make("rom4x3").unwrap();
    let Params::Memory(Some(contents), delays) = &mut rom.params else {
        panic!("a ROM has contents")
    };
    // The words 5, 2, 7 and 1.
    contents.bytes = vec![0b1010_1011, 0b1001_0000];
    *delays = [7.0; 5];
    let library = brought(&library_of(vec![("Codes", rom)]));
    let key = library[0]["key"].as_str().unwrap().to_owned();
    let mut board = alone(&key, &library[0]["shape"].clone(), library);
    board["presses"] = ["i1", "i2", "i3"]
        .map(|signal| json!({"at": 0.0, "signal": signal, "value": false}))
        .into();
    board["presses"]
        .as_array_mut()
        .unwrap()
        .push(json!({"at": 20.0, "signal": "i1", "value": true}));
    board["time"] = json!(60.0);
    let run = call("board", &json!({"board": board}));
    assert_eq!(run["memories"][0]["words"], json!([5, 2, 7, 1]));
    let signals = run["signals"].as_array().unwrap();
    let last = signals.iter().find(|s| s["name"] == "o1").unwrap();
    // The address and then the output each take 7.
    let first = &last["changes"][1][0];
    let other = signals.iter().find(|s| s["name"] == "o2").unwrap();
    assert!(
        [first, &other["changes"][1][0]].contains(&&json!(34.0)),
        "{signals:?}"
    );
}

#[test]
fn two_editions_of_a_library_stay_apart() {
    let edition = |inner: &str| {
        // The outer element is the same, and what it has inside is not.
        let mut outer = titled("adder2", "OUT");
        let Model::Net { elements, .. } = &mut outer.model else {
            panic!("a circuit")
        };
        for e in elements {
            e.part = [0x0abc_def0, 101];
        }
        let mut full = titled("full-adder", "IN");
        full.model = library::make(inner).unwrap().model;
        brought(&library_of(vec![("Outer", outer), ("Inner", full)]))
    };
    let first = edition("full-adder");
    let mut second = edition("mux2x1");
    for own in &mut second {
        let key = format!("{}-2", own["key"].as_str().unwrap());
        own["key"] = key.into();
    }
    let all: Vec<Value> = first.iter().chain(&second).cloned().collect();
    for i in 0..4 {
        let key = all[i]["key"].as_str().unwrap();
        let its = if i < 2 { &first } else { &second };
        let want = rows(&alone(key, &all[i]["shape"], its.clone()));
        let got = rows(&alone(key, &all[i]["shape"], all.clone()));
        assert_eq!(got, want, "{key}");
    }
}

/// One circuit has the library, and another one takes an element out of it with
/// what that element is made of, but nothing else.
#[test]
fn all_circuits_of_a_project_have_the_elements() {
    let mut outer = titled("adder2", "OUT");
    let Model::Net { elements, .. } = &mut outer.model else {
        panic!("a circuit")
    };
    for e in elements {
        e.part = [0x0abc_def0, 101];
    }
    let library = brought(&library_of(vec![
        ("Outer", outer),
        ("Inner", titled("full-adder", "IN")),
        ("Alone", titled("and2", "NO")),
    ]));
    let store = compguru_editor::Store::default();
    let ask = |command: &str, body: Value| {
        let done = compguru_editor::ask(&store, command, &body.to_string(), &|| false);
        done.map(|text| serde_json::from_str::<Value>(&text).unwrap())
    };
    let project = ask("project_new", json!({"name": "P", "names": ["One"]})).unwrap();
    let of = |board: Value| json!({"project": project, "name": "Two", "board": board});
    ask("circuit_add", of(json!({"library": library}))).unwrap();
    let afdk = ask("project", json!({"project": project})).unwrap()["afdk"].clone();
    let names: Vec<_> = afdk
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["name"])
        .collect();
    assert_eq!(names, ["Outer", "Inner", "Alone"]);

    let take = |key: &Value| ask("afdk_element", json!({"project": project, "circuit": key}));
    let taken = take(&afdk[0]["key"]).unwrap();
    assert_eq!(taken, json!([library[0], library[1]]));
    let key = taken[0]["key"].as_str().unwrap();
    let board = alone(key, &taken[0]["shape"], taken.as_array().unwrap().clone());
    let own = library::make("adder2").unwrap();
    let shape = serde_json::to_value(&own.shape).unwrap();
    assert_eq!(rows(&board), rows(&alone("adder2", &shape, vec![])));
    assert!(take(&json!("0abcdef0-00000001")).is_err());
}

#[test]
fn a_library_opened_later_gives_a_project_the_real_element() {
    let mut gate = library::make("and2").unwrap();
    // It looks like AND and works like OR.
    gate.model = library::make("or2").unwrap().model;
    let theirs = library_of(vec![("Odd", gate)]);
    let library = brought(&theirs);
    let key = library[0]["key"].as_str().unwrap();
    let board = alone(key, &library[0]["shape"], library.clone());
    let sent = call("board_export", &json!({"board": board, "whole": true}));
    let mut back = import(&opened(&sent["project"]))["board"].clone();
    let own = back["library"].as_array_mut().unwrap();
    assert_eq!(own.len(), 1);
    own.extend(library);
    assert_eq!(rows(&back), json!(["000", "011", "101", "111"]));
}

#[test]
fn the_number_of_a_library_says_what_is_in_it() {
    let number = |gate: &str| {
        let name = |name: &str, x: i32, y: i32| json!({"name": name, "at": [x, y]});
        let board = json!({
            "elements": [{"part": gate, "at": [10, 10]}],
            "names": [name("a", 9, 11), name("b", 9, 12), name("y", 16, 11)],
        });
        let board = serde_json::from_value(board).unwrap();
        let legs = ["a", "b", "y"].map(String::from);
        let element = json!(own::element(&board, "own-1", "F", &legs));
        let board = alone("own-1", &element["shape"].clone(), vec![element]);
        let sent = call("board_export", &json!({"board": board, "whole": true}));
        match opened(&sent["library"]).item.content {
            Content::Library { id, .. } => id,
            _ => panic!("a library"),
        }
    };
    assert_eq!(number("and2"), number("and2"));
    assert_ne!(number("and2"), number("or2"));
}

#[test]
fn a_person_hears_which_library_the_receiver_needs() {
    let library = brought(&library_of(vec![("Odd", titled("and2", "ODD"))]));
    let key = library[0]["key"].as_str().unwrap();
    let mut board = alone(key, &library[0]["shape"], library.clone());
    board["elements"]
        .as_array_mut()
        .unwrap()
        .push(json!({"part": "and2", "at": [40, 10]}));
    for whole in [false, true] {
        let sent = call("board_export", &json!({"board": board, "whole": whole}));
        assert_eq!(sent["foreign"], json!(["Odd"]));
        // The project names it by the numbers that it has there.
        let Content::Element(e) = opened(&sent["project"]).item.content else {
            panic!("a project")
        };
        assert_eq!(e.symbols[0].part, [0x0abc_def0, 100]);
        assert_eq!(e.symbols.len(), 2);
    }
    // Nobody knows what it is: it cannot be left out in silence.
    board["library"][0]["body"] = json!("shape");
    let refused = ask("board_export", &json!({"board": board})).unwrap_err();
    assert_eq!(
        (&refused["code"], &refused["field"]),
        (&json!("board_unknown_element"), &json!("Odd"))
    );
}

#[test]
fn a_person_hears_what_of_a_project_does_not_come() {
    let board = alone(
        "and2",
        &serde_json::to_value(library::make("and2").unwrap().shape).unwrap(),
        vec![],
    );
    let sent = call("board_export", &json!({"board": board}));
    let mut file = opened(&sent["project"]);
    assert_eq!(import(&file)["lost"], json!([]));
    let views = file.views.as_mut().unwrap();
    // Rows that the person has written are sets of inputs.
    let mut row = views.rows[0].clone();
    row[0] = 0;
    views.rows.extend([row.clone(), row]);
    let came = import(&file);
    assert_eq!(came["lost"], json!([]));
    let set = json!([{"at": 0.0, "signal": "i1", "value": false}]);
    assert_eq!(came["sets"], json!([set, set]));
    // Every combination is no choice of anybody.
    let views = file.views.as_mut().unwrap();
    let row = views.rows[0].clone();
    views.rows = vec![row; 5];
    assert_eq!(import(&file)["sets"], json!([]));

    // A word comes over if its name says which signals it joins.
    let mut wide = file.views.as_ref().unwrap().columns[0].clone();
    wide.width = 2;
    for (name, lost) in [
        ("i[2..1]", json!([])),
        ("i1, i2", json!([])),
        ("i[3..2]", json!(["words"])),
    ] {
        wide.name = name.into();
        file.views.as_mut().unwrap().columns[0] = wide.clone();
        let came = import(&file);
        assert_eq!(came["lost"], lost, "{name}");
        let table = came["board"]["table"].as_array().unwrap();
        assert_eq!(table.contains(&json!(name)), lost == json!([]), "{name}");
    }
}

/// AFDK draws a circle at CS of these two and switches them on by 1. Ours do
/// what is drawn, and a project of AFDK still works as it does there.
#[test]
fn an_element_does_what_its_circle_says() {
    for (key, select) in [("buffer8", 10), ("ram256x8", 11)] {
        let e = library::make(key).unwrap();
        let shape = serde_json::to_value(&e.shape).unwrap();
        assert_eq!(e.shape.left[select - 1].label, "CS");
        assert_eq!(e.shape.left[select - 1].circle, 1);
        let on = |board: &Value, value: bool| {
            let mut board = board.clone();
            board["presses"] = json!([{"at": 0.0, "signal": format!("i{select}"), "value": value}]);
            board["time"] = json!(30.0);
            let run = call("board", &json!({"board": board}));
            let signals = run["signals"].as_array().unwrap();
            let out = signals.iter().find(|s| s["name"] == "o1").unwrap();
            out["value"] != "z"
        };
        let board = alone(key, &shape, vec![]);
        assert_eq!(
            [on(&board, false), on(&board, true)],
            [true, false],
            "{key}"
        );

        // For AFDK the leg gets an inverter, and coming back loses it.
        let sent = call("board_export", &json!({"board": board}));
        let file = opened(&sent["project"]);
        let Content::Element(circuit) = &file.item.content else {
            panic!("a project")
        };
        let Model::Net { elements, .. } = &circuit.model else {
            panic!("a circuit")
        };
        assert_eq!(elements[0].inverted[select - 1], 1, "{key}");
        assert_eq!(circuit.symbols[0].left[select - 1], 0, "{key}");
        let back = import(&file)["board"].clone();
        assert_eq!(back["elements"][0].get("inverted"), None, "{key}");
        assert_eq!([on(&back, false), on(&back, true)], [true, false], "{key}");
    }
}

/// AFDK starts with ones at every input, whatever its file says: there are
/// zeros even where a person has never been. A memory that is switched on by
/// the signal `1` would stay off.
#[test]
fn a_project_starts_with_ones_at_its_inputs() {
    let shape = serde_json::to_value(library::make("and2").unwrap().shape).unwrap();
    let sent = call(
        "board_export",
        &json!({"board": alone("and2", &shape, vec![])}),
    );
    let mut file = opened(&sent["project"]);
    file.views.as_mut().unwrap().rows[0].fill(0);
    let board = &import(&file)["board"];
    assert_eq!(board.get("presses"), None);
}

/// Nothing chosen means every signal here and none in AFDK, whose table and
/// diagram would open empty.
#[test]
fn a_receiver_sees_every_signal_at_once() {
    let shape = serde_json::to_value(library::make("and2").unwrap().shape).unwrap();
    let mut board = alone("and2", &shape, vec![]);
    let views = |board: &Value| {
        let sent = call("board_export", &json!({"board": board}));
        opened(&sent["project"]).views.unwrap()
    };
    let sent = views(&board);
    let names: Vec<_> = sent.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["i1", "i2", "o1"]);
    assert!(sent.columns.iter().all(|c| (c.listed, c.checked) == (1, 1)));
    let lines: Vec<_> = sent.diagram.iter().map(|l| i32::from(l[0])).collect();
    assert_eq!(
        lines,
        sent.columns.iter().map(|c| c.pin).collect::<Vec<_>>()
    );
    // What a person has chosen stays so.
    board["diagram"] = json!(["o1", "", "i2"]);
    let pin = |name: &str| sent.columns.iter().find(|c| c.name == name).unwrap().pin;
    let lines = views(&board).diagram.into_iter().map(|l| i32::from(l[0]));
    assert_eq!(lines.collect::<Vec<_>>(), [pin("o1"), 0, pin("i2")]);
}
