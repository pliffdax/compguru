use compguru_net::*;
use serde_json::{Value, json};

fn raw() -> Value {
    json!({
        "nodes": [
            {"id":"Вихід", "op":"OUTPUT", "width":3},
            {"id":"B", "op":"INPUT", "width":3},
            {"id":"A", "op":"INPUT", "width":3},
            {"id":"g", "op":"AND", "fanIn":2, "width":3}
        ],
        "wires": [
            {"from":"B.out", "to":"g.in2", "width":3},
            {"from":"A.out", "to":"g.in1", "width":3},
            {"from":"g.out", "to":"Вихід.in1", "width":3}
        ]
    })
}

fn changed(change: impl FnOnce(&mut Value)) -> Network {
    let mut raw = raw();
    change(&mut raw);
    serde_json::from_value(raw).unwrap()
}

#[test]
fn declaration_order_and_gate_ports_have_distinct_meanings() {
    let net = changed(|_| {});
    let plan = net.compile().unwrap();
    assert_eq!(plan.input_bits(), 6);
    assert_eq!(plan.inputs(), [1, 2]);
    assert_eq!(plan.outputs(), [0]);
    assert_eq!(plan.order(), [2, 1, 3, 0]);
    assert_eq!(plan.drivers()[3], [2, 1]);
    assert_eq!(plan.loads(), [0, 1, 1, 1]);
}

#[test]
fn a_network_that_cannot_work_names_the_place() {
    let refused = |change: fn(&mut Value)| changed(change).compile().unwrap_err();
    for (change, code, field) in [
        (
            (|v| v["wires"] = json!([])) as fn(&mut Value),
            "missing_driver",
            "Вихід.in1",
        ),
        (
            |v| v["wires"][0]["width"] = json!(2),
            "width_mismatch",
            "g.in2",
        ),
        (
            |v| v["wires"][0]["from"] = json!("g.out"),
            "combinational_cycle",
            "g.in2",
        ),
        (
            |v| v["wires"][0]["from"] = json!("n.out"),
            "missing_node",
            "n.out",
        ),
        (
            |v| v["wires"][0]["to"] = json!("g.in02"),
            "invalid_port",
            "g.in02",
        ),
        (
            |v| v["wires"][1]["to"] = json!("g.in2"),
            "multiple_drivers",
            "g.in2",
        ),
        (
            |v| v["nodes"][3]["op"] = json!("MAGIC"),
            "unknown_gate",
            "g.op",
        ),
        (|v| v["nodes"][1]["id"] = json!("A"), "duplicate_node", "A"),
        (
            |v| v["nodes"] = json!([]),
            "network_size_limit",
            "input.network",
        ),
    ] {
        assert_eq!(refused(change), Diagnostic::new(code, field));
    }
}

#[test]
fn a_row_is_the_words_of_the_inputs_one_after_another() {
    let net = changed(|_| {});
    let plan = net.compile().unwrap();
    for row in 0..64u16 {
        let (b, a) = (row >> 3, row & 7);
        let values = plan.evaluate_row(row.into()).unwrap();
        assert_eq!(values, [a & b, b, a, a & b]);
        assert_eq!(plan.evaluate_inputs(&[b, a]).unwrap(), values);
    }
    assert_eq!(plan.evaluate_row(64).unwrap_err().code, "invalid_row");
    assert_eq!(
        plan.evaluate_inputs(&[8, 0]).unwrap_err().code,
        "invalid_row"
    );
}

#[test]
fn an_inverted_gate_inverts_once_and_all_sixteen_digits() {
    for (op, answer) in [
        ("AND", 0),
        ("OR", 0xffff),
        ("XOR", 0x5aa5),
        ("NAND", 0xffff),
        ("NOR", 0),
        ("XNOR", 0xa55a),
    ] {
        let net: Network = serde_json::from_value(json!({
            "nodes":[
                {"id":"x","op":"CONST","value":"1111111100000000","width":16},
                {"id":"y","op":"CONST","value":"0000000011111111","width":16},
                {"id":"z","op":"CONST","value":"1010010101011010","width":16},
                {"id":"t","op":op,"fanIn":3,"width":16},
                {"id":"o","op":"OUTPUT","width":16}],
            "wires":[
                {"from":"x.out","to":"t.in1","width":16},{"from":"y.out","to":"t.in2","width":16},
                {"from":"z.out","to":"t.in3","width":16},{"from":"t.out","to":"o.in1","width":16}]
        }))
        .unwrap();
        let values = net.compile().unwrap().evaluate_row(0).unwrap();
        assert_eq!(values[4], answer, "{op}");
    }
}

#[test]
fn a_table_has_a_limit_and_one_moment_has_none() {
    let net = changed(|v| {
        for n in v["nodes"].as_array_mut().unwrap() {
            n["width"] = json!(16);
        }
        for w in v["wires"].as_array_mut().unwrap() {
            w["width"] = json!(16);
        }
    });
    let plan = net.compile().unwrap();
    assert_eq!(
        plan.evaluate_row(0).unwrap_err().code,
        "analysis_size_limit"
    );
    let values = plan.evaluate_inputs(&[0xff00, 0x0ff0]).unwrap();
    assert_eq!(values[0], 0x0f00);
}
