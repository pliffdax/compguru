//! Names in a file of AFDK stand where they are clear of the drawing here.
use compguru_afdk::file::Content;
use compguru_board::{
    afp,
    doc::{Board, Item, Name},
    write,
};

/// AND at [6, 3]: its inputs end at [5, 4] and [5, 5], its output at [12, 4].
fn gate(names: &[(&str, [i32; 2], [i32; 2])], wires: &[[i32; 4]]) -> Board {
    let name = |&(name, at, shift): &(&str, _, _)| Name {
        name: name.into(),
        at,
        shift,
    };
    Board {
        elements: vec![Item {
            part: "and2".into(),
            at: [6, 3],
            ..Default::default()
        }],
        names: names.iter().map(name).collect(),
        wires: wires.to_vec(),
        ..Default::default()
    }
}

/// Where the names stand after AFDK's file with this circuit is opened.
fn opened(board: &Board) -> Vec<[i32; 2]> {
    let file = |board| write(board, 46_000.0, false).unwrap().file;
    let read = afp::read(&file(board)).unwrap();
    let again = afp::read(&file(&read)).unwrap();
    assert_eq!(again.names, read.names, "it moves once");
    read.names.iter().map(|n| n.shift).collect()
}

#[test]
fn a_name_that_is_clear_stays() {
    let names = [
        ("x1", [5, 4], [-1, 0]),
        ("x2", [5, 5], [-2, 0]),
        ("y", [12, 4], [0, -1]),
    ];
    let far = [("x1", [5, 4], [-9, -7])];
    assert_eq!(opened(&gate(&names, &[])), names.map(|n| n.2));
    assert_eq!(opened(&gate(&far, &[])), far.map(|n| n.2));
}

/// The digit on the right of the name would lie on the element.
#[test]
fn a_name_goes_off_an_element() {
    let names = [("x1", [5, 4], [0, -1]), ("x2", [5, 5], [0, 1])];
    assert_eq!(opened(&gate(&names, &[])), [[-1, -1], [-1, 1]]);
}

/// Its own line may go through it, as the author has drawn it.
#[test]
fn a_name_goes_off_a_line_of_another_signal() {
    let names = [("x1", [5, 4], [-1, 0]), ("z", [3, 9], [0, 1])];
    let line = [3, 0, 3, 9];
    assert_eq!(opened(&gate(&names, &[line])), [[-1, -1], [0, 1]]);
    let own = [("x1", [5, 4], [-1, 0])];
    let line = [[5, 4, 3, 4], [3, 4, 3, 9]];
    assert_eq!(opened(&gate(&own, &line)), [[-1, 0]]);
}

#[test]
fn a_name_goes_off_another_name() {
    let names = [("x1", [5, 4], [-1, 0]), ("z", [2, 4], [1, 0])];
    let now = opened(&gate(&names, &[[2, 4, 2, 9]]));
    assert_eq!(now, [[-1, -1], [1, 0]]);
}

/// Capitals are wider than digits: at [-1, -1] it would lie on the long one.
#[test]
fn a_name_does_not_go_on_another_name() {
    let names = [("x1", [5, 4], [0, -1]), ("SUM", [0, 3], [1, 0])];
    let now = opened(&gate(&names, &[[0, 3, 0, 9]]));
    assert_eq!(now, [[0, -2], [1, 0]]);
}

/// Its author knows better than a place where it seems to mean another line.
#[test]
fn a_name_without_a_free_place_stays() {
    let names = [("x1", [5, 4], [-1, 0]), ("z", [3, 20], [0, 1])];
    let around = [
        [3, -9, 3, 20],
        [4, -9, 4, 3],
        [4, 3, 5, 3],
        [4, 6, 5, 6],
        [4, 6, 4, 20],
    ];
    assert_eq!(opened(&gate(&names, &around)), names.map(|n| n.2));
}

/// Files of strangers: sizes that do not add up, and more names than a person
/// can write.
#[test]
fn a_strange_file_opens_as_it_is() {
    let names = [("x1", [5, 4], [0, -1])];
    let mut file = write(&gate(&names, &[]), 46_000.0, false).unwrap().file;
    let Content::Element(e) = &mut file.item.content else {
        unreachable!()
    };
    e.symbols[0].shape.size = [i32::MAX, i32::MIN];
    assert_eq!(afp::read(&file).unwrap().names[0].shift, [0, -1]);

    let many = gate(&vec![names[0]; 20_000], &[]);
    let file = write(&many, 46_000.0, false).unwrap().file;
    let started = std::time::Instant::now();
    assert_eq!(afp::read(&file).unwrap().names.len(), 20_000);
    assert!(started.elapsed().as_secs() < 5);
}
