use blue_lang_syntax::{is_lowered_call, parse_program_tree};

#[test]
fn the_tree_of_syntax_and_of_its_spelled_call_are_one() {
    for (src, syntax) in [
        ("[1, 2]\n", true),
        ("list(1, 2)\n", true),
        ("m[:k]\n", true),
        ("m[0]\n", true),
        ("a % b\n", true),
        ("g(*xs)\n", true),
        ("\"a#{x}\"\n", true),
        ("get(m, k)\n", false),
        ("concat(\"a\", x)\n", false),
        ("f(1, 2)\n", false),
    ] {
        let forms = parse_program_tree(src).expect("parses");
        let items = forms[0].as_list().expect("a call");
        assert_eq!(is_lowered_call(items), syntax, "{src}");
    }
}
