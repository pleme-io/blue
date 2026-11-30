use std::path::Path;

use blue_lang_fmt::{comment_count, format_source_lossless};
use blue_lang_pkg::canonical::format_resolved;

const SOURCES: &[&str] = &[
    "x = fn(a)\n  # c\n  a\nend\n",
    "x = fn(a) # c\n  a\nend\n",
    "x = fn(a)\n  a # c\nend\n",
    "x = fn(a)\n  # c\nend\n",
    "x = (a) ->\n  # c\n  a\n",
    "x = (a) -> (\n  # c\n  a\n)\n",
    "f(fn(a)\n  # c\n  a\nend, 1)\n",
    "x = fn(a)\n  # c\n  a\n  b\nend\n",
    "x = f(\n  1\n  # c\n) rescue 2\n",
    "x = a rescue\n  # c\n  b\n",
    "a rescue (if c\n  # n\n  1\nend)\n",
    "def f(a)\n  # c\n  a |> g\nend\n",
];

#[test]
fn the_cli_door_keeps_every_comment_the_library_door_keeps() {
    for src in SOURCES {
        let library = format_source_lossless(src);
        let cli = format_resolved(Path::new("/nonexistent/witness.b"), src);
        match (&library, &cli) {
            (Ok(l), Ok(c)) => {
                assert_eq!(
                    comment_count(c),
                    comment_count(src),
                    "the CLI door dropped a comment of {src:?}\n--- library\n{l}--- cli\n{c}"
                );
            }
            (Ok(l), Err(e)) => {
                panic!("the CLI door refuses what the library formats: {src:?}\n{l}\n{e}")
            }
            (Err(_), _) => {}
        }
    }
}

#[test]
fn a_refusal_is_the_same_at_both_doors() {
    for src in SOURCES {
        let library = format_source_lossless(src).is_ok();
        let cli = format_resolved(Path::new("/nonexistent/witness.b"), src).is_ok();
        assert_eq!(library, cli, "{src:?}");
    }
}

const HALF: &str = "def half(n)\n  if n % 2 == 0\n    {ok: true, value: n / 2}\n  else\n    {ok: false, refusal: [:odd, n]}\n  end\nend\n";

const NESTED: &[&str] = &[
    "def both(go, n)\n  if go\n    if n < 0\n      return :negative\n    else\n      return :positive\n    end\n  end\n  :other\nend\n",
    "def tail(c)\n  if c\n    return 1\n  end\nend\n",
    "def bare_leaf(c, n)\n  case c\n  when :go\n    if n < 0\n      return\n    else\n      return :positive\n    end\n  end\n  :other\nend\n",
    "def bare_in_case(c, d)\n  case c\n  when :x\n    case d\n    when :y\n      return\n    else\n      return :z\n    end\n  end\n  :other\nend\n",
    "def tail_case(go, c)\n  if go\n    case c\n    when :a\n      return 1\n    end\n    :after_case\n  end\nend\n",
    "def tail_if(c, d)\n  if c\n    if d\n      return 1\n    end\n    2\n  end\nend\n",
    "def else_bare(c)\n  if c\n    :v\n  else\n    return\n  end\nend\n",
    "def elsif_else_bare(c, d)\n  if c\n    :v\n  elsif d\n    :w\n  else\n    return\n  end\nend\n",
    "def nil_after_guard(c)\n  if c\n    return 1\n  end\n  nil\nend\n",
    "def nil_in_case(c, x)\n  case x\n  when :a\n    if c\n      return 1\n    end\n    nil\n  end\nend\n",
    "def bare_at_the_end(c)\n  if c\n    return 1\n  end\n  return\nend\n",
    "def bare_after_guard(go, c)\n  if go\n    if c\n      return 1\n    end\n    return\n  end\n  :other\nend\n",
    "def bare_after_case(go, x)\n  if go\n    case x\n    when :a\n      return 1\n    end\n    return\n  end\n  :other\nend\n",
    "def bare_after_elsif(go, c, d)\n  if go\n    if c\n      return 1\n    elsif d\n      return 2\n    end\n    return\n  end\n  :other\nend\n",
    "def guard_beside_bare_else(c, d)\n  if c\n    if d\n      return 1\n    end\n    :x\n  else\n    return\n  end\nend\n",
    "def elsif_guard_beside_bare_else(c, d, e)\n  if c\n    :v\n  elsif d\n    if e\n      return 1\n    end\n    :x\n  else\n    return\n  end\nend\n",
];

const TRIED: &[&str] = &[
    "def in_case(c, n)\n  case c\n  when :go\n    if n < 0\n      return :negative\n    end\n    h = half(n)?\n    return [:half, h]\n  end\n  :other\nend\n",
    "def v1(c, n)\n  case c\n  when :go\n    half(n)?\n  end\n  :other\nend\n",
    "def v2(go, n)\n  if go\n    half(n)?\n  end\n  :other\nend\n",
    "def in_else(c, n)\n  case c\n  when :x\n    :x\n  else\n    half(n)?\n  end\n  :other\nend\n",
    "def two_bare(go, n)\n  if go\n    half(n)?\n    half(n + 1)?\n  end\n  :other\nend\n",
    "def elsif_bare(c, n)\n  if c == :a\n    :a\n  elsif c == :go\n    half(n)?\n  end\n  :other\nend\n",
    "def guard_after_try(c, n)\n  case c\n  when :go\n    h = half(n)?\n    if h < 2\n      return :small\n    end\n    half(h)?\n  end\n  :other\nend\n",
    "def bare_try(c, n)\n  case c\n  when :go\n    if n < 0\n      return :negative\n    end\n    half(n)?\n  end\n  :other\nend\n",
    "def try_then_bare(go, n)\n  if go\n    half(n)?\n    return\n  end\n  :other\nend\n",
    "def bare_after_try_guard(c, n)\n  case c\n  when :go\n    h = half(n)?\n    if h > 1\n      return :big\n    end\n    return\n  end\n  :other\nend\n",
];

fn def_hashes(src: &str) -> std::collections::BTreeMap<String, String> {
    use blue_lang_runtime::pipeline::{check_entry, Checking};
    let checked = check_entry(
        blue_lang_runtime::uses::Entry::anonymous(src),
        &blue_lang_runtime::uses::NoLoader,
        None,
        Checking::Program,
    )
    .unwrap_or_else(|e| panic!("{src}\n{e}"));
    assert!(
        checked.outcome.ok(),
        "{src}\n{:?}",
        checked.outcome.diagnostics
    );
    let hashes = blue_lang_mondou::hash_checked(&checked.program, &checked.lowered());
    hashes
        .defs()
        .iter()
        .map(|d| (d.key.clone(), d.hash.to_string()))
        .collect()
}

#[test]
fn every_write_door_keeps_each_definitions_def_hash() {
    let tried = TRIED.iter().map(|body| format!("{HALF}\n{body}"));
    for canonical in NESTED.iter().map(|s| (*s).to_string()).chain(tried) {
        let messy = canonical.replace("\n  ", "\n    ");
        let written = format_resolved(Path::new("/nonexistent/witness.b"), &messy)
            .unwrap_or_else(|e| panic!("{messy}\n{e}"));
        assert_ne!(written, messy, "the door rewrites the messy layout");
        assert_eq!(
            def_hashes(&written),
            def_hashes(&messy),
            "the door changed a def_hash\n--- before\n{messy}--- written\n{written}"
        );
    }
}
