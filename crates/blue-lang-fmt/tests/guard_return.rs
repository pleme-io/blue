use blue_lang_fmt::{format_source_lossless, format_tree_lossless, keeps_meaning, FormatError};

const KEPT: &[&str] = &[
    "def read(n)\n  s = n * 2\n  if s > 10\n    return :big\n  end\n  if s < 0\n    return\n  end\n  [s, s + 1]\nend\n",
    "def pick(n)\n  if n == 1\n    return :one\n  elsif n == 2\n    x = :two\n  else\n    return :many\n  end\n  x\nend\n",
    "def size(x)\n  case x\n  when 0\n    return :none\n  when 1\n    y = 2\n  end\n  :some\nend\n",
    "def f(a, b)\n  if a\n    if b\n      return :both\n    end\n    return :a_only\n  end\n  :neither\nend\n",
    "def g(n)\n  # the guard\n  if n < 0\n    # why\n    return :neg\n  end\n\n  # the rest\n  n * 2\nend\n",
    "def in_case(c, n)\n  case c\n  when :go\n    if n < 0\n      return :negative\n    end\n    h = half(n)?\n    return [:half, h]\n  end\n  :other\nend\n",
    "def both(c, n)\n  case c\n  when :go\n    if n < 0\n      return :negative\n    else\n      return :positive\n    end\n  end\n  :other\nend\n",
    "def returned_if(c, n)\n  case c\n  when :go\n    return if n < 0\n      :negative\n    else\n      :positive\n    end\n  end\n  :other\nend\n",
    "def nested(c, n)\n  case c\n  when :go\n    if n > 0\n      if n > 10\n        return :big\n      end\n      return :small\n    else\n      return :nonpositive\n    end\n  end\n  :other\nend\n",
    "def bare_leaf(c, n)\n  case c\n  when :go\n    if n < 0\n      return\n    else\n      return :positive\n    end\n  end\n  :other\nend\n",
    "def bare_in_case(c, d)\n  case c\n  when :x\n    case d\n    when :y\n      return\n    else\n      return :z\n    end\n  end\n  :other\nend\n",
    "def try_leaf(c, n)\n  case c\n  when :go\n    if n < 0\n      return\n    else\n      h = half(n)?\n      return [:half, h]\n    end\n  end\n  :other\nend\n",
    "def commented(c, n)\n  case c\n  when :go\n    # either way we return\n    if n < 0\n      return :negative\n    else\n      return :positive\n    end\n  end\n  :other\nend\n",
    "def bare_then_elsif(c, a, b)\n  case c\n  when :go\n    if a\n      return\n    elsif b\n      return :b\n    else\n      return :neither\n    end\n  end\n  :other\nend\n",
];

/// Red run: printing the lowered tree as it stands turned the first guard
/// into `if s > 10 :big elsif s < 0 nil else [s, s + 1] end`.
#[test]
fn a_guard_formats_as_written_from_either_tree() {
    let mut otherwise = Vec::new();
    for src in KEPT {
        let lowered = blue_lang_syntax::parse_program_tree(src).unwrap();
        for (tree, out) in [
            ("the surface tree", format_source_lossless(src)),
            ("the lowered tree", format_tree_lossless(src, &lowered)),
        ] {
            match out {
                Ok(out) if out == *src => {}
                Ok(out) => otherwise.push(format!("from {tree}:\n{src}--- printed\n{out}")),
                Err(e) => otherwise.push(format!("from {tree}:\n{src}--- refused: {e}")),
            }
        }
    }
    assert!(otherwise.is_empty(), "{}", otherwise.join("\n"));
}

#[test]
fn a_returned_nil_on_a_leaf_formats_as_a_bare_return() {
    let src = "def f(c, n)\n  case c\n  when :go\n    if n < 0\n      return nil\n    else\n      return :positive\n    end\n  end\n  :other\nend\n";
    let lowered = blue_lang_syntax::parse_program_tree(src).unwrap();
    assert_eq!(
        format_tree_lossless(src, &lowered).unwrap(),
        src.replace("return nil", "return")
    );
}

#[test]
fn a_return_that_changes_nothing_formats_as_its_value() {
    let src = "def f(c)\n  if c\n    return 1\n  end\nend\n";
    let lowered = blue_lang_syntax::parse_program_tree(src).unwrap();
    assert_eq!(
        format_tree_lossless(src, &lowered).unwrap(),
        "def f(c)\n  if c\n    1\n  end\nend\n"
    );
}

#[test]
fn the_meaning_law_refuses_the_rendering_that_dropped_both_returns() {
    let src = KEPT[5];
    let lowered = blue_lang_syntax::parse_program_tree(src).unwrap();
    let dropped = src
        .replace(
            "      return :negative\n    end\n",
            "      :negative\n    else\n",
        )
        .replace(
            "    h = half(n)?\n    return [:half, h]\n  end\n",
            "      h = half(n)?\n      [:half, h]\n    end\n  end\n",
        );
    match keeps_meaning(src, &lowered, &dropped) {
        Err(FormatError::ChangedMeaning { forms }) => assert_eq!(forms, "`in_case`"),
        other => panic!("the law let a different program through: {other:?}\n{dropped}"),
    }
    assert!(keeps_meaning(src, &lowered, src).is_ok());
}

#[test]
fn a_case_else_the_lowering_filled_is_printed() {
    let src = "def f(c)\n  case c\n  when 1\n    :a\n  end\nend\n";
    let mut tree = blue_lang_syntax::parse_program_tree(src).unwrap();
    fill_else(&mut tree[0]);
    assert_eq!(
        format_tree_lossless(src, &tree).unwrap(),
        "def f(c)\n  case c\n  when 1\n    :a\n  else\n    :z\n  end\nend\n"
    );
}

fn fill_else(node: &mut blue_lang_syntax::Spanned) {
    if let blue_lang_syntax::SpannedForm::List(items) = &mut node.form {
        if items.len() == 2 && items[0].as_symbol() == Some("else") {
            items[1] = blue_lang_syntax::Spanned::new(
                items[0].span,
                blue_lang_syntax::SpannedForm::Atom(blue_lang_syntax::Atom::Keyword("z".into())),
            );
            return;
        }
        for i in items {
            fill_else(i);
        }
    }
}
