use blue_lang_syntax::doc::{doctests, redocument};
use blue_lang_syntax::{documented_copies, parse_program_tree};

#[test]
fn readers_of_one_text_share_its_documented_parse() {
    let defs: String = (0..50)
        .map(|i| format!("@doc \"\"\"\nf{i}: one.\n\"\"\"\ndef f{i}(x)\n  x + {i}\nend\n\n"))
        .collect();
    let before = documented_copies();
    let tree = parse_program_tree(&defs).expect("parses");
    doctests(&defs).expect("doctests");
    let again = redocument(&defs, tree.clone());
    assert_eq!(documented_copies() - before, 1);
    assert!(again.len() >= tree.len());
}
