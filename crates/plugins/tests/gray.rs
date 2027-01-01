//! The plugin of this repository as a person gets it.
use compguru_plugins::{Part, ask, read, run};
use serde_json::json;
use std::{path::Path, time::Instant};

#[path = "../examples/pack.rs"]
mod packed;

#[test]
fn the_gray_code_is_built_packed_and_asked() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/gray");
    let bytes = packed::build(&folder);
    println!("{} bytes", bytes.len());
    assert!(bytes.len() < 200_000);
    assert_eq!(bytes, compguru_plugins::pack(&folder).unwrap());
    let library = read(&bytes).unwrap();
    assert_eq!(library.name.uk, "Код Грея");
    assert!(library.about.en.starts_with("How is a number"));
    assert!(library.about.uk.starts_with("Як записати"));
    let body = json!({"from": "gray", "value": "11111111", "digits": 8});
    let start = Instant::now();
    let answer = run(&library, "gray", "uk", body.as_object().unwrap(), &|| false).unwrap();
    println!("{:?}", start.elapsed());
    let [
        Part::Lines { lines },
        _,
        Part::Table { rows, mark, .. },
        Part::Circuit(circuit),
    ] = &answer.show.unwrap()[..]
    else {
        panic!("four parts")
    };
    assert_eq!(lines[0], "Число = 170");
    assert_eq!((rows.len(), *mark), (256, Some(170)));
    assert_eq!(circuit.network.nodes().len(), 8 + 8 + 7);
    // The other one has a page, which asks it for more than parts to show.
    let body = serde_json::value::to_raw_value(&json!({"digits": 6})).unwrap();
    let words = ask(&library, "wheel", "uk", "words", Some(&body), &|| false).unwrap();
    assert!(words.data.unwrap().get().contains(r#""100000""#));
    let wrong = json!({"value": "16"});
    let answer = run(&library, "gray", "en", wrong.as_object().unwrap(), &|| {
        false
    })
    .unwrap();
    assert_eq!(answer.trouble.unwrap().field.as_deref(), Some("value"));
}
