//! Projects that come with the program. They lie in `examples/` as folders.
use compguru_net::{Diagnostic, Result};
use compguru_project::{Project, read_files};
use serde::Serialize;

macro_rules! files {
    ($($name:literal),+) => {
        &[$(($name, include_str!(concat!("../../../examples/", $name)))),+]
    };
}
/// The names of the files and what is in them. A test holds that none is left
/// out.
const FILES: &[(&str, &str)] = files![
    "adder/compguru.json",
    "adder/circuits/a-half-adder.json",
    "adder/circuits/the-full-adder.json",
    "adder/circuits/four-digits.json",
    "automaton/compguru.json",
    "automaton/circuits/finds-101.json",
    "counter/compguru.json",
    "counter/circuits/counter.json",
    "false-signal/compguru.json",
    "false-signal/circuits/false-signal.json",
    "false-signal/circuits/with-a-filter.json"
];

/// The folder of each and its name, in the order of the start screen.
const ALL: [(&str, &str); 4] = [
    ("adder", "Adder"),
    ("counter", "Counter"),
    ("automaton", "Automaton"),
    ("false-signal", "False signal"),
];

/// The same names in Ukrainian. A circuit that is an element of another one has
/// its name on it, and both names have to make it equally wide.
const UKRAINIAN: [(&str, &str); 9] = [
    ("Adder", "Суматор"),
    ("A half adder", "Напівсуматор"),
    ("The full adder", "Повний суматор"),
    ("Four digits", "Чотири розряди"),
    ("Counter", "Лічильник"),
    ("Automaton", "Автомат"),
    ("Finds 101", "Знаходить 101"),
    ("False signal", "Помилковий сигнал"),
    ("With a filter", "З фільтром"),
];

#[derive(Debug, Serialize)]
pub struct Example {
    key: &'static str,
    name: &'static str,
}

fn named(name: &'static str, language: &str) -> &'static str {
    match UKRAINIAN.iter().find(|n| language == "uk" && n.0 == name) {
        Some(n) => n.1,
        None => name,
    }
}

pub(crate) fn list(language: &str) -> Vec<Example> {
    let one = |&(key, name): &(&'static str, &'static str)| Example {
        key,
        name: named(name, language),
    };
    ALL.iter().map(one).collect()
}

pub(crate) fn project(key: &str, language: &str) -> Result<Project> {
    let files = FILES.iter().filter_map(|(path, text)| {
        let name = path.strip_prefix(key)?.strip_prefix('/')?;
        let mut text = String::from(*text);
        if language == "uk" {
            for (from, to) in UKRAINIAN {
                text = text.replace(&format!("\"{from}\""), &format!("\"{to}\""));
            }
        }
        Some((name.to_owned(), text))
    });
    let files: Vec<_> = files.collect();
    if files.is_empty() {
        return Err(Diagnostic::new("invalid_request", key));
    }
    read_files(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn every_file_of_the_examples_is_in_the_program() {
        fn collect(folder: &Path, root: &Path, all: &mut Vec<String>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    collect(&path, root, all);
                } else if path.extension().is_some_and(|e| e == "json") {
                    let name = path.strip_prefix(root).unwrap().to_str().unwrap();
                    all.push(name.replace('\\', "/"));
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let mut there = vec![];
        collect(&root, &root, &mut there);
        there.sort();
        let mut here: Vec<_> = FILES.iter().map(|f| f.0).collect();
        here.sort_unstable();
        assert_eq!(here, there);
    }
}
