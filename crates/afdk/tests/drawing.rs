//! Check drawings by themselves: what the lines join must be what the file
//! says is joined, and the elements must compute what the circuit does.
use compguru_afdk::file::{Content, Element, File, Model, Params};
use compguru_afdk::parts::{Function, Kind};
use compguru_afdk::{Device, Storage};
use compguru_net::{Network, Node, Wire};
use std::collections::{BTreeMap, BTreeSet, HashMap};

type Point = [i32; 2];

fn circuit(file: &File) -> &Element {
    match &file.item.content {
        Content::Element(e) => e,
        _ => panic!("a project is a circuit"),
    }
}

struct Joined(HashMap<Point, Point>);
impl Joined {
    fn root(&mut self, p: Point) -> Point {
        let up = *self.0.entry(p).or_insert(p);
        if up == p { p } else { self.root(up) }
    }
    fn join(&mut self, a: Point, b: Point) {
        let (a, b) = (self.root(a), self.root(b));
        self.0.insert(a, b);
    }
}

/// Every net as a set of legs, once from the lines and once from the model.
fn check_drawing(file: &File) {
    let e = circuit(file);
    let Model::Net { nets, pins, .. } = &e.model else {
        panic!("a project is a circuit");
    };
    let mut joined = Joined(HashMap::new());
    let mut named: BTreeMap<&str, Point> = BTreeMap::new();
    for w in &e.wires {
        let [x, y] = w.at;
        joined.join(w.at, [x + w.by[0], y + w.by[1]]);
        assert!(w.by[0] == 0 || w.by[1] == 0, "a slanted line");
        if !w.signal.name.is_empty() {
            let first = *named.entry(&w.signal.name).or_insert(w.at);
            joined.join(w.at, first);
        }
    }
    let mut drawn: BTreeMap<Point, BTreeSet<[i32; 2]>> = BTreeMap::new();
    for (i, s) in e.symbols.iter().enumerate() {
        let left = s.shape.left.iter().map(|l| (s.frame[0] - 1, l.row));
        let right = s.shape.right.iter().map(|l| (s.frame[2] + 1, l.row));
        for (leg, (x, row)) in left.chain(right).enumerate() {
            let root = joined.root([x, s.frame[1] + i32::from(row)]);
            drawn
                .entry(root)
                .or_default()
                .insert([i as i32 + 1, leg as i32 + 1]);
        }
    }
    let drawn: BTreeSet<_> = drawn.into_values().filter(|n| n.len() > 1).collect();
    let stored: BTreeSet<BTreeSet<_>> = nets
        .iter()
        .map(|n| n.ends.iter().copied().collect::<BTreeSet<_>>())
        .filter(|n| n.len() > 1)
        .collect();
    assert_eq!(drawn, stored);
    assert_eq!(pins.len(), named.len());

    // No two signals share a cell in the same direction, and no line runs
    // through an element.
    let mut cells: HashMap<(Point, bool), Point> = HashMap::new();
    for w in &e.wires {
        let across = w.by[0] != 0;
        let length = w.by[0].abs() + w.by[1].abs();
        let step = [w.by[0].signum(), w.by[1].signum()];
        let root = joined.root(w.at);
        for k in 0..=length {
            let p = [w.at[0] + step[0] * k, w.at[1] + step[1] * k];
            if length > 0 {
                let known = *cells.entry((p, across)).or_insert(root);
                assert_eq!(known, root, "two signals at {p:?}");
            }
            for s in &e.symbols {
                let [l, t, r, b] = s.frame;
                let inside = p[0] >= l && p[0] <= r && p[1] >= t && p[1] <= b;
                assert!(!inside, "a line through an element at {p:?}");
            }
        }
        // An end that touches a foreign line would join it.
        for end in [w.at, [w.at[0] + w.by[0], w.at[1] + w.by[1]]] {
            for across in [true, false] {
                if let Some(&other) = cells.get(&(end, across)) {
                    assert_eq!(other, root, "a foreign end at {end:?}");
                }
            }
        }
    }
    for (i, a) in e.symbols.iter().enumerate() {
        for b in &e.symbols[i + 1..] {
            let apart = |k: usize| a.frame[k + 2] < b.frame[k] || b.frame[k + 2] < a.frame[k];
            assert!(apart(0) || apart(1), "elements overlap");
        }
    }
}

/// The state of a flip-flop between two clocks, and its inputs R, S or J, K.
fn next(kind: &Kind, q: bool, d: &[bool]) -> bool {
    match kind {
        Kind::D => d[0],
        Kind::T => q ^ d[0],
        Kind::Rs => d[1] || q && !d[0],
        _ => d[0] && !q || !d[1] && q,
    }
}

/// Values of all named signals. `inputs` holds the drawn inputs and `states`
/// the first outputs of the flip-flops by the number of the element.
fn run(
    file: &File,
    inputs: &HashMap<String, bool>,
    states: &mut HashMap<usize, bool>,
    clock: bool,
) -> HashMap<String, bool> {
    let e = circuit(file);
    let Model::Net {
        nets,
        elements,
        pins,
        ..
    } = &e.model
    else {
        panic!("a project is a circuit");
    };
    let mut at = HashMap::new();
    for (n, net) in nets.iter().enumerate() {
        for &[i, leg] in &net.ends {
            at.insert((i as usize - 1, leg as usize - 1), n);
        }
    }
    let mut kinds = vec![
        Kind::Inverter,
        Kind::Repeater,
        Kind::D,
        Kind::T,
        Kind::Rs,
        Kind::Jk,
        Kind::Generator([[1.0; 3]; 2]),
        Kind::gate(Function::Xor, false, 2).0,
    ];
    for n in [2, 3, 4, 8] {
        for f in [Function::And, Function::Or] {
            kinds.push(Kind::gate(f, false, n).0);
            kinds.push(Kind::gate(f, true, n).0);
        }
    }
    let kinds: Vec<&Kind> = elements
        .iter()
        .map(|e| kinds.iter().find(|k| k.part() == e.part).unwrap())
        .collect();
    let mut values: Vec<Option<bool>> = nets
        .iter()
        .map(|n| (n.pin > 0).then(|| inputs.get(&pins[n.pin as usize - 1].name).copied()))
        .map(Option::flatten)
        .collect();
    // Free legs read as 1. Nothing is known about a net until it is driven.
    for _ in 0..=elements.len() {
        for (i, (kind, e)) in kinds.iter().zip(elements).enumerate() {
            let read: Option<Vec<bool>> = (0..kind.inputs())
                .map(|leg| match at.get(&(i, leg)) {
                    Some(&n) => values[n].map(|v| v ^ (e.inverted[leg] != 0)),
                    None => Some(e.inverted[leg] == 0),
                })
                .collect();
            let first = match (kind, &e.params) {
                (Kind::Generator(_), Params::Generator(times)) => {
                    // The clock rests at 0 and the reset is over.
                    let [low, high, _] = times[0];
                    Some(low < high)
                }
                (k, _) if k.memory() => states.get(&i).copied(),
                (Kind::Repeater, _) => read.map(|r| {
                    assert!(!r[1], "a repeater is switched off");
                    r[0]
                }),
                (Kind::Inverter, _) => read.map(|r| !r[0]),
                (
                    Kind::Gate {
                        function, inverted, ..
                    },
                    _,
                ) => read.map(|r| {
                    let v = match function {
                        Function::And => r.iter().all(|&v| v),
                        Function::Or => r.iter().any(|&v| v),
                        Function::Xor => r[0] ^ r[1],
                    };
                    v ^ inverted
                }),
                _ => unreachable!(),
            };
            let outputs = [first, first.map(|v| !v)];
            for (o, v) in outputs.into_iter().enumerate() {
                let leg = kind.inputs() + o;
                if let (Some(&n), Some(v)) = (at.get(&(i, leg)), v) {
                    values[n] = Some(v ^ (e.inverted[leg] != 0));
                }
            }
        }
    }
    if clock {
        for (i, kind) in kinds.iter().enumerate().filter(|(_, k)| k.memory()) {
            let d: Vec<bool> = kind
                .data()
                .iter()
                .map(|&leg| values[at[&(i, leg)]].unwrap() ^ (elements[i].inverted[leg] != 0))
                .collect();
            let q = states.get_mut(&i).unwrap();
            *q = next(kind, *q, &d);
        }
    }
    let named = nets.iter().zip(&values).filter(|(n, _)| n.pin > 0);
    named
        .map(|(n, v)| (pins[n.pin as usize - 1].name.clone(), v.unwrap()))
        .collect()
}

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn node(id: &str, op: &str, fan_in: usize) -> Node {
    Node {
        id: id.into(),
        op: op.into(),
        width: 1,
        fan_in: fan_in as i64,
        ..Default::default()
    }
}
fn wire(from: &str, to: &str, pin: usize) -> Wire {
    Wire {
        from: format!("{from}.out"),
        to: format!("{to}.in{}", pin + 1),
        width: 1,
    }
}

/// Gates that read earlier ones, and an output for each gate nobody reads.
fn random(r: &mut Random, inputs: usize, gates: usize, states: usize) -> (Network, Vec<Storage>) {
    let mut nodes: Vec<Node> = (0..inputs)
        .map(|i| node(&format!("x{i}"), "INPUT", 0))
        .collect();
    nodes.extend((0..states).map(|i| node(&format!("q{i}"), "INPUT", 0)));
    let mut wires = vec![];
    let mut read = BTreeSet::new();
    for g in 0..gates {
        let ops = [
            "AND",
            "OR",
            "NAND",
            "NOR",
            "XOR",
            "XNOR",
            "NOT",
            "BUF",
            "INV_INPUT",
        ];
        let op = ops[r.below(ops.len())];
        let fan_in = if matches!(op, "NOT" | "BUF" | "INV_INPUT") {
            1
        } else {
            2 + r.below(9)
        };
        let id = format!("g{g}");
        for pin in 0..fan_in {
            let sources = if op == "INV_INPUT" {
                inputs
            } else {
                nodes.len()
            };
            let from = nodes[r.below(sources)].id.clone();
            wires.push(wire(&from, &id, pin));
            read.insert(from);
        }
        nodes.push(node(&id, op, fan_in));
    }
    let pick = |r: &mut Random| nodes[r.below(nodes.len())].id.clone();
    let mut storage = vec![];
    for s in 0..states {
        let kind = ["D", "T", "JK", "RS"][r.below(4)];
        let data: Vec<String> = match kind {
            "JK" => vec![pick(r), pick(r)],
            // R and S must not meet, so one of them is a constant below.
            "RS" => vec![pick(r), "zero".into()],
            _ => vec![pick(r)],
        };
        read.extend(data.iter().cloned());
        storage.push(Storage {
            id: format!("q{s}"),
            device: Device {
                kind: kind.into(),
                width: 1,
                initial: r.below(2).to_string(),
                edge: ["rising", "falling"][r.below(2)].into(),
                ..Default::default()
            },
            data,
            ..Default::default()
        });
    }
    let mut zero = node("zero", "CONST", 0);
    zero.value = "0".into();
    if read.contains("zero") {
        nodes.push(zero);
    }
    for g in (0..gates)
        .map(|g| format!("g{g}"))
        .filter(|g| !read.contains(g))
    {
        let id = format!("y{g}");
        nodes.push(node(&id, "OUTPUT", 1));
        wires.push(wire(&g, &id, 0));
    }
    if nodes.iter().all(|n| n.op != "OUTPUT") {
        nodes.push(node("y", "OUTPUT", 1));
        wires.push(wire(&format!("g{}", gates - 1), "y", 0));
    }
    (Network::new(nodes, wires), storage)
}

#[test]
fn random_circuits_keep_their_lines_and_their_functions() {
    let mut r = Random(0x5eed);
    let mut drawn = 0;
    for round in 0..400 {
        // Some do not fit on a screen and are cut up by names.
        let most = if round % 20 == 0 { 90 } else { 24 };
        let (inputs, gates) = (1 + r.below(5), 1 + r.below(most));
        let (network, _) = random(&mut r, inputs, gates, 0);
        let Ok(plan) = network.compile() else {
            continue;
        };
        let file = compguru_afdk::project(1.0, &network, &[]).unwrap();
        assert_eq!(File::read(&file.write().unwrap()).unwrap(), file, "{round}");
        check_drawing(&file);
        for row in 0..1 << inputs {
            let given = (0..inputs)
                .map(|i| (format!("x{i}"), row >> (inputs - 1 - i) & 1 == 1))
                .collect();
            let values = run(&file, &given, &mut HashMap::new(), false);
            let expected = plan.evaluate_row(row).unwrap();
            let views = file.views.as_ref().unwrap();
            for (n, v) in network.nodes().iter().zip(expected) {
                if n.op == "OUTPUT" {
                    assert_eq!(values[&n.id], v == 1, "{round}: {} in row {row}", n.id);
                    let column = views.columns.iter().position(|c| c.name == n.id).unwrap();
                    assert_eq!(views.rows[row + 1][column], i32::from(v));
                }
            }
        }
        drawn += 1;
    }
    assert!(drawn > 300, "{drawn}");
}

#[test]
fn random_machines_go_through_the_same_states() {
    let mut r = Random(0xc10c);
    let mut drawn = 0;
    for round in 0..300 {
        let (inputs, gates, states) = (1 + r.below(3), 1 + r.below(16), 1 + r.below(5));
        let (network, storage) = random(&mut r, inputs, gates, states);
        let Ok(file) = compguru_afdk::project(1.0, &network, &storage) else {
            continue;
        };
        check_drawing(&file);
        let mut loads = HashMap::new();
        for id in storage.iter().flat_map(|s| &s.data) {
            *loads.entry(id.as_str()).or_insert(0) += 1;
        }
        let plan = network.compile_with_loads(&loads).unwrap();
        let mut q: Vec<bool> = storage.iter().map(|s| s.device.initial == "1").collect();
        let at = |id: &str| network.nodes().iter().position(|n| n.id == id).unwrap();
        // Find which element keeps which state by the name of its output.
        let e = circuit(&file);
        let Model::Net { nets, pins, .. } = &e.model else {
            unreachable!()
        };
        let mut kept = HashMap::new();
        for net in nets.iter().filter(|n| n.pin > 0) {
            let name = &pins[net.pin as usize - 1].name;
            let Some(s) = storage.iter().position(|s| &s.id == name) else {
                continue;
            };
            for &[i, leg] in &net.ends {
                let symbol = &e.symbols[i as usize - 1];
                if symbol.shape.title == "T" && leg as usize == symbol.shape.left.len() + 1 {
                    kept.insert(i as usize - 1, q[s]);
                }
            }
        }
        for tick in 0..12 {
            let x: Vec<u16> = (0..inputs).map(|_| r.below(2) as u16).collect();
            let words: Vec<u16> = x
                .iter()
                .copied()
                .chain(q.iter().map(|&q| q.into()))
                .collect();
            let values = plan.evaluate_inputs(&words).unwrap();
            let given = x
                .iter()
                .enumerate()
                .map(|(i, &v)| (format!("x{i}"), v == 1));
            let seen = run(&file, &given.collect(), &mut kept, true);
            for (n, &v) in network.nodes().iter().zip(&values) {
                let state = storage.iter().any(|s| s.id == n.id);
                if n.op == "OUTPUT" || state && seen.contains_key(&n.id) {
                    assert_eq!(seen[&n.id], v == 1, "{round}, clock {tick}: {}", n.id);
                }
            }
            for (q, s) in q.iter_mut().zip(&storage) {
                let d: Vec<bool> = s.data.iter().map(|id| values[at(id)] == 1).collect();
                *q = match s.device.kind.as_str() {
                    "D" => d[0],
                    "T" => *q ^ d[0],
                    "JK" => d[0] && !*q || !d[1] && *q,
                    _ => d[1] || !d[0] && *q,
                };
            }
        }
        drawn += 1;
    }
    assert!(drawn > 200, "{drawn}");
}

/// Words, shifts and counters become flip-flops of single digits.
#[test]
fn words_step_as_registers_and_counters_do() {
    let cases = [
        ("counter", "up", 10),
        ("counter", "down", 10),
        ("counter", "up", 0),
    ];
    let more = [
        ("counter", "down", 0),
        ("register", "left", 0),
        ("register", "right", 0),
    ];
    for (kind, action, modulus) in cases
        .into_iter()
        .chain(more)
        .chain([("register", "load", 0)])
    {
        let word = |id: &str, op: &str, width| Node {
            width,
            ..node(id, op, 0)
        };
        let whole = |w: Wire| Wire { width: 4, ..w };
        let serial = matches!(action, "left" | "right");
        let nodes = vec![
            word("d", "INPUT", if serial { 1 } else { 4 }),
            word("q", "INPUT", 4),
            word("y", "OUTPUT", 4),
        ];
        let network = Network::new(nodes, vec![whole(wire("q", "y", 0))]);
        let device = Device {
            kind: kind.into(),
            width: 4,
            modulus,
            initial: "0110".into(),
            edge: "falling".into(),
        };
        let data = if kind == "counter" {
            vec![]
        } else {
            vec!["d".into()]
        };
        let storage = [Storage {
            id: "q".into(),
            device,
            data,
            action: action.into(),
        }];
        let file = compguru_afdk::project(1.0, &network, &storage).unwrap();
        check_drawing(&file);
        let e = circuit(&file);
        let mut kept = HashMap::new();
        for w in &e.wires {
            let digit = w
                .signal
                .name
                .strip_prefix('q')
                .and_then(|d| d.parse::<i32>().ok());
            let source = e
                .symbols
                .iter()
                .position(|s| s.shape.title == "T" && w.at == [s.frame[2] + 1, s.frame[1] + 1]);
            if let (Some(k), Some(i)) = (digit, source) {
                kept.insert(i, 0b0110 >> k & 1 == 1);
            }
        }
        assert_eq!(kept.len(), 4);
        let mut q = 0b0110;
        for tick in 0..20 {
            let d = tick * 7 % 16;
            let mut given: HashMap<String, bool> =
                (0..4).map(|k| (format!("d{k}"), d >> k & 1 == 1)).collect();
            given.insert("d".into(), d & 1 == 1);
            let seen = run(&file, &given, &mut kept, true);
            let shown = (0..4).fold(0, |v, k| v | i32::from(seen[&format!("y{k}")]) << k);
            assert_eq!(shown, q, "{kind} {action} {modulus} at {tick}");
            let size = if modulus == 0 { 16 } else { modulus as i32 };
            q = match action {
                "up" => (q + 1) % size,
                "down" => (q + size - 1) % size,
                "left" => q << 1 & 15 | d & 1,
                "right" => q >> 1 | (d & 1) << 3,
                _ => d,
            };
        }
    }
}

#[test]
fn a_circuit_is_drawn_from_the_left_to_the_right() {
    let mut nodes: Vec<_> = ["a", "b", "c", "d"].map(|x| node(x, "INPUT", 0)).into();
    let mut wires = vec![];
    for (id, inputs) in [
        ("ab", ["a", "b"].as_slice()),
        ("cd", &["c", "d"]),
        ("bd", &["b", "d"]),
        ("abc", &["ab", "c"]),
        ("bda", &["bd", "a"]),
        ("f", &["abc", "bda", "cd"]),
        ("g", &["ab", "cd"]),
    ] {
        nodes.push(node(id, "NAND", inputs.len()));
        wires.extend(inputs.iter().enumerate().map(|(k, from)| wire(from, id, k)));
    }
    for (out, from) in [("F", "f"), ("G", "g")] {
        nodes.push(node(out, "OUTPUT", 1));
        wires.push(wire(from, out, 0));
    }
    let network = Network::new(nodes, wires);
    let file = compguru_afdk::project(1.0, &network, &[]).unwrap();
    check_drawing(&file);
    let e = circuit(&file);
    let Model::Net { nets, pins, .. } = &e.model else {
        panic!("a project is a circuit");
    };
    let mut fed = BTreeSet::new();
    let edge = |i: i32| e.symbols[i as usize - 1].frame;
    for net in nets
        .iter()
        .filter(|n| n.pin == 0 || pins[usize::from(n.pin) - 1].kind == 4)
    {
        let output = |end: &&[i32; 2]| end[1] as usize > e.symbols[end[0] as usize - 1].left.len();
        let [from, _] = *net.ends.iter().find(output).unwrap();
        for [to, _] in net.ends.iter().filter(|end| !output(end)) {
            assert!(edge(from)[2] < edge(*to)[0]);
            fed.insert(*to);
        }
    }
    // What only the inputs feed stands in the first column.
    let first: BTreeSet<_> = (1..=e.symbols.len() as i32)
        .filter(|i| !fed.contains(i))
        .map(|i| edge(i)[0])
        .collect();
    assert_eq!(first.len(), 1);
    let turns = e.wires.iter().filter(|w| w.by[1] != 0).count();
    assert!(turns <= e.symbols.len(), "{turns}");
    let far = |k: usize| e.symbols.iter().map(|s| s.frame[k]).max().unwrap();
    assert!(far(2) < 60 && far(3) < 40, "{} x {}", far(2), far(3));
}
