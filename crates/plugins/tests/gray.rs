//! The plugin of this repository as a person gets it.
use compguru_plugins::{Part, ask, read, run};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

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

/// A plugin in a repository of its own, without the kit.
#[test]
fn a_library_may_lie_in_another_repository() {
    struct Folder(PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let folder = std::env::temp_dir().join(format!("compguru-elsewhere-{}", std::process::id()));
    let folder = Folder(folder);
    let words = json!({"en": "Mine", "uk": "Моя"});
    let library = json!({"format": 1, "id": "mine", "version": "1.0.0", "name": words,
        "author": "", "licence": ""});
    let plugin = json!({"name": words, "about": words, "fields": []});
    let package = "[package]\nname = \"where-am-i\"\nversion = \"1.0.0\"\nedition = \"2024\"\n\
        [lib]\ncrate-type = [\"cdylib\"]\n[workspace]\n";
    let lock = "version = 4\n\n[[package]]\nname = \"where-am-i\"\nversion = \"1.0.0\"\n";
    // It says the name of its file, which must not be that of a folder here.
    let code = r#"
        static mut ROOM: [u8; 65536] = [0; 65536];
        static mut SAID: String = String::new();
        #[unsafe(no_mangle)]
        pub extern "C" fn room(_: u32) -> *mut u8 {
            &raw mut ROOM as *mut u8
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn answer(_: u32, _: u32) -> u64 {
            let whole = std::panic::Location::caller().file().replace('\\', "/");
            let text = format!("{{\"show\":[{{\"as\":\"text\",\"text\":\"{whole}\"}}]}}");
            unsafe {
                SAID = text;
                let said = &*&raw const SAID;
                (said.as_ptr() as u64) << 32 | said.len() as u64
            }
        }
    "#;
    for (name, text) in [
        ("library.json", library.to_string()),
        ("plugins/where-am-i/plugin.json", plugin.to_string()),
        ("plugins/where-am-i/Cargo.toml", package.into()),
        ("plugins/where-am-i/Cargo.lock", lock.into()),
        ("plugins/where-am-i/src/lib.rs", code.into()),
    ] {
        let to = folder.0.join(name);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, text).unwrap();
    }
    let library = read(&packed::build(&folder.0)).unwrap();
    let body = json!({});
    let body = body.as_object().unwrap();
    let answer = run(&library, "where-am-i", "en", body, &|| false).unwrap();
    let [Part::Text { text }] = &answer.show.unwrap()[..] else {
        panic!("one part")
    };
    assert!(text.ends_with("lib.rs"), "{text}");
    assert!(!Path::new(text).is_absolute(), "{text}");
}
