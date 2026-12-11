use blue_lang_syntax::{parse_program_tree, parse_program_tree_shared, tree_lowerings};

#[test]
fn a_text_read_as_a_tree_twice_is_lowered_once() {
    let defs: String = (0..50)
        .map(|i| format!("def g{i}(x)\n  x + {i}\nend\n\n"))
        .collect();
    let before = tree_lowerings();
    let owned = parse_program_tree(&defs).expect("parses");
    let shared = parse_program_tree_shared(&defs);
    assert_eq!(tree_lowerings() - before, 1);
    assert_eq!(shared.as_ref().as_ref().expect("parses"), &owned);
}

#[test]
fn a_text_that_does_not_parse_is_refused_the_same_way_twice() {
    let bad = "def h(\n";
    let owned = parse_program_tree(bad).expect_err("refused");
    let shared = parse_program_tree_shared(bad);
    assert_eq!(shared.as_ref().as_ref().expect_err("refused"), &owned);
}
