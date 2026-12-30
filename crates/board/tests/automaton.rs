//! State machines as AFDK compiles them. All of them stood on one sheet of AFDK
//! with common inputs, and `seen` is what it showed after each step.
use compguru_afdk::file::{Bits, Leg, Model, Params, Pin, Shape};
use compguru_board::{
    doc::{Board, Body, Item, Name, Own, Press},
    run,
};

struct Machine {
    /// 1 for Mealy, 2 for Moore.
    kind: u8,
    /// Words of the outputs, conditions, states and inputs of the triggers.
    tables: [([u16; 2], &'static [u8]); 4],
    size: [u16; 2],
    cube: &'static [u8],
    /// Y3, Y2 and Y1 as one digit: at the start, and after each step.
    seen: &'static str,
}

/// Which input changes: X1, X2, C or R. All of them are 1 at the start.
const STEPS: &str = "rrcccccc2cc2cc1ccccrccrrcccccccccc222cccc2cc11ccccrrcccc2ccccrccrcccccccc1cc\
            cccc2cccccccrrccrrcccc1cccc2cccc1ccrccccrcccc";

const MACHINES: [Machine; 6] = [
    // a branch, Mealy
    Machine {
        kind: 1,
        tables: [
            ([3, 3], &[231, 0]),
            ([6, 2], &[5, 64]),
            ([2, 1], &[64]),
            ([6, 1], &[232]),
        ],
        size: [3, 2],
        cube: &[2, 1, 0, 0, 0, 0, 0, 0, 0, 1, 2, 1, 0, 0, 0, 1, 0, 2],
        seen: "7777777777777777777777177777117711777771177711117717777711177177777117711777\
            1166111661166771177661117711177111667777771166",
    },
    // a branch, Moore
    Machine {
        kind: 2,
        tables: [
            ([3, 3], &[231, 0]),
            ([6, 2], &[5, 64]),
            ([3, 2], &[24]),
            ([8, 2], &[222, 204]),
        ],
        size: [3, 3],
        cube: &[
            2, 1, 0, 0, 0, 0, 1, 0, 3, 0, 0, 0, 3, 2, 1, 0, 0, 0, 0, 0, 0, 1, 0, 2, 0, 0, 0,
        ],
        seen: "7777777777777777777777177777117711777771177711117717777711177177777117711777\
            1166777116677771177667771177711777117777771166",
    },
    // one after another, Mealy
    Machine {
        kind: 1,
        tables: [
            ([4, 3], &[229, 64]),
            ([2, 2], &[0]),
            ([3, 2], &[24]),
            ([6, 2], &[222, 192]),
        ],
        size: [1, 3],
        cube: &[2, 1, 0, 3, 2, 1, 1, 3, 2],
        seen: "7777777777777777777777477711224411222224411122224417772244411277777112244111\
            2244111224411772277441112244411222447777774411",
    },
    // one after another, Moore
    Machine {
        kind: 2,
        tables: [
            ([4, 3], &[229, 64]),
            ([2, 2], &[0]),
            ([4, 2], &[27]),
            ([8, 2], &[222, 252]),
        ],
        size: [1, 4],
        cube: &[2, 1, 0, 3, 2, 1, 4, 3, 2, 1, 0, 3],
        seen: "7777777777777777777777177722447711222224477711112247777711122477777112244777\
            1122444771122774477771112244477111227777771122",
    },
    // a loop and two branches, Mealy
    Machine {
        kind: 1,
        tables: [
            ([4, 3], &[230, 32]),
            ([8, 2], &[15, 212]),
            ([2, 1], &[64]),
            ([8, 1], &[234]),
        ],
        size: [4, 2],
        cube: &[
            2, 1, 0, 0, 0, 0, 0, 0, 0, 1, 3, 1, 0, 0, 0, 1, 2, 2, 0, 0, 0, 1, 0, 3,
        ],
        seen: "7777777777777777777777177777117711777771177711117717777711177177777117711777\
            1144111221122771177221117711177111447777771144",
    },
    // a loop and two branches, Moore
    Machine {
        kind: 2,
        tables: [
            ([4, 3], &[230, 32]),
            ([8, 2], &[15, 212]),
            ([4, 2], &[27]),
            ([12, 2], &[223, 237, 204]),
        ],
        size: [4, 4],
        cube: &[
            2, 1, 0, 0, 0, 0, 1, 0, 4, 1, 0, 5, 0, 0, 0, 4, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 2,
            2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 1, 3, 0, 0, 0, 0, 0, 0,
        ],
        seen: "7777777777777777777777177711111111111111111111111117771111111177777111111111\
            4477111227711772277771111111111111447777774477",
    },
];

const LEGS: [&str; 4] = ["x2", "x1", "c", "r"];
const OUTPUTS: [&str; 3] = ["y3", "y2", "y1"];

fn sheet(machine: &Machine) -> Board {
    let pin = |name: &str, kind, leg, width| Pin {
        width,
        kind,
        inverted: 0,
        shown: 1,
        leg,
        name: name.into(),
    };
    let mut tables: [Bits; 5] = Default::default();
    for (table, (size, bytes)) in tables.iter_mut().zip(machine.tables) {
        (table.size, table.bytes) = (size, bytes.into());
    }
    let model = Model::Automaton {
        flags: [machine.kind, 1, 2, 3],
        nodes: vec![],
        wires: vec![],
        tables,
        size: machine.size,
        depth: 3,
        cube: machine.cube.into(),
        pins: vec![
            pin("X", 2, 1, 2),
            pin("Y", 4, 5, 3),
            pin("C", 2, 3, 1),
            pin("R", 2, 4, 1),
        ],
    };
    let side = |names: &[&str]| -> Vec<Leg> {
        let leg = |(i, name): (usize, &&str)| Leg {
            label: (*name).into(),
            row: i as u8 + 1,
            ..Default::default()
        };
        names.iter().enumerate().map(leg).collect()
    };
    let name = |(i, name): (usize, &&str), x| Name {
        name: (*name).into(),
        at: [x, i as i32 + 1],
        ..Default::default()
    };
    let left = LEGS.iter().enumerate().map(|n| name(n, -1));
    let right = OUTPUTS.iter().enumerate().map(|n| name(n, 11));
    Board {
        elements: vec![Item {
            part: "fsm".into(),
            ..Default::default()
        }],
        names: left.chain(right).collect(),
        library: vec![Own {
            key: "fsm".into(),
            part: Some([7777, 1]),
            shape: Shape {
                left: side(&LEGS),
                right: side(&OUTPUTS),
                fields: 2,
                column: 3,
                size: [10, 5],
                ..Default::default()
            },
            body: Body::Model(Box::new((model, Params::Automaton([1.0; 2])))),
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// How long the circuit rests after each step.
const REST: f64 = 10.0;

#[test]
fn an_automaton_does_what_it_does_in_afdk() {
    let mut now = [true; 4];
    let press = |(i, step): (usize, char)| {
        let signal = ["x1", "x2", "c", "r"]["12cr".find(step).unwrap()];
        let leg = LEGS.iter().position(|l| *l == signal).unwrap();
        now[leg] = !now[leg];
        Press {
            at: (i + 1) as f64 * REST,
            signal: signal.into(),
            value: now[leg],
        }
    };
    let presses: Vec<Press> = STEPS.chars().enumerate().map(press).collect();
    for (i, machine) in MACHINES.iter().enumerate() {
        let mut board = sheet(machine);
        board.presses.clone_from(&presses);
        board.time = (presses.len() + 1) as f64 * REST;
        let run = run::run(&board, &|| false).unwrap();
        assert_eq!(run.problems, []);
        let digit = |step: usize| {
            let at = (step + 1) as f64 * REST - 1.0;
            let bit = |word: u32, name: &&str| {
                let signal = run.signals.iter().find(|s| s.name == **name).unwrap();
                let last = signal.changes.iter().rfind(|c| c.0 <= at).unwrap();
                word << 1 | u32::from(last.1 == '1')
            };
            char::from_digit(OUTPUTS.iter().fold(0, bit), 10).unwrap()
        };
        let seen: String = (0..=presses.len()).map(digit).collect();
        assert_eq!(seen, machine.seen, "{i}");
    }
}

type Damage<'a> = &'a dyn Fn(&mut [Bits; 5], &mut [u16; 2], &mut u8, &mut Vec<u8>);

/// A damaged file has tables that do not fit each other.
#[test]
fn a_damaged_automaton_stands_still() {
    let mut board = sheet(&MACHINES[4]);
    board.presses = vec![Press {
        at: 1.0,
        signal: "r".into(),
        value: false,
    }];
    board.time = 5.0;
    let damage = |act: &dyn Fn(&mut Model)| {
        let mut board = board.clone();
        let Body::Model(body) = &mut board.library[0].body else {
            panic!("a model")
        };
        act(&mut body.0);
        run::run(&board, &|| false).unwrap()
    };
    let with = |act: Damage| {
        damage(&|m| {
            if let Model::Automaton {
                tables,
                size,
                depth,
                cube,
                ..
            } = m
            {
                act(tables, size, depth, cube);
            }
        })
    };
    with(&|_, _, _, cube| cube.clear());
    with(&|_, _, _, cube| cube.fill(255));
    with(&|_, size, depth, _| (*size, *depth) = ([u16::MAX; 2], 0));
    with(&|tables, _, _, _| tables.iter_mut().for_each(|t| t.bytes.clear()));
    with(&|tables, _, _, _| tables[0].size = [u16::MAX; 2]);
    let run = damage(&|m| {
        if let Model::Automaton { pins, .. } = m {
            pins.pop();
        }
    });
    assert!(!run.problems.is_empty());
}
