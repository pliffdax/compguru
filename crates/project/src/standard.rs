//! How a file says which element of the program it means: with a name and its
//! sizes. The simulator knows the same element by a short key, `and5`.
use serde::{Deserialize, Serialize};

/// The sizes that an element may have. Each kind takes some of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sizes {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inputs: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outputs: Option<u32>,
    /// ANDs in front of the OR.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub groups: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digits: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Size {
    Inputs,
    Outputs,
    Groups,
    Words,
    Digits,
}
use Size::{Digits, Groups, Inputs, Outputs, Words};

/// The name in a file, the sizes it takes, and the key: `#` stands for a size.
const KINDS: [(&str, &[Size], &str); 31] = [
    ("and", &[Inputs], "and#"),
    ("or", &[Inputs], "or#"),
    ("nand", &[Inputs], "nand#"),
    ("nor", &[Inputs], "nor#"),
    ("xor", &[Inputs], "parity#"),
    ("not", &[], "inverter"),
    ("controlled-not", &[Digits], "xor#"),
    ("and-or", &[Inputs, Groups], "and-or-#x#"),
    ("repeater", &[], "repeater"),
    ("generator", &[Outputs], "generator#"),
    ("d", &[], "d"),
    ("t", &[], "t"),
    ("rs", &[], "rs"),
    ("jk", &[], "jk"),
    ("d-latch", &[], "d-latch"),
    ("rs-latch", &[], "rs-latch"),
    ("register", &[Digits], "store#"),
    ("shift-register", &[Digits], "register#"),
    ("counter", &[Digits], "counter#"),
    ("multiplexer", &[Inputs], "mux#"),
    ("choice", &[Digits], "mux2x#"),
    ("decoder", &[Digits], "decoder#"),
    ("decoder-not", &[Digits], "decoder#-inv"),
    ("half-adder", &[], "half-adder"),
    ("full-adder", &[], "full-adder"),
    ("adder", &[Digits], "adder#"),
    ("rom", &[Words, Digits], "rom#x#"),
    ("ram", &[Words, Digits], "ram#x#"),
    ("ram-shared", &[Words, Digits], "ram#x#-shared"),
    ("pla", &[Inputs, Outputs], "pla#x#"),
    ("buffer", &[Digits], "buffer#"),
];

/// Keys of AFDK's own sizes that do not follow the rule.
const ODD: [(&str, &str, &[u32]); 4] = [
    ("xor2", "xor", &[2]),
    ("generator", "generator", &[2]),
    ("ram256x8", "ram-shared", &[256, 8]),
    ("ram256x8-separate", "ram", &[256, 8]),
];

impl Sizes {
    fn at(&mut self, size: Size) -> &mut Option<u32> {
        match size {
            Inputs => &mut self.inputs,
            Outputs => &mut self.outputs,
            Groups => &mut self.groups,
            Words => &mut self.words,
            Digits => &mut self.digits,
        }
    }

    fn of(kind: &[Size], values: &[u32]) -> Self {
        let mut sizes = Self::default();
        for (&size, &value) in kind.iter().zip(values) {
            *sizes.at(size) = Some(value);
        }
        sizes
    }
}

fn kind(name: &str) -> Option<(&'static [Size], &'static str)> {
    let found = KINDS.iter().find(|k| k.0 == name)?;
    Some((found.1, found.2))
}

/// The numbers in `key` where the pattern has a `#`.
fn numbers(pattern: &str, key: &str) -> Option<Vec<u32>> {
    let mut rest = key;
    let mut all = vec![];
    let mut texts = pattern.split('#');
    rest = rest.strip_prefix(texts.next()?)?;
    for text in texts {
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let (digits, after) = rest.split_at(end);
        // `and05` is not `and5`.
        if digits.starts_with('0') {
            return None;
        }
        all.push(digits.parse().ok()?);
        rest = after.strip_prefix(text)?;
    }
    rest.is_empty().then_some(all)
}

/// The name and the sizes of the element with this key.
pub fn name_of(key: &str) -> Option<(&'static str, Sizes)> {
    if let Some(&(_, name, values)) = ODD.iter().find(|o| o.0 == key) {
        return Some((name, Sizes::of(kind(name)?.0, values)));
    }
    // A square array has one number in its key.
    if let Some(n) = numbers("pla#", key) {
        return Some(("pla", Sizes::of(&[Inputs, Outputs], &[n[0], n[0]])));
    }
    let (name, sizes, values) = KINDS
        .iter()
        .find_map(|&(name, sizes, pattern)| Some((name, sizes, numbers(pattern, key)?)))?;
    Some((name, Sizes::of(sizes, &values)))
}

/// The key of an element, if there is one of this name and these sizes.
pub fn key_of(name: &str, sizes: Sizes) -> Option<String> {
    let (wanted, pattern) = kind(name)?;
    let mut left = sizes;
    let mut values = vec![];
    for &size in wanted {
        values.push(left.at(size).take()?);
    }
    // A size that the element does not have is a mistake, not a remark.
    if left != Sizes::default() {
        return None;
    }
    let odd = ODD.iter().find(|o| o.1 == name && o.2 == values);
    let key = match odd {
        Some(o) => o.0.to_owned(),
        None if name == "pla" && values[0] == values[1] => format!("pla{}", values[0]),
        None => {
            let mut texts = pattern.split('#');
            let mut key = texts.next()?.to_owned();
            for (text, value) in texts.zip(&values) {
                key += &value.to_string();
                key += text;
            }
            key
        }
    };
    compguru_board::library::make(&key).map(|_| key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_element_has_one_name_and_comes_back() {
        let mut keys: Vec<String> = compguru_board::library::standard()
            .iter()
            .map(|s| s.key.to_owned())
            .collect();
        let more = "and64 or12 nand5 nor9 parity7 xor32 and-or-8x16 generator8 store32 register2 \
            counter17 mux64 mux2x1 decoder6 decoder1-inv adder32 rom4096x32 ram2x1 ram64x4-shared \
            ram256x8-separate pla1x32 pla32 buffer3";
        keys.extend(more.split_whitespace().map(Into::into));
        let mut names = std::collections::HashSet::new();
        for key in &keys {
            let (name, sizes) = name_of(key).unwrap_or_else(|| panic!("{key}"));
            assert_eq!(key_of(name, sizes).as_ref(), Some(key), "{name} {sizes:?}");
            names.insert(serde_json::to_string(&(name, sizes)).unwrap());
        }
        let different: std::collections::HashSet<_> = keys.iter().collect();
        assert_eq!(names.len(), different.len());
    }

    #[test]
    fn what_is_not_an_element_has_no_key() {
        let of = |json: &str| {
            let sizes = serde_json::from_str(json).unwrap();
            move |name: &str| key_of(name, sizes)
        };
        assert_eq!(of(r#"{"inputs": 5}"#)("and").as_deref(), Some("and5"));
        assert_eq!(of(r#"{"inputs": 65}"#)("and"), None);
        assert_eq!(of("{}")("and"), None);
        assert_eq!(of(r#"{"inputs": 5, "words": 4}"#)("and"), None);
        assert_eq!(of(r#"{"words": 5, "digits": 4}"#)("rom"), None);
        assert_eq!(of("{}")("magic"), None);
        for key in ["and05", "and", "and5x", "own-1", ""] {
            assert_eq!(name_of(key), None, "{key}");
        }
    }
}
