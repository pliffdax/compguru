//! An automaton out of a library of AFDK as a graph that a person can change.
use crate::{
    afp,
    doc::{Body, Own},
    flow,
    graph::{Block, CLOCK, Graph, Kind, RESET, Trigger, Type},
    own::{Look, Side},
};
use compguru_afdk::file::{Leg, Model, Params, Pin};
use std::collections::HashSet;

/// The graph, and how the element looked.
#[derive(Clone, Debug, PartialEq)]
pub struct Taken {
    pub graph: Graph,
    /// The names of the signals at the legs, down the left side and then the
    /// right one.
    pub legs: Vec<(String, Look)>,
    /// The legs that must be inverted where the element stands, from 1: R of
    /// AFDK acts by 1 and ours by 0. Their circles in `legs` are turned already,
    /// so that the element looks as before.
    pub turned: Vec<usize>,
}

/// What stands at the legs of a group, the highest digit first.
fn group<'a>(pin: &Pin, legs: &[&'a Leg]) -> Option<Vec<&'a str>> {
    let first = usize::from(pin.leg).checked_sub(1)?;
    let here = legs.get(first..first + usize::from(pin.width))?;
    Some(here.iter().map(|l| l.label.as_str()).collect())
}

/// Whether these can be the names of the signals as they are.
fn clear(names: &[&str]) -> bool {
    let mut seen = HashSet::from([CLOCK, RESET]);
    let plain = |n: &str| !n.is_empty() && !n.contains(|c: char| c == ',' || c.is_whitespace());
    names.iter().all(|n| plain(n) && seen.insert(n))
}

/// The looks of the legs of one side, whose lines are those between them.
fn looks(legs: &[Leg], lines: &[(String, u8)], side: Side) -> Vec<Look> {
    let mut row = 1u8;
    let one = |leg: &Leg| {
        let line = lines.iter().find(|l| l.1 >= row && l.1 < leg.row);
        let taken = u8::from(line.is_some());
        let look = Look {
            side: Some(side),
            gap: leg.row.saturating_sub(row).saturating_sub(taken),
            line: line.map(|l| l.0.clone()),
            circle: leg.circle != 0,
            slash: leg.slash != 0,
        };
        row = leg.row.max(row).saturating_add(1);
        look
    };
    legs.iter().map(one).collect()
}

/// Nothing if the element is not an automaton, or a damaged one.
pub fn taken(own: &Own) -> Option<Taken> {
    let Body::Model(inside) = &own.body else {
        return None;
    };
    let (
        Model::Automaton {
            flags,
            nodes,
            wires,
            pins,
            ..
        },
        params,
    ) = &**inside
    else {
        return None;
    };
    let [x, y, c, r] = &pins[..] else {
        return None;
    };
    let shape = &own.shape;
    let legs: Vec<&Leg> = shape.left.iter().chain(&shape.right).collect();
    let one = |p: &Pin| p.width == 1 && (1..=legs.len()).contains(&p.leg.into());
    if !one(c) || !one(r) {
        return None;
    }
    let mut inputs: Vec<String> = group(x, &legs)?.into_iter().map(Into::into).collect();
    let mut outputs: Vec<String> = group(y, &legs)?.into_iter().map(Into::into).collect();
    let all: Vec<&str> = inputs.iter().chain(&outputs).map(String::as_str).collect();
    // The names stand in the blocks as well, many of them in one.
    let long: usize = all.iter().map(|n| n.chars().count() + 2).sum();
    if !clear(&all) || long > 1000 {
        let count =
            |letter: char, n: usize| (1..=n).rev().map(|i| format!("{letter}{i}")).collect();
        inputs = count('X', inputs.len());
        outputs = count('Y', outputs.len());
    }
    // `X2` in a block is the second digit, which stands before the last leg.
    let named = |text: &str| -> String {
        let one = |name: &str| {
            let of = |letter: [char; 2], all: &[String]| {
                let digit: usize = name.strip_prefix(letter)?.parse().ok()?;
                all.get(all.len().checked_sub(digit)?).cloned()
            };
            let known = of(['X', 'x'], &inputs).or_else(|| of(['Y', 'y'], &outputs));
            known.unwrap_or_else(|| name.into())
        };
        let parts = text.split(|c: char| c == ',' || c.is_whitespace());
        let parts = parts.filter(|p| !p.is_empty()).map(one);
        parts.collect::<Vec<_>>().join(", ")
    };
    // One that nobody has compiled there has lines and no links.
    let known = nodes.iter().any(|n| n.links != [0, 0]);
    let links = match known {
        true => nodes.iter().map(|n| n.links).collect(),
        false => flow::links(nodes, wires),
    };
    let id = |i: usize| format!("b{i}");
    let to = |link: i32| {
        let i = usize::try_from(link).ok()?;
        (1..=nodes.len()).contains(&i).then(|| id(i))
    };
    let block = |(i, (node, link)): (usize, (&compguru_afdk::file::Block, [i32; 2]))| {
        let is = match node.kind {
            1 => Kind::Begin,
            2 => Kind::End,
            3 => Kind::Operation,
            4 => Kind::Condition,
            _ => return None,
        };
        Some(Block {
            id: id(i + 1),
            is,
            at: node.at,
            text: match is {
                Kind::Begin | Kind::End => String::new(),
                _ => named(&node.text),
            },
            next: to(link[0]).filter(|_| is != Kind::End),
            other: to(link[1]).filter(|_| is == Kind::Condition),
            corners: None,
        })
    };
    let graph = Graph {
        kind: match flags[0] {
            2 => Type::Moore,
            _ => Type::Mealy,
        },
        trigger: match flags[1] {
            2 => Trigger::T,
            3 => Trigger::Jk,
            _ => Trigger::D,
        },
        delays: match params {
            Params::Automaton(d) => d.map(afp::number),
            _ => Graph::default().delays,
        },
        blocks: nodes
            .iter()
            .zip(links)
            .enumerate()
            .map(block)
            .collect::<Option<_>>()?,
    };
    let name = |leg: usize| -> Option<String> {
        let of = |pin: &Pin, names: &[String]| {
            names.get(leg.checked_sub(usize::from(pin.leg))?).cloned()
        };
        let one = |pin: &Pin, name: &str| of(pin, &[name.to_owned()]);
        let signals = of(x, &inputs).or_else(|| of(y, &outputs));
        signals.or_else(|| one(c, CLOCK)).or_else(|| one(r, RESET))
    };
    let left = looks(&shape.left, &shape.left_lines, Side::Left);
    let right = looks(&shape.right, &shape.right_lines, Side::Right);
    let looks = left.into_iter().chain(right).enumerate();
    let named = looks.map(|(i, look)| Some((name(i + 1)?, look)));
    let mut legs: Vec<_> = named.collect::<Option<_>>()?;
    let once: HashSet<&String> = legs.iter().map(|l| &l.0).collect();
    if !graph.fits() || once.len() < legs.len() {
        return None;
    }
    let ways = [(x, false), (y, false), (c, false), (r, true)].into_iter();
    let other = ways.filter(|(pin, ours)| (pin.inverted != 0) != *ours);
    let turned = other.flat_map(|(pin, _)| (usize::from(pin.leg)..).take(pin.width.into()));
    let turned: Vec<usize> = turned.collect();
    for leg in &turned {
        let look = &mut legs[leg - 1].1;
        look.circle = !look.circle;
    }
    Some(Taken {
        turned,
        graph,
        legs,
    })
}
