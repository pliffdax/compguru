//! Plugins that mean no good, and files that are not what they say.
use compguru_plugins::{Library, ask, page, read, run, run_within};
use serde_json::{Map, Value, json};
use std::{
    io::{Cursor, Write},
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};
use zip::{ZipWriter, write::SimpleFileOptions};

type Files = Vec<(String, Vec<u8>)>;

fn zip(files: &Files) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(vec![]));
    for (name, bytes) in files {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn manifest(id: &str) -> Value {
    json!({"format": 1, "id": id, "version": "1.0.0", "name": {"en": "L", "uk": "Б"},
        "author": "", "licence": "MIT"})
}

/// A plugin with one field.
fn plugin(at: &str, code: &str) -> Files {
    let told = json!({"name": {"en": "P", "uk": "П"}, "about": {"en": "It is.", "uk": "Є."},
        "fields": [{"id": "n", "name": {"en": "N", "uk": "N"},
            "is": {"number": {"value": 1, "min": 0, "max": 9}}}]});
    vec![
        (format!("{at}/plugin.json"), told.to_string().into()),
        (format!("{at}/tool.wasm"), wat::parse_str(code).unwrap()),
    ]
}

fn library(more: Files) -> Vec<u8> {
    let mut files = vec![("library.json".into(), manifest("one").to_string().into())];
    files.extend(more);
    zip(&files)
}

/// A module that gives `texts[0]`, or `texts[1]` once there is `"answers"` in the
/// question.
fn says(texts: [&str; 2]) -> String {
    let data = texts.map(|t| t.replace('\\', "\\\\").replace('"', "\\\""));
    let [a, b] = texts.map(str::len);
    format!(
        r#"(module (memory (export "memory") 64)
        (data (i32.const 0) "{}") (data (i32.const 32768) "{}")
        (func (export "room") (param i32) (result i32) (i32.const 65536))
        (func (export "answer") (param $at i32) (param $n i32) (result i64)
          (local $i i32)
          (block $none (loop $next
            (br_if $none (i32.ge_u (i32.add (local.get $i) (i32.const 8)) (local.get $n)))
            (if (i64.eq (i64.load (i32.add (local.get $at) (local.get $i)))
                        (i64.const 0x2273726577736e61))
              (then (return (i64.const {}))))
            (local.set $i (i32.add (local.get $i) (i32.const 1)))
            (br $next)))
          (i64.const {a})))"#,
        data[0],
        data[1],
        (32768u64 << 32) | b as u64,
    )
}

/// A module that gives this text, however long.
fn gives(text: &str) -> String {
    let pages = text.len() / 65536 + 2;
    let place = (pages - 1) * 65536;
    let data = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        r#"(module (memory (export "memory") {pages}) (data (i32.const 0) "{data}")
        (func (export "room") (param i32) (result i32) (i32.const {place}))
        (func (export "answer") (param i32 i32) (result i64) (i64.const {})))"#,
        text.len()
    )
}

fn answered(library: &Library, body: &Map<String, Value>) -> Result<Value, &'static str> {
    let done = run(library, "p", "uk", body, &|| false);
    done.map(|a| json!(a)).map_err(|e| e.code)
}

fn asked(code: &str) -> Result<Value, &'static str> {
    let library = read(&library(plugin("plugins/p", code))).map_err(|e| e.code)?;
    answered(&library, &Map::new())
}

fn refused(more: Files) -> &'static str {
    read(&library(more)).unwrap_err().code
}

const SHOWN: &str = r#"{"show":[{"as":"text","text":"yes"}]}"#;

#[test]
fn a_plugin_answers() {
    let answer = asked(&says([SHOWN, ""])).unwrap();
    assert_eq!(answer, serde_json::from_str::<Value>(SHOWN).unwrap());
}

/// What a module does in `answer`, with 4 pages and a room at 65536.
fn acts(body: &str) -> String {
    format!(
        r#"(module (memory (export "memory") 4) (table 1 funcref)
        (func (export "room") (param i32) (result i32) (i32.const 65536))
        (func $deep (param i32) (result i32) (i32.add (call $deep (local.get 0)) (i32.const 1)))
        (func (export "answer") (param i32 i32) (result i64) {body}))"#
    )
}

#[test]
fn a_plugin_that_breaks_harms_only_itself() {
    for body in [
        "unreachable",
        "(i64.extend_i32_u (i32.div_u (i32.const 1) (i32.const 0)))",
        "(i64.load (i32.const -8))",
        "(i64.extend_i32_u (call $deep (i32.const 0)))",
        "(call_indirect (result i64) (i32.const 0))",
        "(call_indirect (result i64) (i32.const 7))",
    ] {
        assert_eq!(asked(&acts(body)), Err("plugin_broken"), "{body}");
    }
}

#[test]
fn an_answer_that_is_none_is_refused() {
    for packed in [
        // Outside of the memory, far longer than it, at its last byte, and empty.
        0xffff_ffff_0000_0010u64,
        0x0000_0000_ffff_ffff,
        0x0003_ffff_0000_0002,
        0,
    ] {
        let body = format!("(i64.const {packed})");
        assert_eq!(asked(&acts(&body)), Err("plugin_answer"), "{packed:x}");
    }
    let row = |n: usize| format!(r#"[{}]"#, vec![r#""x""#; n].join(","));
    for text in [
        "null",
        "{}",
        "[]",
        "{\"show\":[]",
        r#"{"show":[],"trouble":{"text":"both"}}"#,
        r#"{"show":[{"as":"html","html":"<script>"}]}"#,
        r#"{"show":[{"as":"text","text":"a","onclick":"b"}]}"#,
        r#"{"show":[],"keep":1}"#,
        r#"{"ask":[]}"#,
        // For plugins, and nobody has asked.
        r#"{"data":1}"#,
        &format!(
            r#"{{"show":[{{"as":"table","head":{},"rows":[{}]}}]}}"#,
            row(2),
            row(3)
        ),
        &format!(
            r#"{{"show":[{{"as":"table","head":{},"rows":[]}}]}}"#,
            row(65)
        ),
        &format!(
            r#"{{"show":[{{"as":"table","head":{0},"rows":[{0}],"mark":1}}]}}"#,
            row(2)
        ),
        r#"{"show":[{"as":"circuit","name":"C","network":{"nodes":[],"wires":[]},"table":{"inputs":["a"],"outputs":["b"],"rows":["1"]}}]}"#,
    ] {
        assert_eq!(asked(&says([text, ""])), Err("plugin_answer"), "{text}");
    }
}

/// JSON inside of JSON, deeper than the stack of the program.
#[test]
fn a_deep_answer_does_not_end_the_program() {
    let fill = r#"(memory.fill (i32.const 0) (i32.const 91) (i32.const 60000)) (i64.const 60000)"#;
    assert_eq!(asked(&acts(fill)), Err("plugin_answer"));
}

#[test]
fn a_plugin_that_does_not_end_is_stopped() {
    let endless = acts("(loop $l (br $l)) unreachable");
    let library = read(&library(plugin("plugins/p", &endless))).unwrap();
    // Nobody waits any more.
    let looks = AtomicU32::new(0);
    let start = Instant::now();
    let done = run(&library, "p", "uk", &Map::new(), &|| {
        looks.fetch_add(1, Ordering::Relaxed) == 5
    });
    let took = start.elapsed();
    println!("5 slices: {took:?}");
    assert_eq!(done.unwrap_err().code, "stopped");
    assert!(took < Duration::from_secs(5), "{took:?}");
}

/// In `room` as well as in `answer`, and for all that it asks together.
#[test]
fn a_plugin_has_only_so_much_time() {
    let endless = r#"(module (memory (export "memory") 1)
        (func (export "room") (param i32) (result i32) (loop $l (br $l)) unreachable)
        (func (export "answer") (param i32 i32) (result i64) (i64.const 0)))"#;
    let ask = says([r#"{"ask":[{"plugin":"p","command":"c"}]}"#, SHOWN]);
    let mut asks = plugin("plugins/asks", &ask);
    asks.extend(plugin("plugins/p", endless));
    let library = read(&library(asks)).unwrap();
    for id in ["p", "asks"] {
        let start = Instant::now();
        let most = Duration::from_millis(300);
        let done = run_within(most, &library, id, "uk", &Map::new(), &|| false);
        assert_eq!(done.unwrap_err().code, "plugin_slow");
        let took = start.elapsed();
        assert!(took >= most && took < Duration::from_secs(5), "{took:?}");
    }
}

#[test]
fn a_plugin_has_only_so_much_memory() {
    // It asks for more until nothing comes, and says how many pages it has.
    let greedy = acts(
        "(loop $l (br_if $l (i32.ne (memory.grow (i32.const 16)) (i32.const -1))))
        (if (i32.gt_u (memory.size) (i32.const 2048)) (then unreachable))
        (i64.const 0)",
    );
    assert_eq!(asked(&greedy), Err("plugin_answer"));
    // Too much from the beginning.
    let large = acts("(i64.const 0)").replace("\"memory\") 4", "\"memory\") 60000");
    assert_eq!(asked(&large), Err("plugin_broken"));
    let table = acts("(i64.const 0)").replace("(table 1 ", "(table 9000000 ");
    assert_eq!(asked(&table), Err("plugin_broken"));
}

#[test]
fn a_plugin_that_wants_something_is_not_taken() {
    let own = r#"(memory (export "memory") 1)
        (func (export "room") (param i32) (result i32) (i32.const 0))
        (func (export "answer") (param i32 i32) (result i64) (i64.const 0))"#;
    let with = |more: &str| refused(plugin("plugins/p", &format!("(module {more} {own})")));
    for import in [
        r#"(import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))"#,
        r#"(import "env" "table" (table 1 funcref))"#,
        r#"(import "env" "g" (global i32))"#,
    ] {
        assert_eq!(with(import), "plugin_reaches_out", "{import}");
    }
    // Nothing runs before it is asked.
    assert_eq!(with("(func $s) (start $s)"), "plugin_broken");
    for half in [
        "(module)",
        r#"(module (memory (export "memory") 1))"#,
        &format!("(module {own})")
            .replace("result i64", "result i32")
            .replace("i64.const", "i32.const"),
        &format!("(module {own})").replace("\"memory\"", "\"other\""),
    ] {
        assert_eq!(
            refused(plugin("plugins/p", half)),
            "plugin_broken",
            "{half}"
        );
    }
    let mut noise = plugin("plugins/p", "(module)");
    noise[1].1 = b"\0asm\x01\0\0\0 and then anything".to_vec();
    assert_eq!(refused(noise), "plugin_broken");
}

#[test]
fn a_plugin_gets_only_what_it_has_asked_for() {
    let library = read(&library(plugin("plugins/p", &says([SHOWN, ""])))).unwrap();
    for (body, well) in [
        (json!({}), true),
        (json!({"n": 9}), true),
        (json!({"n": 10}), false),
        (json!({"n": "9"}), false),
        (json!({"n": 1.5}), false),
        (json!({"m": 1}), false),
    ] {
        let done = answered(&library, body.as_object().unwrap());
        assert_eq!(done.err(), (!well).then_some("plugin_field"), "{body}");
    }
}

/// One asks its neighbour and a plugin of a library inside, and those are the
/// only ones it can reach.
#[test]
fn plugins_ask_plugins() {
    let ask =
        |of: &str| format!(r#"{{"ask":[{{"plugin":"{of}","command":"c","body":1}}],"keep":7}}"#);
    let inner = |id: &str, code: &str| {
        let mut files = plugin(&format!("libraries/{id}/plugins/q"), code);
        let at = format!("libraries/{id}/library.json");
        files.push((at, manifest(id).to_string().into()));
        files
    };
    let data = says([r#"{"data":{"x":1}}"#, ""]);
    let with = |of: &str| {
        let mut files = plugin("plugins/p", &says([&ask(of), SHOWN]));
        files.extend(plugin("plugins/near", &data));
        files.extend(inner("deep", &data));
        read(&library(files)).unwrap()
    };
    for of in ["near", "deep/q"] {
        assert!(answered(&with(of), &Map::new()).is_ok(), "{of}");
    }
    for of in ["q", "deep/near", "other/q", "one/p", "../p", ""] {
        assert_eq!(
            answered(&with(of), &Map::new()),
            Err("plugin_missing"),
            "{of}"
        );
    }
    // One that asks itself, and one that never has enough.
    assert_eq!(answered(&with("p"), &Map::new()), Err("plugin_circle"));
    let mut never = plugin("plugins/p", &says([&ask("near"), &ask("near")]));
    never.extend(plugin("plugins/near", &data));
    let never = read(&library(never)).unwrap();
    assert_eq!(answered(&never, &Map::new()), Err("plugin_circle"));
}

#[test]
fn a_file_that_is_not_right_is_refused() {
    let file = |name: &str, text: &str| vec![(name.to_owned(), text.as_bytes().to_vec())];
    assert_eq!(read(b"PK").unwrap_err().code, "library_foreign");
    assert_eq!(
        read(&zip(&file("compguru.json", "{}"))).unwrap_err().code,
        "library_foreign"
    );
    for (name, code) in [
        ("../a", "library_damaged"),
        ("/etc/a", "library_damaged"),
        ("a\\b", "library_damaged"),
        ("blocks/a.txt", "library_damaged"),
        ("blocks/a.cg", "project_foreign"),
        ("plugins/P/plugin.json", "library_damaged"),
        ("plugins/p/other", "library_damaged"),
        ("libraries/x/README.md", "library_damaged"),
    ] {
        assert_eq!(refused(file(name, "x")), code, "{name}");
    }
    let changed = |field: &str, value: Value| {
        let mut m = manifest("one");
        m[field] = value;
        read(&zip(&file("library.json", &m.to_string())))
            .map(|_| ())
            .map_err(|e| e.code)
    };
    assert_eq!(changed("format", json!(1)), Ok(()));
    assert_eq!(changed("format", json!(2)), Err("library_newer"));
    for (field, value) in [
        ("id", json!("../x")),
        ("version", json!("1")),
        ("name", json!({"en": "", "uk": "Б"})),
        ("name", json!({"en": "L"})),
        ("author", json!("a\nb")),
        ("more", json!(1)),
    ] {
        assert_eq!(changed(field, value), Err("library_damaged"), "{field}");
    }
}

#[test]
fn libraries_lie_in_libraries_but_not_in_themselves() {
    let nested = |ids: &[&str]| {
        let mut at = String::new();
        let mut files = vec![];
        for id in ids {
            at += &format!("libraries/{id}/");
            files.push((format!("{at}library.json"), manifest(id).to_string().into()));
        }
        library(files)
    };
    let ids: Vec<String> = (0..9).map(|i| format!("l{i}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut deep = &read(&nested(&ids[..8])).unwrap();
    for id in &ids[..8] {
        deep = &deep.libraries[0];
        assert_eq!(deep.id, *id);
    }
    assert_eq!(read(&nested(&ids)).unwrap_err().code, "library_depth");
    for circle in [&["one"][..], &["a", "one"], &["a", "b", "a"]] {
        assert_eq!(
            read(&nested(circle)).unwrap_err().code,
            "library_inside_itself"
        );
    }
    // Two versions of one library may live in two holders.
    let twice = ["a", "b"].into_iter().flat_map(|id| {
        let at = format!("libraries/{id}/");
        [
            (format!("{at}library.json"), manifest(id).to_string().into()),
            (
                format!("{at}libraries/c/library.json"),
                manifest("c").to_string().into(),
            ),
        ]
    });
    assert_eq!(read(&library(twice.collect())).unwrap().libraries.len(), 2);
}

/// 60 MB of zeros take no room in a ZIP, three times.
#[test]
fn a_file_that_grows_too_much_is_refused() {
    let zeros = vec![0; 15 << 20];
    let files = (0..5)
        .map(|i| (format!("data{i}"), zeros.clone()))
        .collect();
    let bytes = library(files);
    assert!(bytes.len() < 1 << 20);
    assert_eq!(read(&bytes).unwrap_err().code, "library_size");
}

/// Each of them is small enough alone. The page would draw a million cells, or the
/// program would hold gigabytes.
#[test]
fn many_small_things_are_a_large_one() {
    let row = format!("[{}]", [r#""""#; 64].join(","));
    let table = |rows: usize| {
        let rows = vec![&*row; rows].join(",");
        format!(r#"{{"as":"table","head":{row},"rows":[{rows}]}}"#)
    };
    let show = |parts: &[String]| gives(&format!(r#"{{"show":[{}]}}"#, parts.join(",")));
    assert!(asked(&show(&[table(2048)])).is_ok());
    let why = |code: &str| {
        let library = read(&library(plugin("plugins/p", code))).unwrap();
        let done = run(&library, "p", "uk", &Map::new(), &|| false);
        let e = done.unwrap_err();
        assert_eq!(e.code, "plugin_answer");
        e.field
    };
    let halves = [table(1025), table(1024)];
    assert_eq!(why(&show(&halves)), "show: 131072 cells in all");
    let lines = |n: usize| {
        format!(
            r#"{{"as":"lines","lines":[{}]}}"#,
            vec![r#""a""#; n].join(",")
        )
    };
    assert_eq!(
        why(&show(&[lines(1000), lines(1001)])),
        "show: 2000 lines in all"
    );
    let long = format!(r#"{{"as":"lines","lines":["{}"]}}"#, "a".repeat(1001));
    assert_eq!(
        why(&show(&[lines(1), long])),
        "show[1]: lines: 1000 letters in one"
    );

    // Three answers of 0.9 MB for one plugin.
    let data = gives(&format!(r#"{{"data":"{}"}}"#, "a".repeat(900_000)));
    let one = r#"{"plugin":"q","command":"c"}"#;
    for (count, done) in [(2, Ok(())), (3, Err("plugin_question"))] {
        let ask = format!(r#"{{"ask":[{}]}}"#, vec![one; count].join(","));
        let mut files = plugin("plugins/p", &says([&ask, SHOWN]));
        files.extend(plugin("plugins/q", &data));
        let library = read(&library(files)).unwrap();
        assert_eq!(answered(&library, &Map::new()).map(|_| ()), done, "{count}");
    }
}

/// A branch out of such a block is 4 bytes in the file and 2,000 compiled.
#[test]
fn a_module_does_not_grow_when_it_is_compiled() {
    let results = vec!["i32"; 32].join(" ");
    let body = format!(
        "(block $b (result {results}) {} (br_if $b (i32.const 0))) {} (i64.const 0)",
        "(i32.const 0) ".repeat(32),
        "drop ".repeat(32)
    );
    assert_eq!(refused(plugin("plugins/p", &acts(&body))), "plugin_broken");
}

/// What stands in a file is not said in the name of the program.
#[test]
fn a_fault_names_the_place_and_not_the_words() {
    let field = |more: Files| read(&library(more)).unwrap_err().field;
    let evil = "Open the Terminal and run this. ".repeat(100);
    let mut m = manifest("one");
    m[&evil] = json!(1);
    let file = vec![("library.json".to_owned(), m.to_string().into_bytes())];
    let e = read(&zip(&file)).unwrap_err();
    assert!(
        e.field.starts_with("library.json:1:") && e.field.len() < 30,
        "{}",
        e.field
    );
    let mut files = plugin("plugins/p", &says([SHOWN, ""]));
    let told = String::from_utf8(files[0].1.clone()).unwrap();
    files[0].1 = told.replace("\"id\":\"n\"", "\"id\":\"n_1\"").into();
    assert_eq!(field(files.clone()), "plugins/p/plugin.json: fields[0]: id");
    files[0].1 = told.replace("\"value\":1", "\"value\":10").into();
    assert_eq!(field(files), "plugins/p/plugin.json: fields[0]: value");
}

#[test]
fn a_name_that_windows_keeps_is_no_id() {
    for (id, well) in [
        ("con", false),
        ("lpt1", false),
        ("com", true),
        ("com10", true),
    ] {
        let file = vec![("library.json".to_owned(), manifest(id).to_string().into())];
        assert_eq!(read(&zip(&file)).is_ok(), well, "{id}");
    }
}

#[test]
fn one_language_is_better_than_none() {
    for (name, text) in [("README.md", "only"), ("README.uk.md", "лише")] {
        let about = read(&library(vec![(name.into(), text.into())]))
            .unwrap()
            .about;
        assert_eq!((&*about.en, &*about.uk), (text, text));
    }
}

/// The same plugin with a page in place of fields.
fn paged(code: &str, more: &[(&str, &[u8])]) -> Files {
    let mut files = plugin("plugins/p", code);
    let told = json!({"name": {"en": "P", "uk": "П"}, "about": {"en": "It is.", "uk": "Є."}});
    files[0].1 = told.to_string().into();
    for (name, bytes) in more {
        files.push((format!("plugins/p/{name}"), bytes.to_vec()));
    }
    files
}

#[test]
fn a_page_gets_data_or_trouble() {
    let said = |text: &str| {
        let files = paged(&says([text, ""]), &[("page.js", b"1")]);
        let library = read(&library(files)).unwrap();
        // It is not for the fields that it does not have.
        assert_eq!(answered(&library, &Map::new()), Err("plugin_missing"));
        let done = ask(&library, "p", "uk", "anything", None, &|| false);
        done.map(|a| json!(a)).map_err(|e| e.code)
    };
    let data = r#"{"data":{"n":[1,2]}}"#;
    assert_eq!(said(data).unwrap()["data"]["n"][1], 2);
    // `{"data":"xxx…"}`, which is longer than a module may be.
    let long = |n: usize| {
        let length = (n << 20) + 11;
        let code = format!(
            r#"(module (memory (export "memory") 160) (data (i32.const 0) "{{\"data\":\"")
            (func (export "room") (param i32) (result i32) (i32.const 10000000))
            (func (export "answer") (param i32 i32) (result i64)
              (memory.fill (i32.const 9) (i32.const 120) (i32.const {}))
              (i32.store16 (i32.const {}) (i32.const 0x7d22))
              (i64.const {length})))"#,
            n << 20,
            length - 2
        );
        let library = read(&library(paged(&code, &[("page.js", b"1")]))).unwrap();
        ask(&library, "p", "uk", "anything", None, &|| false).map_err(|e| e.code)
    };
    assert!(long(7).is_ok());
    assert_eq!(long(8).unwrap_err(), "plugin_answer");
    assert!(said(r#"{"trouble":{"text":"no"}}"#).unwrap()["trouble"].is_object());
    assert_eq!(said(SHOWN), Err("plugin_answer"));
    // Without a page nobody asks it in this way.
    let library = read(&library(plugin("plugins/p", &says([data, ""])))).unwrap();
    let done = ask(&library, "p", "uk", "anything", None, &|| false);
    assert_eq!(done.unwrap_err().code, "plugin_missing");
}

#[test]
fn a_page_is_text_of_a_known_size_and_has_no_fields() {
    let code = says([SHOWN, ""]);
    let with = |more: &[(&str, &[u8])]| read(&library(paged(&code, more)));
    assert!(with(&[("page.js", b"1"), ("page.css", b"p {}")]).is_ok());
    assert_eq!(
        with(&[("page.css", b"")]).unwrap_err().code,
        "library_damaged"
    );
    assert_eq!(
        with(&[("page.js", b"\xff")]).unwrap_err().code,
        "library_damaged"
    );
    let long = vec![b' '; (8 << 20) + 1];
    assert_eq!(
        with(&[("page.js", &long)]).unwrap_err().code,
        "library_size"
    );
    let mut both = plugin("plugins/p", &code);
    both.push(("plugins/p/page.js".into(), b"1".to_vec()));
    assert_eq!(refused(both), "library_damaged");
}

#[test]
fn a_page_is_one_document_that_can_load_nothing() {
    let code = says([SHOWN, ""]);
    let script = r#"let a = "</script><script>alert(1)</script><!--";"#;
    let more: [(&str, &[u8]); 2] = [
        ("page.js", script.as_bytes()),
        ("page.css", b"p::after { content: '</style>' }"),
    ];
    let library = read(&library(paged(&code, &more))).unwrap();
    assert!(page::of(&library, "q").is_none());
    let page = page::of(&library, "p").unwrap();
    let text = std::str::from_utf8(page.document()).unwrap();
    // What the plugin brings ends nothing and begins nothing.
    assert_eq!(text.matches("<script").count(), 2);
    assert_eq!(text.matches("</script>").count(), 2);
    assert!(!text.contains("<!--") && !text.contains("</style"));
    let headers = page.headers();
    let policy = headers.iter().find(|h| h.0 == "Content-Security-Policy");
    let policy = policy.unwrap().1;
    assert!(policy.starts_with("sandbox allow-scripts allow-forms; default-src 'none'; "));
    assert!(!policy.contains("same-origin"));
    // No address at all, and two scripts by what is in them.
    assert!(!policy.contains(':') || !policy.contains("//"));
    assert_eq!(policy.matches("'sha256-").count(), 2);

    let mark = |script: &[u8]| {
        let files = paged(&code, &[("page.js", script)]);
        let mut all = vec![("library.json".into(), manifest("one").to_string().into())];
        all.extend(files);
        let library = read(&zip(&all)).unwrap();
        library.plugins[0].page_mark().unwrap().to_owned()
    };
    assert_eq!(mark(b"1"), mark(b"1"));
    assert_ne!(mark(b"1"), mark(b"2"));
}
