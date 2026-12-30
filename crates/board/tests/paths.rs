//! The ways through a whole graph.
use compguru_board::{
    graph::{Block, Exit, Graph, Kind},
    paths::{Line, Paths, paths},
};

/// `op a Y1 > b` or `if b X1 > c d`, and the begin and the end.
fn graph(text: &str) -> Graph {
    let block = |line: &str| {
        let (left, right) = line.trim().split_once(" > ").unwrap_or((line.trim(), ""));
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
            text: left.next().unwrap_or_default().into(),
            next: to.next(),
            other: to.next(),
            ..Default::default()
        }
    };
    Graph {
        blocks: text.split(';').map(block).collect(),
        ..Default::default()
    }
}

/// `1 2 ¬3`: the blocks one after another, with ¬ where the line leaves at 0.
fn written(all: &[Vec<Line>]) -> Vec<String> {
    let one = |(id, exit): &Line| match exit {
        Exit::Next => id.clone(),
        Exit::Other => format!("¬{id}"),
    };
    let line = |l: &Vec<Line>| l.iter().map(one).collect::<Vec<_>>().join(" ");
    all.iter().map(line).collect()
}

#[test]
fn a_graph_has_ways_to_the_end_and_circles() {
    let all = paths(&graph(
        "begin 1 > 2; op 2 a > 3; if 3 x > 5 4; if 4 y > 6 2; op 5 b > 7; op 6 c > 7; \
         if 7 z > 8 9; op 8 d > 9; end 9",
    ));
    let whole = [
        "1 2 3 5 7 8",
        "1 2 3 5 ¬7",
        "1 2 ¬3 4 6 7 8",
        "1 2 ¬3 4 6 ¬7",
    ];
    assert_eq!(written(&all.whole), whole);
    assert_eq!(written(&all.circles), ["2 ¬3 ¬4"]);
    assert!(!all.more);
}

/// Two entries to one circle, and a condition that waits.
#[test]
fn a_circle_is_told_once() {
    let all = paths(&graph(
        "begin 1 > 2; if 2 x > 3 4; op 3 a > 4; op 4 b > 5; if 5 y > 6 3; if 6 z > 7 6; end 7",
    ));
    assert_eq!(written(&all.whole), ["1 2 3 4 5 6", "1 ¬2 4 5 6"]);
    assert_eq!(written(&all.circles), ["3 4 ¬5", "¬6"]);
}

/// One input has one value until the next operation, and any after it.
#[test]
fn a_way_that_contradicts_itself_is_none() {
    let all = paths(&graph(
        "begin 1 > 2; if 2 x > 3 3; if 3 x > 4 5; end 4; end 5",
    ));
    assert_eq!(written(&all.whole), ["1 2 3", "1 ¬2 ¬3"]);
    let all = paths(&graph(
        "begin 1 > 2; if 2 x > 3 3; op 3 a > 4; if 4 x > 5 6; end 5; end 6",
    ));
    assert_eq!(all.whole.len(), 4);
}

#[test]
fn a_tangle_does_not_hang() {
    assert_eq!(paths(&graph("begin 1 > 2; op 2 a > 1")), Paths::default());
    // Each of 60 operations goes to one of the two next ones.
    let mut text = String::from("begin b > 0");
    for i in 0..60 {
        let next = |n: usize| {
            if i + n < 60 {
                (i + n).to_string()
            } else {
                "e".into()
            }
        };
        text += &format!("; if {i} x{i} > o{i} {}; op o{i} a > {}", next(1), next(2));
    }
    let all = paths(&graph(&(text + "; end e")));
    assert!(all.more || all.whole.is_empty(), "{}", all.whole.len());
    assert!(all.whole.len() <= 200);
}

/// After an operation of Mealy the machine waits for the clock, and the input
/// that was 0 may be 1 then.
#[test]
fn an_input_may_change_where_a_tact_ends() {
    let all = paths(&graph(
        "begin 1 > 2; if 2 x > 3 4; op 3 a > 4; if 4 x > 5 6; op 5 b > 7; op 6 c > 7; end 7",
    ));
    let want = ["1 2 3 4 5", "1 2 3 ¬4 6", "1 ¬2 4 5", "1 ¬2 ¬4 6"];
    assert_eq!(written(&all.whole), want);
    // One comes to 3 with x = 1 first, and with any x after that.
    let all = paths(&graph(
        "begin 1 > 2; if 2 x > 3 9; if 3 x, > 4 5; op 4 b > 3; op 5 a > 3; end 9",
    ));
    assert_eq!(written(&all.circles), ["3 4", "¬3 5"]);
}

#[test]
fn there_are_never_more_than_a_person_reads() {
    let mut text = String::from("begin b > o0");
    for i in 0..60 {
        let next = if i == 59 {
            "e".into()
        } else {
            format!("o{}", i + 1)
        };
        text += &format!("; op o{i} a > c{i}; if c{i} x{i} > {next} o{}", i * 7 % 60);
    }
    let all = paths(&graph(&(text + "; end e")));
    assert!(all.more && all.whole.len() + all.circles.len() <= 200);
}
