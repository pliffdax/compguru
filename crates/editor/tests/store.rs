//! Projects that are open: who owns them, and what is never lost.
use compguru_board::{
    doc::{Board, Body, Item, Name, Own, Press},
    graph::Trigger,
};
use compguru_editor::Store;
use compguru_project::Face;
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc, time::Duration};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("compguru-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn name(name: &str, x: i32, y: i32) -> Name {
    Name {
        name: name.into(),
        at: [x, y],
        ..Default::default()
    }
}

fn gate(part: &str) -> Board {
    Board {
        elements: vec![Item {
            part: part.into(),
            at: [10, 10],
            ..Default::default()
        }],
        names: vec![name("a", 9, 11), name("b", 9, 12), name("y", 16, 11)],
        ..Default::default()
    }
}

fn legs(names: &[&str]) -> Face {
    let legs = names.iter().map(|&n| (n.into(), Default::default()));
    Face {
        legs: legs.collect(),
        ..Default::default()
    }
}

fn code<T: std::fmt::Debug>(done: Result<T, compguru_net::Diagnostic>) -> &'static str {
    done.unwrap_err().code
}

/// A store with one project and its only circuit.
fn one() -> (Store, u32, String) {
    let store = Store::default();
    let id = store.create("Adder", "Half").unwrap();
    let circuit = store.overview(id).unwrap().main;
    (store, id, circuit)
}

#[test]
fn undo_belongs_to_the_circuit_and_an_old_change_is_refused() {
    let (store, id, circuit) = one();
    let first = store.change(id, &circuit, 0, gate("and2")).unwrap();
    assert_eq!((first.revision, first.undo, first.redo), (1, true, false));
    assert!(!first.board.elements[0].id.is_empty());
    // Another window has not seen the first change yet.
    assert_eq!(
        code(store.change(id, &circuit, 0, gate("or2"))),
        "circuit_changed"
    );
    let mut next = first.board.clone();
    next.elements[0].part = "or2".into();
    let second = store.change(id, &circuit, 1, next).unwrap();
    let back = store.back(id, &circuit, true).unwrap();
    assert_eq!(back.board, first.board);
    assert_eq!((back.revision, back.undo, back.redo), (3, true, true));
    let again = store.back(id, &circuit, false).unwrap();
    assert_eq!(again.board, second.board);
    // Nothing is left to go forward to, and nothing happens.
    assert_eq!(store.back(id, &circuit, false).unwrap(), again);
}

#[test]
fn what_the_inputs_do_is_not_undone_but_follows_a_name() {
    let (store, id, circuit) = one();
    let view = store.change(id, &circuit, 0, gate("and2")).unwrap();
    let mut board = view.board.clone();
    board.names[0].name = "load".into();
    let view = store.change(id, &circuit, view.revision, board).unwrap();
    let mut board = view.board.clone();
    board.presses.push(Press {
        at: 5.0,
        signal: "load".into(),
        value: false,
    });
    store.change(id, &circuit, view.revision, board).unwrap();
    let back = store.back(id, &circuit, true).unwrap().board;
    assert_eq!(back.names[0].name, "a");
    assert_eq!(back.presses[0].signal, "a");
    let again = store.back(id, &circuit, false).unwrap().board;
    assert_eq!(again.presses[0].signal, "load");
}

#[test]
fn a_changed_circuit_reaches_those_that_use_it() {
    let (store, id, half) = one();
    store.change(id, &half, 0, gate("and2")).unwrap();
    let full = store.add(id, "Full", None).unwrap();
    let own = store.element(id, &half).unwrap();
    assert_eq!(own.legs.len(), 3);
    let board = Board {
        elements: vec![Item {
            part: own.key.clone(),
            at: [10, 10],
            ..Default::default()
        }],
        library: vec![own],
        ..Default::default()
    };
    let view = store.change(id, &full, 0, board).unwrap();
    assert!(view.fresh.is_empty());
    // One more leg on top of the others.
    let now = store.view(id, &half).unwrap();
    let mut board = now.board;
    board.names.push(name("z", 0, 0));
    store.change(id, &half, now.revision, board).unwrap();
    store.look(id, &half, legs(&["z", "a", "b", "y"])).unwrap();
    let view = store.view(id, &full).unwrap();
    assert_eq!(view.fresh[0].legs.len(), 4);
    assert_eq!(view.fresh[0].legs[1..], view.board.library[0].legs[..]);

    let list = store.overview(id).unwrap().circuits;
    assert_eq!(list[0].users, ["Full"]);
    assert_eq!(list[0].around, [half.clone(), full.clone()]);
    let refused = store.remove(id, &half).unwrap_err();
    assert_eq!((refused.code, &*refused.field), ("circuit_used", "Full"));
    store.remove(id, &full).unwrap();
    assert_eq!(code(store.remove(id, &half)), "circuit_last");
}

#[test]
fn a_graph_changes_step_by_step() {
    let (store, id, _) = one();
    let machine = store.add_graph(id, "Machine", None, None).unwrap();
    let view = store.view(id, &machine).unwrap();
    let mut graph = view.graph.unwrap();
    assert_eq!(view.machine.unwrap().faults, []);
    graph.blocks[0].next = None;
    let view = store.draw(id, &machine, 0, graph.clone()).unwrap();
    assert_eq!(view.machine.unwrap().faults[0].code, "graph_open");
    assert_eq!(code(store.draw(id, &machine, 0, graph)), "circuit_changed");
    let back = store.back(id, &machine, true).unwrap();
    assert_eq!(back.machine.unwrap().faults, []);
    // The page has only the inputs of the drawing to change.
    let mut board = back.board;
    board.elements.clear();
    let view = store.change(id, &machine, back.revision, board).unwrap();
    assert_eq!((view.board.elements.len(), view.undo), (1, false));
}

/// AFDK has no RS flip-flops for them, and the person hears which ones they are.
#[test]
fn automata_with_rs_are_named_when_they_go_to_afdk() {
    let (store, id, main) = one();
    let first = store.add_graph(id, "Plain", None, None).unwrap();
    let mut graph = store.view(id, &first).unwrap().graph.unwrap();
    graph.trigger = Trigger::Rs;
    let rs = ["Lamp", "Door"].map(|n| store.add_graph(id, n, Some(graph.clone()), None).unwrap());
    let sent = |circuit: &str, whole: bool| {
        let board = store.view(id, circuit).unwrap().board;
        let body = json!({"project": id, "board": board, "whole": whole}).to_string();
        let sent = compguru_editor::ask(&store, "board_export", &body, &|| false).unwrap();
        serde_json::from_str::<Value>(&sent).unwrap()["turned"].clone()
    };
    let with = |all: &[&String]| {
        let own = |circuit: &&String| store.element(id, circuit).unwrap();
        let library: Vec<Own> = all.iter().map(own).collect();
        let placed = (0..).zip(&library).map(|(i, own)| Item {
            part: own.key.clone(),
            at: [10, 10 + 20 * i],
            ..Default::default()
        });
        let [x, y] = compguru_board::sheet::ends(&library[0].shape, [10, 10])
            .next()
            .unwrap();
        Board {
            elements: placed.collect(),
            names: vec![name("p", x, y)],
            library: library.clone(),
            ..Default::default()
        }
    };
    store
        .change(id, &main, 0, with(&[&first, &rs[0], &rs[1]]))
        .unwrap();
    let outer = store.add(id, "Outer", None).unwrap();
    store.change(id, &outer, 0, with(&[&main])).unwrap();
    for whole in [false, true] {
        assert_eq!(sent(&main, whole), json!(["Door", "Lamp"]));
        assert_eq!(sent(&outer, whole), json!(["Door", "Lamp"]));
        // The page knows what the circuit itself is called.
        assert_eq!(sent(&rs[0], whole), json!([""]));
        assert_eq!(sent(&first, whole), json!([]));
    }
}

#[test]
fn a_look_is_a_step_and_a_try_is_none() {
    let (store, id, half) = one();
    store.change(id, &half, 0, gate("and2")).unwrap();
    let face = |title: &str| Face {
        title: Some(title.into()),
        ..legs(&["b", "a", "y"])
    };
    let tried = store.try_look(id, &half, face("&&")).unwrap();
    assert_eq!(
        (&*tried.shape.title, &*tried.shape.left[0].label),
        ("&&", "b")
    );
    let view = store.view(id, &half).unwrap();
    assert_eq!((view.revision, view.title), (1, None));
    let view = store.look(id, &half, face("&&")).unwrap();
    assert_eq!((view.revision, view.title.as_deref()), (2, Some("&&")));
    // The name of the circuit says nothing new.
    assert_eq!(store.look(id, &half, face("Half")).unwrap().title, None);
    let back = store.back(id, &half, true).unwrap();
    assert_eq!(back.title.as_deref(), Some("&&"));
}

#[test]
fn a_file_is_one_project_and_a_copy_of_it_is_another() {
    let folder = Folder::new("files");
    let (store, id, circuit) = one();
    store.change(id, &circuit, 0, gate("and2")).unwrap();
    assert!(store.overview(id).unwrap().unsaved);
    assert_eq!(code(store.save(id, None, false)), "project_unnamed");
    let path = folder.0.join("adder.cg");
    store.save(id, Some(&path), false).unwrap();
    assert!(!store.overview(id).unwrap().unsaved);
    assert_eq!(store.open(&path).unwrap(), id);
    let copy = folder.0.join("copy.cg");
    std::fs::copy(&path, &copy).unwrap();
    let other = store.open(&copy).unwrap();
    assert_ne!(other, id);
    assert_eq!(code(store.save(id, Some(&copy), false)), "project_taken");
    // Nothing but the two files is left behind.
    assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 2);

    let view = store.view(id, &circuit).unwrap();
    let mut board = view.board;
    board.elements[0].part = "or2".into();
    store.change(id, &circuit, view.revision, board).unwrap();
    assert_eq!(code(store.close(id, false)), "project_unsaved");
    // Somebody else has written the file meanwhile.
    std::fs::write(&path, b"something else").unwrap();
    assert_eq!(code(store.save(id, None, false)), "project_changed");
    store.save(id, None, true).unwrap();
    store.close(id, false).unwrap();
    let again = store.open(&path).unwrap();
    let main = store.overview(again).unwrap().main;
    assert_eq!(
        store.view(again, &main).unwrap().board.elements[0].part,
        "or2"
    );
}

#[test]
fn unsaved_work_comes_back_after_the_program_has_ended() {
    let folder = Folder::new("copies");
    let copies = folder.0.join("copies");
    let path = folder.0.join("saved.cg");
    {
        let store = Store::new(Some(copies.clone()));
        let named = store.create("Named", "One").unwrap();
        store.save(named, Some(&path), false).unwrap();
        for id in [named, store.create("New", "One").unwrap()] {
            let circuit = store.overview(id).unwrap().main;
            store.change(id, &circuit, 0, gate("and2")).unwrap();
        }
        // This one is as it is in its file, so it needs no copy.
        let calm = store.create("Calm", "One").unwrap();
        store
            .save(calm, Some(&folder.0.join("calm.cg")), false)
            .unwrap();
        store.copy();
        // The program ends here without a word.
    }
    let store = Store::new(Some(copies.clone()));
    let mut all = store.list();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    let names: Vec<_> = all
        .iter()
        .map(|p| (&*p.name, p.unsaved, p.path.is_some()))
        .collect();
    assert_eq!(names, [("Named", true, true), ("New", true, false)]);
    for p in &all {
        assert_eq!(store.view(p.id, &p.main).unwrap().board.elements.len(), 1);
    }
    for p in &all {
        store.close(p.id, true).unwrap();
    }
    assert_eq!(std::fs::read_dir(&copies).unwrap().count(), 0);
    assert!(Store::new(Some(copies)).list().is_empty());
}

/// A generator that changes for a very long time.
#[test]
fn a_long_run_holds_up_nobody() {
    let (store, id, circuit) = one();
    let store = Arc::new(store);
    let mut board = gate("and2");
    board.elements.push(Item {
        part: "generator1".into(),
        at: [30, 10],
        waves: vec![[0.01, 0.01, 0.0]],
        ..Default::default()
    });
    board.time = 1e6;
    let body = serde_json::json!({"project": id, "board": board}).to_string();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let run = std::thread::spawn({
        let (store, stop) = (store.clone(), stop.clone());
        move || {
            compguru_editor::ask(&store, "board", &body, &|| {
                stop.load(std::sync::atomic::Ordering::Relaxed)
            })
        }
    });
    std::thread::sleep(Duration::from_millis(50));
    assert!(!run.is_finished());
    store.change(id, &circuit, 0, gate("or2")).unwrap();
    assert!(!run.is_finished());
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(run.join().unwrap().unwrap_err().code, "stopped");
}

#[test]
fn a_window_hears_of_a_change_in_another_one() {
    let (store, id, circuit) = one();
    let store = Arc::new(store);
    let seen = store.wait(u64::MAX, Duration::ZERO);
    let waiting = std::thread::spawn({
        let store = store.clone();
        move || store.wait(seen, Duration::from_secs(20))
    });
    store.change(id, &circuit, 0, gate("and2")).unwrap();
    assert!(waiting.join().unwrap() > seen);
}

/// Everything that comes with the program opens, works and is not changed by
/// that, whatever the language is.
#[test]
fn the_examples_open_and_work() {
    let store = Store::default();
    let call = |command: &str, body: Value| -> Value {
        let done = compguru_editor::ask(&store, command, &body.to_string(), &|| false);
        serde_json::from_str(&done.unwrap_or_else(|e| panic!("{command}: {e:?}"))).unwrap()
    };
    for language in ["en", "uk"] {
        let all = call("examples", json!({"language": language}));
        assert_eq!(all.as_array().unwrap().len(), 4);
        for example in all.as_array().unwrap() {
            let id = call(
                "example",
                json!({"name": example["key"], "language": language}),
            );
            let project = call("project", json!({"project": id}));
            assert_eq!(project["name"], example["name"]);
            assert_eq!(project["unsaved"], false);
            for circuit in project["circuits"].as_array().unwrap() {
                let name = circuit["name"].as_str().unwrap();
                let ukrainian = name.chars().any(|c| ('а'..='я').contains(&c));
                assert_eq!(ukrainian, language == "uk", "{name}");
                let view = call("circuit", json!({"project": id, "circuit": circuit["id"]}));
                assert_eq!(view["fresh"], json!([]), "{name}");
                let mut board = view["board"].clone();
                board["time"] = json!(150.0);
                let run = call("board", json!({"project": id, "board": board}));
                assert_eq!(run["problems"], json!([]), "{name}");
            }
        }
    }
}

#[test]
fn a_circuit_has_several_sets_of_inputs() {
    let store = Store::default();
    let id = store.create("P", "C").unwrap();
    let main = store.overview(id).unwrap().main;
    let press = |signal: &str| Press {
        at: 0.0,
        signal: signal.into(),
        value: false,
    };
    let signals = |board: &Board| -> String {
        let all = board.presses.iter().map(|p| p.signal.as_str());
        all.collect::<Vec<_>>().join(" ")
    };
    let mut board = store.view(id, &main).unwrap().board;
    board.elements.push(Item {
        part: "and2".into(),
        ..Default::default()
    });
    board.presses = vec![press("a")];
    let view = store.change(id, &main, 0, board).unwrap();
    assert_eq!((view.sets.len(), view.current), (1, 0));

    // A new one begins as the current one is, and then goes its own way.
    let mut view = store.add_set(id, &main, "second").unwrap();
    assert_eq!(
        (view.sets.as_slice(), view.current),
        (["".into(), "second".into()].as_slice(), 1)
    );
    assert_eq!(signals(&view.board), "a");
    view.board.presses.push(press("b"));
    store.change(id, &main, view.revision, view.board).unwrap();
    assert_eq!(signals(&store.choose_set(id, &main, 0).unwrap().board), "a");
    assert_eq!(
        signals(&store.choose_set(id, &main, 1).unwrap().board),
        "a b"
    );
    assert_eq!(
        store.choose_set(id, &main, 2).unwrap_err().code,
        "set_missing"
    );

    // Undo is for the drawing, and the sets stay.
    let view = store.back(id, &main, true).unwrap();
    assert!(view.board.elements.is_empty());
    assert_eq!((view.sets.len(), signals(&view.board).as_str()), (2, "a b"));

    // All of them are in the file.
    let other = store.take(&store.bytes(id).unwrap()).unwrap();
    let main = store.overview(other).unwrap().main;
    let view = store.rename_set(other, &main, 0, " first ").unwrap();
    assert_eq!(
        (view.sets.as_slice(), view.current),
        (["first".into(), "second".into()].as_slice(), 1)
    );
    let view = store.remove_set(other, &main, 1).unwrap();
    assert_eq!((view.current, signals(&view.board).as_str()), (0, "a"));
    assert_eq!(
        store.remove_set(other, &main, 0).unwrap_err().code,
        "set_missing"
    );
    assert_eq!(
        store.put_sets(other, &main, vec![]).unwrap_err().code,
        "set_missing"
    );
}

/// AFDK's automaton on a sheet, as its library brings it: R acts by 1, and the
/// blocks call the signals by numbers.
fn brought() -> Board {
    use compguru_afdk::file::{Block, Leg, Model, Params, Pin, Shape};
    let block = |kind, y, text: &str, links| Block {
        at: [10, y],
        kind,
        text: text.into(),
        links,
    };
    let pin = |name: &str, kind, width, leg| Pin {
        name: name.into(),
        kind,
        width,
        leg,
        shown: 1,
        inverted: 0,
    };
    let leg = |(i, label): (usize, &&str)| Leg {
        label: (*label).into(),
        row: i as u8 + 2,
        ..Default::default()
    };
    let side = |all: &[&str]| all.iter().enumerate().map(leg).collect();
    let model = Model::Automaton {
        flags: [1, 3, 2, 2],
        nodes: vec![
            block(1, 2, "", [2, 0]),
            block(3, 9, "Y2", [3, 0]),
            block(4, 16, "X1", [4, 2]),
            block(3, 23, "Y1,Y2", [5, 0]),
            block(2, 30, "", [1, 0]),
        ],
        wires: vec![],
        tables: Default::default(),
        size: [0, 0],
        depth: 0,
        cube: vec![],
        pins: vec![
            pin("X", 2, 2, 1),
            pin("Y", 4, 2, 5),
            pin("C", 2, 1, 3),
            pin("R", 2, 1, 4),
        ],
    };
    let own = Own {
        key: "afdk-1".into(),
        name: "Control".into(),
        shape: Shape {
            left: side(&["go", "stop", "CLK", "RES"]),
            right: side(&["load", "shift"]),
            fields: 2,
            column: 3,
            size: [10, 7],
            title: "FSM".into(),
            at: [1, 1],
            ..Default::default()
        },
        body: Body::Model(Box::new((model, Params::Automaton([1.0, 2.0])))),
        ..Default::default()
    };
    Board {
        elements: vec![Item {
            part: "afdk-1".into(),
            at: [20, 10],
            delays: vec![1.0, 3.0],
            ..Default::default()
        }],
        library: vec![own],
        ..Default::default()
    }
}

#[test]
fn an_automaton_of_afdk_becomes_a_circuit() {
    let store = Store::default();
    let id = store.create("P", "Sheet").unwrap();
    let main = store.overview(id).unwrap().main;
    let before = store.change(id, &main, 0, brought()).unwrap();
    assert_eq!(code(store.unfold(id, &main, "nobody")), "circuit_missing");
    let done = store
        .unfold(id, &main, &before.board.elements[0].id)
        .unwrap();
    // Both the graph and the element speak of the signals at the legs.
    let new = store.view(id, &done.id).unwrap();
    assert_eq!((&*new.name, new.title.as_deref()), ("Control", Some("FSM")));
    let graph = new.graph.unwrap();
    let texts: Vec<&str> = graph.blocks.iter().map(|b| &*b.text).collect();
    assert_eq!(texts, ["", "load", "stop", "shift, load", ""]);
    assert_eq!(graph.delays, [1.0, 3.0]);
    assert_eq!(new.machine.unwrap().faults, []);
    let item = &done.view.board.elements[0];
    assert_eq!(
        (item.at, &*item.part),
        ([20, 10], &*format!("here/{}", done.id))
    );
    // R still acts by 1, and nothing says the opposite on the sheet.
    assert_eq!((&item.inverted[..], item.delays.len()), (&[4][..], 0));
    let names = |own: &Own| -> Vec<String> {
        let legs = own.shape.left.iter().chain(&own.shape.right);
        legs.map(|l| l.label.clone()).collect()
    };
    let there = done.view.board.library.last().unwrap();
    assert_eq!(names(there), ["go", "stop", "C", "R", "load", "shift"]);
    // `go` is asked nowhere, so nothing is left of it but the line.
    let now = &done.view.fresh[0];
    assert_eq!(names(now), ["stop", "C", "R", "load", "shift"]);
    // One step back, and the element of AFDK is there again.
    let back = store.back(id, &main, true).unwrap();
    assert_eq!(back.board, before.board);
}

/// Others stay as they are: those with other delays, and those that have the
/// automaton inside.
#[test]
fn only_elements_like_the_chosen_one_become_a_circuit() {
    let store = Store::default();
    let id = store.create("P", "Sheet").unwrap();
    let main = store.overview(id).unwrap().main;
    let mut board = brought();
    for (i, delays) in [vec![1.0, 3.0], vec![1.0, 30.0]].into_iter().enumerate() {
        let mut item = board.elements[0].clone();
        (item.at, item.delays) = ([20, 30 + 20 * i as i32], delays);
        board.elements.push(item);
    }
    let before = store.change(id, &main, 0, board).unwrap();
    let done = store
        .unfold(id, &main, &before.board.elements[1].id)
        .unwrap();
    let parts: Vec<_> = done
        .view
        .board
        .elements
        .iter()
        .map(|e| e.part.starts_with("here/"))
        .collect();
    assert_eq!(parts, [true, true, false]);
    assert!(done.view.board.library.iter().any(|o| o.key == "afdk-1"));
}

/// What a stranger's library has too much of is cut, and the project still opens.
#[test]
fn an_automaton_with_an_odd_look_becomes_a_circuit() {
    let store = Store::default();
    let id = store.create("P", "Sheet").unwrap();
    let main = store.overview(id).unwrap().main;
    let mut board = brought();
    let own = &mut board.library[0];
    own.folder = ["", "A", &"x".repeat(300), "B", "C", "D", "E", "F", "G", "H"]
        .map(Into::into)
        .into();
    own.note = "n".repeat(400);
    own.shape.size = [0, 5000];
    own.shape.column = -3;
    own.shape.left_lines = vec![("s".repeat(90), 1)];
    own.shape.left[2].slash = 1;
    let before = store.change(id, &main, 0, board).unwrap();
    let done = store
        .unfold(id, &main, &before.board.elements[0].id)
        .unwrap();
    let new = store.view(id, &done.id).unwrap();
    assert!(new.legs[2].look.slash && new.legs[3].look.circle);
    let bytes = store.bytes(id).unwrap();
    store.take(&bytes).unwrap();
}

/// Undo of a graph leaves what the inputs do, and the legs that others use.
#[test]
fn undo_of_a_graph_keeps_presses_and_legs() {
    let store = Store::default();
    let id = store.create("P", "Sheet").unwrap();
    let machine = store.add_graph(id, "Machine", None, None).unwrap();
    let view = store.view(id, &machine).unwrap();
    let mut graph = view.graph.unwrap();
    let end = graph.blocks[1].id.clone();
    let condition = |id: &str, text: &str, to: &str| compguru_board::graph::Block {
        id: id.into(),
        is: compguru_board::graph::Kind::Condition,
        text: text.into(),
        next: Some(to.into()),
        other: Some(to.into()),
        ..Default::default()
    };
    graph.blocks[0].next = Some("c1".into());
    graph.blocks.push(condition("c1", "X1", &end));
    store.draw(id, &machine, 0, graph.clone()).unwrap();
    graph.blocks[2] = condition("c1", "X1", "c2");
    graph.blocks.push(condition("c2", "X2", &end));
    let view = store.draw(id, &machine, 1, graph).unwrap();
    let mut board = view.board;
    let press = |signal: &str| Press {
        at: 5.0,
        signal: signal.into(),
        value: false,
    };
    board.presses = vec![press("X1"), press("X2")];
    store.change(id, &machine, view.revision, board).unwrap();
    let legs = store.element(id, &machine).unwrap().legs;
    assert_eq!(legs.len(), 4);
    let back = store.back(id, &machine, true).unwrap();
    // C has not got what X2 did, whose row it has now.
    assert_eq!(back.board.presses, [press("X1"), press("X2")]);
    let ids: Vec<_> = back.legs.iter().map(|l| l.id.clone()).collect();
    assert_eq!(ids, legs);
}

/// A press is no step, also beside an element of which something is said.
#[test]
fn a_press_beside_an_element_with_a_note_keeps_redo() {
    let store = Store::default();
    let id = store.create("P", "Sheet").unwrap();
    let main = store.overview(id).unwrap().main;
    let part = store.add(id, "Part", Some(gate("and2"))).unwrap();
    let face = Face {
        note: "It is said".into(),
        ..legs(&["a", "b", "y"])
    };
    store.look(id, &part, face).unwrap();
    let own = store.element(id, &part).unwrap();
    let item = Item {
        part: own.key.clone(),
        at: [30, 30],
        ..Default::default()
    };
    let board = Board {
        elements: vec![item.clone()],
        library: vec![own],
        names: vec![name("p", 29, 31)],
        ..Default::default()
    };
    let first = store.change(id, &main, 0, board).unwrap();
    let mut more = first.board.clone();
    more.names.push(name("q", 29, 32));
    store.change(id, &main, first.revision, more).unwrap();
    let back = store.back(id, &main, true).unwrap();
    assert!(back.redo);
    let mut board = back.board;
    board.presses = vec![Press {
        at: 5.0,
        signal: "p".into(),
        value: false,
    }];
    assert!(store.change(id, &main, back.revision, board).unwrap().redo);
}
