//! Files read and written. Ours are drawn here; `COMPGURU_AFDK_FILES` names a
//! folder with more of them, because real projects belong to those who drew
//! them and are not kept in the repository.
use compguru_afdk::{Device, File, Storage};
use compguru_net::{Network, Node, Wire};

/// A full adder with a flip-flop that keeps its carry.
fn ours() -> File {
    let nodes = [
        ("a", "INPUT", 0),
        ("b", "INPUT", 0),
        ("c", "INPUT", 0),
        ("p", "XOR", 2),
        ("s", "XOR", 2),
        ("g", "AND", 2),
        ("h", "AND", 2),
        ("r", "OR", 2),
        ("sum", "OUTPUT", 1),
    ];
    let nodes = nodes.map(|(id, op, fan_in)| Node {
        id: id.into(),
        op: op.into(),
        width: 1,
        fan_in,
        ..Default::default()
    });
    let wires = [
        ("a", "p.in1"),
        ("b", "p.in2"),
        ("p", "s.in1"),
        ("c", "s.in2"),
        ("a", "g.in1"),
        ("b", "g.in2"),
        ("p", "h.in1"),
        ("c", "h.in2"),
        ("g", "r.in1"),
        ("h", "r.in2"),
        ("s", "sum.in1"),
    ];
    let wires = wires.map(|(from, to)| Wire {
        from: format!("{from}.out"),
        to: to.into(),
        width: 1,
    });
    let carry = Storage {
        id: "c".into(),
        device: Device {
            kind: "D".into(),
            width: 1,
            initial: "0".into(),
            edge: "falling".into(),
            ..Default::default()
        },
        data: vec!["r".into()],
        ..Default::default()
    };
    let network = Network::new(nodes.into(), wires.into());
    compguru_afdk::project(46_000.0, &network, &[carry]).unwrap()
}

const KEPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/files");

fn files() -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let folders = [Some(KEPT.into()), std::env::var_os("COMPGURU_AFDK_FILES")];
    folders
        .into_iter()
        .flatten()
        .flat_map(|folder| std::fs::read_dir(folder).unwrap())
        .map(|f| f.unwrap().path())
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("afp") || e.eq_ignore_ascii_case("afl"))
        })
        .map(|p| (p.clone(), std::fs::read(p).unwrap()))
        .collect()
}

/// Not a byte of what we write may change by accident. If it has to,
/// `COMPGURU_WRITE=1` writes the file anew, and somebody opens it in AFDK.
#[test]
fn a_project_is_written_as_it_was() {
    let path = format!("{KEPT}/serial-adder.AFP");
    let now = ours().write().unwrap();
    if std::env::var_os("COMPGURU_WRITE").is_some() {
        std::fs::write(&path, &now).unwrap();
    }
    assert!(std::fs::read(path).unwrap() == now);
    assert_eq!(File::read(&now).unwrap(), ours());
}

#[test]
fn files_are_written_back_byte_for_byte() {
    assert!(!files().is_empty());
    for (path, bytes) in files() {
        let file = File::read(&bytes).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        assert!(file.write().unwrap() == bytes, "{path:?}");
    }
}

#[test]
fn damage_is_refused() {
    for (path, mut bytes) in files().into_iter().take(20) {
        for cut in [0, 3, 40, bytes.len() / 2, bytes.len() - 1] {
            assert!(File::read(&bytes[..cut]).is_err(), "{path:?}");
        }
        let middle = bytes.len() / 2;
        bytes[middle] ^= 1;
        assert!(File::read(&bytes).is_err(), "{path:?}");
    }
}

/// The library itself is not kept here either, so the elements are written
/// down in the code and compared with it where it is available.
#[test]
#[ignore = "needs the library of AFDK in COMPGURU_AFDK_FILES"]
fn elements_are_those_of_the_standard_library() {
    use compguru_afdk::file::{Content, Element, Item};
    use compguru_afdk::parts::{Function, Kind};
    fn collect(item: Item, all: &mut Vec<(String, Element)>) {
        if let Content::Element(e) = item.content {
            all.push((item.name, *e));
        }
        item.items.into_iter().for_each(|i| collect(i, all));
    }
    let mut kinds = vec![
        Kind::Inverter,
        Kind::Repeater,
        Kind::D,
        Kind::T,
        Kind::Rs,
        Kind::Jk,
        Kind::Generator([[1.0, 1.0, 1.0], [1.0, 1.0, 0.0]]),
        Kind::gate(Function::Xor, false, 2).0,
    ];
    for n in [2, 3, 4, 8] {
        for f in [Function::And, Function::Or] {
            kinds.push(Kind::gate(f, false, n).0);
            kinds.push(Kind::gate(f, true, n).0);
        }
    }
    for (path, bytes) in files() {
        if !path.extension().unwrap().eq_ignore_ascii_case("afl") {
            continue;
        }
        let mut all = vec![];
        collect(File::read(&bytes).unwrap().item, &mut all);
        for kind in &kinds {
            let [_, id] = kind.part();
            let (name, e) = all.iter().find(|(_, e)| e.id == id).unwrap();
            assert_eq!(e.shape, kind.shape(), "{name}");
            let rounded = |p: &compguru_afdk::file::Params| {
                format!("{p:?}")
                    .replace("0.99999", "1.0")
                    .replace("1.00001", "1.0")
            };
            assert_eq!(rounded(&e.params), rounded(&kind.params()), "{name}");
        }
    }
}
