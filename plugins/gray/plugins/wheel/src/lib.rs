//! What the page of the wheel asks: the words on its tracks, and the circuit that
//! makes a binary number of them.
use compguru_kit::{Answer, Circuit, Question, json, plugin};

plugin!(wheel);

const DIGITS: std::ops::RangeInclusive<i64> = 2..=6;

fn gray(n: usize) -> usize {
    n ^ n >> 1
}

fn wheel(q: &Question) -> Answer {
    let digits = q.number("digits");
    if !DIGITS.contains(&digits) {
        return q.trouble("digits", ["From 2 to 6 digits.", "Від 2 до 6 розрядів."]);
    }
    let digits = digits as usize;
    match q.command.as_str() {
        "words" => {
            let words = |code: fn(usize) -> usize| -> Vec<String> {
                let all = (0..1 << digits).map(|n| format!("{:0digits$b}", code(n)));
                all.collect()
            };
            Answer::data(json!({"gray": words(gray), "binary": words(|n| n)}))
        }
        "circuit" => Answer::data(circuit(q, digits).value()),
        _ => q.trouble("", ["Not known", "Невідомо"]),
    }
}

/// Each binary digit is the sum of its own track and of all inside of it.
fn circuit(q: &Question, digits: usize) -> Circuit {
    let mut c = Circuit::new(q.say(["From the wheel", "З диска"]));
    let order = (0..digits).rev();
    let tracks: Vec<_> = order.clone().map(|i| c.input(&format!("G{i}"))).collect();
    let mut sum = tracks[0].clone();
    for (track, i) in tracks.iter().zip(order).skip(1) {
        c.output(&format!("B{}", i + 1), &sum);
        sum = c.gate("XOR", &[&sum, track]);
    }
    c.output("B0", &sum);
    c.table(|word| {
        let n = (0..1usize << digits).find(|n| gray(*n) == word);
        let n = n.expect("each word is there once");
        (0..digits).rev().map(|i| Some(n >> i & 1 != 0)).collect()
    });
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use compguru_kit::Value;

    fn asked(command: &str, digits: i64) -> Value {
        let q = Question {
            command: command.into(),
            language: "en".into(),
            body: json!({"digits": digits}).as_object().unwrap().clone(),
            ..Default::default()
        };
        wheel(&q).value().clone()
    }

    /// As on the wheel of every textbook.
    #[test]
    fn eight_sectors() {
        let words = &asked("words", 3)["data"];
        let gray = ["000", "001", "011", "010", "110", "111", "101", "100"];
        assert_eq!(words["gray"], json!(gray));
        assert_eq!(words["binary"][6], "110");
    }

    #[test]
    fn a_wheel_of_another_size_is_refused() {
        for digits in [0, 1, 7, -1] {
            assert_eq!(asked("words", digits)["trouble"]["field"], "digits");
        }
    }

    #[test]
    fn a_gate_for_each_track_but_one() {
        for digits in DIGITS {
            let circuit = &asked("circuit", digits)["data"];
            let nodes = circuit["network"]["nodes"].as_array().unwrap();
            let gates = nodes.iter().filter(|n| n["op"] == "XOR").count();
            assert_eq!(gates as i64, digits - 1);
        }
    }
}
