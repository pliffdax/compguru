//! The formulas of a machine, and how short they are.
use compguru_board::{
    functions::{Function, Functions, Term, functions},
    graph::{Block, Graph, Kind, Machine, Trigger, Type},
    logic::{Cube, Sum, least},
};
use std::{collections::HashMap, time::Instant};

/// Numbers that are the same in every run.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32
    }

    fn below(&mut self, n: usize) -> usize {
        self.next() as usize % n
    }
}

fn holds(cube: &Cube, point: u128) -> bool {
    (point ^ cube.value) & cube.mask == 0
}

fn meet(a: &Cube, b: &Cube) -> bool {
    a.mask & b.mask & (a.value ^ b.value) == 0
}

/// Whether the products have all of a cube, by halves.
fn has_all(terms: &[Cube], cube: Cube) -> bool {
    let near: Vec<Cube> = terms.iter().filter(|t| meet(t, &cube)).copied().collect();
    let Some(open) = near.iter().map(|t| t.mask & !cube.mask).min() else {
        return false;
    };
    if open == 0 {
        return true;
    }
    let bit = open.isolate_lowest_one();
    [0, bit].iter().all(|value| {
        let half = Cube {
            mask: cube.mask | bit,
            value: cube.value | value,
        };
        has_all(&near, half)
    })
}

fn correct(sum: &Sum, on: &[Cube], off: &[Cube]) -> bool {
    on.iter().all(|c| has_all(&sum.terms, *c))
        && !off.iter().any(|o| sum.terms.iter().any(|t| meet(t, o)))
}

fn size(terms: &[Cube]) -> (usize, usize) {
    let digits = terms.iter().map(|t| t.mask.count_ones() as usize);
    (terms.len(), digits.sum())
}

/// The slow way: the first place that is not covered yet gets every product
/// that fits, prime or not.
struct Slow {
    /// The places of each product, and its digits.
    products: Vec<(u32, usize)>,
    known: HashMap<u32, (usize, usize)>,
}

impl Slow {
    fn least(width: u32, on: u32, off: u32) -> (usize, usize) {
        let mut products = vec![];
        for mask in 0..1u128 << width {
            for value in (0..=mask).filter(|v| v & !mask == 0) {
                let cube = Cube { mask, value };
                let places = (0..1u32 << width).filter(|p| holds(&cube, (*p).into()));
                let places = places.fold(0, |all, p| all | 1 << p);
                if places & off == 0 {
                    products.push((places, mask.count_ones() as usize));
                }
            }
        }
        let known = HashMap::from([(0, (0, 0))]);
        Self { products, known }.rest(on)
    }

    fn rest(&mut self, on: u32) -> (usize, usize) {
        if let Some(known) = self.known.get(&on) {
            return *known;
        }
        let first = on.isolate_lowest_one();
        let fit: Vec<_> = self.products.clone();
        let fit = fit.into_iter().filter(|(places, _)| places & first != 0);
        let all = fit.map(|(places, digits)| {
            let (terms, more) = self.rest(on & !places);
            (terms + 1, more + digits)
        });
        let best = all.min().unwrap();
        self.known.insert(on, best);
        best
    }
}

/// The places with this digit in a number of base 3.
fn places(width: u32, mut code: usize) -> [Vec<Cube>; 2] {
    let mut sets = [vec![], vec![]];
    for value in 0..1u128 << width {
        let mask = (1 << width) - 1;
        if let Some(set) = sets.get_mut(code % 3) {
            set.push(Cube { mask, value });
        }
        code /= 3;
    }
    sets
}

fn as_short_as_the_slow_way(width: u32, code: usize) {
    let [on, off] = places(width, code);
    let sum = least(width as usize, &on, &off);
    let word = |of: &[Cube]| of.iter().fold(0, |all, c| all | 1u32 << c.value);
    let slow = Slow::least(width, word(&on), word(&off));
    assert!(correct(&sum, &on, &off), "{width} {code}: {sum:?}");
    assert_eq!(size(&sum.terms), slow, "{width} {code}: {sum:?}");
    assert!(sum.exact, "{width} {code}");
}

#[test]
fn every_function_of_three_digits_is_the_shortest() {
    for code in 0..3usize.pow(8) {
        as_short_as_the_slow_way(3, code);
    }
}

#[test]
fn functions_of_four_digits_are_the_shortest() {
    let mut dice = Dice(7);
    for _ in 0..6000 {
        as_short_as_the_slow_way(4, dice.below(3usize.pow(16)));
    }
}

/// Ten more digits that all products need make a table of all products too large.
/// What is said to be the shortest must be it there too.
#[test]
fn what_is_proven_for_many_digits_is_true() {
    let mut dice = Dice(13);
    let (mut proven, mut longer) = (0, 0);
    for _ in 0..3000 {
        let [on, off] = places(4, dice.below(3usize.pow(16)));
        if on.is_empty() {
            continue;
        }
        let word = |of: &[Cube]| of.iter().fold(0, |all, c| all | 1u32 << c.value);
        let (terms, digits) = Slow::least(4, word(&on), word(&off));
        let more = 1023 << 4;
        let wide = |c: &Cube| Cube {
            mask: c.mask | more,
            value: c.value | more,
        };
        let on: Vec<Cube> = on.iter().map(wide).collect();
        let mut off: Vec<Cube> = off.iter().map(wide).collect();
        off.extend((4..14).map(|i| Cube {
            mask: 1 << i,
            value: 0,
        }));
        let sum = least(14, &on, &off);
        assert!(correct(&sum, &on, &off));
        let shortest = (terms, digits + 10 * terms);
        assert!(size(&sum.terms) >= shortest);
        longer += usize::from(sum.terms.len() > terms);
        if sum.exact {
            proven += 1;
            assert_eq!(size(&sum.terms), shortest, "{sum:?}");
        }
    }
    println!("proven {proven}, longer than needed {longer} of 3000");
    assert!(proven > 500 && longer < 300);
}

fn cube(text: &str) -> Cube {
    text.chars().fold(Cube { mask: 0, value: 0 }, |c, d| Cube {
        mask: c.mask << 1 | u128::from(d != '-'),
        value: c.value << 1 | u128::from(d == '1'),
    })
}

fn text(width: usize, sum: &Sum) -> Vec<String> {
    let digit = |c: &Cube, i: usize| match (c.mask >> i & 1, c.value >> i & 1) {
        (0, _) => '-',
        (_, 0) => '0',
        _ => '1',
    };
    let one = |c: &Cube| (0..width).rev().map(|i| digit(c, i)).collect();
    sum.terms.iter().map(one).collect()
}

#[test]
fn a_sum_reads_from_its_highest_digit() {
    let of = |width, on: &[&str], off: &[&str]| {
        let [on, off] = [on, off].map(|all| all.iter().map(|t| cube(t)).collect::<Vec<_>>());
        let sum = least(width, &on, &off);
        assert!(sum.exact);
        text(width, &sum)
    };
    assert_eq!(of(2, &[], &["--"]), [""; 0]);
    assert_eq!(of(2, &["0-", "1-"], &[]), ["--"]);
    assert_eq!(of(2, &["01", "10"], &["00", "11"]), ["10", "01"]);
    assert_eq!(
        of(
            3,
            &["111", "110", "001", "101"],
            &["000", "010", "100", "011"]
        ),
        ["11-", "-01"]
    );
    // Many digits, and still nobody can write it shorter.
    let wide = [
        "1-----------",
        "01----------",
        "001111111111",
        "000---------",
    ];
    assert_eq!(of(12, &wide[..1], &wide[1..]), ["1-----------"]);
    let off = [
        "001---------",
        "010-------00",
        "0000--------",
        "1---------11",
    ];
    let on = ["011-------11", "1--------00-"];
    assert_eq!(of(12, &on, &off).len(), 2);
}

/// Somebody says 1 and 0 at once. There is no answer, but no end either.
#[test]
fn a_contradiction_is_survived() {
    for width in [0, 1, 4, 20, 128, 500] {
        let all = Cube { mask: 0, value: 0 };
        let one = Cube { mask: 1, value: 1 };
        let high = Cube {
            mask: u128::MAX,
            value: u128::MAX,
        };
        for on in [all, one, high] {
            for off in [all, one, high] {
                least(width, &[on, one], &[off]);
            }
        }
    }
}

/// The leaves of a tree of questions, which never meet.
fn leaves(dice: &mut Dice, width: usize, most: usize) -> Vec<Cube> {
    let mut open = vec![Cube { mask: 0, value: 0 }];
    while open.len() < most {
        let at = dice.below(open.len());
        let bit = 1 << dice.below(width);
        if open[at].mask & bit == 0 {
            open[at].mask |= bit;
            let other = open[at].value | bit;
            open.push(Cube {
                value: other,
                ..open[at]
            });
        }
    }
    open
}

#[test]
fn larger_sums_are_correct() {
    let mut dice = Dice(11);
    for round in 0..600 {
        let width = 5 + round % 36;
        let most = 2 + dice.below((1usize << width.min(8)) - 2);
        let mut sets = [vec![], vec![], vec![]];
        for leaf in leaves(&mut dice, width, most) {
            sets[dice.below(3)].push(leaf);
        }
        let [on, off, _] = sets;
        let sum = least(width, &on, &off);
        assert!(correct(&sum, &on, &off), "{round}");
        assert!(sum.terms.len() <= on.len());
        assert_eq!(sum, least(width, &on, &off));
    }
}

/// As many steps, inputs, digits of the state and outputs as a graph may have.
#[test]
fn the_largest_functions_do_not_take_long() {
    let mut dice = Dice(5);
    let mut rows = vec![];
    // From each state a chain of 32 conditions: all before one are 1.
    for state in 0..125 {
        let start = dice.below(33);
        for last in 0..32 {
            let bit = 1u128 << (start + last);
            let before = bit - (1 << start);
            rows.push(Cube {
                mask: before | bit | 255 << 64,
                value: before | state << 64,
            });
        }
    }
    let start = Instant::now();
    for _ in 0..80 {
        let (on, off): (Vec<Cube>, Vec<Cube>) = rows.iter().partition(|_| dice.below(2) == 0);
        let sum = least(72, &on, &off);
        assert!(sum.terms.len() <= on.len());
    }
    let took = start.elapsed();
    println!("80 functions of 72 digits: {took:?}");
    assert!(took.as_secs() < 10, "{took:?}");
}

/// `op a Y1,Y2 > b` or `if b X1 > c d`, and the begin and the end.
fn graph(kind: Type, trigger: Trigger, text: &str) -> Graph {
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
        trigger,
        blocks: lines.map(block).collect(),
        ..Default::default()
    }
}

/// Y1, then a loop to it while X1 is 0, and then Y2 or Y3 by X2.
const LOOP: &str = "begin 1 > 2; op 2 Y1 > 3; if 3 X1 > 4 2; if 4 X2 > 6 5; op 5 Y3 > 7; \
                    op 6 Y2 > 7; end 7";
const TRIGGERS: [Trigger; 4] = [Trigger::D, Trigger::T, Trigger::Jk, Trigger::Rs];

fn written(terms: &[Term]) -> String {
    let digit = |(name, value): &(String, bool)| format!("{}{name}", if *value { "" } else { "!" });
    let term = |t: &Term| t.iter().map(digit).collect::<Vec<_>>().join(" ");
    terms.iter().map(term).collect::<Vec<_>>().join(" + ")
}

fn lines(all: &[Function], of: fn(&Function) -> &Vec<Term>) -> Vec<String> {
    let line = |f: &Function| format!("{} = {}", f.name, written(of(f)));
    all.iter().map(line).collect()
}

#[test]
fn a_machine_has_formulas() {
    let mealy = functions(&graph(Type::Mealy, Trigger::D, LOOP));
    assert_eq!(
        lines(&mealy.triggers, |f| f.full.as_ref().unwrap()),
        ["D1 = !Q1"]
    );
    assert_eq!(
        lines(&mealy.outputs, |f| f.full.as_ref().unwrap()),
        ["Y1 = !Q1", "Y2 = Q1 X1 X2", "Y3 = Q1 X1 !X2"]
    );
    assert_eq!(
        lines(&mealy.outputs, |f| f.least.as_ref().unwrap()),
        ["Y1 = !Q1", "Y2 = Q1 X1 X2", "Y3 = Q1 X1 !X2"]
    );
    let moore = functions(&graph(Type::Moore, Trigger::Jk, LOOP));
    assert_eq!(
        lines(&moore.triggers, |f| f.full.as_ref().unwrap()),
        [
            "J2 = !Q2 Q1 X1 X2 + !Q2 Q1 X1 !X2",
            "J1 = !Q2 !Q1",
            "K2 = Q2 !Q1 + Q2 Q1",
            "K1 = !Q2 Q1 X1 !X2 + Q2 Q1"
        ]
    );
    assert_eq!(
        lines(&moore.triggers, |f| f.least.as_ref().unwrap()),
        ["J2 = Q1 X1", "J1 = !Q2", "K2 = ", "K1 = Q2 + X1 !X2"]
    );
    assert_eq!(moore.triggers[2].least, Some(vec![vec![]]));
    // The state alone decides, and the begin has no signals.
    assert_eq!(
        lines(&moore.outputs, |f| f.least.as_ref().unwrap()),
        ["Y1 = !Q2 Q1", "Y2 = Q2 Q1", "Y3 = Q2 !Q1"]
    );
}

#[test]
fn a_graph_with_faults_has_no_formulas() {
    let of = |text| functions(&graph(Type::Mealy, Trigger::D, text));
    assert_eq!(of("begin 1 > 2; op 2 a > 1"), Functions::default());
    let alone = of("begin 1 > 2; op 2 a > 3; end 3; op 4 b > 3");
    assert_eq!(
        lines(&alone.outputs, |f| f.least.as_ref().unwrap())[0],
        "a = "
    );
}

#[test]
fn digits_of_the_state_give_way_to_a_signal() {
    let names = |text: &str| {
        let all = functions(&graph(Type::Moore, Trigger::D, text));
        written(all.triggers[0].full.as_ref().unwrap())
    };
    let with = |a: &str, b: &str| {
        names(&format!(
            "begin 1 > 2; if 2 {a} > 3 2; op 3 y > 4; if 4 {b} > 5 4; end 5"
        ))
    };
    assert_eq!(with("a", "Q"), "!Q1 a + Q1 !Q");
    assert_eq!(with("Q1", "Qx"), "!S1 Q1 + S1 !Qx");
    assert_eq!(with("Q7", "S12"), "!Z1 Q7 + Z1 !S12");
}

fn value(terms: &[Term], digits: &HashMap<String, bool>) -> bool {
    let one = |t: &Term| t.iter().all(|(name, value)| digits[name] == *value);
    terms.iter().any(one)
}

/// The flip-flops and gates of the formulas do in every state and for all inputs
/// what the machine does.
fn works(graph: &Graph) {
    let machine: Machine = graph.machine();
    let all = functions(graph);
    assert!(!machine.steps.is_empty(), "{:?}", machine.faults);
    let digits = machine.codes[0].len();
    assert_eq!(all.outputs.len(), machine.outputs.len());
    for of in [
        |f: &Function| f.full.clone().unwrap(),
        |f: &Function| f.least.clone().unwrap(),
    ] {
        let code = |state: usize| -> Vec<(String, bool)> {
            let bits = machine.codes[state].chars().zip((1..=digits).rev());
            bits.map(|(c, i)| (format!("Q{i}"), c == '1')).collect()
        };
        for state in 0..machine.states.len() {
            for word in 0..1u32 << machine.inputs.len() {
                let inputs = machine.inputs.iter().enumerate();
                let inputs = inputs.map(|(i, name)| (name.clone(), word >> i & 1 != 0));
                let now: HashMap<String, bool> = code(state).into_iter().chain(inputs).collect();
                let fits = |s: &&compguru_board::graph::Step| {
                    let mut all = s.when.chars().zip(&machine.inputs);
                    s.from == state && all.all(|(c, name)| c == '-' || (c == '1') == now[name])
                };
                let step = machine.steps.iter().find(fits).unwrap();
                let get = |name: String| {
                    let f = all.triggers.iter().find(|f| f.name == name).unwrap();
                    value(&of(f), &now)
                };
                let mut next: HashMap<String, bool> = HashMap::new();
                for i in 1..=digits {
                    let old = now[&format!("Q{i}")];
                    let new = match graph.trigger {
                        Trigger::D => get(format!("D{i}")),
                        Trigger::T => old != get(format!("T{i}")),
                        Trigger::Jk => match (get(format!("J{i}")), get(format!("K{i}"))) {
                            (false, false) => old,
                            (true, true) => !old,
                            (j, _) => j,
                        },
                        Trigger::Rs => match (get(format!("S{i}")), get(format!("R{i}"))) {
                            (false, false) => old,
                            (true, true) => panic!("S and R are both 1: {graph:?}"),
                            (s, _) => s,
                        },
                    };
                    next.insert(format!("Q{i}"), new);
                }
                assert_eq!(next, code(step.to).into_iter().collect(), "{graph:?}");
                // The clock writes the outputs of the one, and the new state is
                // those of the other.
                let seen = match graph.kind {
                    Type::Mealy => &now,
                    Type::Moore => &next,
                };
                for f in &all.outputs {
                    let want = step.out.contains(&f.name);
                    assert_eq!(value(&of(f), seen), want, "{} {graph:?}", f.name);
                }
            }
        }
    }
}

/// Whether S and R of one flip-flop are 1 together for a code that no state has.
fn clashes(graph: &Graph) -> bool {
    let machine = graph.machine();
    let all = functions(graph);
    let digits = machine.codes[0].len();
    (machine.states.len()..1 << digits).any(|code| {
        (0..1u32 << machine.inputs.len()).any(|word| {
            let state = (1..=digits).map(|i| (format!("Q{i}"), code >> (i - 1) & 1 != 0));
            let inputs = machine.inputs.iter().enumerate();
            let inputs = inputs.map(|(i, name)| (name.clone(), word >> i & 1 != 0));
            let now: HashMap<String, bool> = state.chain(inputs).collect();
            let get = |f: &Function| value(f.least.as_ref().unwrap(), &now);
            let (s, r) = all.triggers.split_at(digits);
            s.iter().zip(r).any(|(s, r)| get(s) && get(r))
        })
    })
}

/// Blocks with lines to anywhere but the begin.
fn any_graph(dice: &mut Dice) -> String {
    let last = 3 + dice.below(10);
    let mut text = String::from("begin 1 > 2");
    for i in 2..last {
        let mut to = || 2 + dice.below(last - 1);
        let (a, b) = (to(), to());
        if dice.below(2) == 0 {
            text += &format!("; if {i} x{} > {a} {b}", dice.below(4));
        } else {
            text += &format!("; op {i} y{},y{} > {a}", dice.below(5), dice.below(5));
        }
    }
    text + &format!("; end {last}")
}

#[test]
fn formulas_do_what_the_machine_does() {
    let mut texts = vec![
        LOOP.to_string(),
        "begin 1 > 2; end 2".into(),
        "begin 1 > 2; if 2 go > 3 2; op 3 a > 4; if 4 x > 5 6; if 6 y > 5 4; op 5 b > 7; end 7"
            .into(),
    ];
    let mut seen = [0; 2];
    let mut dice = Dice(3);
    texts.extend((0..400).map(|_| any_graph(&mut dice)));
    for text in &texts {
        for kind in [Type::Mealy, Type::Moore] {
            for trigger in TRIGGERS {
                works(&graph(kind, trigger, text));
            }
            let graph = graph(kind, Trigger::Rs, text);
            let clash = clashes(&graph);
            assert_eq!(functions(&graph).clash, clash, "{graph:?}");
            seen[usize::from(clash)] += 1;
        }
    }
    assert!(seen.iter().all(|n| *n > 20), "{seen:?}");
}

#[test]
fn an_rs_is_not_asked_for_what_it_has() {
    let all = functions(&graph(Type::Moore, Trigger::Rs, LOOP));
    assert_eq!(
        lines(&all.triggers, |f| f.full.as_ref().unwrap()),
        [
            "S2 = !Q2 Q1 X1 X2 + !Q2 Q1 X1 !X2",
            "S1 = !Q2 !Q1",
            "R2 = Q2 !Q1 + Q2 Q1",
            "R1 = !Q2 Q1 X1 !X2 + Q2 Q1"
        ]
    );
    // Each of the four codes is a state.
    assert!(!all.clash);
    // The digits of the state are not called like the inputs of the flip-flops.
    let text = "begin 1 > 2; if 2 Q1 > 3 2; op 3 y > 4; end 4";
    let named = functions(&graph(Type::Moore, Trigger::Rs, text));
    let full = written(named.triggers[0].full.as_ref().unwrap());
    assert!(full.contains("Z1"), "{full}");
}

/// 40 states from which one chain of 64 conditions begins, each at another place
/// of it, and up to 50 signals in a block.
#[test]
fn the_largest_graph_does_not_take_long() {
    let name = |i: usize| char::from_u32(0x410 + i as u32).unwrap().to_string();
    let mut dice = Dice(9);
    let mut text = String::from("begin 1 > o0");
    for i in 0..40 {
        let signals: Vec<String> = (0..64).filter(|_| dice.below(4) != 0).map(name).collect();
        text += &format!(
            "; op o{i} {} > d{i}",
            signals[..signals.len().min(50)].join(",")
        );
        text += &format!("; if d{i} x0 > c{i} o{}", dice.below(40));
    }
    for i in 0..64 {
        let next = if i == 63 {
            "e".into()
        } else {
            format!("c{}", i + 1)
        };
        text += &format!("; if c{i} x{i} > {next} o{}", dice.below(40));
    }
    text += "; end e";
    let kinds = [Type::Mealy, Type::Moore].into_iter();
    for (kind, trigger) in kinds.flat_map(|k| [(k, Trigger::Jk), (k, Trigger::Rs)]) {
        let graph = graph(kind, trigger, &text);
        let steps = graph.machine().steps.len();
        let start = Instant::now();
        let all = functions(&graph);
        let took = start.elapsed();
        println!(
            "{:?} {steps} steps, {} functions: {took:?}",
            graph.kind,
            all.triggers.len() + all.outputs.len()
        );
        assert!(steps > 1000 && all.outputs.len() == 64);
        assert!(took.as_secs() < 10, "{took:?}");
    }
}
