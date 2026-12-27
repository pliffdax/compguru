//! Flip-flops that stand behind some inputs of a network.
use crate::{Result, fail};
use compguru_net::Network;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Default, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Storage {
    /// The input of the network that gives what is kept.
    pub id: String,
    pub device: Device,
    /// Nodes that lead to the inputs of the device.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub data: Vec<String>,
    /// What a register or a counter does at each clock: `load`, `left`,
    /// `right`, `up`, `down`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub action: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Device {
    /// `D`, `T`, `RS`, `JK`, `register` or `counter`.
    #[serde(rename = "type")]
    pub kind: String,
    pub width: i64,
    /// How far a counter counts. 0 is as far as its digits go.
    #[serde(skip_serializing_if = "zero")]
    pub modulus: i64,
    pub initial: String,
    /// `rising` or `falling`.
    pub edge: String,
}

fn zero(v: &i64) -> bool {
    *v == 0
}

const MAX_WIDTH: i64 = 8;

/// Each pin of a flip-flop is a load of the node it is connected to.
pub(crate) fn loads(storage: &[Storage]) -> HashMap<&str, usize> {
    let mut loads = HashMap::new();
    for id in storage.iter().flat_map(|s| &s.data) {
        *loads.entry(id.as_str()).or_default() += 1;
    }
    loads
}

/// The flip-flops fit the network.
pub(crate) fn check(network: &Network, storage: &[Storage]) -> Result<()> {
    let nodes: HashMap<_, _> = network.nodes().iter().map(|n| (n.id.as_str(), n)).collect();
    let mut known = HashSet::new();
    for s in storage {
        let d = &s.device;
        let output = nodes.get(s.id.as_str()).filter(|n| n.op == "INPUT");
        if output.is_none() || !known.insert(&s.id) {
            return fail("invalid_storage", &s.id);
        }
        // How many inputs of data it has, and their width.
        let word = matches!(d.kind.as_str(), "register" | "counter");
        let (count, width) = match (d.kind.as_str(), s.action.as_str()) {
            ("D" | "T", "") => (1, 1),
            ("RS" | "JK", "") => (2, 1),
            ("register", "load") => (1, d.width),
            ("register", "left" | "right") => (1, 1),
            ("counter", "up" | "down") => (0, 0),
            _ => return fail("invalid_storage", &s.id),
        };
        let widest = if word { MAX_WIDTH } else { 1 };
        let whole = (1..=widest).contains(&d.width)
            && output.is_some_and(|n| n.width == d.width)
            && d.initial.len() as i64 == d.width
            && d.initial.bytes().all(|b| matches!(b, b'0' | b'1'))
            && matches!(d.edge.as_str(), "rising" | "falling")
            && (d.modulus == 0 || d.kind == "counter" && (2..=1 << d.width).contains(&d.modulus));
        if !whole {
            return fail("invalid_storage", &s.id);
        }
        let fits = |id: &String| nodes.get(id.as_str()).is_some_and(|n| n.width == width);
        if s.data.len() != count || !s.data.iter().all(fits) {
            return fail("invalid_storage_data", &s.id);
        }
    }
    Ok(())
}
