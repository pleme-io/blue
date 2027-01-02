//! The goals pass's contract (Track V, V2): every partial operation the
//! IR carries becomes a named obligation, and a program with no partial
//! site owes none. Drives the real pipeline like `lowering.rs` — check,
//! lower, then `goals` — so a change in what lowers to `+` or a field
//! read fails here rather than downstream.

use blue_lang_ir::{goals, lower, Claim, PARTIAL};
use blue_lang_runtime::docs::{Topic, NAMES};
use blue_lang_runtime::pipeline::{check_entry, Checking};
use blue_lang_runtime::session::{Config, Session};
use blue_lang_runtime::uses::{Entry, Loader, NoLoader};

struct Fixed(Vec<(&'static str, &'static str)>);

impl Loader for Fixed {
    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        self.0
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(n, src)| vec![(format!("{n}.b"), (*src).to_string())])
            .ok_or_else(|| format!("no package named `{name}`"))
    }
}

fn modules_of(src: &str) -> Vec<blue_lang_ir::Module> {
    let checked = check_entry(
        Entry::anonymous(src),
        &blue_lang_runtime::uses::NoLoader,
        None,
        Checking::Program,
    )
    .expect("the program checks");
    assert!(checked.outcome.ok());
    lower(&checked).expect("the program lowers")
}

#[test]
fn an_addition_owes_an_overflow_goal() {
    let found = goals(&modules_of("def f(a, b)\n  a + b\nend\n"));
    assert!(
        found.iter().any(|g| g.op == "overflow"),
        "no overflow goal for `a + b`: {found:?}"
    );
}

#[test]
fn a_field_read_owes_a_presence_goal() {
    let found = goals(&modules_of("def g(r)\n  r.x\nend\n"));
    assert!(
        found.iter().any(|g| g.op == "field_present"),
        "no presence goal for `r.x`: {found:?}"
    );
}

#[test]
fn every_goal_names_its_function() {
    let found = goals(&modules_of("def f(a, b)\n  a + b\nend\n"));
    assert!(
        found.iter().all(|g| g.function.contains("f")),
        "a goal lost its function: {found:?}"
    );
}

#[test]
fn a_total_program_owes_no_goal() {
    let found = goals(&modules_of("def h(a)\n  to_s(a)\nend\n"));
    assert!(
        found.is_empty(),
        "a program with no partial site owes goals: {found:?}"
    );
}

/// A call of each partial word that fails, on values of the right type.
const WITNESS: &[(&str, &str)] = &[
    ("+", "9_223_372_036_854_775_807 + 1"),
    ("-", "-9_223_372_036_854_775_807 - 2"),
    ("*", "9_223_372_036_854_775_807 * 2"),
    ("inc", "inc(9_223_372_036_854_775_807)"),
    ("dec", "dec(-9_223_372_036_854_775_807 - 1)"),
    ("abs", "abs(-9_223_372_036_854_775_807 - 1)"),
    ("expt", "expt(9, 99)"),
    ("gcd", "gcd(0, -9_223_372_036_854_775_807 - 1)"),
    ("lcm", "lcm(9_223_372_036_854_775_807, 2)"),
    ("floor", "floor(1.0e300)"),
    ("ceiling", "ceiling(1.0e300)"),
    ("round", "round(1.0e300)"),
    ("truncate", "truncate(1.0e300)"),
    ("/", "1 / zero"),
    ("mod", "mod(1, 0)"),
    ("modulo", "modulo(1, 0)"),
    ("rem", "rem(1, 0)"),
    ("unsigned_div", "unsigned_div(1, 0)"),
    ("unsigned_mod", "unsigned_mod(1, 0)"),
    ("shift_left", "shift_left(1, 64)"),
    ("shift_right", "shift_right(1, 64)"),
    ("shift_right_logical", "shift_right_logical(1, 64)"),
    ("asin", "asin(7)"),
    ("acos", "acos(7)"),
    ("range", "range(0, 3, 0)"),
    ("bytes_text", "bytes_text([300])"),
    ("hex_encode", "hex_encode([300])"),
    ("first", "first([])"),
    ("last", "last([])"),
    ("car", "car([])"),
    ("cdr", "cdr([])"),
    ("rest", "rest([])"),
    ("next", "next([])"),
    ("butlast", "butlast([])"),
    ("second", "second([1])"),
    ("third", "third([1, 2])"),
    ("fourth", "fourth([1, 2, 3])"),
    ("to_int!", "to_int!(\"x\")"),
    ("json_parse", "json_parse(\"{\")"),
    ("json_read", "json_read(\"{\")"),
    ("json_canonical", "json_canonical(\"{\")"),
    ("xml_parse", "xml_parse(\"<\")"),
];

/// The pure words that never fail on values of the right type: each was run
/// over a grid of values of every kind, and only a wrong type raised.
const TOTAL: &[&str] = &[
    "append",
    "assoc",
    "atan",
    "atan2",
    "atom?",
    "bit_and",
    "bit_not",
    "bit_or",
    "bit_xor",
    "bool?",
    "boolean?",
    "bury",
    "cast",
    "chan?",
    "chars",
    "compare",
    "concat",
    "cons",
    "contains?",
    "coroutine?",
    "cos",
    "count",
    "dig",
    "dissoc",
    "distinct",
    "downcase",
    "drop",
    "empty?",
    "ends_with?",
    "eq?",
    "equal?",
    "even?",
    "exp",
    "flatten",
    "float?",
    "float_from_bits",
    "float_to_bits",
    "foreign?",
    "frequencies",
    "get",
    "go?",
    "hex_decode",
    "hypot",
    "integer?",
    "interleave",
    "intersperse",
    "is?",
    "iterate",
    "join",
    "join_lines",
    "json_get",
    "json_get_or",
    "json_stringify",
    "json_write",
    "keyword?",
    "length",
    "line_break",
    "list",
    "list?",
    "log",
    "map?",
    "map_entries",
    "max",
    "member?",
    "min",
    "negative?",
    "nil?",
    "nth",
    "null?",
    "number?",
    "odd?",
    "pair?",
    "partition",
    "position",
    "positive?",
    "procedure?",
    "promise?",
    "record_fields",
    "record_name",
    "repeatedly",
    "replace",
    "reverse",
    "sin",
    "some?",
    "sort_keyed",
    "split",
    "sqrt",
    "starts_with?",
    "string",
    "string?",
    "symbol?",
    "take",
    "tan",
    "text_bytes",
    "text_index",
    "text_last_index",
    "the",
    "to_float",
    "to_int",
    "to_s",
    "trim",
    "unlines",
    "unsigned_less?",
    "upcase",
    "wrapping_add",
    "wrapping_mul",
    "wrapping_sub",
    "xml_render",
    "zero?",
    "zip",
    "zipmap",
];

fn says(call: &str) -> Result<String, String> {
    let mut session = Session::new(Config::new(Box::new(NoLoader)));
    let code = format!(
        "zero = 0\n\ndef says()\n  {call}\n  \"held\"\nrescue e\n  to_s(e.kind)\nend\n\nsays"
    );
    session
        .eval(&code, None, None)
        .result
        .map_err(|e| format!("{e:?}"))
}

#[test]
fn every_partial_word_has_a_witness_that_fails_at_run_time_and_not_for_its_type() {
    let mut wrong = Vec::new();
    for (word, _) in PARTIAL {
        let Some((_, call)) = WITNESS.iter().find(|(w, _)| w == word) else {
            wrong.push(format!("{word}: no witness"));
            continue;
        };
        match says(call) {
            Ok(kind)
                if !["held", "type_mismatch", "type_error"]
                    .iter()
                    .any(|k| kind.contains(k)) => {}
            other => wrong.push(format!("{word}: `{call}` gave {other:?}")),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(PARTIAL.len(), WITNESS.len());
}

#[test]
fn every_pure_word_is_partial_or_total_and_never_both() {
    let pure = |t: Topic| {
        matches!(
            t,
            Topic::Number
                | Topic::Text
                | Topic::List
                | Topic::Map
                | Topic::Predicate
                | Topic::Json
                | Topic::Xml
        )
    };
    let partial = |n: &str| PARTIAL.iter().any(|(w, _)| *w == n);
    let unsaid: Vec<_> = NAMES
        .iter()
        .filter(|d| pure(d.topic) && partial(d.name) == TOTAL.contains(&d.name))
        .map(|d| d.name)
        .collect();
    assert!(
        unsaid.is_empty(),
        "give each a row in goals::PARTIAL with a witness, or a place in TOTAL: {unsaid:?}"
    );
}

#[test]
fn a_nil_test_owes_nothing_and_a_raise_owes_that_no_run_reaches_it() {
    let found = goals(&modules_of(
        "def f(a)\n  if a.nil?\n    raise(:bad, \"no\")\n  end\n  a\nend\n",
    ));
    let ops: Vec<_> = found.iter().map(|g| g.op).collect();
    assert_eq!(ops, ["raise_reached"], "{found:?}");
}

#[test]
fn a_claim_names_the_value_it_is_about() {
    let found = goals(&modules_of("def f(a, b)\n  a % b\nend\n"));
    let claims: Vec<_> = found.iter().map(|g| &g.claim).collect();
    assert_eq!(
        claims,
        [&Claim::NonZero { value: 1 }, &Claim::Fits { result: 2 }]
    );
}

#[test]
fn an_optional_argument_left_out_owes_nothing() {
    assert!(goals(&modules_of("def f(n)\n  range(0, n)\nend\n")).is_empty());
    let found = goals(&modules_of("def f(n, by)\n  range(0, n, by)\nend\n"));
    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn goals_print_the_same_on_two_runs() {
    let src = "def f(a, b)\n  first([a / b, a * b])\nend\n";
    let print = || {
        goals(&modules_of(src))
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(print(), print());
    assert_eq!(print().len(), 3, "{:?}", print());
}
