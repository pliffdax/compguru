//! Networks of gates, and the message of a fault that every crate here gives.

mod evaluate;
mod network;

pub use network::{Network, Node, Plan, Wire, identifier};
use serde::Serialize;

pub const MAX_NODES: usize = 512;
pub const MAX_WIRES: usize = 2048;
pub const MAX_FAN_IN: i64 = 64;
pub const MAX_WIDTH: i64 = 16;
/// A truth table has a row for every combination of the inputs.
pub const MAX_INPUT_BITS: usize = 9;
pub const MAX_OUTPUTS: usize = 16;

/// A fault: a code that the page has words for, and the place it is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub field: String,
}

impl Diagnostic {
    pub fn new(code: &'static str, field: impl Into<String>) -> Self {
        Self {
            code,
            field: field.into(),
        }
    }
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.field)
    }
}

impl std::error::Error for Diagnostic {}

pub type Result<T> = std::result::Result<T, Diagnostic>;

pub fn fail<T>(code: &'static str, field: impl Into<String>) -> Result<T> {
    Err(Diagnostic::new(code, field))
}

fn binary(word: &str, width: usize) -> bool {
    word.len() == width && word.bytes().all(|b| matches!(b, b'0' | b'1'))
}

fn is_zero(x: &i64) -> bool {
    *x == 0
}
