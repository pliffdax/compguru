//! Elements of the standard library of AFDK that circuits are built from.
use crate::file::{Leg, Params, Part, Shape};

/// `StandardEng.AFL`, which comes with the program.
const STANDARD: i32 = 0x13e9_0dbb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Function {
    And,
    Or,
    Xor,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A gate with 2, 3, 4 or 8 inputs. Free inputs read as 1.
    Gate {
        function: Function,
        inverted: bool,
        inputs: usize,
    },
    Inverter,
    Repeater,
    /// Two latches one after the other: the output changes when C falls.
    D,
    T,
    Rs,
    Jk,
    /// Two independent outputs. Each is 0, then 1, and starts at a moment of
    /// its period.
    Generator([[f32; 3]; 2]),
}

/// Legs of a flip-flop, counted from 0. The first and the last input work
/// without the clock and are active at 0.
pub mod flip {
    pub const RESET: usize = 0;
}

impl Kind {
    /// The smallest gate of the library with room for `n` inputs, and
    /// whether its output has to be inverted by hand.
    pub fn gate(function: Function, inverted: bool, n: usize) -> (Self, bool) {
        let inputs = [2, 3, 4, 8].into_iter().find(|&k| k >= n).unwrap_or(8);
        let missing = match function {
            Function::And => inputs == 8,
            Function::Or => false,
            Function::Xor => true,
        };
        let by_hand = inverted && missing;
        let kind = Self::Gate {
            function,
            inverted: inverted && !missing,
            inputs,
        };
        (kind, by_hand)
    }

    pub fn inputs(&self) -> usize {
        self.shape().left.len()
    }

    /// Number of the leg that carries output `i`.
    pub fn output(&self, i: usize) -> usize {
        self.inputs() + i
    }

    pub fn memory(&self) -> bool {
        matches!(self, Self::D | Self::T | Self::Rs | Self::Jk)
    }

    /// The input that takes the clock.
    pub fn clock(&self) -> usize {
        2
    }

    /// The inputs that are read at the clock.
    pub fn data(&self) -> &'static [usize] {
        match self {
            Self::Rs | Self::Jk => &[1, 3],
            _ => &[1],
        }
    }

    pub fn set(&self) -> usize {
        self.inputs() - 1
    }

    pub fn part(&self) -> Part {
        let id: u32 = match self {
            Self::Gate {
                function,
                inverted,
                inputs,
            } => match (function, inverted, inputs) {
                (Function::And, false, 2) => 0x7d2e_7d0d,
                (Function::And, false, 3) => 0x73a2_ea63,
                (Function::And, false, 4) => 0x7b6d_4ef2,
                (Function::And, false, _) => 0x8bea_31c0,
                (Function::Or, false, 2) => 0xbed2_87de,
                (Function::Or, false, 3) => 0xd6cd_a0cc,
                (Function::Or, false, 4) => 0x581e_400a,
                (Function::Or, false, _) => 0xbd55_7d18,
                (Function::And, true, 2) => 0xf53b_b0ea,
                (Function::And, true, 3) => 0x69d1_93b8,
                (Function::And, true, _) => 0xaec8_826b,
                (Function::Or, true, 2) => 0x3102_ebb3,
                (Function::Or, true, 3) => 0x9891_d916,
                (Function::Or, true, 4) => 0x529a_2091,
                (Function::Or, true, _) => 0xefc6_8247,
                (Function::Xor, ..) => 0x1bae_bf5b,
            },
            Self::Inverter => 0x1b17_97c6,
            Self::Repeater => 0x0a90_6e74,
            Self::Generator(_) => 0xac76_93ad,
            Self::D => 0xd43f_d923,
            Self::Rs => 0xb99c_d5be,
            Self::T => 0xa934_a185,
            Self::Jk => 0x0e2c_d5b4,
        };
        [STANDARD, id as i32]
    }

    pub fn params(&self) -> Params {
        match self {
            Self::Gate { .. } | Self::Inverter | Self::Repeater => Params::Gate([1.0; 2]),
            Self::Generator([first, second]) => Params::Generator(vec![*second, *first]),
            Self::D | Self::T | Self::Rs | Self::Jk => Params::Net(1.0),
        }
    }

    pub fn shape(&self) -> Shape {
        let leg = |row: usize, label: &str, circle: bool, slash: bool| Leg {
            label: label.into(),
            row: row as u8,
            spare: 0,
            circle: circle.into(),
            slash: slash.into(),
        };
        let plain = |title: &str, width, height, left: Vec<Leg>, right: Vec<Leg>| Shape {
            left,
            right,
            column: 3,
            size: [width, height],
            title: title.into(),
            at: [1, 1],
            ..Default::default()
        };
        match self {
            Self::Gate {
                function,
                inverted,
                inputs,
            } => {
                let title = match function {
                    Function::And => "&",
                    Function::Or => "1",
                    Function::Xor => "=1",
                };
                let left = (1..=*inputs).map(|i| leg(i, "", false, false));
                let right = vec![leg(1, "", *inverted, false)];
                plain(title, 5, *inputs as i32 + 1, left.collect(), right)
            }
            Self::Inverter => plain(
                "1",
                4,
                2,
                vec![leg(1, "", false, false)],
                vec![leg(1, "", true, false)],
            ),
            Self::Repeater => plain(
                "1",
                4,
                4,
                vec![leg(1, "", false, false), leg(3, "CS", true, false)],
                vec![leg(1, "", false, false)],
            ),
            Self::Generator(_) => plain(
                "G",
                4,
                3,
                vec![],
                vec![leg(1, "", false, false), leg(2, "", true, false)],
            ),
            Self::D => self.flip_flop(&["D"], ""),
            Self::T => self.flip_flop(&["T"], ""),
            Self::Rs => self.flip_flop(&["R"], "S"),
            Self::Jk => self.flip_flop(&["J"], "K"),
        }
    }

    /// Reset, the data around the clock, and set, between two lines.
    fn flip_flop(&self, before: &[&str], after: &str) -> Shape {
        let mut names = vec![("R", true, false)];
        names.extend(before.iter().map(|&s| (s, false, false)));
        names.push(("C", true, true));
        names.extend((!after.is_empty()).then_some((after, false, false)));
        let mut left: Vec<Leg> = names
            .into_iter()
            .zip([1, 3, 4, 5])
            .map(|((label, circle, slash), row)| Leg {
                label: label.into(),
                row,
                spare: 0,
                circle: circle.into(),
                slash: slash.into(),
            })
            .collect();
        let line = left.last().expect("a clock").row + 1;
        let bottom = Leg {
            row: line + 1,
            circle: 1,
            ..Default::default()
        };
        left.push(Leg {
            label: "S".into(),
            ..bottom.clone()
        });
        let top = Leg {
            row: 1,
            ..Default::default()
        };
        Shape {
            left_lines: vec![(String::new(), 2), (String::new(), line)],
            size: [6, i32::from(line) + 2],
            left,
            right: vec![top, bottom],
            fields: 1,
            column: 2,
            title: "T".into(),
            at: [1, 1],
            ..Default::default()
        }
    }
}
