//! What a plugin gives back. The program draws it, so nothing in it is a page.
use compguru_net::{Diagnostic, Network, Result};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

/// Bytes of one answer, and of all that a plugin has asked for.
pub(crate) const BYTES: usize = 2 << 20;
/// The same for the page of a plugin, which draws what it likes of it.
pub(crate) const BYTES_FOR_PAGE: usize = 8 << 20;
/// More than this nobody reads, and the page would take long to draw it. Lines and
/// cells are counted over all parts together.
const PARTS: usize = 100;
const LINES: usize = 2000;
const CELLS: usize = 2048 * 64;
const ROWS: usize = 2048;
const COLUMNS: usize = 64;
/// Circuits of one answer, and the inputs, outputs and gates of one. To find places
/// for more of them takes longer than anybody waits.
const CIRCUITS: usize = 4;
const NODES: usize = 256;
/// The one that the page of a plugin gives comes alone.
const NODES_FOR_PAGE: usize = compguru_net::MAX_NODES;
/// More lines than that are drawn for longer than anybody waits, and read by nobody.
const WIRES: usize = 1024;
/// Letters in one line or cell, and in one text.
const LINE: usize = 1000;
const TEXT: usize = 20_000;
/// Other plugins that one asks for at a time.
const ASKED: usize = 32;

/// One of the first four. `keep` goes with `ask`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Answer {
    /// The answer for the person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show: Option<Vec<Part>>,
    /// What is wrong with the question.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trouble: Option<Trouble>,
    /// The answer for another plugin. It stays a text: as a tree it could take a
    /// hundred times its length.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Box<RawValue>>,
    /// Questions to other plugins. The same question comes again after them, with
    /// `answers` and with what was in `keep`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask: Option<Vec<Asked>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep: Option<Box<RawValue>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asked {
    /// `plugin` of the same library, or `library/plugin` of one that lies in it.
    pub plugin: String,
    pub command: String,
    #[serde(default)]
    pub body: Option<Box<RawValue>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trouble {
    pub text: String,
    /// The field that it is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "as", rename_all = "lowercase", deny_unknown_fields)]
pub enum Part {
    Text {
        text: String,
    },
    /// Formulas or steps, one under another.
    Lines {
        lines: Vec<String>,
    },
    Table {
        head: Vec<String>,
        rows: Vec<Vec<String>>,
        /// The row that the question was about, from 0.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mark: Option<usize>,
    },
    Circuit(Circuit),
}

/// Gates and what connects them. The program finds their places.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Circuit {
    pub name: String,
    pub network: Network,
    /// What it has to do. The program tries it out before the person sees it.
    pub table: Table,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    /// For each combination of the inputs, counted up from 0, the outputs: `1`, `0`,
    /// or `-` for any.
    pub rows: Vec<String>,
}

fn short(text: &str, most: usize) -> bool {
    text.chars().nth(most).is_none()
}

/// What is wrong, for the author of the plugin.
type Fits = std::result::Result<(), String>;

fn demand(well: bool, rule: &str) -> Fits {
    if well { Ok(()) } else { Err(rule.into()) }
}

impl Part {
    fn fits(&self) -> Fits {
        let line = |text: &String| short(text, LINE);
        match self {
            Self::Text { text } => demand(short(text, TEXT), "text: 20000 letters"),
            Self::Lines { lines } => demand(lines.iter().all(line), "lines: 1000 letters in one"),
            Self::Table { head, rows, mark } => {
                demand(
                    (1..=COLUMNS).contains(&head.len()),
                    "table: 1 to 64 columns",
                )?;
                demand(rows.len() <= ROWS, "table: 2048 rows")?;
                let row = |r: &Vec<String>| r.len() == head.len();
                demand(rows.iter().all(row), "table: rows as long as the head")?;
                let mut cells = rows.iter().flatten().chain(head);
                demand(cells.all(line), "table: 1000 letters in a cell")?;
                demand(mark.is_none_or(|i| i < rows.len()), "table: mark")
            }
            Self::Circuit(c) => c.fits(NODES),
        }
    }

    fn lines(&self) -> usize {
        match self {
            Self::Lines { lines } => lines.len(),
            _ => 0,
        }
    }

    fn cells(&self) -> usize {
        match self {
            Self::Table { head, rows, .. } => head.len() * rows.len(),
            _ => 0,
        }
    }
}

impl Circuit {
    /// Whether the program can draw it and try it out.
    pub fn check(&self) -> Result<()> {
        self.fits(NODES_FOR_PAGE)
            .map_err(|rule| Diagnostic::new("plugin_answer", rule))
    }

    fn fits(&self, most: usize) -> Fits {
        let Table {
            inputs,
            outputs,
            rows,
        } = &self.table;
        demand(
            short(&self.name, 100) && !self.name.trim().is_empty(),
            "circuit: name",
        )?;
        demand(
            (1..=10).contains(&inputs.len()),
            "circuit: table: 1 to 10 inputs",
        )?;
        demand(
            (1..=compguru_net::MAX_OUTPUTS).contains(&outputs.len()),
            "circuit: table: 1 to 16 outputs",
        )?;
        demand(
            rows.len() == 1 << inputs.len(),
            "circuit: table: a row for each combination of the inputs",
        )?;
        let row = |r: &String| {
            r.len() == outputs.len() && r.bytes().all(|b| matches!(b, b'0' | b'1' | b'-'))
        };
        demand(
            rows.iter().all(row),
            "circuit: table: 0, 1 or - for each output",
        )?;
        let nodes = self.network.nodes();
        demand(
            nodes.len() <= most,
            &format!("circuit: {most} inputs, outputs and gates"),
        )?;
        demand(
            self.network.wires().len() <= WIRES,
            "circuit: 1024 lines from one of them to another",
        )?;
        demand(nodes.iter().all(|n| n.width == 1), "circuit: width 1")?;
        // The names in the table are those of the inputs and outputs, each once.
        for (op, wanted) in [("INPUT", inputs), ("OUTPUT", outputs)] {
            let mut own: Vec<_> = nodes.iter().filter(|n| n.op == op).collect();
            own.sort_by_key(|n| n.label());
            let mut wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
            wanted.sort_unstable();
            demand(
                own.iter().map(|n| n.label()).eq(wanted),
                "circuit: names in the table and in the network",
            )?;
        }
        let mut names: Vec<&String> = inputs.iter().chain(outputs).collect();
        let name = |n: &&String| {
            let strange = |c: char| c.is_control() || c.is_whitespace() || c == ',';
            !n.is_empty() && short(n, 64) && !n.contains(strange)
        };
        demand(
            names.iter().all(name),
            "circuit: names without spaces and commas",
        )?;
        names.sort();
        let count = names.len();
        names.dedup();
        demand(names.len() == count, "circuit: a name for one line only")
    }
}

impl Answer {
    /// Whether it is one answer, and one that the program can show. If not, says
    /// where and why.
    pub(crate) fn fits(&self) -> Fits {
        let kinds = [
            self.show.is_some(),
            self.trouble.is_some(),
            self.data.is_some(),
            self.ask.is_some(),
        ];
        demand(
            kinds.iter().filter(|k| **k).count() == 1,
            "one of show, trouble, data and ask",
        )?;
        demand(
            self.keep.is_none() || self.ask.is_some(),
            "keep goes with ask",
        )?;
        let parts = self.show.as_deref().unwrap_or_default();
        demand(parts.len() <= PARTS, "show: 100 parts")?;
        for (i, part) in parts.iter().enumerate() {
            part.fits().map_err(|rule| format!("show[{i}]: {rule}"))?;
        }
        let sum = |of: fn(&Part) -> usize| parts.iter().map(of).sum::<usize>();
        demand(sum(Part::lines) <= LINES, "show: 2000 lines in all")?;
        demand(sum(Part::cells) <= CELLS, "show: 131072 cells in all")?;
        let circuit = |p: &&Part| matches!(p, Part::Circuit(_));
        demand(
            parts.iter().filter(circuit).count() <= CIRCUITS,
            "show: 4 circuits",
        )?;
        if let Some(trouble) = &self.trouble {
            demand(short(&trouble.text, LINE), "trouble: 1000 letters")?;
        }
        if let Some(ask) = &self.ask {
            demand((1..=ASKED).contains(&ask.len()), "ask: 1 to 32 questions")?;
        }
        Ok(())
    }
}
