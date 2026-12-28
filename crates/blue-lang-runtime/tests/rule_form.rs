use blue_lang_runtime::project_rules::{RuleProgram, RULE_STEPS};
use blue_lang_runtime::uses::{Entry, NoLoader};

fn received(src: &str) -> String {
    let mut rule = RuleProgram::load(
        Entry::anonymous("def r(form)\n  [{at: [], message: to_s(form[2]), fix: 1}]\nend\n"),
        &NoLoader,
        RULE_STEPS,
    )
    .expect("loads");
    let form = blue_lang_syntax::parse_program_tree(src)
        .expect("parses")
        .remove(0);
    let found = rule.run("r", &form, RULE_STEPS).expect("runs");
    found[0].message.clone()
}

#[test]
fn a_rule_receives_a_quote_as_quasiquote_with_its_unquotes_inside() {
    assert_eq!(
        received("t = quote\n  f(unquote(x), unquote_splice(ys))\nend\n"),
        "[quasiquote, [f, [unquote, x], [unquote-splice, ys]]]"
    );
}
