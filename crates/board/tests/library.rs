//! Our elements against the library that comes with AFDK. It is not ours to
//! keep in the repository: `COMPGURU_AFDK_LIBRARY` names the file.
use compguru_afdk::file::{Content, Element, File, Item, Model, Params, Pin};
use compguru_board::{
    library::{self, standard},
    sim::{Bounds, Placed, Sim},
};
use std::collections::HashMap;

fn collect(item: Item, to: &mut HashMap<i32, (String, Element)>) {
    if let Content::Element(e) = item.content {
        to.insert(e.id, (item.name, *e));
    }
    item.items.into_iter().for_each(|i| collect(i, to));
}

fn installed() -> HashMap<i32, (String, Element)> {
    let path = std::env::var_os("COMPGURU_AFDK_LIBRARY").expect("a path");
    let file = File::read(&std::fs::read(path).unwrap()).unwrap();
    let mut all = HashMap::new();
    collect(file.item, &mut all);
    all
}

/// Two elements there are switched on by 1 although a circle is drawn at their
/// CS, the last leg on the left. Ours do what is drawn.
fn contrary(key: &str) -> bool {
    matches!(key, "buffer8" | "ram256x8")
}

/// What a leg is: its pin kind and whether it is inverted, and its order.
fn legs(pins: &[Pin]) -> Vec<(u8, u8, u8)> {
    let mut all: Vec<_> = pins
        .iter()
        .flat_map(|p| (0..p.width).map(move |i| (p.leg + i, p.kind, p.inverted)))
        .collect();
    all.sort_unstable();
    all
}

fn pins(model: &Model) -> &[Pin] {
    match model {
        Model::Net { pins, .. }
        | Model::Gate { pins, .. }
        | Model::Automaton { pins, .. }
        | Model::Register { pins, .. }
        | Model::Generator { pins, .. }
        | Model::Memory { pins, .. }
        | Model::Matrix { pins, .. } => pins,
    }
}

#[test]
fn every_element_has_its_own_name() {
    let mut keys: Vec<_> = standard().iter().map(|s| s.key).collect();
    let mut parts: Vec<_> = standard().iter().map(|s| s.part()).collect();
    keys.sort_unstable();
    keys.dedup();
    parts.sort_unstable();
    parts.dedup();
    assert_eq!([keys.len(), parts.len()], [standard().len(); 2]);
    assert_eq!(library::by_key("d").unwrap().element.shape.title, "T");
}

#[test]
#[ignore = "needs COMPGURU_AFDK_LIBRARY"]
fn elements_look_and_connect_as_in_the_installed_library() {
    let mut installed = installed();
    for ours in standard() {
        let (name, theirs) = installed.remove(&ours.element.id).expect(ours.key);
        let mut shape = theirs.shape.clone();
        for lines in [&mut shape.left_lines, &mut shape.right_lines] {
            // Some lines are drawn twice there.
            let mut seen = vec![];
            lines.retain(|(text, y)| {
                let first = !seen.contains(y);
                seen.push(*y);
                first || !text.is_empty()
            });
            lines.sort_by_key(|l| l.1);
        }
        let mut mine = ours.element.shape.clone();
        if ours.key == "counter8" {
            // Q6 stands in a wrong place there.
            mine.right.clear();
            shape.right.clear();
        }
        assert_eq!(mine, shape, "{name}");
        let mut there = legs(pins(&theirs.model));
        if contrary(ours.key) {
            there[ours.element.shape.left.len() - 1].2 = 1;
        }
        assert_eq!(legs(pins(&ours.element.model)), there, "{name}");
        match (&ours.element.model, &theirs.model) {
            (Model::Net { .. }, Model::Net { .. }) => {}
            (Model::Register { flags: a, .. }, Model::Register { flags: b, .. }) => {
                assert_eq!(a, b, "{name}")
            }
            (Model::Memory { flags: a, .. }, Model::Memory { flags: b, .. }) => {
                assert_eq!(a, b, "{name}")
            }
            (Model::Gate { function: a, .. }, Model::Gate { function: b, .. }) => {
                assert_eq!(a, b, "{name}")
            }
            _ => {}
        }
        assert_eq!(
            std::mem::discriminant::<Params>(&ours.element.params),
            std::mem::discriminant(&theirs.params)
        );
    }
    let left: Vec<_> = installed.values().map(|(name, _)| name).collect();
    assert_eq!(left, ["Macro"]);
}

/// The element alone on a sheet, with a line at each leg.
fn alone<'a>(
    e: &'a Element,
    params: &'a Params,
    inverted: &'a [u8],
    find: &dyn Fn([i32; 2]) -> Option<&'a Element>,
) -> Sim {
    let legs = e.shape.left.len() + e.shape.right.len();
    let placed = Placed {
        element: e,
        params,
        inverted,
        legs: (0..legs).map(Some).collect(),
    };
    Sim::new(&[Some(placed)], legs, find)
}

/// Both elements get the same random signals and must answer the same.
#[test]
#[ignore = "needs COMPGURU_AFDK_LIBRARY"]
fn elements_work_as_in_the_installed_library() {
    let installed = installed();
    let theirs = |part: [i32; 2]| installed.get(&part[1]).map(|(_, e)| e);
    let mine = |part| library::by_part(part).map(|s| &s.element);
    let mut seed = 1u64;
    for ours in standard() {
        let (name, their) = &installed[&ours.element.id];
        // The memories there are not empty.
        let params = match &their.params {
            Params::Memory(..) => &their.params,
            _ => &ours.element.params,
        };
        let mut turned = vec![0; ours.element.shape.left.len()];
        if contrary(ours.key) {
            turned[ours.element.shape.left.len() - 1] = 1;
        }
        let mut a = alone(&ours.element, params, turned.leak(), &mine);
        let mut b = alone(their, &their.params, &[], &theirs);
        assert!(a.missing.is_empty() && b.missing.is_empty(), "{name}");
        a.start();
        b.start();
        let inputs: Vec<usize> = (0..their.shape.left.len() + their.shape.right.len())
            .filter(|&n| !a.driven(n) || matches!(ours.group, "buses" | "memory"))
            .collect();
        for step in 1..400 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let time = f64::from(step) * 50.0;
            if !inputs.is_empty() {
                let n = inputs[(seed >> 33) as usize % inputs.len()];
                let value = seed >> 62 & 1 != 0;
                a.press(n, value, time);
                b.press(n, value, time);
            }
            a.run(time + 49.0, &Bounds::NONE).unwrap();
            b.run(time + 49.0, &Bounds::NONE).unwrap();
            let states =
                |s: &Sim| -> Vec<_> { (0..name_legs(their)).map(|n| s.state(n)).collect() };
            assert_eq!(states(&a), states(&b), "{name} at {time}");
        }
    }
}

fn name_legs(e: &Element) -> usize {
    e.shape.left.len() + e.shape.right.len()
}
