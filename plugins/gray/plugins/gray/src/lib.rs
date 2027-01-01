//! Gray code: the words, the steps, the table and the circuit.
use compguru_kit::{Answer, Circuit, Question, plugin};

plugin!(gray);

fn coded(n: usize) -> usize {
    n ^ n >> 1
}

/// Each digit is the sum of all that stand before it, itself included.
fn decoded(word: usize) -> usize {
    std::iter::successors(Some(word), |w| Some(w >> 1))
        .take_while(|w| *w != 0)
        .fold(0, |sum, w| sum ^ w)
}

/// The number that the person means, or what is wrong with it.
fn read(from: &str, text: &str, digits: usize) -> Result<usize, [&'static str; 2]> {
    let text = text.trim();
    let base = if from == "number" { 10 } else { 2 };
    if text.is_empty() || !text.chars().all(|c| c.is_digit(base)) {
        return Err(match base {
            10 => [
                "Write a whole number, 0 or more.",
                "Напишіть ціле число, 0 або більше.",
            ],
            _ => ["Write a word of 0 and 1.", "Напишіть слово з 0 та 1."],
        });
    }
    let n = usize::from_str_radix(text, base).unwrap_or(usize::MAX);
    // A word that is shorter gets zeros before it, and a longer one has no place.
    if n >> digits != 0 || base == 2 && text.len() > digits {
        return Err([
            "It does not fit in so many digits.",
            "Не вміщується в стільки розрядів.",
        ]);
    }
    Ok(if from == "gray" { decoded(n) } else { n })
}

fn gray(q: &Question) -> Answer {
    let digits = q.number("digits") as usize;
    let n = match read(q.text("from"), q.text("value"), digits) {
        Ok(n) => n,
        Err(words) => return q.trouble("value", words),
    };
    let word = |n: usize| format!("{n:0digits$b}");
    let bit = |n: usize, i: usize| n >> i & 1;
    let steps = (0..digits)
        .rev()
        .map(|i| match (i + 1 == digits, q.text("from") == "gray") {
            (true, false) => format!("G{i} = B{i} = {}", bit(n, i)),
            (true, true) => format!("B{i} = G{i} = {}", bit(n, i)),
            (false, false) => format!(
                "G{i} = B{} ⊕ B{i} = {} ⊕ {} = {}",
                i + 1,
                bit(n, i + 1),
                bit(n, i),
                bit(coded(n), i)
            ),
            (false, true) => format!(
                "B{i} = B{} ⊕ G{i} = {} ⊕ {} = {}",
                i + 1,
                bit(n, i + 1),
                bit(coded(n), i),
                bit(n, i)
            ),
        });
    let head = [
        q.say(["Number", "Число"]),
        q.say(["Binary", "Двійкове"]),
        q.say(["Gray code", "Код Грея"]),
    ];
    let rows = (0..1 << digits).map(|n| vec![n.to_string(), word(n), word(coded(n))]);
    Answer::new()
        .lines([
            format!("{} = {n}", head[0]),
            format!("{} = {}", head[1], word(n)),
            format!("{} = {}", head[2], word(coded(n))),
        ])
        .lines(steps)
        .table(&head, rows.collect(), Some(n))
        .circuit(&circuit(q, digits))
}

/// To Gray code, or out of it if the person has a word of it.
fn circuit(q: &Question, digits: usize) -> Circuit {
    let back = q.text("from") == "gray";
    let (a, b) = if back { ("G", "B") } else { ("B", "G") };
    let mut c = Circuit::new(q.say(if back {
        ["From Gray code", "З коду Грея"]
    } else {
        ["To Gray code", "У код Грея"]
    }));
    let names = |letter: &str| -> Vec<String> {
        (0..digits).rev().map(|i| format!("{letter}{i}")).collect()
    };
    let inputs: Vec<_> = names(a).iter().map(|name| c.input(name)).collect();
    let mut before = inputs[0].clone();
    c.output(&names(b)[0], &before);
    for (i, name) in names(b).iter().enumerate().skip(1) {
        let sum = c.gate("XOR", &[&before, &inputs[i]]);
        c.output(name, &sum);
        before = if back { sum } else { inputs[i].clone() };
    }
    c.table(|n| {
        let out = if back { decoded(n) } else { coded(n) };
        (0..digits).rev().map(|i| Some(out >> i & 1 != 0)).collect()
    });
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The table that stands in every textbook.
    #[test]
    fn the_first_eight() {
        let words = [0b000, 0b001, 0b011, 0b010, 0b110, 0b111, 0b101, 0b100];
        for (n, word) in words.into_iter().enumerate() {
            assert_eq!((coded(n), decoded(word)), (word, n));
        }
    }

    #[test]
    fn neighbours_differ_in_one_digit() {
        for n in 0..256 {
            assert_eq!((coded(n) ^ coded((n + 1) % 256)).count_ones(), 1);
            assert_eq!(decoded(coded(n)), n);
        }
    }

    fn asked(from: &str, value: &str, digits: i64) -> serde_json::Value {
        let body = json!({"from": from, "value": value, "digits": digits});
        let q = Question {
            language: "en".into(),
            body: body.as_object().unwrap().clone(),
            ..Default::default()
        };
        gray(&q).value().clone()
    }

    #[test]
    fn ten_is_1111_from_all_three_sides() {
        for (from, value) in [("number", "10"), ("binary", "1010"), ("gray", " 1111 ")] {
            let answer = asked(from, value, 4);
            let lines = ["Number = 10", "Binary = 1010", "Gray code = 1111"];
            assert_eq!(answer["show"][0]["lines"], json!(lines));
            assert_eq!(answer["show"][2]["mark"], 10);
        }
        let steps = &asked("number", "10", 4)["show"][1]["lines"];
        assert_eq!(steps[1], "G2 = B3 ⊕ B2 = 1 ⊕ 0 = 1");
    }

    #[test]
    fn a_wrong_value_is_said() {
        for (from, value) in [
            ("number", ""),
            ("number", "-1"),
            ("number", "16"),
            ("number", "99999999999999999999999"),
            ("binary", "12"),
            ("binary", "00001"),
            ("gray", "x"),
        ] {
            assert_eq!(
                asked(from, value, 4)["trouble"]["field"],
                "value",
                "{value}"
            );
        }
    }
}
