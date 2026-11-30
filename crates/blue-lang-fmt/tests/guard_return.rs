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
    "def v1(c, n)\n  case c\n  when :go\n    half(n)?\n  end\n  :other\nend\n",
    "def v2(go, n)\n  if go\n    half(n)?\n  end\n  :other\nend\n",
    "def in_else(c, n)\n  case c\n  when :x\n    :x\n  else\n    half(n)?\n  end\n  :other\nend\n",
    "def two_bare(go, n)\n  if go\n    half(n)?\n    half(n + 1)?\n  end\n  :other\nend\n",
    "def elsif_bare(c, n)\n  if c == :a\n    :a\n  elsif c == :go\n    half(n)?\n  end\n  :other\nend\n",
    "def guard_after_try(c, n)\n  case c\n  when :go\n    h = half(n)?\n    if h < 2\n      return :small\n    end\n    half(h)?\n  end\n  :other\nend\n",
    "def bare_try(c, n)\n  case c\n  when :go\n    if n < 0\n      return :negative\n    end\n    half(n)?\n  end\n  :other\nend\n",
    "def try_then_bare(go, n)\n  if go\n    half(n)?\n    return\n  end\n  :other\nend\n",
    "def tail_case(go, c)\n  if go\n    case c\n    when :a\n      return 1\n    end\n    :after_case\n  end\nend\n",
    "def tail_if(c, d)\n  if c\n    if d\n      return 1\n    end\n    2\n  end\nend\n",
    "def else_bare(c)\n  if c\n    :v\n  else\n    return\n  end\nend\n",
    "def elsif_else_bare(c, d)\n  if c\n    :v\n  elsif d\n    :w\n  else\n    return\n  end\nend\n",
    "def nil_after_guard(c)\n  if c\n    return 1\n  end\n  nil\nend\n",
    "def nil_in_case(c, x)\n  case x\n  when :a\n    if c\n      return 1\n    end\n    nil\n  end\nend\n",
    "def bare_after_guard(go, c)\n  if go\n    if c\n      return 1\n    end\n    return\n  end\n  :other\nend\n",
    "def bare_after_case(go, x)\n  if go\n    case x\n    when :a\n      return 1\n    end\n    return\n  end\n  :other\nend\n",
    "def bare_after_elsif(go, c, d)\n  if go\n    if c\n      return 1\n    elsif d\n      return 2\n    end\n    return\n  end\n  :other\nend\n",
    "def bare_after_try_guard(c, n)\n  case c\n  when :go\n    h = half(n)?\n    if h > 1\n      return :big\n    end\n    return\n  end\n  :other\nend\n",
    "def guard_beside_bare_else(c, d)\n  if c\n    if d\n      return 1\n    end\n    :x\n  else\n    return\n  end\nend\n",
    "def elsif_guard_beside_bare_else(c, d, e)\n  if c\n    :v\n  elsif d\n    if e\n      return 1\n    end\n    :x\n  else\n    return\n  end\nend\n",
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
    for (src, value) in [
        (
            "def f(c)\n  if c\n    return 1\n  end\nend\n",
            "def f(c)\n  if c\n    1\n  end\nend\n",
        ),
        (
            "def f(c)\n  if c\n    return 1\n  end\n  return\nend\n",
            "def f(c)\n  if c\n    return 1\n  end\n  nil\nend\n",
        ),
        (
            "def f(c)\n  if c\n    return 1\n  end\n  return nil\nend\n",
            "def f(c)\n  if c\n    return 1\n  end\n  nil\nend\n",
        ),
        (
            "def f(go, c)\n  if go\n    if c\n      return 1\n    end\n    return\n  end\nend\n",
            "def f(go, c)\n  if go\n    if c\n      return 1\n    end\n    nil\n  end\nend\n",
        ),
    ] {
        let lowered = blue_lang_syntax::parse_program_tree(src).unwrap();
        assert_eq!(format_tree_lossless(src, &lowered).unwrap(), value, "{src}");
    }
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

#[derive(Clone)]
enum Shape {
    Value,
    Nil,
    Return,
    BareReturn,
    Bound,
    Bare,
    If(Vec<Shape>, Option<Vec<Shape>>, Option<Vec<Shape>>),
    Case(Vec<Shape>, Option<Vec<Shape>>),
}

use Shape::{Bare, BareReturn, Bound, Nil, Return, Value};

fn branches(s: &Shape) -> Vec<&[Shape]> {
    let held: Vec<&Vec<Shape>> = match s {
        Shape::If(then, elsif, els) => [Some(then), elsif.as_ref(), els.as_ref()]
            .into_iter()
            .flatten()
            .collect(),
        Shape::Case(arm, els) => [Some(arm), els.as_ref()].into_iter().flatten().collect(),
        _ => Vec::new(),
    };
    held.into_iter().map(Vec::as_slice).collect()
}

fn always_returns(seq: &[Shape]) -> bool {
    match seq.last() {
        Some(Return | BareReturn) => true,
        Some(s @ (Shape::If(_, _, Some(_)) | Shape::Case(_, Some(_)))) => {
            branches(s).into_iter().all(always_returns)
        }
        _ => false,
    }
}

fn never_runs(seq: &[Shape]) -> bool {
    seq.iter().enumerate().any(|(i, s)| {
        i + 1 < seq.len() && always_returns(std::slice::from_ref(s))
            || branches(s).into_iter().any(never_runs)
    })
}

fn line(out: &mut String, depth: usize, text: &str) {
    out.push_str(&"  ".repeat(depth));
    out.push_str(text);
    out.push('\n');
}

fn write(out: &mut String, seq: &[Shape], depth: usize, tail: bool, kept: bool) {
    for (i, s) in seq.iter().enumerate() {
        write_one(out, s, depth, tail && i + 1 == seq.len(), kept);
    }
}

fn write_one(out: &mut String, s: &Shape, depth: usize, tail: bool, kept: bool) {
    let returned = !tail || kept;
    match s {
        Value => line(out, depth, ":v"),
        Nil => line(out, depth, "nil"),
        Return => line(out, depth, if returned { "return :r" } else { ":r" }),
        BareReturn => line(out, depth, if returned { "return" } else { "nil" }),
        Bound => line(out, depth, "h = half(n)?"),
        Bare => line(out, depth, "half(n)?"),
        Shape::If(then, elsif, els) => {
            line(out, depth, "if c");
            write(out, then, depth + 1, tail, kept);
            if let Some(b) = elsif {
                line(out, depth, "elsif d");
                write(out, b, depth + 1, tail, kept);
            }
            if let Some(b) = els {
                line(out, depth, "else");
                let whole = matches!(b.as_slice(), [BareReturn]);
                write(out, b, depth + 1, tail, kept || whole);
            }
            line(out, depth, "end");
        }
        Shape::Case(arm, els) => {
            line(out, depth, "case x");
            line(out, depth, "when :a");
            write(out, arm, depth + 1, tail, kept);
            if let Some(b) = els {
                line(out, depth, "else");
                write(out, b, depth + 1, tail, kept);
            }
            line(out, depth, "end");
        }
    }
}

fn written(body: &[Shape], kept: bool) -> String {
    let mut out = String::from("def f(c, d, x, n)\n");
    write(&mut out, body, 1, true, kept);
    out.push_str("end\n");
    out
}

fn program(body: &[Shape], kept: bool) -> String {
    let out = written(body, kept);
    format_source_lossless(&out).unwrap_or_else(|e| panic!("{out}{e}"))
}

fn leaves() -> Vec<Vec<Shape>> {
    vec![
        vec![Value],
        vec![Return],
        vec![BareReturn],
        vec![Bound],
        vec![Bare],
        vec![Bound, Return],
        vec![Bare, Value],
        vec![Bare, Return],
        vec![Bound, Bare],
        vec![Bare, BareReturn],
        vec![Bound, BareReturn],
        vec![Value, BareReturn],
        vec![Nil],
        vec![Bare, Nil],
        vec![Bound, Nil],
    ]
}

fn branching() -> Vec<Shape> {
    let others = [vec![Value], vec![Return], vec![Bare], vec![BareReturn]];
    let mut out = Vec::new();
    for a in leaves() {
        out.push(Shape::If(a.clone(), None, None));
        out.push(Shape::Case(a.clone(), None));
        for b in &others {
            out.push(Shape::If(a.clone(), None, Some(b.clone())));
            out.push(Shape::Case(a.clone(), Some(b.clone())));
        }
    }
    for a in &others {
        for b in &others {
            for e in &others {
                out.push(Shape::If(a.clone(), Some(b.clone()), Some(e.clone())));
            }
        }
    }
    out
}

fn sequences() -> Vec<Vec<Shape>> {
    let mut out = leaves();
    for b in branching() {
        out.push(vec![b.clone()]);
        out.push(vec![b.clone(), Value]);
        out.push(vec![b.clone(), Return]);
        out.push(vec![b.clone(), BareReturn]);
        out.push(vec![b.clone(), Nil]);
        out.push(vec![Bare, b]);
    }
    out
}

fn bodies(x: &[Shape]) -> Vec<Vec<Shape>> {
    let x = x.to_vec();
    let v = || vec![Value];
    let mut out = vec![x.clone(), [x.clone(), v()].concat()];
    for held in [
        Shape::If(x.clone(), None, None),
        Shape::If(x.clone(), None, Some(v())),
        Shape::If(v(), None, Some(x.clone())),
        Shape::If(v(), Some(x.clone()), Some(v())),
        Shape::If(v(), Some(v()), Some(x.clone())),
        Shape::If(x.clone(), None, Some(vec![BareReturn])),
        Shape::If(v(), Some(x.clone()), Some(vec![BareReturn])),
        Shape::Case(x.clone(), None),
        Shape::Case(x.clone(), Some(v())),
        Shape::Case(v(), Some(x.clone())),
    ] {
        out.push(vec![held.clone()]);
        out.push(vec![held, Value]);
    }
    out
}

#[test]
fn every_guard_shape_formats_as_written() {
    let mut otherwise = Vec::new();
    let mut shapes = 0;
    for x in sequences() {
        for body in bodies(&x) {
            if never_runs(&body) {
                let src = written(&body, true);
                let lowered = blue_lang_syntax::parse_program_tree(&src);
                if let Some(Err(e)) = lowered.ok().map(|t| format_tree_lossless(&src, &t)) {
                    otherwise.push(format!("{src}--- refused: {e}"));
                }
                continue;
            }
            let src = program(&body, true);
            let lowered = blue_lang_syntax::parse_program_tree(&src);
            shapes += 1;
            let lowered = lowered.unwrap_or_else(|e| panic!("{src}{e}"));
            let expected = program(&body, false);
            match format_tree_lossless(&src, &lowered) {
                Ok(out) if out == expected => {}
                Ok(out) => {
                    otherwise.push(format!("{src}--- expected\n{expected}--- printed\n{out}"))
                }
                Err(e) => otherwise.push(format!("{src}--- refused: {e}")),
            }
        }
    }
    assert_eq!(shapes, 24540, "the shapes every run checks");
    assert!(
        otherwise.is_empty(),
        "{} of {shapes} shapes:\n{}",
        otherwise.len(),
        otherwise[..otherwise.len().min(3)].join("\n")
    );
}
