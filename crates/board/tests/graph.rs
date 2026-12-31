//! State machines that are drawn as a flowchart.
use compguru_afdk::file::{Content, Item as Entry, Model};
use compguru_board::{
    afp,
    doc::{Board, Press},
    graph::{Block, Graph, Kind, Machine, Type},
    run, write,
};

/// `op a Y1,Y2 > b` or `if b X1 > c d`, and the begin and the end.
fn graph(kind: Type, text: &str) -> Graph {
    let block = |(i, line): (usize, &str)| {
        let (left, right) = line.split_once(" > ").unwrap_or((line, ""));
        let mut left = left.split(' ');
        let is = match left.next().unwrap() {
            "begin" => Kind::Begin,
            "end" => Kind::End,
            "op" => Kind::Operation,
            _ => Kind::Condition,
        };
        let mut to = right.split(' ').filter(|t| !t.is_empty()).map(String::from);
        Block {
            id: left.next().unwrap().into(),
            is,
            at: [0, 6 * i as i32],
            text: left.next().unwrap_or_default().into(),
            next: to.next(),
            other: to.next(),
            corners: None,
        }
    };
    let lines = text.split(';').map(str::trim).enumerate();
    Graph {
        kind,
        blocks: lines.map(block).collect(),
        ..Default::default()
    }
}

/// Y1, then a loop to it while X1 is 0, and then Y2 or Y3 by X2.
const LOOP: &str = "begin 1 > 2; op 2 Y1 > 3; if 3 X1 > 4 2; if 4 X2 > 6 5; op 5 Y3 > 7; \
                    op 6 Y2 > 7; end 7";

fn steps(machine: &Machine) -> Vec<String> {
    let one = |s: &compguru_board::graph::Step| {
        format!("{} {} {} {}", s.from, s.when, s.to, s.out.join("+"))
    };
    let mut all: Vec<String> = machine.steps.iter().map(one).collect();
    all.sort();
    all
}

#[test]
fn a_graph_becomes_states_and_transitions() {
    let mealy = graph(Type::Mealy, LOOP).machine();
    assert_eq!(mealy.faults, []);
    assert_eq!(mealy.inputs, ["X1", "X2"]);
    assert_eq!(mealy.outputs, ["Y1", "Y2", "Y3"]);
    assert_eq!(mealy.states, ["2", "3"]);
    // The way back to Y1 comes to the place of S0 and does nothing.
    assert_eq!(
        steps(&mealy),
        ["0 -- 1 Y1", "1 0- 0 ", "1 10 0 Y3", "1 11 0 Y2"]
    );
    let moore = graph(Type::Moore, LOOP).machine();
    assert_eq!(moore.states, ["1", "2", "5", "6"]);
    let want = [
        "0 -- 1 Y1",
        "1 0- 1 Y1",
        "1 10 2 Y3",
        "1 11 3 Y2",
        "2 -- 0 ",
        "3 -- 0 ",
    ];
    assert_eq!(steps(&moore), want);
}

#[test]
fn a_circle_of_conditions_waits() {
    let text =
        "begin 1 > 2; if 2 go > 3 2; op 3 a > 4; if 4 x > 5 6; if 6 y > 5 4; op 5 b > 7; end 7";
    let mealy = graph(Type::Mealy, text).machine();
    assert_eq!(mealy.faults, []);
    let want = [
        "0 0-- 0 ",
        "0 1-- 1 a",
        "1 -00 1 ",
        "1 -01 0 b",
        "1 -1- 0 b",
    ];
    assert_eq!(steps(&mealy), want);
    let moore = graph(Type::Moore, text).machine();
    let want = [
        "0 0-- 0 ",
        "0 1-- 1 a",
        "1 -00 1 a",
        "1 -01 2 b",
        "1 -1- 2 b",
        "2 --- 0 ",
    ];
    assert_eq!(steps(&moore), want);
}

/// One input asked twice on a way has one value, so half of the ways are none.
#[test]
fn a_way_does_not_contradict_itself() {
    let text = "begin 1 > 2; if 2 x > 3 3; if 3 x > 4 5; op 4 a > 6; op 5 b > 6; end 6";
    let machine = graph(Type::Mealy, text).machine();
    assert_eq!(steps(&machine), ["0 0 0 b", "0 1 0 a"]);
}

#[test]
fn what_is_wrong_is_told_with_its_place() {
    let of = |text: &str| -> Vec<String> {
        let machine = graph(Type::Mealy, text).machine();
        let one = |f: &compguru_board::graph::Fault| {
            let block = f.block.clone().unwrap_or_default();
            format!("{} {block} {}", f.code, f.name).trim_end().into()
        };
        machine.faults.iter().map(one).collect()
    };
    assert_eq!(of("end 1"), ["graph_no_begin", "graph_alone 1"]);
    assert_eq!(
        of("begin 1 > 3; begin 2 > 3; end 3"),
        ["graph_two_begins 2"]
    );
    assert_eq!(of("begin 1"), ["graph_open 1"]);
    assert_eq!(of("begin 1 > 2; op 2 a > 1"), ["graph_open 2"]);
    assert_eq!(of("begin 1 > 2; if 2 x > 3 9; end 3"), ["graph_open 2 0"]);
    assert_eq!(of("begin 1 > 2; if 2  > 3 3; end 3"), ["graph_no_input 2"]);
    assert_eq!(
        of("begin 1 > 2; if 2 x,y > 3 3; end 3"),
        ["graph_inputs 2 x,y"]
    );
    assert_eq!(of("begin 1 > 2; op 2 a,R > 3; end 3"), ["graph_name 2 R"]);
    let both = "begin 1 > 2; op 2 a > 3; if 3 a > 4 4; end 4";
    assert_eq!(of(both), ["graph_both 2 a"]);
    // It works without the block that nobody comes to.
    let alone = "begin 1 > 2; op 2 a > 3; op 4 b > 3; end 3";
    assert_eq!(of(alone), ["graph_alone 4"]);
    assert_eq!(graph(Type::Mealy, alone).machine().steps.len(), 1);
}

/// Thirty conditions in a row, each with its own input, have more ways than any
/// table holds.
#[test]
fn too_many_ways_are_refused_at_once() {
    let mut text = String::from("begin 0 > 1");
    for i in 1..=30 {
        text += &format!("; if {i} x{i} > {0} {0}", i + 1);
    }
    let machine = graph(Type::Mealy, &(text + "; end 31")).machine();
    assert_eq!(machine.faults[0].code, "graph_large");
}

/// The outputs after each step. A step is an input that changes, or `c`: C goes
/// down and up again. All inputs are 0 at the start, and R is 1.
fn play(board: &Board, steps: &str) -> Vec<String> {
    const REST: f64 = 20.0;
    let mut board = board.clone();
    let mut now: std::collections::HashMap<&str, bool> = [("C", true), ("R", true)].into();
    let mut presses = vec![];
    for n in ["X1", "X2"] {
        presses.push((0.0, n, false));
    }
    let mut at = 0.0;
    for step in steps.split(' ') {
        at += REST;
        if step == "c" {
            presses.extend([(at, "C", false), (at + REST / 2.0, "C", true)]);
        } else {
            let value = now.entry(step).or_default();
            *value = !*value;
            presses.push((at, step, *value));
        }
    }
    let press = |(at, signal, value): (f64, &str, bool)| Press {
        at,
        signal: signal.into(),
        value,
    };
    board.presses = presses.into_iter().map(press).collect();
    board.time = at + REST;
    let run = run::run(&board, &|| false).unwrap();
    assert_eq!(run.problems, []);
    let after = |i: usize| -> String {
        let at = (i + 1) as f64 * REST - 1.0;
        let on =
            |s: &&run::Signal| !s.input && s.changes.iter().rfind(|c| c.0 <= at).unwrap().1 == '1';
        let names: Vec<&str> = run.signals.iter().filter(on).map(|s| &*s.name).collect();
        names.join("+")
    };
    (0..=steps.split(' ').count()).map(after).collect()
}

const WALK: &str = "c c X1 c c X2 c c c R c R c c";

#[test]
fn it_works_tact_by_tact() {
    let mealy = play(&graph(Type::Mealy, LOOP).board(), WALK);
    let want = [
        "", "Y1", "", "", "Y1", "Y3", "Y3", "Y1", "Y2", "Y1", "", "", "", "Y1", "Y2",
    ];
    assert_eq!(mealy, want);
    // It stays in Y1 while X1 is 0.
    let moore = play(&graph(Type::Moore, LOOP).board(), WALK);
    let want = [
        "", "Y1", "Y1", "Y1", "Y3", "", "", "Y1", "Y2", "", "", "", "", "Y1", "Y2",
    ];
    assert_eq!(moore, want);
}

/// Each clock is told with the state before it and after it, also one that
/// waits. A reset is no clock.
#[test]
fn it_tells_what_it_has_done() {
    let mut board = graph(Type::Mealy, LOOP).board();
    let press = |(at, signal, value): (f64, &str, bool)| Press {
        at,
        signal: signal.into(),
        value,
    };
    let clocks = [10.0, 20.0, 30.0, 50.0].map(|t| [(t - 5.0, "C", false), (t, "C", true)]);
    let others = [
        (0.0, "X1", false),
        (25.0, "X1", true),
        (40.0, "R", false),
        (42.0, "R", true),
    ]; // prettier-ignore
    board.presses = others
        .into_iter()
        .chain(clocks.concat())
        .map(press)
        .collect();
    let tacts = |time: f64| {
        let mut board = board.clone();
        board.time = time;
        let run = run::run(&board, &|| false).unwrap();
        assert_eq!((run.walks.len(), run.walks[0].before), (1, 0));
        run.walks[0].tacts.clone()
    };
    assert_eq!(tacts(9.0), []);
    assert_eq!(tacts(20.0), [(10.0, 0, 1), (20.0, 1, 0)]);
    let all = tacts(60.0);
    assert_eq!(all.len(), 4);
    assert_eq!((all[3].0, all[3].1), (50.0, 0));
}

/// AFDK gets the machine in a library, with the blocks of its graph. There R
/// only holds the outputs, so nobody touches it here.
#[test]
fn afdk_gets_it_as_an_automaton() {
    let board = graph(Type::Moore, LOOP).board();
    let files = write(&board, 46000.0, false).unwrap();
    assert!(files.split.is_empty());
    let library = files.library.unwrap();
    fn first(item: &Entry) -> Option<&Model> {
        match &item.content {
            Content::Element(e) => Some(&e.model),
            _ => item.items.iter().find_map(first),
        }
    }
    let Some(Model::Automaton {
        flags,
        nodes,
        wires,
        ..
    }) = first(&library.item)
    else {
        panic!("an automaton")
    };
    // Its lines are there too. The way back goes round the first operation.
    assert!(wires.len() > 6);
    assert!(wires.iter().all(|w| (w.by[0] == 0) != (w.by[1] == 0)));
    assert_eq!(flags, &[2, 1, 2, 3]);
    let text: Vec<_> = nodes.iter().map(|n| (n.kind, &*n.text, n.links)).collect();
    // The first leg has the highest number there.
    let want = [
        (1, "", [2, 0]),
        (3, "Y3", [3, 0]),
        (4, "X2", [4, 2]),
        (4, "X1", [6, 5]),
        (3, "Y1", [7, 0]),
        (3, "Y2", [7, 0]),
        (2, "", [1, 0]),
    ];
    assert_eq!(text, want);
    let mut back = afp::read(&files.file).unwrap();
    back.library.extend(afp::library(&library).unwrap());
    let walk = "c c X1 c c X2 c c c";
    let ours = play(&board, walk);
    let theirs = play(&back, walk);
    // AFDK begins with ones and takes the first C for a clock.
    assert_eq!(ours[1..], theirs[1..]);
    // Of a machine of Moore R shows the word of the first state there, and the
    // machine itself goes on.
    let held = play(&back, "c c X1 c R c R c c");
    assert_eq!(held[5..], ["", "", "", "Y1", "Y3"], "{held:?}");
}

#[test]
fn a_graph_that_is_not_ready_has_its_legs() {
    let board = graph(Type::Mealy, "begin 1; op 2 a > 1; if 3 x > 9 9").board();
    let names: Vec<&str> = board.names.iter().map(|n| &*n.name).collect();
    assert_eq!(names, ["x", "C", "R", "a"]);
    assert_eq!(play(&board, "c c"), ["", "", ""]);
}

/// A place where nobody comes is no state, so it stops nobody.
#[test]
fn a_block_that_nothing_leads_to_changes_nothing() {
    let text = "begin 1 > 2; op 2 a > 3; if 3 x > 4 5; op 4 b > 8; if 5 y > 6 7; op 6 c > 8; \
                op 7 d > 8; end 8";
    for kind in [Type::Mealy, Type::Moore] {
        let plain = graph(kind, text).machine();
        let more = graph(kind, &format!("{text}; op 9 z > 5")).machine();
        assert_eq!(more.faults.len(), 1);
        assert_eq!((more.states, more.steps), (plain.states, plain.steps));
    }
}

/// The outputs of a graph whose delays from R and from C are these, at the ends
/// of the steps: C rises at 20 and R is 0 from 21 to 23, or so.
fn reset(delays: [f64; 2], presses: &[(f64, &str, bool)]) -> Vec<(f64, char)> {
    let mut graph = graph(Type::Mealy, "begin 1 > 2; op 2 a > 3; op 3 b > 4; end 4");
    graph.delays = delays;
    let mut board = graph.board();
    let press = |&(at, signal, value): &(f64, &str, bool)| Press {
        at,
        signal: signal.into(),
        value,
    };
    board.presses = presses.iter().map(press).collect();
    board.time = 60.0;
    let run = run::run(&board, &|| false).unwrap();
    run.signals
        .into_iter()
        .find(|s| s.name == "a")
        .unwrap()
        .changes
}

#[test]
fn a_reset_and_a_clock_with_other_delays_do_not_mix() {
    let clock = [(0.0, "C", false), (20.0, "C", true)];
    // The word of the clock before the reset would come after it.
    let late = [&clock[..], &[(21.0, "R", false), (23.0, "R", true)]].concat();
    assert_eq!(reset([1.0, 5.0], &late), [(0.0, '0')]);
    // The clock comes while the outputs are still held, and is seen after that.
    let held = [
        &[(0.0, "R", false), (0.0, "C", false)][..],
        &[(20.0, "R", true), (22.0, "C", true)],
    ];
    assert_eq!(reset([5.0, 1.0], &held.concat()), [(0.0, '0'), (25.0, '1')]);
}

/// The inputs get their first values at the moment 0, and that is no clock.
#[test]
fn a_machine_begins_in_its_first_state() {
    let mut board = graph(Type::Mealy, LOOP).board();
    let c = board.library[0]
        .shape
        .left
        .iter()
        .position(|l| l.label == "C")
        .unwrap()
        + 1;
    board.elements[0].inverted = vec![c];
    board.presses = vec![Press {
        at: 0.0,
        signal: "C".into(),
        value: false,
    }];
    board.time = 20.0;
    let run = run::run(&board, &|| false).unwrap();
    assert_eq!(run.states[0].1, 0);
    // The same with an element before it, which answers a little later.
    board.elements[0].inverted.clear();
    board.elements.push(compguru_board::doc::Item {
        part: "inverter".into(),
        at: [-20, 40],
        ..Default::default()
    });
    let at = board.names.iter().position(|n| n.name == "C").unwrap();
    let mut clock = board.names[at].clone();
    board.names[at].name = "K".into();
    clock.at = [-21, 41];
    let mut inverse = clock.clone();
    (inverse.name, inverse.at) = ("K".into(), [-15, 41]);
    board.names.extend([clock, inverse]);
    let run = run::run(&board, &|| false).unwrap();
    assert_eq!(run.problems, []);
    assert_eq!(run.states[0].1, 0);
}

/// A signal may be called like an input of a flip-flop.
#[test]
fn inputs_of_flip_flops_give_way_to_a_signal() {
    let text = "begin 1 > 2; if 2 D1 > 3 2; op 3 y > 4; end 4";
    let machine = graph(Type::Moore, text).machine();
    assert_eq!(machine.steps[0].set, ["DD1"]);
}

/// 498 blocks with 333 names in each: it is said that this is too much, at once.
#[test]
fn a_graph_with_too_many_signals_does_not_take_long() {
    let mut text = String::from("begin 0 > 1");
    for i in 1..=498 {
        let names: Vec<String> = (0..160).map(|k| format!("{:x}", 160 * i + k)).collect();
        text += &format!("; op {i} {} > {}", names.join(","), i + 1);
    }
    let graph = graph(Type::Mealy, &(text + "; end 499"));
    let start = std::time::Instant::now();
    let board = graph.board();
    assert!(board.names.len() <= 130 && start.elapsed().as_secs() < 5);
    assert!(
        graph
            .machine()
            .faults
            .iter()
            .any(|f| f.code == "graph_large")
    );
}
