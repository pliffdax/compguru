//! Libraries of an open project: taken in, updated, undone and given away.
use compguru_board::doc::{Board, Item, Name};
use compguru_editor::{Store, Taken};
use compguru_project::Face;
use serde_json::{Value, json};
use std::time::Duration;

fn name(name: &str, at: [i32; 2]) -> Name {
    Name {
        name: name.into(),
        at,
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
        names: vec![name("a", [9, 11]), name("b", [9, 12]), name("y", [16, 11])],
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

/// The workshop of the author and the number of the library there.
struct Author {
    store: Store,
    id: u32,
    gate: String,
}

impl Author {
    fn new() -> Self {
        let store = Store::default();
        let id = store.create("Gates", "Gate").unwrap();
        let gate_id = store.overview(id).unwrap().main;
        store.change(id, &gate_id, 0, gate("and2")).unwrap();
        Self {
            store,
            id,
            gate: gate_id,
        }
    }

    fn file(&self) -> Vec<u8> {
        self.store.bytes(self.id).unwrap()
    }

    fn change(&self, act: impl FnOnce(&mut Board)) {
        let view = self.store.view(self.id, &self.gate).unwrap();
        let mut board = view.board;
        act(&mut board);
        self.store
            .change(self.id, &self.gate, view.revision, board)
            .unwrap();
    }

    fn key(&self) -> String {
        format!("library/{}/{}", self.gate, self.gate)
    }
}

/// The element of the library alone on a sheet, with names at its legs.
fn placed(store: &Store, id: u32, key: &str) -> Board {
    let own = store.element(id, key).unwrap();
    let ends = compguru_board::sheet::ends(&own.shape, [10, 10]);
    Board {
        elements: vec![Item {
            part: own.key.clone(),
            at: [10, 10],
            ..Default::default()
        }],
        names: ends
            .zip(["p", "q", "r"])
            .map(|(at, n)| name(n, at))
            .collect(),
        library: vec![own],
        ..Default::default()
    }
}

/// A project with the library and two circuits that use it.
fn using(author: &Author) -> (Store, u32, [String; 2]) {
    let store = Store::default();
    let id = store.create("P", "One").unwrap();
    let taken = store.take_library(id, &author.file(), false).unwrap();
    assert_eq!(
        taken,
        Taken::Added {
            name: "Gates".into()
        }
    );
    let one = store.overview(id).unwrap().main;
    let board = placed(&store, id, &author.key());
    store.change(id, &one, 0, board.clone()).unwrap();
    let two = store.add(id, "Two", None).unwrap();
    store.change(id, &two, 0, board).unwrap();
    (store, id, [one, two])
}

fn rows(store: &Store, id: u32, circuit: &str) -> Value {
    let board = store.view(id, circuit).unwrap().board;
    let body = json!({"project": id, "board": board}).to_string();
    let table = compguru_editor::ask(store, "board_table", &body, &|| false).unwrap();
    serde_json::from_str::<Value>(&table).unwrap()["rows"].clone()
}

fn and() -> Value {
    json!(["000", "010", "100", "111"])
}
fn or() -> Value {
    json!(["000", "011", "101", "111"])
}

#[test]
fn a_library_is_made_packed_taken_and_updated() {
    let author = Author::new();
    let (store, id, [one, two]) = using(&author);
    let shelf = &store.overview(id).unwrap().libraries[0];
    assert_eq!((&*shelf.name, &shelf.version), ("Gates", &None));
    assert_eq!(shelf.elements[0].key, author.key());
    assert_eq!(rows(&store, id, &one), and());
    assert_eq!(
        store.take_library(id, &author.file(), false).unwrap(),
        Taken::Same {
            name: "Gates".into()
        }
    );

    author.change(|b| b.elements[0].part = "or2".into());
    let offer = store.take_library(id, &author.file(), false).unwrap();
    let Taken::Offer { changes, older, .. } = offer else {
        panic!("{offer:?}")
    };
    assert_eq!((changes.len(), older), (1, false));
    assert_eq!(changes[0].users, ["One", "Two"]);
    // Nothing has changed yet.
    assert_eq!(rows(&store, id, &one), and());
    let done = store.take_library(id, &author.file(), true).unwrap();
    assert_eq!(
        done,
        Taken::Updated {
            name: "Gates".into(),
            used: true
        }
    );
    assert_eq!(rows(&store, id, &one), or());

    // Undo in one circuit is undo in the project, and so is the way back.
    let seen = store.overview(id).unwrap().circuits[1].revision;
    let view = store.back(id, &one, true).unwrap();
    assert!(view.redo);
    for circuit in [&one, &two] {
        assert_eq!(rows(&store, id, circuit), and());
    }
    assert!(store.overview(id).unwrap().circuits[1].revision > seen);
    store.back(id, &two, false).unwrap();
    for circuit in [&one, &two] {
        assert_eq!(rows(&store, id, circuit), or());
    }
    // It goes on being one step for each.
    store.back(id, &two, true).unwrap();
    store.back(id, &two, true).unwrap();
    assert!(store.view(id, &two).unwrap().board.elements.is_empty());
    assert_eq!(rows(&store, id, &one), and());
    // It comes back out of the file.
    let again = store.take(&store.bytes(id).unwrap()).unwrap();
    assert_eq!(rows(&store, again, &one), and());
}

#[test]
fn work_after_an_update_is_not_lost_by_its_undo() {
    let author = Author::new();
    let (store, id, [one, two]) = using(&author);
    author.change(|b| b.elements[0].part = "or2".into());
    store.take_library(id, &author.file(), true).unwrap();
    let view = store.view(id, &two).unwrap();
    let mut board = view.board;
    board.names[2].name = "sum".into();
    store.change(id, &two, view.revision, board).unwrap();
    store.back(id, &one, true).unwrap();
    assert_eq!(rows(&store, id, &two), and());
    let now = store.view(id, &two).unwrap();
    assert_eq!(now.board.names[2].name, "sum");
    // Its own steps go back as always, and the library stays the old one.
    for _ in 0..2 {
        store.back(id, &two, true).unwrap();
        assert_eq!(rows(&store, id, &two), and());
    }
}

#[test]
fn a_leg_that_goes_or_comes_is_told_and_the_others_keep_their_lines() {
    let author = Author::new();
    let (store, id, [one, _]) = using(&author);
    // `b` goes, and `c` comes before `a`.
    author.change(|b| {
        b.names[1].name = "c".into();
        b.names[1].at = [9, 31];
        b.names.push(name("c", [9, 12]));
    });
    let face = legs(&["c", "a", "y"]);
    author.store.look(author.id, &author.gate, face).unwrap();
    let Taken::Offer { changes, .. } = store.take_library(id, &author.file(), false).unwrap()
    else {
        panic!("an offer")
    };
    assert_eq!(
        (&changes[0].lost[..], &changes[0].come[..]),
        (&["b".into()][..], &["c".into()][..])
    );
    store.take_library(id, &author.file(), true).unwrap();
    let view = store.view(id, &one).unwrap();
    let old = &view.board.library[0];
    let now = &view.fresh[0];
    assert_eq!((&now.legs[1], &now.legs[2]), (&old.legs[0], &old.legs[2]));
    // The page lays the lines anew. That is no step, or undo would never get
    // past it.
    let mut board = view.board.clone();
    board.library = view.fresh.clone();
    let laid = store.lay(id, &one, view.revision, board).unwrap();
    assert!(laid.fresh.is_empty());
    let back = store.back(id, &one, true).unwrap();
    assert_eq!(back.board.library[0].legs, old.legs);
    assert!(back.fresh.is_empty() && back.redo);
    assert_eq!(rows(&store, id, &one), and());
}

/// The same for a circuit of the project itself: undo goes on past the moment
/// when the lines were laid anew.
#[test]
fn laying_lines_anew_is_no_step() {
    let author = Author::new();
    let Author { store, id, gate } = &author;
    let user = store.add(*id, "User", None).unwrap();
    store
        .change(*id, &user, 0, placed(store, *id, gate))
        .unwrap();
    store.look(*id, gate, legs(&["b", "a", "y"])).unwrap();
    let view = store.view(*id, &user).unwrap();
    let mut board = view.board;
    board.library = view.fresh;
    store.lay(*id, &user, view.revision, board).unwrap();
    let back = store.back(*id, &user, true).unwrap();
    assert!(back.board.elements.is_empty() && !back.undo);
}

#[test]
fn a_library_in_use_stays_and_an_undone_step_finds_it() {
    let author = Author::new();
    let (store, id, [one, two]) = using(&author);
    let refused = store.drop_library(id, &author.gate).unwrap_err();
    assert_eq!(
        (refused.code, &*refused.field),
        ("library_used", "One, Two")
    );
    store.remove(id, &two).unwrap();
    let view = store.view(id, &one).unwrap();
    store
        .change(id, &one, view.revision, Board::default())
        .unwrap();
    store.drop_library(id, &author.gate).unwrap();
    assert_eq!(
        code(store.drop_library(id, &author.gate)),
        "library_missing"
    );
    assert!(store.overview(id).unwrap().libraries.is_empty());
    store.back(id, &one, true).unwrap();
    assert_eq!(rows(&store, id, &one), and());
    assert_eq!(store.overview(id).unwrap().libraries.len(), 1);
}

#[test]
fn a_version_is_what_it_was_when_it_was_given() {
    let author = Author::new();
    let give = |version: &str| author.store.give(author.id, version, " Author ", "MIT");
    let label = || author.store.overview(author.id).unwrap().given.unwrap();
    assert_eq!(code(give("one")), "version_wrong");
    let first = give("1.0.0").unwrap();
    assert_eq!((&*label().version, &*label().author), ("1.0.0", "Author"));
    // Again as it is, for one more person.
    assert_eq!(give("1.0.0").unwrap(), first);

    let store = Store::default();
    let id = store.create("P", "One").unwrap();
    store.take_library(id, &first, false).unwrap();
    let shelf = store.overview(id).unwrap().libraries.remove(0);
    assert_eq!(
        (shelf.version.as_deref(), &*shelf.author, &*shelf.licence),
        (Some("1.0.0"), "Author", "MIT")
    );

    author.change(|b| b.elements[0].part = "or2".into());
    assert_eq!(label().version, "1.0.1");
    // The author tries it before giving it away.
    let draft = store.take_library(id, &author.file(), false).unwrap();
    assert!(
        matches!(
            draft,
            Taken::Offer {
                versions: [Some(_), None],
                ..
            }
        ),
        "{draft:?}"
    );
    for version in ["1.0.0", "0.9.9"] {
        assert_eq!(code(give(version)), "version_old");
    }
    let second = give("1.1.0").unwrap();
    // Somebody gives out something else under the same number.
    let twin = Store::default();
    let copy = twin.take(&first).unwrap();
    let view = twin.view(copy, &author.gate).unwrap();
    let mut board = view.board;
    board.elements[0].part = "xor2".into();
    twin.change(copy, &author.gate, view.revision, board)
        .unwrap();
    let fake = twin.give(copy, "1.1.0", "", "").unwrap();
    store.take_library(id, &second, true).unwrap();
    let refused = store.take_library(id, &fake, true).unwrap_err();
    assert_eq!(
        (refused.code, &*refused.field),
        ("library_version", "Gates 1.1.0")
    );
    // The older one can come back, and is called so.
    let old = store.take_library(id, &first, false).unwrap();
    assert!(matches!(old, Taken::Offer { older: true, .. }));
}

#[test]
fn the_inside_of_a_library_is_seen_and_not_changed() {
    let author = Author::new();
    let (store, id, [one, _]) = using(&author);
    let view = store.view(id, &author.key()).unwrap();
    assert_eq!(view.board.elements[0].part, "and2");
    assert_eq!(rows(&store, id, &author.key()), and());
    let board = gate("or2");
    let key = author.key();
    assert_eq!(
        code(store.change(id, &key, 0, board.clone())),
        "library_closed"
    );
    assert_eq!(code(store.back(id, &key, true)), "library_closed");
    assert_eq!(code(store.look(id, &key, legs(&[]))), "library_closed");
    assert_eq!(code(store.add_set(id, &key, "")), "library_closed");
    assert_eq!(code(store.rename(id, Some(&key), "x")), "library_closed");
    assert_eq!(code(store.view(id, "library/none/none")), "circuit_missing");
    assert_eq!(rows(&store, id, &one), and());
}

#[test]
fn elements_of_a_library_are_copied_where_the_library_is() {
    let author = Author::new();
    let (store, id, [one, _]) = using(&author);
    let board = store.view(id, &one).unwrap().board;
    store.copied(id, board).unwrap();
    assert!(store.pasted(id).unwrap().is_some());
    let other = store.create("Q", "One").unwrap();
    assert_eq!(code(store.pasted(other)), "clip_library");
    store.take_library(other, &author.file(), false).unwrap();
    assert!(store.pasted(other).unwrap().is_some());
}

#[test]
fn a_project_is_no_library_of_itself_or_without_elements() {
    let author = Author::new();
    let (store, id) = (&author.store, author.id);
    assert_eq!(
        code(store.take_library(id, &author.file(), false)),
        "library_itself"
    );
    let empty = store.create("Empty", "One").unwrap();
    let bytes = store.bytes(empty).unwrap();
    assert_eq!(code(store.take_library(id, &bytes, false)), "library_empty");
    assert_eq!(code(store.give(empty, "1.0.0", "", "")), "library_empty");
    assert_eq!(
        code(store.take_library(id, b"nothing", false)),
        "project_foreign"
    );
    let example = compguru_editor::ask(store, "example", r#"{"name":"adder"}"#, &|| false);
    let example: u32 = example.unwrap().parse().unwrap();
    store
        .take_library(id, &store.bytes(example).unwrap(), false)
        .unwrap();
    let shelf = &store.overview(id).unwrap().libraries[0];
    assert_eq!(shelf.elements.len(), 3);
}

#[test]
fn unsaved_work_with_a_library_comes_back() {
    let folder = std::env::temp_dir().join(format!("compguru-shelf-{}", std::process::id()));
    let author = Author::new();
    {
        let store = Store::new(Some(folder.clone()));
        let id = store.create("P", "One").unwrap();
        store.take_library(id, &author.file(), false).unwrap();
        let one = store.overview(id).unwrap().main;
        store
            .change(id, &one, 0, placed(&store, id, &author.key()))
            .unwrap();
        let seen = store.wait(u64::MAX, Duration::ZERO);
        store.copy();
        assert_eq!(store.wait(u64::MAX, Duration::ZERO), seen);
    }
    let store = Store::new(Some(folder.clone()));
    let all = store.list();
    let same = rows(&store, all[0].id, &all[0].main);
    std::fs::remove_dir_all(folder).unwrap();
    assert_eq!(same, and());
}

/// AFDK gets the elements of a library as those of the project: as gates, or in
/// a library of its own.
#[test]
fn a_circuit_with_a_library_goes_to_afdk() {
    let author = Author::new();
    let (store, id, [one, _]) = using(&author);
    let board = store.view(id, &one).unwrap().board;
    for whole in [false, true] {
        let body = json!({"project": id, "board": board, "whole": whole}).to_string();
        let sent = compguru_editor::ask(&store, "board_export", &body, &|| false).unwrap();
        let sent: Value = serde_json::from_str(&sent).unwrap();
        assert_eq!(sent["library"].is_null(), !whole);
        let body = json!({"data": sent["project"]}).to_string();
        let back = compguru_editor::call("board_import", &body, &|| false).unwrap();
        let mut back = serde_json::from_str::<Value>(&back).unwrap()["board"].clone();
        if whole {
            let body = json!({"data": sent["library"]}).to_string();
            let own = compguru_editor::call("board_import", &body, &|| false).unwrap();
            let own: Value = serde_json::from_str(&own).unwrap();
            let all = back["library"].as_array_mut().unwrap();
            all.extend(own["library"].as_array().unwrap().iter().cloned());
        }
        back["table"] = json!(["p", "q", "r"]);
        let body = json!({"board": back}).to_string();
        let table = compguru_editor::call("board_table", &body, &|| false).unwrap();
        let table: Value = serde_json::from_str(&table).unwrap();
        assert_eq!(table["rows"], and(), "whole: {whole}");
    }
}
