//! Projects of several circuits: what they are, and how their files are kept.
use compguru_board::{
    doc::{Board, Item, Name, Press},
    graph::{Block, Corner, Graph, Kind, Trigger},
    own::{Look, Side},
    run,
};
use compguru_project::{
    Circuit, FORMAT, Face, HERE, Leg, Project, read, read_folder, write, write_folder,
};
use std::io::{Cursor, Read, Write};

fn item(part: &str, x: i32, y: i32) -> Item {
    Item {
        part: part.into(),
        at: [x, y],
        ..Default::default()
    }
}

fn name(name: &str, x: i32, y: i32) -> Name {
    Name {
        name: name.into(),
        at: [x, y],
        shift: [0, -1],
    }
}

/// `s = a ⊕ b` and `p = ab`.
fn half() -> Board {
    Board {
        elements: vec![item("xor2", 10, 0), item("and2", 10, 10)],
        names: vec![
            name("a", 9, 1),
            name("b", 9, 2),
            name("s", 16, 1),
            name("a", 9, 11),
            name("b", 9, 12),
            name("p", 16, 11),
        ],
        ..Default::default()
    }
}

/// Puts a circuit of the project on a sheet, a name at each of its legs.
fn place(project: &Project, board: &mut Board, id: &str, at: [i32; 2], names: &[&str]) {
    let own = project.element(id).unwrap();
    let ends = compguru_board::sheet::ends(&own.shape, at);
    for (end, text) in ends.zip(names) {
        board.names.push(name(text, end[0], end[1]));
    }
    board.elements.push(item(&own.key, at[0], at[1]));
    if board.library.iter().all(|o| o.key != own.key) {
        board.library.push(own);
    }
}

/// A half adder, a full adder made of two of them, and their IDs.
fn adder() -> (Project, String, String) {
    let mut project = Project::new("Adder", "Half adder");
    let half_id = project.main.clone();
    project.get_mut(&half_id).unwrap().change(half());
    project.give_legs(&half_id).unwrap();
    let mut board = Board::default();
    place(
        &project,
        &mut board,
        &half_id,
        [20, 0],
        &["x", "y", "u", "g"],
    );
    place(
        &project,
        &mut board,
        &half_id,
        [50, 0],
        &["u", "z", "sum", "h"],
    );
    board.elements.push(item("or2", 80, 0));
    board
        .names
        .extend([name("g", 79, 1), name("h", 79, 2), name("carry", 86, 1)]);
    board.presses.push(Press {
        at: 3.0,
        signal: "x".into(),
        value: false,
    });
    let mut full = Circuit::new("Full adder");
    full.change(board);
    let full_id = project.add(full);
    project.main.clone_from(&full_id);
    (project, half_id, full_id)
}

fn rows(project: &Project, id: &str) -> Vec<String> {
    let mut board = project.filled(&project.get(id).unwrap().board).unwrap();
    if board.names.iter().any(|n| n.name == "carry") {
        board.table = ["x", "y", "z", "carry", "sum"].map(String::from).into();
    }
    let table = run::table(&board, &|| false).unwrap();
    assert_eq!(table.problems, []);
    table.rows
}

const SUM: [&str; 8] = [
    "00000", "00101", "01001", "01110", "10001", "10110", "11010", "11111",
];

#[test]
fn a_circuit_works_as_an_element_of_another() {
    let (project, half, full) = adder();
    let legs: Vec<_> = project
        .get(&half)
        .unwrap()
        .legs
        .iter()
        .map(|l| &*l.name)
        .collect();
    assert_eq!(legs, ["a", "b", "s", "p"]);
    assert_eq!(rows(&project, &full), SUM);
    assert_eq!(project.users(&half), [full.as_str()]);
}

#[test]
fn a_repair_of_an_element_is_a_repair_everywhere() {
    let (mut project, half, full) = adder();
    let mut board = project.get(&half).unwrap().board.clone();
    board.elements[1].part = "or2".into();
    project.get_mut(&half).unwrap().change(board);
    // Now it gives a carry for one digit already.
    assert_eq!(rows(&project, &full)[4], "10011");
}

#[test]
fn a_line_stays_on_its_leg_whatever_happens_to_the_others() {
    let (mut project, half, full) = adder();
    let circuit = project.get_mut(&half).unwrap();
    // The legs change their order, and one more comes first.
    circuit.legs.swap(0, 1);
    circuit.legs.swap(2, 3);
    circuit.legs.insert(
        0,
        Leg {
            id: "extra".into(),
            name: "e".into(),
            look: Look::default(),
        },
    );
    let mut board = circuit.board.clone();
    board.names.push(name("e", 9, 21));
    board.elements.push(item("inverter", 10, 20));
    circuit.change(board);
    assert_eq!(rows(&project, &full), SUM);
}

#[test]
fn a_leg_follows_the_new_name_of_its_signal() {
    let (mut project, half, full) = adder();
    let before = project.get(&half).unwrap().legs.clone();
    let mut board = project.get(&half).unwrap().board.clone();
    for n in board.names.iter_mut().filter(|n| n.name == "s") {
        n.name = "S1".into();
    }
    project.get_mut(&half).unwrap().change(board);
    let after = &project.get(&half).unwrap().legs;
    assert_eq!(after[2].id, before[2].id);
    assert_eq!(after[2].name, "S1");
    assert_eq!(rows(&project, &full), SUM);
    let shown = project.shown(&full).unwrap();
    assert!(shown.library[0].shape.right.iter().any(|l| l.label == "S1"));
}

/// `p` stands on the left now, and `a` on the right under a line.
fn face() -> Face {
    let look = |side| Look {
        side: Some(side),
        ..Default::default()
    };
    let a = Look {
        gap: 2,
        line: Some("in".into()),
        circle: true,
        slash: true,
        ..look(Side::Right)
    };
    let legs = [
        ("b", Look::default()),
        ("p", look(Side::Left)),
        ("s", Look::default()),
        ("a", a),
    ];
    Face {
        title: Some("HA".into()),
        legs: legs.map(|(name, look)| (name.into(), look)).into(),
        ..Default::default()
    }
}

#[test]
fn the_look_of_an_element_is_kept_and_changes_nothing_else() {
    let (mut project, half, full) = adder();
    let before = project.clone();
    let tried = project.tried(&half, face()).unwrap();
    assert_eq!(project, before);
    project.get_mut(&half).unwrap().put_face(&half, face());
    let own = project.element(&half).unwrap();
    assert_eq!(own.shape, tried.shape);
    assert_eq!((&*own.name, &*own.shape.title), ("Half adder", "HA"));
    let side = |legs: &[compguru_afdk::file::Leg]| -> Vec<_> {
        let one = |l: &compguru_afdk::file::Leg| (l.label.clone(), l.row, l.circle + l.slash);
        legs.iter().map(one).collect()
    };
    assert_eq!(
        side(&own.shape.left),
        [("b".into(), 1, 0), ("p".into(), 2, 0)]
    );
    assert_eq!(
        side(&own.shape.right),
        [("s".into(), 1, 0), ("a".into(), 5, 2)]
    );
    assert_eq!(own.shape.right_lines, [("in".into(), 4)]);
    assert_eq!(own.shape.size[1], 6);
    // The lines know their legs by ID, wherever these stand.
    assert_eq!(rows(&project, &full), SUM);

    let mut board = Board::default();
    place(&project, &mut board, &half, [20, 0], &["y", "g", "u", "x"]);
    let user = project.add(Circuit::new("User"));
    project.get_mut(&user).unwrap().change(board);
    // The table has the inputs first: y, x and then g, u.
    assert_eq!(rows(&project, &user), ["0000", "0101", "1001", "1110"]);

    let bytes = write(&project).unwrap();
    let back = read(&bytes).unwrap();
    assert_eq!(back, project);
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    zip.by_index(0).unwrap().read_to_string(&mut text).unwrap();
    assert!(text.contains("\"format\": 4"));
}

/// Y1 and then Y2, or nothing while X is 0.
fn machine() -> Graph {
    let block = |id: &str, is, text: &str, next: &[&str]| Block {
        id: id.into(),
        is,
        at: [0, 6 * id.len() as i32],
        text: text.into(),
        next: next.first().map(|n| (*n).into()),
        other: next.get(1).map(|n| (*n).into()),
        ..Default::default()
    };
    Graph {
        blocks: vec![
            block("a", Kind::Begin, "", &["aa"]),
            block("aa", Kind::Condition, "X", &["aaa", "aa"]),
            block("aaa", Kind::Operation, "Y1", &["aaaa"]),
            block("aaaa", Kind::Operation, "Y2", &["a5"]),
            block("a5", Kind::End, "", &[]),
        ],
        ..Default::default()
    }
}

#[test]
fn a_state_machine_is_a_circuit_like_any_other() {
    let mut project = Project::new("P", "Machine");
    let main = project.main.clone();
    project.circuits[0].1 = Circuit::machine("Machine", machine());
    project.give_legs(&main).unwrap();
    let names = |p: &Project| -> Vec<String> {
        let legs = &p.get(&main).unwrap().legs;
        legs.iter().map(|l| l.name.clone()).collect()
    };
    assert_eq!(names(&project), ["X", "C", "R", "Y1", "Y2"]);
    let mut board = Board::default();
    place(
        &project,
        &mut board,
        &main,
        [20, 0],
        &["x", "c", "r", "p", "q"],
    );
    let user = project.add(Circuit::new("User"));
    project.get_mut(&user).unwrap().change(board);
    let press = |at, signal: &str, value| Press {
        at,
        signal: signal.into(),
        value,
    };
    let last = |project: &Project| -> String {
        let mut board = project.filled(&project.get(&user).unwrap().board).unwrap();
        board.presses = [10.0, 30.0]
            .into_iter()
            .flat_map(|t| [press(t, "c", false), press(t + 10.0, "c", true)])
            .collect();
        board.time = 45.0;
        let run = run::run(&board, &|| false).unwrap();
        let value = |n: &str| run.signals.iter().find(|s| s.name == n).unwrap().value;
        ["p", "q"].map(value).iter().collect()
    };
    assert_eq!(last(&project), "01");
    // Its file has the graph and nothing that is made of it.
    let bytes = write(&project).unwrap();
    let back = read(&bytes).unwrap();
    assert_eq!(back, project);
    assert!(back.from_afdk().is_empty());
    // Another name of a signal is no other leg.
    let id = project.get(&main).unwrap().legs[3].id.clone();
    let mut graph = machine();
    graph.blocks[2].text = "load".into();
    project.get_mut(&main).unwrap().draw(graph);
    let leg = |name: &str| {
        let legs = &project.get(&main).unwrap().legs;
        legs.iter().find(|l| l.name == name).map(|l| l.id.clone())
    };
    assert_eq!(leg("load"), Some(id));
    assert_eq!(last(&project), "01");
    // While something is wrong the element keeps its legs and stands still.
    let mut graph = project.get(&main).unwrap().graph.clone().unwrap();
    graph.blocks[2].next = None;
    project.get_mut(&main).unwrap().draw(graph);
    assert_eq!(project.element(&main).unwrap().legs.len(), 5);
    assert_eq!(last(&project), "00");
}

#[test]
fn a_look_without_room_for_its_legs_is_refused() {
    let (mut project, half, _) = adder();
    let code = |change: &dyn Fn(&mut Face)| {
        let mut face = face();
        change(&mut face);
        project.tried(&half, face).unwrap_err().code
    };
    let refused = "circuit_legs";
    assert_eq!(code(&|f| f.legs[0].1.gap = 255), refused);
    assert_eq!(code(&|f| f.legs[0].0 = "a".into()), refused);
    assert_eq!(code(&|f| f.title = Some("x".repeat(101))), refused);
    assert_eq!(code(&|f| f.legs[0].1.line = Some("x".repeat(41))), refused);
    // A file cannot bring it either.
    project.get_mut(&half).unwrap().legs[0].look.gap = 255;
    assert_eq!(
        read(&write(&project).unwrap()).unwrap_err().code,
        "project_damaged"
    );
}

#[test]
fn a_circuit_cannot_have_itself_inside() {
    let (project, half, full) = adder();
    let mut board = Board::default();
    board.elements.push(item(&format!("{HERE}{full}"), 0, 0));
    let refused = project.allowed(&half, &board).unwrap_err();
    assert_eq!(refused.code, "project_circle");
    assert_eq!(refused.field, "Half adder → Full adder → Half adder");
    assert!(project.allowed(&full, &board).is_err());
    let mut broken = project.clone();
    broken.get_mut(&half).unwrap().change(board);
    assert_eq!(write(&broken).unwrap_err().code, "project_circle");
}

#[test]
fn a_project_comes_back_the_same_to_a_byte() {
    let (project, _, full) = adder();
    let bytes = write(&project).unwrap();
    let back = read(&bytes).unwrap();
    assert_eq!(back, project);
    assert_eq!(write(&back).unwrap(), bytes);
    assert_eq!(rows(&back, &full), SUM);

    let folder = std::env::temp_dir().join(format!("compguru-{}", std::process::id()));
    write_folder(&project, &folder).unwrap();
    let same = read_folder(&folder).unwrap();
    let text = std::fs::read_to_string(folder.join("circuits/full-adder.json")).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(same, project);
    // One element on one line, so that a change of one is seen as such.
    let lines = text.lines().filter(|l| l.contains("\"use\":\"std/or\""));
    assert_eq!(lines.count(), 1);
}

/// The files of a packed project, changed by a person who means no good.
fn packed(change: impl Fn(&mut Vec<(String, Vec<u8>)>)) -> Vec<u8> {
    let bytes = write(&adder().0).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut files = vec![];
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).unwrap();
        let name = file.name().unwrap().into_owned();
        let mut data = vec![];
        file.read_to_end(&mut data).unwrap();
        files.push((name, data));
    }
    change(&mut files);
    let mut out = zip::ZipWriter::new(Cursor::new(vec![]));
    for (name, data) in files {
        let options = zip::write::SimpleFileOptions::default();
        out.start_file(name, options).unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

fn replaced(file: usize, from: &'static str, to: &'static str) -> Vec<u8> {
    packed(move |files| {
        let text = String::from_utf8(files[file].1.clone()).unwrap();
        assert!(text.contains(from), "{from}");
        files[file].1 = text.replacen(from, to, 1).into_bytes();
    })
}

#[test]
fn a_strange_file_gets_a_message() {
    let code = |bytes: &[u8]| read(bytes).unwrap_err().code;
    assert!(read(&packed(|_| {})).is_ok());
    assert_eq!(code(b""), "project_foreign");
    assert_eq!(code(b"PK\x03\x04 not really"), "project_foreign");
    assert_eq!(code(&packed(Vec::clear)), "project_foreign");
    let other = packed(|f| *f = vec![("manifest.json".into(), b"{}".to_vec())]);
    assert_eq!(code(&other), "project_other");
    assert_eq!(code(&packed(|f| f.truncate(1))), "project_damaged");
    for name in ["../a.json", "/etc/a", "a//b", "a/./b", "a\\b", "c:x"] {
        let bytes = packed(|f| f.push((name.into(), vec![])));
        assert_eq!(code(&bytes), "project_damaged", "{name}");
    }

    let newer = replaced(0, "\"format\": 2", "\"format\": 6, \"new\": []");
    let refused = read(&newer).unwrap_err();
    assert_eq!((refused.code, &*refused.field), ("project_newer", "6"));
    for (file, from, to, wanted) in [
        (0, "\"kind\"", "\"kin\"", "project_damaged"),
        (0, "\"project\"", "\"library\"", "project_newer"),
        (0, "\"main\": \"", "\"main\": \"x", "project_damaged"),
        (
            1,
            "\"std/or\",\"inputs\":2",
            "\"std/or\",\"inputs\":99",
            "project_element",
        ),
        (1, "\"std/or\"", "\"std/magic\"", "project_element"),
        (1, "\"std/or\"", "\"file:///etc\"", "project_element"),
        (1, "\"at\":[80,0]", "\"at\":[2000000000,0]", "board_place"),
        (
            1,
            "\"at\":[80,0]",
            "\"at\":[80,0],\"new\":1",
            "project_damaged",
        ),
        (1, "\"row\":1", "\"row\":300", "project_damaged"),
        (1, "\"size\":[", "\"size\":[-9", "project_damaged"),
        (
            1,
            "\"presses\":[{\"at\":3.0",
            "\"presses\":[{\"at\":-3.0",
            "board_time",
        ),
    ] {
        assert_eq!(code(&replaced(file, from, to)), wanted, "{to}");
    }
}

/// A few small files that unfold into more than there is memory for.
#[test]
fn a_project_that_unfolds_without_end_is_refused() {
    let mut project = Project::new("Bomb", "0");
    let mut below = project.main.clone();
    project.get_mut(&below).unwrap().change(half());
    project.give_legs(&below).unwrap();
    for level in 1..9 {
        let mut board = half();
        for i in 0..60 {
            let at = [40 + i * 30, 0];
            place(&project, &mut board, &below, at, &[]);
        }
        let mut circuit = Circuit::new(&level.to_string());
        circuit.change(board);
        below = project.add(circuit);
        let _ = project.give_legs(&below);
        if project.element(&below).is_err() {
            break;
        }
    }
    let board = &project.get(&below).unwrap().board;
    let refused = project.filled(board).unwrap_err();
    assert!(["board_depth", "board_size"].contains(&refused.code));
}

#[test]
fn the_lines_of_a_condition_begin_where_they_were_put() {
    let mut project = Project::new("P", "Machine");
    let mut graph = machine();
    let text = |graph: &Graph, project: &mut Project| {
        project.circuits[0].1 = Circuit::machine("Machine", graph.clone());
        let bytes = write(project).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
        let mut text = String::new();
        zip.by_index(0).unwrap().read_to_string(&mut text).unwrap();
        (read(&bytes).map(|p| p == *project), text)
    };
    let (_, plain) = text(&graph, &mut project);
    assert!(plain.contains("\"format\": 4"));
    // A program that does not know RS flip-flops hears that the file is newer.
    graph.trigger = Trigger::Rs;
    let (same, with_rs) = text(&graph, &mut project);
    assert!(same.unwrap() && with_rs.contains(&format!("\"format\": {FORMAT}")));
    graph.trigger = Trigger::D;
    graph.blocks[1].corners = Some([Corner::Left, Corner::Down]);
    let (same, cornered) = text(&graph, &mut project);
    assert!(same.unwrap() && cornered.contains(&format!("\"format\": {FORMAT}")));
    // Two lines do not share a corner, and no other block has them.
    graph.blocks[1].corners = Some([Corner::Down, Corner::Down]);
    assert_eq!(
        text(&graph, &mut project).0.unwrap_err().code,
        "project_damaged"
    );
    graph.blocks[1].corners = None;
    graph.blocks[2].corners = Some([Corner::Left, Corner::Down]);
    assert_eq!(
        text(&graph, &mut project).0.unwrap_err().code,
        "project_damaged"
    );
}

#[test]
fn an_element_has_a_note_and_a_folder() {
    let mut project = Project::new("P", "Counter");
    let main = project.main.clone();
    let plain = write(&project).unwrap();
    let face = Face {
        note: "  Counts to 10.\nThen stops. ".into(),
        folder: vec!["Counters".into(), " BCD ".into()],
        ..Default::default()
    };
    project.get_mut(&main).unwrap().put_face(&main, face);
    let circuit = project.get(&main).unwrap();
    assert_eq!(circuit.note, "Counts to 10.\nThen stops.");
    assert_eq!(circuit.folder, ["Counters", "BCD"]);
    let own = project.element(&main).unwrap();
    assert_eq!(
        (own.note, own.folder),
        (circuit.note.clone(), circuit.folder.clone())
    );
    let bytes = write(&project).unwrap();
    assert_eq!(read(&bytes).unwrap(), project);
    // Only then the file is one that an older program does not know.
    let format = |bytes: Vec<u8>| {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut text = String::new();
        zip.by_index(0).unwrap().read_to_string(&mut text).unwrap();
        text.contains("\"format\": 4")
    };
    assert!(format(bytes) && !format(plain));
}

#[test]
fn a_note_and_a_folder_have_limits() {
    let check = |note: &str, folder: &[&str]| {
        let folder = folder.iter().map(|f| (*f).into()).collect();
        let note = note.into();
        Face {
            note,
            folder,
            ..Default::default()
        }
        .check()
        .map_err(|e| e.code)
    };
    assert_eq!(check(&"я".repeat(255), &["A"; 8]), Ok(()));
    for (note, folder) in [
        (&*"я".repeat(256), &[][..]),
        ("", &["A"; 9]),
        ("", &[" "]),
        ("", &[&*"A".repeat(101)]),
    ] {
        assert_eq!(check(note, folder).unwrap_err().to_string(), "circuit_note");
    }
}

/// A leg whose signal has gone gets it back with the name, and no two legs have
/// one name: such a file would not open any more.
#[test]
fn two_legs_never_get_one_name() {
    let mut project = Project::new("P", "Machine");
    let main = project.main.clone();
    let graph = |a: &str, b: &str| {
        let mut graph = machine();
        graph.blocks[1].text = a.into();
        graph.blocks.push(Block {
            id: "more".into(),
            is: Kind::Condition,
            text: b.into(),
            next: Some("a5".into()),
            other: Some("a5".into()),
            ..Default::default()
        });
        graph
    };
    project.circuits[0].1 = Circuit::machine("Machine", graph("a", "b"));
    project.give_legs(&main).unwrap();
    let circuit = project.get_mut(&main).unwrap();
    // `a` has no signal for a moment, and then `b` is called so.
    circuit.draw(graph("b", "b"));
    circuit.draw(graph("a", "a"));
    let names: Vec<&str> = circuit.legs.iter().map(|l| &*l.name).collect();
    assert_eq!(names, ["a", "b", "C", "R", "Y1", "Y2"]);
    assert_eq!(read(&write(&project).unwrap()).unwrap(), project);
}

/// An input of a graph gets another name, and what was drawn for it stays.
#[test]
fn presses_and_rows_go_along_with_a_name_in_a_graph() {
    let mut circuit = Circuit::machine("Machine", machine());
    let press = |signal: &str| Press {
        at: 5.0,
        signal: signal.into(),
        value: false,
    };
    let mut board = circuit.board.clone();
    board.presses = vec![press("X")];
    (board.table, board.diagram) = (vec!["X, Y1".into()], vec!["X".into(), "Y1".into()]);
    circuit.change(board);
    let mut graph = machine();
    graph.blocks[1].text = "go".into();
    circuit.draw(graph);
    assert_eq!(circuit.board.presses, [press("go")]);
    assert_eq!(circuit.sets[0].presses, [press("go")]);
    assert_eq!(
        (&*circuit.board.table[0], &circuit.board.diagram[..]),
        ("go, Y1", &["go".to_owned(), "Y1".into()][..])
    );
}
