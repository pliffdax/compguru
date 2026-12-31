//! Projects as libraries of others: what is kept in the file, and what a file
//! of a stranger may not do.
use compguru_board::{
    doc::{Board, Item, Name},
    run,
};
use compguru_project::{
    Circuit, Face, Given, LIBRARY, Project, read, read_files, read_folder, write, write_folder,
};
use std::{
    io::{Cursor, Read, Write},
    sync::Arc,
};

fn legs(names: &[&str]) -> Face {
    let legs = names.iter().map(|&n| (n.into(), Default::default()));
    Face {
        legs: legs.collect(),
        ..Default::default()
    }
}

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

/// `y` of `a` and `b`.
fn gate(part: &str) -> Board {
    Board {
        elements: vec![item(part, [10, 10])],
        names: vec![name("a", [9, 11]), name("b", [9, 12]), name("y", [16, 11])],
        ..Default::default()
    }
}

/// The element alone on a sheet with a name at each of its legs.
fn around(project: &Project, circuit: &str, names: &[&str]) -> Board {
    let own = project.element(circuit).unwrap();
    let ends = compguru_board::sheet::ends(&own.shape, [10, 10]);
    Board {
        elements: vec![item(&own.key, [10, 10])],
        names: ends.zip(names).map(|(at, n)| name(n, at)).collect(),
        library: vec![own],
        ..Default::default()
    }
}

/// A project with one circuit around a gate, ready to be a library.
fn library(called: &str, part: &str) -> Project {
    let mut project = Project::new(called, "Gate");
    let main = project.main.clone();
    project.get_mut(&main).unwrap().change(gate(part));
    project.give_all_legs().unwrap();
    project
}

/// A project whose only circuit has the main one of `library` inside.
fn user(called: &str, library: &Project) -> Project {
    let mut project = Project::new(called, "User");
    project.put_library(Arc::new(library.clone())).unwrap();
    let main = project.main.clone();
    let board = around(&project, &key(library), &["p", "q", "r"]);
    project.get_mut(&main).unwrap().change(board);
    project.give_all_legs().unwrap();
    project
}

fn key(library: &Project) -> String {
    format!("{LIBRARY}{}/{}", library.id, library.main)
}

fn rows(project: &Project, circuit: &str) -> Vec<String> {
    let board = project.seen(circuit).unwrap().board;
    let table = run::table(&project.filled(&board).unwrap(), &|| false).unwrap();
    assert_eq!(table.problems, []);
    table.rows
}

const AND: [&str; 4] = ["000", "010", "100", "111"];
const OR: [&str; 4] = ["000", "011", "101", "111"];

#[test]
fn a_project_with_a_library_is_one_file() {
    let project = user("P", &library("L", "and2"));
    assert_eq!(rows(&project, &project.main), AND);
    let bytes = write(&project).unwrap();
    let back = read(&bytes).unwrap();
    assert_eq!(back, project);
    assert_eq!(write(&back).unwrap(), bytes);
    assert_eq!(rows(&back, &back.main), AND);

    let folder = std::env::temp_dir().join(format!("compguru-library-{}", std::process::id()));
    write_folder(&project, &folder).unwrap();
    let same = read_folder(&folder);
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(same.unwrap(), project);
}

/// Two libraries of the same name with elements of the same name, and each of
/// them has its own version of a third one.
#[test]
fn two_versions_of_a_third_library_work_side_by_side() {
    let first = library("Gates", "and2");
    let mut second = first.clone();
    second.get_mut(&first.main).unwrap().change(gate("or2"));
    let (a, b) = (user("Same", &first), user("Same", &second));
    let mut project = Project::new("P", "One");
    for l in [&a, &b] {
        project.put_library(Arc::new(l.clone())).unwrap();
    }
    for (l, want) in [(&a, AND), (&b, OR)] {
        let mut circuit = Circuit::new("C");
        circuit.change(around(&project, &key(l), &["x", "y", "z"]));
        let id = project.add(circuit);
        assert_eq!(rows(&project, &id), want);
    }
    // Both on one sheet as well.
    let mut both = around(&project, &key(&a), &["x", "y", "z"]);
    let other = around(&project, &key(&b), &["x", "y", "w"]);
    both.elements.extend(
        other
            .elements
            .into_iter()
            .map(|e| Item { at: [10, 40], ..e }),
    );
    both.names.extend(other.names.into_iter().map(|n| Name {
        at: [n.at[0], n.at[1] + 30],
        ..n
    }));
    both.library.extend(other.library);
    both.table = ["x", "y", "z", "w"].map(String::from).into();
    let id = project.add(Circuit::new("Both"));
    project.get_mut(&id).unwrap().change(both);
    let back = read(&write(&project).unwrap()).unwrap();
    assert_eq!(rows(&back, &id), ["0000", "0101", "1001", "1111"]);
    // The inside of a library is seen with the library that lies in it.
    let inside = back.seen(&key(&a)).unwrap().board;
    let deep = format!("{LIBRARY}{}/{}", a.id, key(&first));
    assert_eq!(inside.elements[0].part, deep);
    assert_eq!(rows(&back, &key(&a)), AND);
    assert_eq!(rows(&back, &deep), AND);
}

#[test]
fn a_file_without_libraries_is_as_before() {
    let project = library("L", "and2");
    let text = |p: &Project| {
        let bytes = write(p).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut text = String::new();
        zip.by_index(0).unwrap().read_to_string(&mut text).unwrap();
        text
    };
    assert!(text(&project).contains("\"format\": 2"));
    assert!(!text(&project).contains("\"id\": "));
    let user = user("P", &project);
    assert!(text(&user).contains("\"format\": 3"));
    // The ID stays when the circuit that it came from goes.
    let mut other = project.clone();
    other.add(Circuit::new("Second"));
    other.circuits.remove(0);
    other.main = other.circuits[0].0.clone();
    assert_eq!(read(&write(&other).unwrap()).unwrap().id, project.id);
    let mut given = project;
    given.given = Some(Given {
        version: "1.2.0".parse().unwrap(),
        author: "Somebody".into(),
        licence: "MIT".into(),
        draft: true,
    });
    assert_eq!(read(&write(&given).unwrap()).unwrap(), given);
}

/// Nobody has used the circuit yet, so its file says nothing of legs. Every
/// copy of it gives them the same IDs, or an update would tear the lines off.
#[test]
fn legs_have_the_same_ids_in_every_copy() {
    let mut project = Project::new("L", "Gate");
    let main = project.main.clone();
    project.get_mut(&main).unwrap().change(gate("and2"));
    let mut copy = read(&write(&project).unwrap()).unwrap();
    copy.give_all_legs().unwrap();
    // The author chooses them later, in another order.
    let circuit = project.get_mut(&main).unwrap();
    circuit.put_face(&main, legs(&["b", "a", "y"]));
    let ids = |p: &Project| {
        let mut all: Vec<_> = p.get(&main).unwrap().legs.clone();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        all
    };
    assert_eq!(ids(&copy), ids(&project));
    // One that takes the old name of another is a new one.
    let circuit = project.get_mut(&main).unwrap();
    circuit.legs[1].name = "c".into();
    circuit.put_face(&main, legs(&["a", "b", "c", "y"]));
    let mut all: Vec<_> = circuit.legs.iter().map(|l| &l.id).collect();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 4);
}

#[test]
fn an_update_says_what_it_changes_here() {
    let old = library("L", "and2");
    let project = user("P", &old);
    let changes = |change: &dyn Fn(&mut Project)| {
        let mut new = old.clone();
        change(&mut new);
        project.differences(&new)
    };
    assert_eq!(changes(&|_| {}), []);
    // A new name of the library, or an element that is not in use.
    assert_eq!(changes(&|p| p.name = "M".into()), []);
    assert_eq!(changes(&|p| drop(p.add(Circuit::new("N")))), []);
    let works = changes(&|p| p.circuits[0].1.change(gate("or2")));
    assert_eq!(works.len(), 1);
    assert_eq!((works[0].gone, works[0].lost.len()), (false, 0));
    let legs = changes(&|p| {
        let id = p.main.clone();
        let mut board = gate("and2");
        board.names[1].name = "c".into();
        board.names[1].at = [9, 30];
        let circuit = p.get_mut(&id).unwrap();
        circuit.change(board);
        circuit.put_face(&id, legs(&["a", "c", "y"]));
    });
    assert_eq!(
        (&legs[0].lost[..], &legs[0].come[..]),
        (&["b".into()][..], &["c".into()][..])
    );
    assert_eq!(legs[0].users, ["User"]);
    let gone = changes(&|p| {
        let other = p.add(Circuit::new("N"));
        p.circuits.remove(0);
        p.main = other;
    });
    assert!(gone[0].gone && gone[0].name == "Gate");
}

/// An element whose circuit is gone is unknown, whatever its name says.
#[test]
fn an_element_that_is_gone_does_nothing() {
    let mut project = user("P", &library("L", "and2"));
    let main = project.main.clone();
    let mut board = project.get(&main).unwrap().board.clone();
    let shape = &mut board.library[0].shape;
    shape.title = "&".into();
    shape.left.iter_mut().for_each(|l| l.label.clear());
    project.get_mut(&main).unwrap().change(board);
    project.libraries.clear();
    let board = project.filled(&project.get(&main).unwrap().board).unwrap();
    let run = run::run(&board, &|| false).unwrap();
    assert_eq!(run.problems[0].code, "unknown_element");
}

/// The files of a packed project, changed by a person who means no good.
fn packed(project: &Project, change: impl Fn(&mut Vec<(String, String)>)) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(write(project).unwrap())).unwrap();
    let mut files = vec![];
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).unwrap();
        let mut text = String::new();
        file.read_to_string(&mut text).unwrap();
        files.push((file.name().unwrap().into_owned(), text));
    }
    change(&mut files);
    let mut out = zip::ZipWriter::new(Cursor::new(vec![]));
    for (name, text) in files {
        let options = zip::write::SimpleFileOptions::default();
        out.start_file(name, options).unwrap();
        out.write_all(text.as_bytes()).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn a_strange_library_gets_a_message() {
    let inner = library("L", "and2");
    let project = user("P", &inner);
    let own = format!("libraries/{}/compguru.json", inner.id);
    let code = |file: &str, from: &str, to: &str| {
        let bytes = packed(&project, |files| {
            let (_, text) = files.iter_mut().find(|f| f.0.ends_with(file)).unwrap();
            assert!(text.contains(from), "{file} has no {from}");
            *text = text.replacen(from, to, 1);
        });
        read(&bytes).map_or_else(|e| e.code, |_| "fine")
    };
    let outer = "compguru.json";
    let id = format!("\"{}\"", inner.id);
    for (file, from, to, wanted) in [
        (outer, &*id, "\"nothing\"", "project_damaged"),
        (outer, &*id, "\"../../etc\"", "project_damaged"),
        (outer, &*id, &format!("{id}, {id}"), "project_damaged"),
        (outer, "\"format\": 3", "\"format\": 6", "project_newer"),
        (&*own, "\"format\": 2", "\"format\": 9", "project_newer"),
        (&*own, "\"format\": 2", "\"format\": 0", "project_newer"),
        (
            &*own,
            "\"format\": 2",
            "\"new\": 1, \"format\": 2",
            "project_damaged",
        ),
        (
            &*own,
            "\"kind\"",
            "\"id\": \"other\", \"kind\"",
            "project_damaged",
        ),
        (
            &*own,
            "\"kind\"",
            "\"version\": \"1.x\", \"kind\"",
            "project_damaged",
        ),
        (&*own, "\"main\": \"", "\"main\": \"x", "project_damaged"),
        (
            "user.json",
            "\"use\":\"library/",
            "\"use\":\"library/x/library/",
            "project_element",
        ),
        (
            "user.json",
            "\"use\":\"library/",
            "\"use\":\"library/../",
            "project_element",
        ),
        ("user.json", "\"size\":[", "\"size\":[-9", "project_damaged"),
    ] {
        assert_eq!(code(file, from, to), wanted, "{file}: {to}");
    }
    let long = "x".repeat(1001);
    let name = code(&own, "\"name\": \"", &format!("\"name\": \"{long}"));
    assert_eq!(name, "project_damaged");
    // Without the files of the library.
    let bytes = packed(&project, |f| f.retain(|f| !f.0.starts_with("libraries/")));
    assert_eq!(read(&bytes).unwrap_err().code, "project_damaged");
    // An element that the library does not have opens, and is unknown.
    let ok = code(
        "user.json",
        &format!("{}\",\"at\"", inner.main),
        "nothing\",\"at\"",
    );
    assert_eq!(ok, "fine");
}

/// Every file of the project, cut and turned at many places: the answer is a
/// project or a message, and never the end of the program.
#[test]
fn a_damaged_file_never_ends_the_program() {
    let project = user("Q", &user("P", &library("L", "and2")));
    let bytes = write(&project).unwrap();
    for i in (0..bytes.len()).step_by(7) {
        let _ = read(&bytes[..i]);
        let mut turned = bytes.clone();
        turned[i] ^= 0x55;
        let _ = read(&turned);
    }
    // The same inside of the packed texts.
    let mut count = 0;
    let texts = std::cell::RefCell::new(vec![]);
    packed(&project, |files| *texts.borrow_mut() = files.clone());
    let texts = texts.into_inner();
    for (n, (_, text)) in texts.iter().enumerate() {
        for i in (0..text.len()).step_by(5) {
            for sign in *b"9\"]-" {
                let mut bytes = text.clone().into_bytes();
                bytes[i] = sign;
                let Ok(changed) = String::from_utf8(bytes) else {
                    continue;
                };
                let mut files = texts.clone();
                files[n].1 = changed;
                if let Ok(p) = read_files(files) {
                    for (id, circuit) in &p.circuits {
                        let _ = p.shown(id);
                        let _ = p.filled(&circuit.board);
                    }
                }
                count += 1;
            }
        }
    }
    assert!(count > 1000, "{count}");
}

#[test]
fn libraries_do_not_go_round_or_down_without_end() {
    let a = library("A", "and2");
    let b = user("B", &a);
    // A may not take what has A inside, however deep.
    let c = user("C", &b);
    let mut again = a.clone();
    assert_eq!(
        again.put_library(Arc::new(a.clone())).unwrap_err().code,
        "library_itself"
    );
    let refused = again.put_library(Arc::new(c.clone())).unwrap_err();
    assert_eq!(
        (refused.code, &*refused.field),
        ("library_circle", "A → C → B → A")
    );
    assert!(again.libraries.is_empty());
    // Somebody writes such a file by hand.
    let mut files = std::cell::RefCell::new(vec![]);
    packed(&c, |f| *files.borrow_mut() = f.clone());
    let files = files.get_mut();
    let round = files
        .iter()
        .map(|(name, text)| (name.clone(), text.replace(&a.id, &c.id)));
    let round = read_files(round.collect::<Vec<_>>()).unwrap_err();
    assert!(
        ["library_circle", "project_damaged"].contains(&round.code),
        "{round:?}"
    );

    let mut deep = a;
    for level in 0.. {
        let mut next = Project::new(&level.to_string(), "C");
        match next.put_library(Arc::new(deep.clone())) {
            Ok(()) => deep = next,
            Err(e) => {
                assert_eq!((e.code, level), ("library_depth", 8));
                break;
            }
        }
    }
    // The deepest one that can be made can be read.
    assert_eq!(read(&write(&deep).unwrap()).unwrap(), deep);
}

/// Libraries that lie in one another double with each step, and so does the
/// project that takes them. It stops before the file cannot be read any more.
#[test]
fn a_project_that_grows_out_of_its_file_is_refused() {
    let mut below = library("0", "and2");
    let mut stopped = false;
    for level in 1..12 {
        let mut next = Project::new(&level.to_string(), "C");
        for _ in 0..12 {
            let mut twin = below.clone();
            twin.id = compguru_project::new_id();
            if let Err(e) = next.put_library(Arc::new(twin)) {
                assert_eq!(e.code, "project_size");
                stopped = true;
                break;
            }
        }
        assert!(read(&write(&next).unwrap()).is_ok());
        if stopped {
            break;
        }
        below = next;
    }
    assert!(stopped);
}

#[test]
fn a_version_is_three_numbers() {
    let good = |t: &str| {
        t.parse::<compguru_project::Version>()
            .map(|v| v.to_string())
    };
    assert_eq!(good(" 1.20.3 ").unwrap(), "1.20.3");
    for bad in [
        "",
        "1",
        "1.2",
        "1.2.3.4",
        "1.2.x",
        "+1.2.3",
        "-1.0.0",
        "1..2",
        "99999999999.0.0",
    ] {
        assert_eq!(good(bad).unwrap_err().code, "version_wrong", "{bad}");
    }
    let of = |t: &str| t.parse::<compguru_project::Version>().unwrap();
    assert!(of("1.10.0") > of("1.9.9"));
}

/// Eight deep, and each names the next one six times: a million libraries to read.
#[test]
fn a_library_that_is_named_twice_is_refused_at_once() {
    let mut files = vec![];
    let mut at = String::new();
    for i in 0..9 {
        let next = format!("\"l{}\"", i + 1);
        let libraries = if i < 8 {
            [&*next; 6].join(",")
        } else {
            String::new()
        };
        let text = format!(
            r#"{{"format":3,"kind":"project","id":"l{i}","name":"L","main":"c",
            "circuits":[{{"id":"c","file":"circuits/c.json"}}],"libraries":[{libraries}]}}"#
        );
        files.push((format!("{at}compguru.json"), text));
        files.push((format!("{at}circuits/c.json"), r#"{"name":"C"}"#.into()));
        at += &format!("libraries/l{}/", i + 1);
    }
    let start = std::time::Instant::now();
    assert_eq!(read_files(files).unwrap_err().code, "project_damaged");
    assert!(start.elapsed().as_secs() < 1);
}
