//! What the page has to know of an element to draw it and to set it.
use compguru_afdk::file::Model;
use compguru_board::library;
use serde_json::{Value, json};

/// How to draw an element and how to connect to it.
pub(crate) fn part(key: &str) -> Option<Value> {
    let e = library::make(key)?;
    let group = library::by_key(key).map(|s| s.group);
    Some(json!({"key": key, "group": group, "shape": e.shape, "setting": setting(&e.model)}))
}

/// What a person can change in an element besides its inverters.
pub(crate) fn setting(model: &Model) -> Value {
    match model {
        Model::Net { .. } => json!({"delays": ["scale"]}),
        Model::Gate { enable, .. } => match enable {
            0 => json!({"delays": ["gate"]}),
            _ => json!({"delays": ["gate", "enable"]}),
        },
        Model::Automaton { .. } => json!({"delays": ["gate", "enable"]}),
        Model::Register { .. } => json!({"delays": ["data", "output", "set", "count"]}),
        Model::Generator { pins, .. } => {
            let outputs: u32 = pins.iter().map(|p| u32::from(p.width)).sum();
            json!({"waves": outputs})
        }
        Model::Memory { flags, .. } => {
            json!({"delays": ["select", "read", "address", "output", "data"],
                "words": 1u32 << flags[1].min(16), "width": flags[2], "ones": flags[0] == 0})
        }
        Model::Matrix { pins, .. } => {
            let width = |i: usize| pins.get(i).map_or(0, |p| p.width);
            json!({"delays": ["gate", "enable"], "inputs": width(0), "outputs": width(1)})
        }
    }
}
