use blue_lang_codegen::zone::{Answer, Arg, Fault, HeaplessJit, Word};
use blue_lang_ir::lower;
use blue_lang_runtime::pipeline::{check_entry, Checking};
use blue_lang_runtime::session::{Config, Session};
use blue_lang_runtime::uses::{Entry, NoLoader};

fn jit(src: &str) -> HeaplessJit {
    let checked = check_entry(Entry::anonymous(src), &NoLoader, None, Checking::Program)
        .expect("the program checks");
    assert!(checked.outcome.ok());
    HeaplessJit::new(lower(&checked).expect("the program lowers"))
}

fn vm(code: &str) -> String {
    let mut session = Session::new(Config::new(Box::new(NoLoader)));
    match session.eval(code, None, None).result {
        Ok(text) => text,
        Err(e) => format!("error: {e:?}"),
    }
}

fn flat(s: &str) -> String {
    s.split_whitespace().collect()
}

fn text(w: Word) -> String {
    match w {
        Word::Int(i) => i.to_string(),
        Word::Bool(b) => b.to_string(),
        Word::Nil => "nil".to_string(),
        Word::Char(c) => format!("\"{c}\""),
    }
}

fn spell(w: Word) -> String {
    match w {
        Word::Int(i64::MIN) => "(0 - 9_223_372_036_854_775_807 - 1)".to_string(),
        Word::Int(i) if i < 0 => format!("(0 - {})", i.unsigned_abs()),
        other => text(other),
    }
}

fn agrees(src: &str, function: &str, args: &[Word]) -> Word {
    let j = jit(src);
    let name = format!("%root/{function}");
    assert!(
        j.zone().admits(&name),
        "{name} is outside the zone: {:?}",
        j.zone()
    );
    let native = match j.call(&name, args) {
        Answer::Native(w) => w,
        other => panic!("{function}({args:?}) did not answer natively: {other:?}"),
    };
    let call = format!(
        "{src}{function}({})",
        args.iter()
            .map(|w| spell(*w))
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert_eq!(text(native), flat(&vm(&call)), "{function}({args:?})");
    native
}

const GCD: &str = "def gcd(a, b)\n  if b == 0\n    a\n  else\n    gcd(b, a % b)\n  end\nend\n";

const FIB: &str =
    "def fib(n)\n  if n < 2\n    n\n  else\n    fib(n - 1) + fib(n - 2)\n  end\nend\n";

#[test]
fn recursion_compiles_and_agrees_with_the_vm() {
    assert_eq!(
        agrees(GCD, "gcd", &[Word::Int(1071), Word::Int(462)]),
        Word::Int(21)
    );
    assert_eq!(agrees(FIB, "fib", &[Word::Int(20)]), Word::Int(6765));
}

#[test]
fn a_name_bound_again_in_one_branch_keeps_its_value_in_the_others() {
    let src = "def leaks(a, n)\n  if a > 0\n    n = 100\n    n + a\n  elsif a > -5\n    \
               n + 1\n  else\n    n + 2\n  end\nend\n";
    for (a, want) in [(1, 101), (-1, 8), (-9, 9)] {
        assert_eq!(
            agrees(src, "leaks", &[Word::Int(a), Word::Int(7)]),
            Word::Int(want)
        );
    }
}

#[test]
fn mod_follows_the_language_on_every_sign() {
    let src = "def m(a, b)\n  a % b\nend\n";
    for (a, b) in [
        (7, 2),
        (-7, 2),
        (7, -2),
        (-7, -2),
        (0, 5),
        (5, 5),
        (i64::MAX, 7),
        (i64::MIN, 7),
    ] {
        agrees(src, "m", &[Word::Int(a), Word::Int(b)]);
    }
}

#[test]
fn comparisons_min_max_abs_and_not_agree() {
    let src = "def k(a, b)\n  if a < b and min(a, b) == a\n    max(a, b) - abs(a)\n  else\n    abs(b - a)\n  end\nend\n";
    for (a, b) in [(1, 9), (9, 1), (-4, 4), (4, -4), (0, 0)] {
        agrees(src, "k", &[Word::Int(a), Word::Int(b)]);
    }
}

#[test]
fn not_equal_agrees_with_the_vm_on_every_pair_of_kinds_and_through_a_branch() {
    let src = "def differs(a, b)\n  a != b\nend\n";
    let words = [
        Word::Int(0),
        Word::Int(1),
        Word::Bool(true),
        Word::Bool(false),
        Word::Nil,
    ];
    for a in words {
        for b in words {
            agrees(src, "differs", &[a, b]);
        }
    }
    let branch = "def pick(a, b)\n  if a != b\n    a\n  else\n    0 - 1\n  end\nend\n";
    assert_eq!(
        agrees(branch, "pick", &[Word::Int(4), Word::Int(4)]),
        Word::Int(-1)
    );
    assert_eq!(
        agrees(branch, "pick", &[Word::Int(4), Word::Int(5)]),
        Word::Int(4)
    );
    assert_eq!(
        agrees(branch, "pick", &[Word::Int(4), Word::Nil]),
        Word::Int(4)
    );
}

#[test]
fn a_record_is_scalarized_and_agrees() {
    let src = "def r(a, b)\n  p = {x: a, y: b + 1}\n  q = {s: p.x * p.y, d: p.y - p.x}\n  q.s + q.d\nend\n";
    agrees(src, "r", &[Word::Int(6), Word::Int(7)]);
}

#[test]
fn booleans_and_nil_cross_both_ways() {
    let src = "def b(a)\n  if a.nil?\n    false\n  else\n    a > 3\n  end\nend\n";
    assert_eq!(agrees(src, "b", &[Word::Int(5)]), Word::Bool(true));
    assert_eq!(agrees(src, "b", &[Word::Int(1)]), Word::Bool(false));
    assert_eq!(agrees(src, "b", &[Word::Nil]), Word::Bool(false));
    let src = "def n(a)\n  if a\n    nil\n  else\n    nil\n  end\nend\n";
    assert_eq!(agrees(src, "n", &[Word::Bool(true)]), Word::Nil);
}

#[test]
fn an_int_is_truthy_and_nil_is_not() {
    let src = "def t(a)\n  if a\n    1\n  else\n    2\n  end\nend\n";
    assert_eq!(agrees(src, "t", &[Word::Int(0)]), Word::Int(1));
    assert_eq!(agrees(src, "t", &[Word::Nil]), Word::Int(2));
    assert_eq!(agrees(src, "t", &[Word::Bool(false)]), Word::Int(2));
}

#[test]
fn overflow_declines_to_the_walker() {
    let src = "def o(a, b)\n  a + b\nend\n";
    let j = jit(src);
    assert!(matches!(
        j.call("%root/o", &[Word::Int(i64::MAX), Word::Int(1)]),
        Answer::Declined(Fault::Overflow)
    ));
    assert!(vm(&format!("{src}o(9_223_372_036_854_775_807, 1)")).contains("overflow"));
    let src = "def o(a)\n  abs(a) * 2\nend\n";
    let j = jit(src);
    assert!(matches!(
        j.call("%root/o", &[Word::Int(i64::MIN)]),
        Answer::Declined(Fault::Overflow)
    ));
    assert!(matches!(
        j.call("%root/o", &[Word::Int(i64::MAX)]),
        Answer::Declined(Fault::Overflow)
    ));
    assert!(matches!(
        j.call("%root/o", &[Word::Int(-3)]),
        Answer::Native(Word::Int(6))
    ));
}

#[test]
fn a_fault_deep_in_the_recursion_declines_the_whole_call() {
    let src = "def p(n)\n  if n == 0\n    9_223_372_036_854_775_807\n  else\n    p(n - 1) + 1\n  end\nend\n";
    let j = jit(src);
    assert!(matches!(
        j.call("%root/p", &[Word::Int(5)]),
        Answer::Declined(Fault::Overflow)
    ));
    assert!(matches!(
        j.call("%root/p", &[Word::Int(0)]),
        Answer::Native(Word::Int(i64::MAX))
    ));
}

#[test]
fn division_by_zero_and_mod_overflow_decline() {
    let src = "def m(a, b)\n  a % b\nend\n";
    let j = jit(src);
    assert!(matches!(
        j.call("%root/m", &[Word::Int(5), Word::Int(0)]),
        Answer::Declined(Fault::DivisionByZero)
    ));
    assert!(matches!(
        j.call("%root/m", &[Word::Int(i64::MIN), Word::Int(-1)]),
        Answer::Declined(Fault::Overflow)
    ));
}

#[test]
fn recursion_past_the_depth_declines_and_the_unit_recovers() {
    let src = "def d(n)\n  if n == 0\n    0\n  else\n    d(n - 1) + 1\n  end\nend\n";
    let j = jit(src);
    assert!(matches!(
        j.call("%root/d", &[Word::Int(1_000_000)]),
        Answer::Declined(Fault::Depth)
    ));
    assert!(matches!(
        j.call("%root/d", &[Word::Int(500)]),
        Answer::Native(Word::Int(500))
    ));
}

#[test]
fn a_function_outside_the_zone_is_refused_not_run() {
    let j = jit("def s(a)\n  \"xy\"\nend\n");
    assert!(matches!(
        j.call("%root/s", &[Word::Int(1)]),
        Answer::Refused(_)
    ));
}

#[test]
fn a_kind_clash_is_refused_at_compile_time() {
    let j = jit("def c(a)\n  if a > 0\n    1\n  else\n    false\n  end\nend\n");
    assert!(
        matches!(j.call("%root/c", &[Word::Int(1)]), Answer::Refused(r) if r.0.contains("join"))
    );
    assert!(matches!(
        j.call("%root/c", &[Word::Bool(true)]),
        Answer::Refused(_)
    ));
}

#[test]
fn each_argument_kind_is_its_own_instance() {
    let src = "def e(a, b)\n  a == b\nend\n";
    assert_eq!(
        agrees(src, "e", &[Word::Int(1), Word::Int(1)]),
        Word::Bool(true)
    );
    assert_eq!(
        agrees(src, "e", &[Word::Int(1), Word::Bool(true)]),
        Word::Bool(false)
    );
    assert_eq!(agrees(src, "e", &[Word::Nil, Word::Nil]), Word::Bool(true));
    assert_eq!(
        agrees(src, "e", &[Word::Bool(false), Word::Bool(false)]),
        Word::Bool(true)
    );
}

#[test]
fn a_seeded_sweep_agrees_with_the_vm() {
    let src = "def s(a, b)\n  x = a * 3 - b\n  if x % 5 > 2\n    min(x, b) + abs(a - b)\n  else\n    max(x, a) % (abs(b) + 1)\n  end\nend\n";
    let j = jit(src);
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % 2001) as i64 - 1000
    };
    let mut calls = String::new();
    let mut natives = Vec::new();
    for _ in 0..64 {
        let (a, b) = (next(), next());
        let Answer::Native(w) = j.call("%root/s", &[Word::Int(a), Word::Int(b)]) else {
            panic!("s({a}, {b}) did not answer natively");
        };
        natives.push(text(w));
        calls.push_str(&format!(
            "s({}, {}), ",
            spell(Word::Int(a)),
            spell(Word::Int(b))
        ));
    }
    let want = vm(&format!("{src}[{}]", calls.trim_end_matches(", ")));
    assert_eq!(format!("[{}]", natives.join(",")), flat(&want));
}

const TABLE: &str = "def fact_of(i)\n  t = [1, 1, 2, 6, 24, 120, 720]\n  t[i]\nend\n";

#[test]
fn a_frame_list_indexed_at_run_time_agrees_at_every_index() {
    for i in 0..7 {
        agrees(TABLE, "fact_of", &[Word::Int(i)]);
    }
    assert_eq!(agrees(TABLE, "fact_of", &[Word::Int(5)]), Word::Int(120));
}

#[test]
fn an_index_outside_the_frame_list_declines_and_the_walker_gives_nil() {
    let j = jit(TABLE);
    for i in [7, 8, 1_000, -1, i64::MIN, i64::MAX] {
        assert!(
            matches!(
                j.call("%root/fact_of", &[Word::Int(i)]),
                Answer::Declined(Fault::Index)
            ),
            "{i}"
        );
        assert_eq!(
            flat(&vm(&format!("{TABLE}fact_of({})", spell(Word::Int(i))))),
            "nil"
        );
    }
    assert!(matches!(
        j.call("%root/fact_of", &[Word::Int(3)]),
        Answer::Native(Word::Int(6))
    ));
}

#[test]
fn length_first_last_and_a_constant_index_resolve_in_the_frame() {
    let src = "def s(a, b)\n  l = [a, b, a + b]\n  length(l) * 1000 + first(l) * 100 + last(l) * 10 + nth(1, l)\nend\n";
    assert_eq!(
        agrees(src, "s", &[Word::Int(2), Word::Int(3)]),
        Word::Int(3000 + 200 + 50 + 3)
    );
    let src = "def k(a)\n  l = [a, a]\n  nth(5, l)\nend\n";
    assert_eq!(agrees(src, "k", &[Word::Int(9)]), Word::Nil);
    let src = "def k(a)\n  l = [a, a]\n  nth(0 - 1, l)\nend\n";
    let j = jit(src);
    assert!(j.zone().admits("%root/k"));
    assert!(matches!(
        j.call("%root/k", &[Word::Int(9)]),
        Answer::Declined(Fault::Index)
    ));
    assert_eq!(flat(&vm(&format!("{src}k(9)"))), "nil");
}

#[test]
fn a_list_of_booleans_and_an_empty_list_agree() {
    let src = "def b(i)\n  l = [true, false, true]\n  if l[i]\n    1\n  else\n    2\n  end\nend\n";
    for i in 0..3 {
        agrees(src, "b", &[Word::Int(i)]);
    }
    let src = "def e(i)\n  l = []\n  nth(i, l)\nend\n";
    assert_eq!(agrees(src, "e", &[Word::Int(0)]), Word::Nil);
    assert_eq!(agrees(src, "e", &[Word::Int(-4)]), Word::Nil);
}

#[test]
fn mixed_items_under_a_run_time_index_and_first_of_empty_are_refused() {
    let j = jit("def m(i)\n  l = [1, true]\n  l[i]\nend\n");
    assert!(
        matches!(j.call("%root/m", &[Word::Int(0)]), Answer::Refused(r) if r.0.contains("join")),
    );
    let j = jit("def m(i)\n  l = []\n  first(l)\nend\n");
    assert!(
        matches!(j.call("%root/m", &[Word::Int(0)]), Answer::Refused(r) if r.0.contains("empty list")),
    );
}

#[test]
fn a_frame_list_in_a_recursive_function_agrees() {
    let src = "def walk(i, acc)\n  t = [3, 1, 4, 1, 5, 9, 2, 6]\n  if i >= length(t)\n    acc\n  else\n    walk(i + 1, acc + t[i])\n  end\nend\n";
    assert_eq!(
        agrees(src, "walk", &[Word::Int(0), Word::Int(0)]),
        Word::Int(31)
    );
}

const SUM: &str = "def sum(l, i, acc)\n  if i >= length(l)\n    acc\n  else\n    sum(l, i + 1, acc + l[i])\n  end\nend\n\ndef total(a)\n  sum([a, a * 2, a * 3, 7], 0, 0)\nend\n\ndef ends(a)\n  edge([a, 0, 0 - a])\nend\n\ndef edge(l)\n  first(l) * 100 + last(l) * 10 + nth(1, l) + length(l)\nend\n";

#[test]
fn a_list_passed_down_is_read_by_the_callee_and_agrees() {
    for a in [0, 1, 5, -7, 1_000] {
        agrees(SUM, "total", &[Word::Int(a)]);
    }
    assert_eq!(agrees(SUM, "total", &[Word::Int(2)]), Word::Int(19));
}

#[test]
fn a_borrowed_list_resolves_first_last_and_a_constant_index() {
    for a in [3, -3, 0] {
        agrees(SUM, "ends", &[Word::Int(a)]);
    }
}

#[test]
fn a_borrowed_list_indexed_past_its_end_declines() {
    let src = "def at(l, i)\n  l[i]\nend\n\ndef pick(i)\n  at([10, 20, 30], i)\nend\n";
    let j = jit(src);
    assert!(matches!(
        j.call("%root/pick", &[Word::Int(2)]),
        Answer::Native(Word::Int(30))
    ));
    for i in [3, -1] {
        assert!(
            matches!(
                j.call("%root/pick", &[Word::Int(i)]),
                Answer::Declined(Fault::Index)
            ),
            "{i}"
        );
        assert_eq!(
            flat(&vm(&format!("{src}pick({})", spell(Word::Int(i))))),
            "nil"
        );
    }
}

#[test]
fn a_borrowed_list_returned_or_mixed_is_refused() {
    let j = jit("def id(l)\n  l\nend\n\ndef f(a)\n  id([a])\n  1\nend\n");
    assert!(j.zone().admits("%root/f"), "{:?}", j.zone());
    assert!(
        matches!(j.call("%root/f", &[Word::Int(1)]), Answer::Refused(r) if r.0.contains("a list where a scalar is read")),
        "a list returned up out of its callee compiled"
    );
    let j = jit("def at(l, i)\n  l[i]\nend\n\ndef f(i)\n  at([1, true], i)\nend\n");
    assert!(
        matches!(j.call("%root/f", &[Word::Int(0)]), Answer::Refused(r) if r.0.contains("join")),
    );
}

#[test]
fn each_list_length_is_its_own_instance() {
    let src = "def n(l)\n  length(l)\nend\n\ndef f(a)\n  n([a]) * 10 + n([a, a, a])\nend\n";
    assert_eq!(agrees(src, "f", &[Word::Int(4)]), Word::Int(13));
}

fn spell_arg(a: Arg<'_>) -> String {
    match a {
        Arg::Word(w) => spell(w),
        Arg::Text(t) => format!("\"{t}\""),
    }
}

fn agrees_on(src: &str, function: &str, args: &[Arg<'_>]) -> Word {
    let j = jit(src);
    let name = format!("%root/{function}");
    assert!(
        j.zone().admits(&name),
        "{name} is outside the zone: {:?}",
        j.zone()
    );
    let native = match j.call_with(&name, args) {
        Answer::Native(w) => w,
        other => panic!("{function}({args:?}) did not answer natively: {other:?}"),
    };
    let call = format!(
        "{src}{function}({})",
        args.iter()
            .map(|a| spell_arg(*a))
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert_eq!(text(native), flat(&vm(&call)), "{function}({args:?})");
    native
}

const PATHS: &str = "def slashes(path)\n  count(chars(path), 0, length(path), 0)\nend\n\ndef count(cs, i, n, acc)\n  if i == n\n    acc\n  elsif nth(i, cs) == \"/\"\n    count(cs, i + 1, n, acc + 1)\n  else\n    count(cs, i + 1, n, acc)\n  end\nend\n\ndef head(word)\n  first(chars(word))\nend\n\ndef tail(word)\n  last(chars(word))\nend\n\ndef at(word, i)\n  nth(i, chars(word))\nend\n\ndef size(word)\n  length(word)\nend\n\ndef get?(method)\n  cs = chars(method)\n  length(method) == 3 and nth(0, cs) == \"G\" and nth(1, cs) == \"E\" and nth(2, cs) == \"T\"\nend\n";

#[test]
fn a_string_at_the_door_is_read_through_its_characters_and_agrees_with_the_vm() {
    for (path, n) in [
        ("/", 1),
        ("/a/b/c", 3),
        ("", 0),
        ("no-slash", 0),
        ("//é/ü/", 4),
    ] {
        assert_eq!(
            agrees_on(PATHS, "slashes", &[Arg::Text(path)]),
            Word::Int(n),
            "{path}"
        );
    }
    assert_eq!(
        agrees_on(PATHS, "head", &[Arg::Text("GET")]),
        Word::Char('G')
    );
    assert_eq!(
        agrees_on(PATHS, "tail", &[Arg::Text("héllo")]),
        Word::Char('o')
    );
    assert_eq!(
        agrees_on(PATHS, "size", &[Arg::Text("héllo")]),
        Word::Int(5)
    );
    assert_eq!(
        agrees_on(PATHS, "at", &[Arg::Text("héllo"), Arg::Word(Word::Int(1))]),
        Word::Char('é')
    );
    for (method, yes) in [("GET", true), ("PUT", false), ("GETS", false), ("", false)] {
        assert_eq!(
            agrees_on(PATHS, "get?", &[Arg::Text(method)]),
            Word::Bool(yes),
            "{method}"
        );
    }
}

#[test]
fn an_index_past_a_strings_end_declines_and_never_reads_past_its_characters() {
    let src = "def far(word, i)\n  nth(i, chars(word)) == \"x\"\nend\n";
    let j = jit(src);
    assert!(matches!(
        j.call_with("%root/far", &[Arg::Text("ab"), Arg::Word(Word::Int(1))]),
        Answer::Native(Word::Bool(false))
    ));
    assert!(matches!(
        j.call_with("%root/far", &[Arg::Text("abx"), Arg::Word(Word::Int(2))]),
        Answer::Native(Word::Bool(true))
    ));
    for i in [2, 3, -1, i64::MAX] {
        assert!(
            matches!(
                j.call_with("%root/far", &[Arg::Text("ab"), Arg::Word(Word::Int(i))]),
                Answer::Declined(Fault::Index)
            ),
            "{i}"
        );
    }
}

#[test]
fn a_string_kept_returned_or_read_as_a_list_is_refused() {
    let src = "def same(word)\n  word\nend\n\ndef raw(word)\n  first(word)\nend\n\ndef long(word)\n  word == \"GET\"\nend\n\ndef keep(word)\n  chars(word)\nend\n";
    let j = jit(src);
    for f in ["same", "raw", "keep", "long"] {
        assert!(
            matches!(
                j.call_with(&format!("%root/{f}"), &[Arg::Text("GET")]),
                Answer::Refused(_)
            ),
            "{f}"
        );
    }
    assert!(
        !j.zone().admits("%root/long"),
        "a string of three characters allocates: {:?}",
        j.zone()
    );
}

#[test]
fn a_named_constant_answers_natively_as_the_vm_does() {
    let src = "LIMIT = 5\nSTEP = 2\n\ndef next(n)\n  if n > LIMIT\n    n - STEP\n  else\n    n + LIMIT * STEP\n  end\nend\n";
    assert_eq!(agrees(src, "next", &[Word::Int(9)]), Word::Int(7));
    assert_eq!(agrees(src, "next", &[Word::Int(5)]), Word::Int(15));
}
