use super::{
    Diagnostic, MAX_FAN_IN, MAX_NODES, MAX_OUTPUTS, MAX_WIDTH, MAX_WIRES, Result, binary, fail,
    is_zero,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Node {
    pub id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub op: String,
    pub width: i64,
    #[serde(skip_serializing_if = "is_zero")]
    pub fan_in: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub value: String,
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wire {
    pub from: String,
    pub to: String,
    pub width: i64,
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Network {
    nodes: Vec<Node>,
    wires: Vec<Wire>,
}

pub fn identifier(id: &str) -> bool {
    !id.is_empty()
        && id.chars().enumerate().all(|(i, ch)| {
            i < 64 && (ch == '_' || (i > 0 && matches!(ch, ':' | '-')) || ch.is_alphanumeric())
        })
}

impl Node {
    pub fn label(&self) -> &str {
        if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        }
    }

    pub fn arity(&self) -> usize {
        match self.op.as_str() {
            "INPUT" | "CONST" => 0,
            "NOT" | "BUF" | "INV_INPUT" | "OUTPUT" => 1,
            _ => self.fan_in.try_into().unwrap_or_default(),
        }
    }

    pub fn port(&self, i: usize) -> String {
        format!("{}.in{}", self.id, i + 1)
    }
    pub fn out(&self) -> String {
        format!("{}.out", self.id)
    }

    fn validate(&self) -> Result<()> {
        let id = &self.id;
        if !identifier(id) {
            return fail("invalid_node_id", id);
        }
        if !(1..=MAX_WIDTH).contains(&self.width) {
            return fail("invalid_width", format!("{id}.width"));
        }
        if self.name.chars().count() > 128 || self.name.contains(['\n', '\r', '\0']) {
            return fail("invalid_node_name", format!("{id}.name"));
        }
        if self.op == "CONST" && !binary(&self.value, self.width as usize)
            || self.op != "CONST" && !self.value.is_empty()
        {
            return fail("invalid_constant", format!("{id}.value"));
        }
        let valid_arity = match self.op.as_str() {
            "INPUT" | "CONST" | "NOT" | "BUF" | "INV_INPUT" | "OUTPUT" => {
                self.fan_in == 0 || self.fan_in == self.arity() as i64
            }
            "AND" | "OR" | "XOR" | "NAND" | "NOR" | "XNOR" => {
                (2..=MAX_FAN_IN).contains(&self.fan_in)
            }
            _ => return fail("unknown_gate", format!("{id}.op")),
        };
        if !valid_arity {
            return fail("invalid_fan_in", format!("{id}.fanIn"));
        }
        Ok(())
    }
}

/// Executable indices into a checked, immutably borrowed network.
#[derive(Debug)]
pub struct Plan<'a> {
    pub(crate) network: &'a Network,
    pub(crate) inputs: Vec<usize>,
    pub(crate) outputs: Vec<usize>,
    pub(crate) order: Vec<usize>,
    pub(crate) drivers: Vec<Vec<usize>>,
    pub(crate) loads: Vec<usize>,
    pub(crate) input_bits: usize,
}

struct Index<'a> {
    nodes: &'a [Node],
    ids: HashMap<&'a str, usize>,
}

impl Index<'_> {
    fn split<'a>(&self, port: &'a str) -> Result<(usize, &'a str)> {
        let (id, pin) = port.split_once('.').unwrap_or((port, ""));
        let &i = self
            .ids
            .get(id)
            .ok_or_else(|| Diagnostic::new("missing_node", port))?;
        Ok((i, pin))
    }

    fn source(&self, port: &str) -> Result<usize> {
        let (i, pin) = self.split(port)?;
        if pin != "out" || self.nodes[i].op == "OUTPUT" {
            return fail("invalid_port", port);
        }
        Ok(i)
    }

    fn sink(&self, port: &str) -> Result<(usize, usize)> {
        let (i, pin) = self.split(port)?;
        if let Some(k) = pin.strip_prefix("in").and_then(|s| s.parse::<usize>().ok())
            && (1..=self.nodes[i].arity()).contains(&k)
            && self.nodes[i].port(k - 1) == port
        {
            return Ok((i, k - 1));
        }
        fail("invalid_port", port)
    }
}

impl Network {
    pub fn new(nodes: Vec<Node>, wires: Vec<Wire>) -> Self {
        Self { nodes, wires }
    }
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }
    pub fn wires(&self) -> &[Wire] {
        &self.wires
    }

    fn index(&self) -> Result<Index<'_>> {
        let nodes = self.nodes();
        if nodes.is_empty() || nodes.len() > MAX_NODES || self.wires().len() > MAX_WIRES {
            return fail("network_size_limit", "input.network");
        }
        let mut ids = HashMap::with_capacity(nodes.len());
        for (i, n) in nodes.iter().enumerate() {
            n.validate()?;
            if ids.insert(n.id.as_str(), i).is_some() {
                return fail("duplicate_node", &n.id);
            }
        }
        Ok(Index { nodes, ids })
    }

    pub fn compile(&self) -> Result<Plan<'_>> {
        self.compile_with_loads(&HashMap::new())
    }

    /// Storage readers consume a node without introducing a combinational edge.
    pub fn compile_with_loads(&self, external: &HashMap<&str, usize>) -> Result<Plan<'_>> {
        let index = self.index()?;
        let nodes = self.nodes();
        let mut inputs = Vec::new();
        let mut outputs = Vec::new();
        let mut input_bits = 0;
        let mut drivers = Vec::with_capacity(nodes.len());
        let mut loads = vec![0usize; nodes.len()];
        for (i, n) in nodes.iter().enumerate() {
            match n.op.as_str() {
                "INPUT" => {
                    inputs.push(i);
                    input_bits += n.width as usize;
                }
                "OUTPUT" => outputs.push(i),
                _ => {}
            }
            drivers.push(vec![usize::MAX; n.arity()]);
        }
        if !(1..=MAX_OUTPUTS).contains(&outputs.len()) {
            return fail("output_count", "input.network.nodes");
        }
        for wire in self.wires() {
            let from = index.source(&wire.from)?;
            let (to, k) = index.sink(&wire.to)?;
            if wire.width != nodes[from].width || wire.width != nodes[to].width {
                return fail("width_mismatch", &wire.to);
            }
            if drivers[to][k] != usize::MAX {
                return fail("multiple_drivers", &wire.to);
            }
            if nodes[to].op == "INV_INPUT" && nodes[from].op != "INPUT" {
                return fail("invalid_port", &wire.to);
            }
            drivers[to][k] = from;
            // The inverted input is a pin of its own, not a load of the direct one.
            loads[from] += usize::from(nodes[to].op != "INV_INPUT");
        }
        for (i, row) in drivers.iter().enumerate() {
            if let Some(k) = row.iter().position(|&s| s == usize::MAX) {
                return fail("missing_driver", nodes[i].port(k));
            }
        }
        let order = visit(nodes, &drivers)?;
        for (i, n) in nodes.iter().enumerate() {
            if let Some(&extra) = external.get(n.id.as_str()) {
                loads[i] = loads[i]
                    .checked_add(extra)
                    .ok_or_else(|| Diagnostic::new("network_size_limit", "input.network"))?;
            }
            if loads[i] == 0 && !matches!(n.op.as_str(), "INPUT" | "OUTPUT") {
                return fail("dangling_signal", n.out());
            }
        }
        Ok(Plan {
            network: self,
            inputs,
            outputs,
            drivers,
            order,
            loads,
            input_bits,
        })
    }
}

// DFS follows ports in numerical order. Visit disconnected components too.
fn visit(nodes: &[Node], drivers: &[Vec<usize>]) -> Result<Vec<usize>> {
    let mut state = vec![0; nodes.len()];
    let mut order = Vec::with_capacity(nodes.len());
    let mut stack = Vec::new();
    for root in 0..nodes.len() {
        if state[root] == 2 {
            continue;
        }
        stack.push((root, 0));
        state[root] = 1;
        while let Some((i, k)) = stack.pop() {
            let Some(&src) = drivers[i].get(k) else {
                state[i] = 2;
                order.push(i);
                continue;
            };
            stack.push((i, k + 1));
            match state[src] {
                1 => return fail("combinational_cycle", nodes[i].port(k)),
                0 => {
                    state[src] = 1;
                    stack.push((src, 0));
                }
                _ => {}
            }
        }
    }
    Ok(order)
}

impl<'a> Plan<'a> {
    pub fn network(&self) -> &'a Network {
        self.network
    }
    pub fn inputs(&self) -> &[usize] {
        &self.inputs
    }
    pub fn outputs(&self) -> &[usize] {
        &self.outputs
    }
    pub fn drivers(&self) -> &[Vec<usize>] {
        &self.drivers
    }
    pub fn order(&self) -> &[usize] {
        &self.order
    }
    pub fn loads(&self) -> &[usize] {
        &self.loads
    }
    pub fn input_bits(&self) -> usize {
        self.input_bits
    }
}
