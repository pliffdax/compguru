//! Libraries of the program, by the commands that the page gives.
use compguru_editor::{Store, ask};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
};

#[path = "../../plugins/examples/pack.rs"]
mod packed;

/// The library of this repository. It is built in its folder, so only once.
static GRAY: LazyLock<Vec<u8>> = LazyLock::new(|| packed::build(&source()));
fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/gray")
}

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn call(store: &Store, command: &str, body: Value) -> Result<Value, String> {
    let done = ask(store, command, &body.to_string(), &|| false);
    let done = done.map_err(|e| e.code.to_owned())?;
    Ok(serde_json::from_str(&done).unwrap())
}

/// The wheel: its page asks, keeps something and gives a circuit.
#[test]
fn a_page_asks_keeps_and_gives() {
    use base64::prelude::{BASE64_STANDARD, Engine as _};
    let folder = Folder(std::env::temp_dir().join(format!("compguru-page-{}", std::process::id())));
    let data = BASE64_STANDARD.encode(&*GRAY);
    let begin = || Store::default().with_libraries(folder.0.clone());
    let store = begin();
    call(&store, "plugins_add", json!({"data": data})).unwrap();
    let list = call(&store, "plugins", json!({})).unwrap();
    let all = list["libraries"][0]["plugins"].as_array().unwrap();
    assert_eq!(
        (&all[0]["page"], &all[1]["id"]),
        (&json!(null), &json!("wheel"))
    );
    assert!(all[1]["page"].is_string());

    let own = |more: Value| {
        let mut body = json!({"library": "gray-code", "name": "wheel", "language": "uk"});
        let more = more.as_object().unwrap().clone();
        body.as_object_mut().unwrap().extend(more);
        body
    };
    let asked = |command: &str, digits: i64| {
        let body = own(json!({"command": command, "body": {"digits": digits}}));
        call(&store, "plugin_ask", body).unwrap()
    };
    assert_eq!(
        asked("words", 2)["data"]["gray"],
        json!(["00", "01", "11", "10"])
    );
    assert_eq!(asked("words", 9)["trouble"]["field"], "digits");
    let mut made = asked("circuit", 3)["data"].clone();
    let drawn = call(&store, "plugin_circuit", json!({"made": made})).unwrap();
    assert_eq!(
        drawn["board"]["table"],
        json!(["G2", "G1", "G0", "B2", "B1", "B0"])
    );
    // What the page says is not believed.
    made["table"]["rows"][3] = json!("111");
    let wrong = call(&store, "plugin_circuit", json!({"made": made}));
    assert_eq!(wrong, Err("plugin_circuit".into()));
    made["table"]["rows"] = json!([]);
    let wrong = call(&store, "plugin_circuit", json!({"made": made}));
    assert_eq!(wrong, Err("plugin_answer".into()));
    let none = call(&store, "plugin_circuit", json!({}));
    assert_eq!(none, Err("plugin_made".into()));

    let kept = |store: &Store| call(store, "plugin_kept", own(json!({}))).unwrap();
    assert_eq!(kept(&store), json!(null));
    call(&store, "plugin_keep", own(json!({"data": "{\"at\":1}"}))).unwrap();
    assert_eq!(kept(&store), "{\"at\":1}");
    assert_eq!(kept(&begin()), json!(null));
    store.copy();
    assert_eq!(kept(&begin()), "{\"at\":1}");
    let long = own(json!({"data": "x".repeat((1 << 20) + 1)}));
    assert_eq!(
        call(&store, "plugin_keep", long),
        Err("plugin_question".into())
    );
    for name in ["gray", "../wheel", ""] {
        let body = json!({"library": "gray-code", "name": name, "data": "x"});
        let done = call(&store, "plugin_keep", body);
        assert_eq!(done, Err("plugins_missing".into()));
    }
    call(&store, "plugins_drop", json!({"library": "gray-code"})).unwrap();
    call(&store, "plugins_add", json!({"data": data})).unwrap();
    assert_eq!(kept(&store), json!(null));
    assert_eq!(kept(&begin()), json!(null));
}

/// The library of this repository with a block in it.
fn library(at: &Path) -> String {
    use base64::prelude::{BASE64_STANDARD, Engine as _};
    LazyLock::force(&GRAY);
    for name in [
        "library.json",
        "README.md",
        "README.uk.md",
        "plugins/gray/plugin.json",
        "plugins/gray/tool.wasm",
        "plugins/wheel/plugin.json",
        "plugins/wheel/page.js",
        "plugins/wheel/page.css",
        "plugins/wheel/tool.wasm",
    ] {
        let to = at.join(name);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(source().join(name), to).unwrap();
    }
    let author = Store::default();
    let id = author.create("Half adder", "Half").unwrap();
    let circuit = author.overview(id).unwrap().main;
    let board = json!({"elements": [{"part": "and2", "at": [10, 10]}],
        "names": [{"name": "a", "at": [9, 11]}, {"name": "b", "at": [9, 12]}, {"name": "y", "at": [16, 11]}]});
    author
        .change(id, &circuit, 0, serde_json::from_value(board).unwrap())
        .unwrap();
    std::fs::create_dir_all(at.join("blocks")).unwrap();
    std::fs::write(at.join("blocks/half.cg"), author.bytes(id).unwrap()).unwrap();
    BASE64_STANDARD.encode(compguru_plugins::pack(at).unwrap())
}

#[test]
fn a_library_is_seen_added_asked_and_dropped() {
    let folder = std::env::temp_dir().join(format!("compguru-plugins-{}", std::process::id()));
    let folder = Folder(folder);
    let data = library(&folder.0.join("source"));
    let kept = folder.0.join("kept");
    let store = Store::default().with_libraries(kept.clone());
    let nothing = json!({"libraries": [], "broken": []});
    assert_eq!(call(&store, "plugins", json!({})).unwrap(), nothing);

    // To look at it changes nothing.
    let seen = call(&store, "plugins_look", json!({"data": data})).unwrap();
    assert_eq!((&seen["now"], &seen["same"]), (&json!(null), &json!(false)));
    assert_eq!(
        seen["library"]["blocks"],
        json!([{"id": "half", "name": "Half adder"}])
    );
    assert_eq!(seen["library"]["plugins"][0]["fields"][1]["id"], "value");
    assert_eq!(call(&store, "plugins", json!({})).unwrap(), nothing);
    assert!(!kept.exists());
    call(&store, "plugins_add", json!({"data": data})).unwrap();
    let seen = call(&store, "plugins_look", json!({"data": data})).unwrap();
    assert_eq!(
        (&seen["now"], &seen["same"]),
        (&json!("1.1.0"), &json!(true))
    );

    // It is there after the next start, and what is broken is named.
    std::fs::write(kept.join("noise.cglib"), "noise").unwrap();
    std::fs::copy(kept.join("gray-code.cglib"), kept.join("other.cglib")).unwrap();
    let store = Store::default().with_libraries(kept.clone());
    let all = call(&store, "plugins", json!({})).unwrap();
    assert_eq!(all["libraries"][0]["id"], "gray-code");
    assert_eq!(all["broken"], json!(["noise.cglib", "other.cglib"]));

    let asked = |fields: Value| {
        let body =
            json!({"library": "gray-code", "name": "gray", "language": "uk", "fields": fields});
        call(&store, "plugin", body)
    };
    assert_eq!(
        asked(json!({"value": "x"})).unwrap()["trouble"]["field"],
        "value"
    );
    assert_eq!(asked(json!({"digits": 9})), Err("plugin_field".into()));
    for from in ["number", "gray"] {
        for digits in [2, 5, 8] {
            let answer = asked(json!({"from": from, "value": "10", "digits": digits}));
            if digits == 2 && from == "number" {
                assert!(answer.unwrap()["trouble"].is_object());
                continue;
            }
            let answer = answer.unwrap();
            let circuit = &answer["show"][3];
            assert_eq!(circuit["as"], "circuit");
            let gates = circuit["board"]["elements"].as_array().unwrap();
            let is = |e: &&Value| e["part"].as_str().unwrap().contains("xor");
            assert_eq!(gates.iter().filter(is).count(), digits - 1);
            // It becomes a circuit of the project and works there.
            let project = store.create("P", "One").unwrap();
            let body =
                json!({"project": project, "name": circuit["name"], "board": circuit["board"]});
            let id = call(&store, "circuit_add", body).unwrap();
            let view = call(
                &store,
                "circuit",
                json!({"project": project, "circuit": id}),
            )
            .unwrap();
            let table = json!({"project": project, "board": view["board"]});
            let table = call(&store, "board_table", table).unwrap();
            assert_eq!(table["rows"].as_array().unwrap().len(), 1 << digits);
        }
    }

    // A block is a library of the project from then on.
    let project = store.create("P", "One").unwrap();
    let block = json!({"project": project, "library": "gray-code", "name": "half"});
    assert_eq!(
        call(&store, "block_take", block.clone()).unwrap()["done"],
        "added"
    );
    assert_eq!(call(&store, "block_take", block).unwrap()["done"], "same");
    let missing = json!({"project": project, "library": "gray-code", "name": "other"});
    assert_eq!(
        call(&store, "block_take", missing),
        Err("plugins_missing".into())
    );

    for id in ["../source/library", "other", ""] {
        let done = call(&store, "plugins_drop", json!({"library": id}));
        assert_eq!(done, Err("plugins_missing".into()));
    }
    call(&store, "plugins_drop", json!({"library": "gray-code"})).unwrap();
    assert!(!kept.join("gray-code.cglib").exists());
    assert_eq!(asked(json!({})), Err("plugins_missing".into()));
    // The project has its own copy.
    let shelves = store.overview(project).unwrap().libraries;
    assert_eq!(shelves[0].name, "Half adder");
}

/// A library of one plugin that always gives this answer.
fn answers(at: &Path, answer: &Value) -> Vec<u8> {
    let text = answer.to_string();
    let data = text.replace('\\', "\\\\").replace('"', "\\\"");
    let code = format!(
        r#"(module (memory (export "memory") 4) (data (i32.const 0) "{data}")
        (func (export "room") (param i32) (result i32) (i32.const 196608))
        (func (export "answer") (param i32 i32) (result i64) (i64.const {})))"#,
        text.len()
    );
    let words = json!({"en": "P", "uk": "П"});
    let plugin = at.join("plugins/p");
    std::fs::create_dir_all(&plugin).unwrap();
    let library = json!({"format": 1, "id": "one", "version": "1.0.0", "name": words, "author": "", "licence": ""});
    std::fs::write(at.join("library.json"), library.to_string()).unwrap();
    let told = json!({"name": words, "about": words, "fields": []});
    std::fs::write(plugin.join("plugin.json"), told.to_string()).unwrap();
    std::fs::write(plugin.join("tool.wasm"), wat::parse_str(code).unwrap()).unwrap();
    compguru_plugins::pack(at).unwrap()
}

/// A circuit of gates: `(name, op, what it reads)`.
fn circuit(gates: &[(&str, &str, &[&str])], io: [&[&str]; 2], rows: &[&str]) -> Value {
    let id = |name: &str| {
        let at = gates.iter().position(|g| g.0 == name).unwrap();
        format!("n{at}")
    };
    let nodes = gates.iter().map(|(name, op, from)| {
        let many = matches!(*op, "AND" | "XOR");
        json!({"id": id(name), "name": name, "op": op, "width": 1, "fanIn": if many { from.len() } else { 0 }})
    });
    let wires = gates.iter().flat_map(|(name, _, from)| {
        let one = |(i, of): (usize, &&str)| {
            json!({"from": format!("{}.out", id(of)), "to": format!("{}.in{}", id(name), i + 1), "width": 1})
        };
        from.iter().enumerate().map(one).collect::<Vec<_>>()
    });
    json!({"show": [{"as": "circuit", "name": "C",
        "network": {"nodes": nodes.collect::<Vec<_>>(), "wires": wires.collect::<Vec<_>>()},
        "table": {"inputs": io[0], "outputs": io[1], "rows": rows}}]})
}

fn drawn(name: &str, answer: &Value) -> Result<Value, (String, String)> {
    let folder =
        Folder(std::env::temp_dir().join(format!("compguru-{name}-{}", std::process::id())));
    let store = Store::default();
    store.add_plugins(&answers(&folder.0, answer)).unwrap();
    let body = json!({"library": "one", "name": "p"}).to_string();
    let done = ask(&store, "plugin", &body, &|| false).map_err(|e| (e.code.to_owned(), e.field))?;
    Ok(serde_json::from_str::<Value>(&done).unwrap()["show"][0]["board"].clone())
}

#[test]
fn a_right_circuit_is_drawn_whatever_its_lines_are_called() {
    let long = "a".repeat(64);
    for [a, b, y] in [
        ["a", "b", "y"],
        ["x₁", "x₀", "Σ"],
        ["CLK", "RST", "1"],
        ["a", "A", "Q̅"],
        ["A[1]", "A[0]", "p1"],
        ["L1_", "L0_", "L2_"],
        ["n0", &long, "б"],
    ] {
        let gates: &[(&str, &str, &[&str])] = &[
            (a, "INPUT", &[]),
            (b, "INPUT", &[]),
            ("", "XOR", &[a, b]),
            (y, "OUTPUT", &[""]),
        ];
        let answer = circuit(gates, [&[a, b], &[y]], &["0", "1", "1", "0"]);
        let board = drawn("names", &answer).unwrap();
        assert_eq!(board["table"], json!([a, b, y]));
        let mut names: Vec<&str> = board["names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["name"].as_str().unwrap())
            .collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 3, "{names:?}");
    }
}

#[test]
fn an_input_that_nothing_reads_is_no_fault() {
    let gates: &[(&str, &str, &[&str])] = &[
        ("a", "INPUT", &[]),
        ("b", "INPUT", &[]),
        ("c", "INPUT", &[]),
        ("g", "AND", &["a", "c"]),
        ("y", "OUTPUT", &["g"]),
    ];
    let with = |rows: &[&str]| drawn("unread", &circuit(gates, [&["a", "b", "c"], &["y"]], rows));
    assert!(with(&["0", "0", "0", "0", "0", "1", "0", "1"]).is_ok());
    assert!(with(&["0", "-", "0", "0", "0", "1", "-", "1"]).is_ok());
    // It is wrong for b = 1 only.
    let wrong = with(&["0", "0", "0", "0", "0", "1", "0", "0"]).unwrap_err();
    assert_eq!(wrong, ("plugin_circuit".into(), "C".into()));
}

#[test]
fn the_author_hears_what_is_wrong_with_a_circuit() {
    let io: [&[&str]; 2] = [&["a"], &["y"]];
    let mut gates: Vec<(&str, &str, &[&str])> = vec![
        ("a", "INPUT", &[]),
        ("n", "NOT", &["a"]),
        ("y", "OUTPUT", &["n"]),
    ];
    assert!(drawn("fault", &circuit(&gates, io, &["1", "0"])).is_ok());
    let field = |answer: &Value| {
        let (code, field) = drawn("fault", answer).unwrap_err();
        assert_eq!(code, "plugin_answer");
        field
    };
    let rows = "show[0]: circuit: table: a row for each combination of the inputs";
    assert_eq!(field(&circuit(&gates, io, &["1"])), rows);
    let names = "show[0]: circuit: names in the table and in the network";
    assert_eq!(
        field(&circuit(&gates, [&["b"], &["y"]], &["1", "0"])),
        names
    );
    gates.push(("m", "NOT", &["a"]));
    let network = field(&circuit(&gates, io, &["1", "0"]));
    assert_eq!(network, "circuit: network: dangling_signal n3.out");
}

/// What a person or another program does to the folder meanwhile.
#[test]
fn the_folder_may_change_meanwhile() {
    let folder =
        Folder(std::env::temp_dir().join(format!("compguru-meanwhile-{}", std::process::id())));
    let show = json!({"show": []});
    let bytes = answers(&folder.0.join("source"), &show);
    let kept = folder.0.join("kept");
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::write(kept.join("one.cglib"), "noise").unwrap();
    let store = Store::default().with_libraries(kept.clone());
    assert_eq!(store.plugins().broken, ["one.cglib"]);
    store.add_plugins(&bytes).unwrap();
    assert_eq!(
        (
            store.plugins().libraries.len(),
            store.plugins().broken.len()
        ),
        (1, 0)
    );
    std::fs::remove_file(kept.join("one.cglib")).unwrap();
    store.drop_plugins("one").unwrap();
    assert!(store.plugins().libraries.is_empty());

    // Where One and one are the same file it is found again.
    std::fs::write(kept.join("One.cglib"), "noise").unwrap();
    store.add_plugins(&bytes).unwrap();
    let store = Store::default().with_libraries(kept.clone());
    assert_eq!(store.plugins().libraries.len(), 1);
}

/// It has no names to read and no gates, and still it is a circuit.
#[test]
fn a_circuit_may_be_a_constant() {
    use compguru_kit::Circuit;
    for one in [false, true] {
        let mut c = Circuit::new("C");
        c.input("a");
        let line = c.constant(one);
        c.output("y", &line);
        c.table(|_| vec![Some(one)]);
        let store = Store::default();
        let made = json!({"made": c.value()});
        let drawn = call(&store, "plugin_circuit", made).unwrap();
        assert_eq!(drawn["name"], "C");
    }
}

/// The limits let through only what is drawn in a time that a person waits.
#[test]
fn the_largest_circuits_do_not_take_long() {
    let names: Vec<String> = (0..255).map(|i| format!("g{i}")).collect();
    let mut dice = 7u32;
    let from: Vec<[&str; 2]> = (3..255)
        .map(|i| {
            dice = dice.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            [&*names[i - 1], &*names[(dice >> 8) as usize % (i - 1)]]
        })
        .collect();
    let mut gates: Vec<(&str, &str, &[&str])> = names[..3]
        .iter()
        .map(|n| (&**n, "INPUT", &[][..]))
        .collect();
    gates.extend(
        names[3..]
            .iter()
            .zip(&from)
            .map(|(n, from)| (&**n, "XOR", &from[..])),
    );
    let last = [&*names[254]];
    gates.push(("y", "OUTPUT", &last));
    let answer = circuit(&gates, [&["g0", "g1", "g2"], &["y"]], &["-"; 8]);
    let start = std::time::Instant::now();
    let done = drawn("large", &answer).map(|_| ());
    println!("{done:?} {:?}", start.elapsed());
    assert!(start.elapsed().as_secs() < 10);
}
