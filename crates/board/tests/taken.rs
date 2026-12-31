//! Automata that go to AFDK and come back as graphs, and the parts of a graph
//! that only its formulas and its lines ask for.
use compguru_afdk::file::{Model, Params};
use compguru_board::{
    afp,
    doc::{Body, Own, Press},
    graph::{Block, Exit, Graph, Kind, Trigger, Type},
    run,
    taken::taken,
    write,
};

fn graph(kind: Type, trigger: Trigger) -> Graph {
    let block = |id: &str, is, text: &str, next: &str, other: &str| Block {
        id: id.into(),
        is,
        at: [0, 0],
        text: text.into(),
        next: (!next.is_empty()).then(|| next.into()),
        other: (!other.is_empty()).then(|| other.into()),
        corners: None,
    };
    let mut blocks = vec![
        block("a", Kind::Begin, "", "b", ""),
        block("b", Kind::Condition, "go", "c", "b"),
        block("c", Kind::Operation, "load", "d", ""),
        block("d", Kind::Condition, "stop", "f", "e"),
        block("e", Kind::Operation, "shift, load", "d", ""),
        block("f", Kind::End, "", "", ""),
    ];
    for (i, b) in blocks.iter_mut().enumerate() {
        b.at = [3 * (i as i32 % 2), 6 * i as i32];
    }
    Graph {
        kind,
        trigger,
        delays: [2.0, 3.0],
        blocks,
    }
}

/// The element of the library that AFDK would get.
fn sent(graph: &Graph) -> Own {
    let files = write(&graph.board(), 46000.0, false).unwrap();
    let mut all = afp::library(&files.library.unwrap()).unwrap();
    let found =
        |o: &Own| matches!(&o.body, Body::Model(m) if matches!(m.0, Model::Automaton { .. }));
    let at = all.iter().position(found).unwrap();
    all.swap_remove(at)
}

/// Nothing but the formulas is another one there, and the person hears of it.
#[test]
fn rs_flip_flops_go_to_afdk_as_d() {
    let ours = graph(Type::Mealy, Trigger::Rs);
    let board = ours.board();
    let files = write(&board, 46000.0, false).unwrap();
    assert_eq!(files.turned, [""]);
    let own = sent(&ours);
    let Body::Model(model) = &own.body else {
        panic!("a model")
    };
    let Model::Automaton { flags, .. } = &model.0 else {
        panic!("an automaton")
    };
    assert_eq!(flags[1], 1);
    let back = taken(&own).unwrap().graph;
    assert_eq!(back.trigger, Trigger::D);
    let (a, b) = (ours.machine(), back.machine());
    assert_eq!(
        (&a.inputs, &a.outputs, &a.codes),
        (&b.inputs, &b.outputs, &b.codes)
    );
    let ways = |m: &compguru_board::graph::Machine| -> Vec<_> {
        let one = |s: &compguru_board::graph::Step| (s.from, s.to, s.when.clone(), s.out.clone());
        m.steps.iter().map(one).collect()
    };
    assert_eq!(ways(&a), ways(&b));
    let usual = write(&graph(Type::Mealy, Trigger::Jk).board(), 46000.0, false).unwrap();
    assert!(usual.turned.is_empty());
}

#[test]
fn a_graph_comes_back_from_afdk() {
    for kind in [Type::Mealy, Type::Moore] {
        for (trigger, number) in [(Trigger::D, 1), (Trigger::T, 2), (Trigger::Jk, 3)] {
            let ours = graph(kind, trigger);
            let own = sent(&ours);
            let Body::Model(model) = &own.body else {
                panic!("a model")
            };
            let Model::Automaton { flags, .. } = &model.0 else {
                panic!("an automaton")
            };
            // The mark that it is ours stays here.
            assert_eq!(flags[1], number);
            assert_eq!(model.1, Params::Automaton([2.0, 3.0]));
            let back = taken(&own).unwrap();
            assert_eq!(back.turned, [] as [usize; 0]);
            let names: Vec<&str> = back.legs.iter().map(|l| &*l.0).collect();
            assert_eq!(names, ["go", "stop", "C", "R", "load", "shift"]);
            assert_eq!(back.graph.kind, kind);
            assert_eq!(back.graph.trigger, trigger);
            assert_eq!(back.graph.delays, ours.delays);
            // The blocks have other IDs, and all the rest is the same.
            let (a, b) = (ours.machine(), back.graph.machine());
            assert_eq!(b.faults, []);
            let steps = |m: &compguru_board::graph::Machine| -> Vec<_> {
                let one = |s: &compguru_board::graph::Step| {
                    let mut out = s.out.clone();
                    out.sort();
                    (s.from, s.to, s.when.clone(), out, s.set.clone())
                };
                m.steps.iter().map(one).collect()
            };
            assert_eq!((&a.inputs, &a.outputs), (&b.inputs, &b.outputs));
            assert_eq!(steps(&a), steps(&b));
        }
    }
}

#[test]
fn names_that_say_nothing_become_numbers() {
    let mut own = sent(&graph(Type::Mealy, Trigger::D));
    own.shape.left[1].label = "go".into();
    let back = taken(&own).unwrap();
    let names: Vec<&str> = back.legs.iter().map(|l| &*l.0).collect();
    assert_eq!(names, ["X2", "X1", "C", "R", "Y2", "Y1"]);
    let texts: Vec<&str> = back.graph.blocks.iter().map(|b| &*b.text).collect();
    assert_eq!(texts, ["", "X2", "Y2", "X1", "Y1, Y2", ""]);
}

#[test]
fn what_is_no_automaton_or_is_damaged_gives_nothing() {
    assert_eq!(taken(&Own::default()), None);
    let own = sent(&graph(Type::Mealy, Trigger::D));
    let with = |act: &dyn Fn(&mut Model)| {
        let mut own = own.clone();
        if let Body::Model(m) = &mut own.body {
            act(&mut m.0);
        }
        taken(&own)
    };
    let pins = |act: &'static dyn Fn(&mut Vec<compguru_afdk::file::Pin>)| {
        with(&|m| {
            if let Model::Automaton { pins, .. } = m {
                act(pins);
            }
        })
    };
    assert_eq!(pins(&|p| p.truncate(3)), None);
    assert_eq!(pins(&|p| p[0].leg = 200), None);
    assert_eq!(pins(&|p| p[0].leg = 0), None);
    assert_eq!(pins(&|p| p[3].leg = 0), None);
    assert_eq!(pins(&|p| p[3].width = 200), None);
    assert_eq!(pins(&|p| p[2].leg = 99), None);
    // Two groups at the same legs.
    assert_eq!(pins(&|p| p[1].leg = 1), None);
    let nodes = |act: &'static dyn Fn(&mut compguru_afdk::file::Block)| {
        with(&|m| {
            if let Model::Automaton { nodes, .. } = m {
                nodes.iter_mut().for_each(act);
            }
        })
    };
    assert_eq!(nodes(&|n| n.kind = 9), None);
    assert_eq!(nodes(&|n| n.at[0] = i32::MAX), None);
    // Links to nowhere are open exits, and the graph says so by itself.
    let open = nodes(&|n| n.links = [-3, 77]).unwrap();
    assert!(
        open.graph
            .machine()
            .faults
            .iter()
            .any(|f| f.code == "graph_open")
    );
}

/// D gets the next code, T what changes, and a JK or an RS only what it must do.
#[test]
fn the_flip_flops_get_what_leads_to_the_next_state() {
    let sets = |t: Trigger| {
        let machine = graph(Type::Moore, t).machine();
        let one = |s: &compguru_board::graph::Step| {
            format!(
                "{}>{} {}",
                machine.codes[s.from],
                machine.codes[s.to],
                s.set.join(" ")
            )
        };
        machine
            .steps
            .iter()
            .map(one)
            .map(|s| s.trim_end().to_owned())
            .collect::<Vec<_>>()
    };
    let codes = ["00>01", "00>00", "01>00", "01>10", "10>00", "10>10"];
    let with = |all: [&str; 6]| -> Vec<String> {
        let one = |(c, s): (&&str, &str)| format!("{c} {s}").trim_end().to_owned();
        codes.iter().zip(all).map(one).collect()
    };
    assert_eq!(sets(Trigger::D), with(["D1", "", "", "D2", "", "D2"]));
    assert_eq!(sets(Trigger::T), with(["T1", "", "T1", "T2 T1", "T2", ""]));
    assert_eq!(sets(Trigger::Jk), with(["J1", "", "K1", "J2 K1", "K2", ""]));
    assert_eq!(sets(Trigger::Rs), with(["S1", "", "R1", "S2 R1", "R2", ""]));
}

/// The lines that a transition goes along lead from its state to the next one.
#[test]
fn a_transition_knows_its_way() {
    let ways = |kind| -> Vec<String> {
        let machine = graph(kind, Trigger::D).machine();
        let line = |(id, exit): &(String, Exit)| match exit {
            Exit::Next => id.clone(),
            Exit::Other => format!("¬{id}"),
        };
        let one = |s: &compguru_board::graph::Step| {
            let way: Vec<String> = s.way.iter().map(line).collect();
            format!("{}>{} {}", s.from, s.to, way.join(" "))
        };
        machine.steps.iter().map(one).collect()
    };
    // The first state of Mealy stands after the begin.
    let mealy = ["0>1 b c", "0>0 ¬b", "1>0 d", "1>1 ¬d e"];
    assert_eq!(ways(Type::Mealy), mealy);
    let moore = [
        "0>1 a b",
        "0>0 a ¬b",
        "1>0 c d",
        "1>2 c ¬d",
        "2>0 e d",
        "2>2 e ¬d",
    ];
    assert_eq!(ways(Type::Moore), moore);
}

/// The outputs answer C and R after the time that the graph says.
#[test]
fn the_delays_of_a_graph_are_those_of_its_element() {
    let mut board = graph(Type::Mealy, Trigger::D).board();
    let press = |at, signal: &str, value| Press {
        at,
        signal: signal.into(),
        value,
    };
    board.presses = vec![
        press(0.0, "C", false),
        press(0.0, "stop", false),
        press(10.0, "C", true),
        press(20.0, "R", false),
    ];
    board.time = 40.0;
    let run = run::run(&board, &|| false).unwrap();
    let load = run.signals.iter().find(|s| s.name == "load").unwrap();
    let changes: Vec<(f64, char)> = load.changes.iter().map(|c| (c.0, c.1)).collect();
    assert_eq!(changes, [(0.0, '0'), (13.0, '1'), (22.0, '0')]);
    for wrong in [-1.0, f64::NAN, f64::INFINITY] {
        let delays = [1.0, wrong];
        assert!(
            !Graph {
                delays,
                ..graph(Type::Mealy, Trigger::D)
            }
            .fits()
        );
    }
}

/// What a person says of an element, and the folder where it lies, go to a
/// library of AFDK and come back.
#[test]
fn notes_and_folders_go_to_afdk_and_come_back() {
    let mut board = graph(Type::Mealy, Trigger::D).board();
    let mut other = board.library[0].clone();
    let long = "я".repeat(300);
    (board.library[0].note, board.library[0].folder) = (
        "Керує лічильником → і зсувом".into(),
        vec!["Автомати".into(), "Мілі".into()],
    );
    (other.key, other.name, other.note) = ("other".into(), "Other".into(), long);
    other.folder = vec!["Автомати".into()];
    board.library.push(other);
    let mut item = board.elements[0].clone();
    (item.part, item.id, item.at) = ("other".into(), "other".into(), [60, 0]);
    board.elements.push(item);
    let library = write(&board, 46000.0, true).unwrap().library.unwrap();
    // One folder with the other element, and one more folder inside of it.
    assert_eq!(library.item.items.len(), 1);
    assert_eq!(library.item.items[0].items.len(), 2);
    let bytes = library.write().unwrap();
    let back = afp::library(&compguru_afdk::File::read(&bytes).unwrap()).unwrap();
    let mut all: Vec<_> = back
        .iter()
        .map(|o| (&*o.name, &*o.note, o.folder.join("/")))
        .collect();
    all.sort();
    // AFDK has no arrow, and no room for more than 255 letters.
    let cut = "я".repeat(255);
    let want = [
        (
            "FSM",
            "Керує лічильником ? і зсувом",
            "Автомати/Мілі".to_owned(),
        ),
        ("Other", &*cut, "Автомати".to_owned()),
    ];
    assert_eq!(all, want);
}
