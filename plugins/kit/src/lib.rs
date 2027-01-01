//! What a plugin of Comp Guru is written with: a function from a question to an
//! answer, and one line that makes a plugin of it.
//!
//! ```
//! use compguru_kit::{Answer, Question, plugin};
//!
//! fn double(q: &Question) -> Answer {
//!     let n = q.number("n");
//!     if n > 1000 {
//!         return q.trouble("n", ["Too large", "Завелике"]);
//!     }
//!     Answer::new().text(format!("{}", 2 * n))
//! }
//! plugin!(double);
//! # fn main() {}
//! ```
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Map;
/// What `Answer::data` and `Answer::ask` take.
pub use serde_json::{Value, json};
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Question {
    /// `run` when a person has filled in the fields. Other ones are for plugins
    /// that ask this one, and for its own page.
    pub command: String,
    /// `en` or `uk`
    pub language: String,
    #[serde(deserialize_with = "map")]
    pub body: Map<String, Value>,
    /// What the plugins have said that this one has asked, in the same order.
    pub answers: Vec<Value>,
    /// What this one has kept while it asked.
    pub keep: Value,
}

/// Without a body there is an empty one.
fn map<'de, D: Deserializer<'de>>(from: D) -> Result<Map<String, Value>, D::Error> {
    Option::deserialize(from).map(Option::unwrap_or_default)
}

impl Question {
    /// One of two texts, in the language of the person.
    pub fn say<'a>(&self, [en, uk]: [&'a str; 2]) -> &'a str {
        if self.language == "en" { en } else { uk }
    }

    /// What a person has filled in is always there and fits. Another plugin may leave
    /// something out, and then it is empty, 0 or off.
    pub fn text(&self, field: &str) -> &str {
        let value = self.body.get(field).and_then(Value::as_str);
        value.unwrap_or_default()
    }

    pub fn number(&self, field: &str) -> i64 {
        let value = self.body.get(field).and_then(Value::as_i64);
        value.unwrap_or_default()
    }

    pub fn switch(&self, field: &str) -> bool {
        let value = self.body.get(field).and_then(Value::as_bool);
        value.unwrap_or_default()
    }

    /// Says what is wrong with a field.
    pub fn trouble(&self, field: &str, words: [&str; 2]) -> Answer {
        Answer(json!({"trouble": {"field": field, "text": self.say(words)}}))
    }
}

/// Parts one under another.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Answer(Value);

impl Default for Answer {
    fn default() -> Self {
        Self(json!({"show": []}))
    }
}

impl Answer {
    pub fn new() -> Self {
        Self::default()
    }

    fn part(mut self, part: Value) -> Self {
        if let Some(all) = self.0["show"].as_array_mut() {
            all.push(part);
        }
        self
    }

    pub fn text(self, text: impl Into<String>) -> Self {
        self.part(json!({"as": "text", "text": text.into()}))
    }

    pub fn lines<T: Into<String>>(self, lines: impl IntoIterator<Item = T>) -> Self {
        let lines: Vec<String> = lines.into_iter().map(Into::into).collect();
        self.part(json!({"as": "lines", "lines": lines}))
    }

    /// `mark` is the row that the person has asked about, from 0.
    pub fn table(self, head: &[&str], rows: Vec<Vec<String>>, mark: Option<usize>) -> Self {
        self.part(json!({"as": "table", "head": head, "rows": rows, "mark": mark}))
    }

    pub fn circuit(self, circuit: &Circuit) -> Self {
        self.part(circuit.part())
    }

    /// For another plugin or for the page of this one, and not for a person.
    pub fn data(data: Value) -> Self {
        Self(json!({"data": data}))
    }

    /// Asks other plugins: `(plugin, command, body)`. The same question comes again
    /// with `answers` and `keep`.
    pub fn ask(all: &[(&str, &str, Value)], keep: Value) -> Self {
        let one = |(plugin, command, body): &(&str, &str, Value)| json!({"plugin": plugin, "command": command, "body": body});
        Self(json!({"ask": all.iter().map(one).collect::<Vec<_>>(), "keep": keep}))
    }

    pub fn value(&self) -> &Value {
        &self.0
    }
}

/// Gates. The program finds their places and lays the lines, and before that it
/// compares the circuit with its table.
#[derive(Clone, Debug)]
pub struct Circuit {
    name: String,
    nodes: Vec<Value>,
    wires: Vec<Value>,
    inputs: Vec<String>,
    outputs: Vec<String>,
    rows: Vec<String>,
}

/// The output of a gate, or an input of the circuit.
#[derive(Clone, Debug)]
pub struct Line(String);

impl Circuit {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            nodes: vec![],
            wires: vec![],
            inputs: vec![],
            outputs: vec![],
            rows: vec![],
        }
    }

    fn node(&mut self, op: &str, name: &str, from: &[&Line]) -> Line {
        let id = format!("n{}", self.nodes.len());
        let several = matches!(op, "AND" | "OR" | "XOR" | "NAND" | "NOR" | "XNOR");
        let fan_in = if several { from.len() } else { 0 };
        self.nodes
            .push(json!({"id": id, "name": name, "op": op, "width": 1, "fanIn": fan_in}));
        for (i, line) in from.iter().enumerate() {
            let (from, to) = (format!("{}.out", line.0), format!("{id}.in{}", i + 1));
            self.wires.push(json!({"from": from, "to": to, "width": 1}));
        }
        Line(id)
    }

    /// The first one is the highest digit of the table.
    pub fn input(&mut self, name: &str) -> Line {
        self.inputs.push(name.into());
        self.node("INPUT", name, &[])
    }

    /// `AND`, `OR`, `XOR`, `NAND`, `NOR` or `XNOR` of two lines or more, or `NOT` of one.
    pub fn gate(&mut self, op: &str, from: &[&Line]) -> Line {
        self.node(op, "", from)
    }

    /// 1 or 0 that never changes.
    pub fn constant(&mut self, one: bool) -> Line {
        let line = self.node("CONST", "", &[]);
        let value = if one { "1" } else { "0" };
        self.nodes.last_mut().expect("it was added")["value"] = value.into();
        line
    }

    pub fn output(&mut self, name: &str, from: &Line) {
        self.outputs.push(name.into());
        self.node("OUTPUT", name, &[from]);
    }

    /// What the circuit has to do: the outputs for each combination of the inputs,
    /// counted up from 0. `None` is any value.
    pub fn table(&mut self, of: impl Fn(usize) -> Vec<Option<bool>>) {
        let sign = |value: Option<bool>| match value {
            None => '-',
            Some(one) => char::from(b'0' + u8::from(one)),
        };
        let rows = 0..1usize << self.inputs.len();
        self.rows = rows
            .map(|n| of(n).into_iter().map(sign).collect())
            .collect();
    }

    /// For `data`: the page of a plugin gives it to `kit.add`.
    pub fn value(&self) -> Value {
        json!({
            "name": self.name,
            "network": {"nodes": self.nodes, "wires": self.wires},
            "table": {"inputs": self.inputs, "outputs": self.outputs, "rows": self.rows},
        })
    }

    fn part(&self) -> Value {
        let mut part = self.value();
        part["as"] = "circuit".into();
        part
    }
}

/// The memory where the program writes the question, and the one where it reads
/// the answer. Only `plugin!` needs them.
#[doc(hidden)]
#[derive(Debug)]
pub struct Desk([Mutex<Vec<u8>>; 2]);

fn lock(of: &Mutex<Vec<u8>>) -> MutexGuard<'_, Vec<u8>> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Desk {
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Self([Mutex::new(vec![]), Mutex::new(vec![])])
    }

    pub fn room(&self, length: u32) -> *mut u8 {
        let mut question = lock(&self.0[0]);
        *question = vec![0; length as usize];
        question.as_mut_ptr()
    }

    /// Where the answer is and how long: two numbers of 32 digits in one.
    pub fn answer(&self, act: fn(&Question) -> Answer) -> u64 {
        // A question that is not understood is a fault, and the program says so.
        let question = serde_json::from_slice(&lock(&self.0[0])).expect("a question");
        let mut answer = lock(&self.0[1]);
        *answer = act(&question).0.to_string().into_bytes();
        (answer.as_ptr() as u64) << 32 | answer.len() as u64
    }
}

/// Makes a plugin of a function `fn(&Question) -> Answer`.
#[macro_export]
macro_rules! plugin {
    ($act:path) => {
        static DESK: $crate::Desk = $crate::Desk::new();

        #[unsafe(no_mangle)]
        pub extern "C" fn room(length: u32) -> *mut u8 {
            DESK.room(length)
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn answer(_at: u32, _length: u32) -> u64 {
            DESK.answer($act)
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugin_may_ask_with_less_than_a_person() {
        for body in [json!({}), json!(null), json!({"n": "text"})] {
            let q: Question = serde_json::from_value(json!({"body": body})).unwrap();
            assert_eq!((q.number("n"), q.switch("n")), (0, false));
            assert_eq!(q.text("m"), "");
        }
        assert!(serde_json::from_value::<Question>(json!({"body": 1})).is_err());
    }
}
