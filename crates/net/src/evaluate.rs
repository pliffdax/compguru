//! What the nodes of a network are when its inputs are known.
use super::{MAX_INPUT_BITS, Node, Plan, Result, fail};

fn mask(width: i64) -> u16 {
    ((1u32 << width) - 1) as u16
}

fn apply(node: &Node, drivers: &[usize], values: &[u16]) -> u16 {
    if node.op == "CONST" {
        return u16::from_str_radix(&node.value, 2).expect("checked binary constant");
    }
    let mut out = values[drivers[0]];
    for &i in &drivers[1..] {
        match node.op.as_str() {
            "AND" | "NAND" => out &= values[i],
            "OR" | "NOR" => out |= values[i],
            "XOR" | "XNOR" => out ^= values[i],
            _ => unreachable!("checked gate arity"),
        }
    }
    if matches!(
        node.op.as_str(),
        "NOT" | "INV_INPUT" | "NAND" | "NOR" | "XNOR"
    ) {
        out ^= mask(node.width);
    }
    out
}

impl Plan<'_> {
    /// The value of every node for one row of the truth table.
    pub fn evaluate_row(&self, index: usize) -> Result<Vec<u16>> {
        if self.input_bits > MAX_INPUT_BITS {
            return fail("analysis_size_limit", "input.network.nodes");
        }
        if index >= 1 << self.input_bits {
            return fail("invalid_row", "row");
        }
        Ok(self.evaluate(index))
    }

    // A row index is the concatenation of declared input words, first word high.
    fn evaluate(&self, index: usize) -> Vec<u16> {
        debug_assert!(self.input_bits <= MAX_INPUT_BITS);
        let nodes = self.network.nodes();
        let mut shift = self.input_bits;
        let inputs = self.inputs.iter().map(|&i| {
            shift -= nodes[i].width as usize;
            (index >> shift) as u16 & mask(nodes[i].width)
        });
        self.propagate(inputs)
    }

    /// The value of every node when each input has the given word. Unlike a
    /// row of the table this has no limit on the number of inputs.
    pub fn evaluate_inputs(&self, words: &[u16]) -> Result<Vec<u16>> {
        let nodes = self.network.nodes();
        if words.len() != self.inputs.len()
            || words
                .iter()
                .zip(&self.inputs)
                .any(|(&word, &i)| word > mask(nodes[i].width))
        {
            return fail("invalid_row", "inputs");
        }
        Ok(self.propagate(words.iter().copied()))
    }

    fn propagate(&self, inputs: impl Iterator<Item = u16>) -> Vec<u16> {
        let nodes = self.network.nodes();
        let mut values = vec![0; nodes.len()];
        for (&i, word) in self.inputs.iter().zip(inputs) {
            values[i] = word;
        }
        for &i in &self.order {
            if nodes[i].op != "INPUT" {
                values[i] = apply(&nodes[i], &self.drivers[i], &values);
            }
        }
        values
    }
}
