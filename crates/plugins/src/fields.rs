//! What a plugin asks the person for.
use crate::Words;
use compguru_net::{Result, fail};
use compguru_project::identifier;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Far more than anybody fills in.
const FIELDS: usize = 32;
const OPTIONS: usize = 64;
/// Letters that a person may type into one field.
const TEXT: usize = 20_000;
/// Whole numbers that JSON and the page can both hold.
const NUMBER: i64 = 1 << 53;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub id: String,
    pub name: Words,
    /// What stands under it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<Words>,
    #[serde(rename = "is")]
    pub kind: Kind,
}

/// Each with the value that it has at the beginning.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Kind {
    Text {
        value: String,
        /// It has several lines.
        #[serde(default)]
        long: bool,
    },
    /// A whole one.
    Number {
        value: i64,
        min: i64,
        max: i64,
    },
    Choice {
        value: String,
        options: Vec<Choice>,
    },
    Switch {
        value: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub value: String,
    pub name: Words,
}

impl Kind {
    fn usual(&self) -> Value {
        match self {
            Self::Text { value, .. } | Self::Choice { value, .. } => json!(value),
            Self::Number { value, .. } => json!(value),
            Self::Switch { value } => json!(value),
        }
    }

    fn takes(&self, value: &Value) -> bool {
        match self {
            Self::Text { long, .. } => value.as_str().is_some_and(|text| {
                text.chars().nth(TEXT).is_none() && (*long || !text.contains('\n'))
            }),
            Self::Number { min, max, .. } => {
                value.as_i64().is_some_and(|n| (*min..=*max).contains(&n))
            }
            Self::Choice { options, .. } => value
                .as_str()
                .is_some_and(|v| options.iter().any(|o| o.value == v)),
            Self::Switch { .. } => value.is_boolean(),
        }
    }
}

/// Whether the plugin asks for something that can be answered. If not, says which
/// field is wrong and why.
pub(crate) fn check(fields: &[Field]) -> std::result::Result<(), String> {
    if fields.len() > FIELDS {
        return Err("32 fields".into());
    }
    for (i, f) in fields.iter().enumerate() {
        let well = match &f.kind {
            Kind::Number { min, max, .. } => {
                (-NUMBER..=NUMBER).contains(min) && (-NUMBER..=NUMBER).contains(max)
            }
            Kind::Choice { options, .. } => {
                let mut values: Vec<_> = options.iter().map(|o| &o.value).collect();
                values.sort();
                values.dedup();
                values.len() == options.len()
                    && options.len() <= OPTIONS
                    && options.iter().all(|o| o.name.short())
            }
            _ => true,
        };
        let rules = [
            (identifier(&f.id), "id"),
            (
                fields[..i].iter().all(|o| o.id != f.id),
                "id is there twice",
            ),
            (f.name.short(), "name"),
            (f.hint.as_ref().is_none_or(Words::short), "hint"),
            (well, "is"),
            (f.kind.takes(&f.kind.usual()), "value"),
        ];
        if let Some((_, rule)) = rules.iter().find(|(well, _)| !well) {
            return Err(format!("fields[{i}]: {rule}"));
        }
    }
    Ok(())
}

/// What the person has filled in, and the rest as it is at the beginning. The
/// plugin gets nothing that it has not asked for.
pub(crate) fn filled(fields: &[Field], body: &Map<String, Value>) -> Result<Map<String, Value>> {
    let mut all = Map::new();
    for f in fields {
        let value = body.get(&f.id).cloned().unwrap_or_else(|| f.kind.usual());
        if !f.kind.takes(&value) {
            return fail("plugin_field", &f.id);
        }
        all.insert(f.id.clone(), value);
    }
    match body.keys().find(|key| !all.contains_key(*key)) {
        Some(key) => fail("plugin_field", key),
        None => Ok(all),
    }
}
