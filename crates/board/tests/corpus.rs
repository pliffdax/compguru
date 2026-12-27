//! Circuits that become projects and come back. Ours are drawn here;
//! `COMPGURU_AFDK_FILES` names a folder with more of them, because real projects
//! belong to those who drew them and are not kept in the repository.
use compguru_afdk::{
    File,
    file::{Content, Model},
};
use compguru_board::{
    afp,
    doc::{Board, Item, Kit, Name},
    library::standard,
    run,
    sheet::{Lines, ends},
};
use compguru_net::{Network, Node, Wire};
use std::collections::BTreeSet;

/// Every standard element on one sheet. Names join some legs, lines others.
fn sheet() -> File {
    let mut board = Board::default();
    for (i, s) in standard().iter().enumerate() {
        let (column, row) = (i as i32 % 6, i as i32 / 6);
        let at = [column * 40, row * 60];
        let ends: Vec<_> = ends(&s.element.shape, at).collect();
        board.names.push(Name {
            name: format!("n{}", i % 20),
            at: ends[0],
            ..Default::default()
        });
        if let [.., a, b] = ends[..]
            && a[0] == b[0]
            && ends.len() > 3
        {
            board.wires.push([a[0], a[1], b[0], b[1]]);
        }
        board.elements.push(Item {
            part: s.key.into(),
            at,
            inverted: vec![1],
            ..Default::default()
        });
    }
    let file = compguru_board::write(&board, 46000.0, false).unwrap().file;
    File::read(&file.write().unwrap()).unwrap()
}

/// A project with the truth table that the network, and not the simulator, has
/// given: a majority of three and its inverse.
fn majority() -> File {
    let nodes = [
        ("a", "INPUT", 0),
        ("b", "INPUT", 0),
        ("c", "INPUT", 0),
        ("ab", "NAND", 2),
        ("bc", "NAND", 2),
        ("ca", "NAND", 2),
        ("m", "NAND", 3),
        ("n", "NOT", 0),
        ("M", "OUTPUT", 0),
        ("N", "OUTPUT", 0),
    ];
    let nodes = nodes.map(|(id, op, fan_in)| Node {
        id: id.into(),
        op: op.into(),
        width: 1,
        fan_in,
        ..Default::default()
    });
    let wires = [
        ("a", "ab.in1"),
        ("b", "ab.in2"),
        ("b", "bc.in1"),
        ("c", "bc.in2"),
        ("c", "ca.in1"),
        ("a", "ca.in2"),
        ("ab", "m.in1"),
        ("bc", "m.in2"),
        ("ca", "m.in3"),
        ("m", "n.in1"),
        ("m", "M.in1"),
        ("n", "N.in1"),
    ];
    let wires = wires.map(|(from, to)| Wire {
        from: format!("{from}.out"),
        to: to.into(),
        width: 1,
    });
    let network = Network::new(nodes.into(), wires.into());
    compguru_afdk::project(46_000.0, &network, &[]).unwrap()
}

fn files() -> Vec<(std::path::PathBuf, File)> {
    let mut all = vec![("sheet".into(), sheet()), ("majority".into(), majority())];
    if let Some(folder) = std::env::var_os("COMPGURU_AFDK_FILES") {
        let paths = std::fs::read_dir(folder).unwrap();
        let paths = paths.map(|f| f.unwrap().path());
        let projects = paths.filter(|p| {
            let kind = p.extension();
            kind.is_some_and(|e| e.eq_ignore_ascii_case("afp"))
        });
        let read = |p: &_| File::read(&std::fs::read(p).unwrap()).unwrap();
        all.extend(projects.map(|p| (p.clone(), read(&p))));
    }
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

/// The lines of the drawing connect the same legs that AFDK has stored.
#[test]
fn drawings_connect_what_the_projects_say() {
    for (path, file) in files() {
        let board = afp::read(&file).unwrap();
        let kit = Kit::new(&board);
        let lines = Lines::new(&board, &kit);
        let mut ours = vec![BTreeSet::new(); lines.count];
        for (e, legs) in lines.legs.iter().enumerate() {
            for (leg, line) in legs.iter().enumerate() {
                if let Some(line) = line {
                    ours[*line].insert((e, leg));
                }
            }
        }
        let Content::Element(e) = &file.item.content else {
            unreachable!()
        };
        let Model::Net { nets, .. } = &e.model else {
            unreachable!()
        };
        let theirs = nets.iter().map(|n| {
            let ends = n.ends.iter();
            ends.map(|[e, leg]| ((e & 0xffff) as usize - 1, (leg & 0xff) as usize - 1))
                .collect::<BTreeSet<_>>()
        });
        let many = |s: &BTreeSet<_>| s.len() > 1;
        let ours: BTreeSet<_> = ours.into_iter().filter(many).collect();
        let theirs: BTreeSet<_> = theirs.filter(many).collect();
        let extra: Vec<_> = ours.difference(&theirs).take(4).collect();
        let lost: Vec<_> = theirs.difference(&ours).take(4).collect();
        assert!(ours == theirs, "{path:?}: {extra:?} instead of {lost:?}");
    }
}

/// AFDK keeps the truth table it has calculated in the file.
#[test]
fn truth_tables_are_those_of_the_program() {
    let (mut tables, mut rows, mut different) = (0, 0, vec![]);
    for (path, file) in files() {
        let views = file.views.as_ref().unwrap();
        if views.rows.len() < 3 || views.columns.iter().all(|c| c.listed == 0) {
            continue;
        }
        let board = afp::read(&file).unwrap();
        if board.elements.iter().any(|e| e.part == "generator") {
            // The person has written this table, not the program.
            continue;
        }
        let table = run::table(&board, &|| false).unwrap();
        if table.rows.is_empty() {
            println!("{path:?} {:?}", table.problems);
            continue;
        }
        let at = |name: &str| views.columns.iter().position(|c| c.name == name);
        let names = table.inputs.iter().chain(&table.outputs);
        let columns: Vec<_> = names.map(|n| at(n).unwrap()).collect();
        let mut wrong = 0;
        for row in &views.rows[1..] {
            let row: String = columns.iter().map(|&c| row[c].to_string()).collect();
            let given = &row[..table.inputs.len()];
            let ours = table.rows.iter().find(|r| r.starts_with(given)).unwrap();
            wrong += usize::from(*ours != row);
        }
        tables += 1;
        rows += views.rows.len() - 1;
        if wrong > 0 {
            let name = path.file_stem().unwrap().to_owned();
            different.push((name, wrong, views.rows.len() - 1, table.problems));
        }
    }
    println!("{tables} tables, {rows} rows");
    assert!(tables > 0);
    assert!(different.is_empty(), "{different:#?}");
}

/// Everything on a sheet is known, and a project that was read and written
/// connects and looks the same.
#[test]
fn projects_come_back() {
    let mut parts = std::collections::BTreeMap::<String, usize>::new();
    for (path, file) in files() {
        let board = afp::read(&file).unwrap();
        let kit = Kit::new(&board);
        for e in &board.elements {
            assert!(kit.get(&e.part).is_some(), "{path:?}: {}", e.part);
            *parts.entry(e.part.clone()).or_default() += 1;
        }
        let export = compguru_board::write(&board, 46000.0, false).unwrap();
        let back = File::read(&export.file.write().unwrap()).unwrap();
        let mut again = afp::read(&back).unwrap();
        if export.split.is_empty() && export.kept.is_empty() {
            again.presses.clone_from(&board.presses);
            if board.table.is_empty() {
                again.table.clear();
            }
            assert_eq!(again.table, board.table, "{path:?}");
            assert_eq!(again.diagram, board.diagram, "{path:?}");
            assert!(again == board, "{path:?}");
        } else {
            println!("{:?} {:?}", export.split, export.kept);
        }
    }
    println!("{parts:?}");
}
