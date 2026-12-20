fn holds(src: &str) {
    let v = blue_lang_runtime::run(src)
        .unwrap_or_else(|e| panic!("{src}\n{e}"))
        .value;
    assert_eq!(format!("{v:?}"), "Bool(true)", "{src}");
}

const EMPTY: &[&str] = &[
    "[]",
    "rest([1])",
    "next([1])",
    "cdr([1])",
    "butlast([1])",
    "take(0, [1])",
    "drop(1, [1])",
    "reverse([])",
    "range(0, 0)",
    "flatten([])",
    "flatten([[]])",
    "flatten([[], [[]]])",
    "distinct([])",
    "zip([], [])",
    "interleave([], [])",
    "intersperse(0, [])",
    "append([], [])",
    "filter((x) -> false, [1])",
    "map((x) -> x, [])",
    "chars(\"\")",
];

#[test]
fn a_list_word_whose_result_is_empty_answers_the_empty_list_never_nil() {
    for e in EMPTY {
        holds(&format!("{e} == []"));
        holds(&format!("!({e}).nil?"));
    }
}

#[test]
fn the_re_bound_list_words_keep_their_answers() {
    holds("butlast([1, 2, 3]) == [1, 2]");
    holds("flatten([1, [2, [3, [4]]], []]) == [1, 2, 3, 4]");
    holds("intersperse(0, [1, 2, 3]) == [1, 0, 2, 0, 3]");
    holds("flatten(nil).nil?");
    assert!(blue_lang_runtime::run("butlast([])").is_err());
}
