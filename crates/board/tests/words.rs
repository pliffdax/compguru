//! Several signals as one number.
use compguru_board::{
    doc::{Board, Item, Name, word},
    run,
};

#[test]
fn a_word_names_its_signals_from_the_highest_digit() {
    let of = |text: &str| word(text).map(|all| all.join(" "));
    assert_eq!(of("RG[3..0]").as_deref(), Some("RG3 RG2 RG1 RG0"));
    assert_eq!(of("d[1..3]").as_deref(), Some("d1 d2 d3"));
    assert_eq!(of("a[5..5]").as_deref(), Some("a5"));
    assert_eq!(of("x, y ,z").as_deref(), Some("x y z"));
    let not = [
        "a",
        "",
        "a,",
        "[3..0]",
        "a[3]",
        "a[..]",
        "a[3..x]",
        "a[99..0]",
        "a[4294967295..0]",
        "a[-1..2]",
        "a[1..2",
        "a[99999999999..0]",
    ];
    for text in not {
        assert_eq!(word(text), None, "{text}");
    }
}

/// `f = x1 x0`, asked for by a word.
#[test]
fn a_table_has_the_signals_of_its_words() {
    let name = |name: &str, at| Name {
        name: name.into(),
        at,
        ..Default::default()
    };
    let mut board = Board {
        elements: vec![Item {
            part: "and2".into(),
            ..Default::default()
        }],
        names: vec![name("x0", [-1, 1]), name("x1", [-1, 2]), name("f", [6, 1])],
        table: vec!["x[1..0]".into(), "f".into()],
        ..Default::default()
    };
    let table = run::table(&board, &|| false).unwrap();
    assert_eq!(table.inputs, ["x1", "x0"]);
    assert_eq!(table.rows, ["000", "010", "100", "111"]);
    // A signal of the very name is no word.
    board.names[0].name = "x[1..0]".into();
    let table = run::table(&board, &|| false).unwrap();
    assert_eq!(table.inputs, ["x[1..0]"]);
}
