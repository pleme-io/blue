//! Every message blue can raise has a fix. The sources are read for each
//! place a message is made, so a new one without a witness here is refused,
//! and each witness is repaired by the fix its own finding carries.

use blue_lang_check::{Code, Fix, Rule, Then, RULES};
use blue_lang_pkg::witness::{all_diagnostics, repaired, Repaired, World};
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Clone, Copy)]
struct Row {
    code: Code,
    src: &'static str,
    imports: &'static [(&'static str, &'static str)],
    frontend: Option<&'static str>,
    package: Option<&'static str>,
    role: Option<&'static str>,
    bluefile: Option<&'static str>,
}

const fn row(code: Code, src: &'static str) -> Row {
    Row {
        code,
        src,
        imports: &[],
        frontend: None,
        package: None,
        role: None,
        bluefile: None,
    }
}

impl Row {
    fn rule(&self) -> Rule {
        Rule {
            witness: self.src,
            imports: self.imports,
            frontend: self.frontend,
            package: self.package,
            role: self.role,
            bluefile: self.bluefile,
            ..*self.code.rule()
        }
    }
}

/// Rounds a file that does not parse may take: one mistake can hide the next.
const ROUNDS: usize = 8;

/// Which literals of a maker are messages.
#[derive(Clone, Copy)]
enum Reads {
    /// Its first.
    First,
    /// Each that is a sentence.
    Every,
    /// Its first, said inside another message.
    Within,
}

/// The files that make messages, what makes one in them, and what is read.
const SOURCES: &[(&str, &[&str], Reads)] = &[
    ("blue-lang-check/src", &["Diagnostic::new("], Reads::First),
    (
        "blue-lang-runtime/src/pipeline.rs",
        &["Diagnostic::new("],
        Reads::First,
    ),
    (
        "blue-lang-syntax/src",
        &["ParseError::new(", "self.err(", "self.error("],
        Reads::First,
    ),
    ("blue-lang-syntax/src/parse.rs", &["fail("], Reads::First),
    (
        "blue-lang-check/src/names.rs",
        &["bad(", "refuse(", "return Err(", "ok_or_else("],
        Reads::First,
    ),
    ("blue-lang-check/src/waiver.rs", &["bad("], Reads::First),
    (
        "blue-lang-check/src/namespace_rules.rs",
        &["at(format!("],
        Reads::First,
    ),
    ("blue-lang-check/src/controls.rs", &["Err("], Reads::First),
    (
        "blue-lang-check/src/names.rs",
        &["let message = "],
        Reads::Every,
    ),
    (
        "blue-lang-check/src/form_rules.rs",
        &["let message = "],
        Reads::Every,
    ),
    (
        "blue-lang-runtime/src/pipeline.rs",
        &["let message = "],
        Reads::Every,
    ),
    (
        "blue-lang-check/src/package_moves.rs",
        &["fn headline", "diagnostic("],
        Reads::Every,
    ),
    (
        "blue-lang-syntax/src/parse.rs",
        &["let shape = ", "const SHAPE: &str = ", "keyword_list("],
        Reads::Every,
    ),
    ("blue-lang-syntax/src/doc.rs", &["fail("], Reads::Within),
];

/// Fewer places than this means the reader is blind, not that blue is quiet.
const PLACES: usize = 200;

/// The places whose message another place makes, which is read there.
const PASSED_ON: &[(&str, &str)] = &[
    ("form_rules.rs", "(Code::B0043, message,"),
    ("form_rules.rs", "(Code::B0069, why,"),
    ("names.rs", "(Code::B0022, msg,"),
    ("names.rs", "(Code::B0021, message,"),
    ("names.rs", "(msg)"),
    ("namespace_rules.rs", "(Code::B0015, msg,"),
    ("package_moves.rs", "(Code::B0074, message,"),
    ("waiver.rs", "(Code::B0007, why,"),
    ("pipeline.rs", "(spelling_code(n.spelling), message,"),
    ("pipeline.rs", "( e.code"),
    ("parse.rs", "(message, span)"),
    ("parse.rs", "(message, self.peek_span())"),
    ("parse.rs", "(shape, "),
    ("parse.rs", "(SHAPE, "),
    ("parse.rs", "(empty, "),
    ("parse.rs", "(item, "),
];

/// The messages no witness here can raise, and why.
const UNREACHED: &[(&str, &str)] = &[
    (
        "invalid UTF-8 in source",
        "the lexer is given a `&str`, which is UTF-8",
    ),
    (
        "invalid float literal {text:?}",
        "the text is digits, one `.` and an exponent, which Rust always reads",
    ),
    (
        "expected `=` after the pattern of a destructuring binding",
        "the look-ahead has already found the `=` after the bracket that closes the pattern",
    ),
    (
        "{}is not where its text is",
        "an example's lines are lines of the file they are read from",
    ),
    (
        "no project rule has the code {}",
        "it is a message of a project, judged on disk: `blue-lang-cli/tests/project_rules.rs`",
    ),
    (
        "expected exactly one expression, found {n}",
        "`parse_expr` is asked for one expression by a session or a test, never for a file",
    ),
];

const ROWS: &[Row] = &[
    row(Code::B0001, "def f(xs)\n  zqxwv(xs)\nend\n"),
    row(Code::B0001, "x = zqxwv\n"),
    row(Code::B0001, "def f()\n  zqxwv + 1\nend\n"),
    row(Code::B0003, "def f() -> i8\n  300\nend\n"),
    row(Code::B0003, "def f() -> u8\n  0 - 1\nend\n"),
    row(Code::B0003, "def f(a: Int) -> Int\n  [a]\nend\n"),
    row(Code::B0003, "record point(x, y)\n\ndef f(p: point) -> Int\n  p\nend\n"),
    row(Code::B0004, "def f(a: i8, b: i16) -> Int\n  a + b\nend\n"),
    row(Code::B0004, "def f(a: i8) -> Int\n  a + 300\nend\n"),
    row(Code::B0004, "def f() -> Int\n  \"a\" + 1\nend\n"),
    row(Code::B0004, "def f(a: i8, b: i16) -> Bool\n  a < b\nend\n"),
    row(Code::B0004, "def f(a: i8) -> Bool\n  a < 300\nend\n"),
    row(Code::B0004, "def f(s: Str) -> Bool\n  s < 1\nend\n"),
    row(Code::B0005, "def g(a: i8) -> i8\n  a\nend\n\ndef f()\n  g(300)\nend\n"),
    row(Code::B0005, "def g(a: Bool) -> Bool\n  a\nend\n\ndef f()\n  g(\"x\")\nend\n"),
    row(Code::B0005, "def g(a: Str) -> Str\n  a\nend\n\ndef f()\n  g(1)\nend\n"),
    row(Code::B0005, "def g(a: List) -> List\n  a\nend\n\ndef f()\n  g(1)\nend\n"),
    row(Code::B0007, "# waive nonsense: why\ndef f()\n  1\nend\n"),
    row(Code::B0007, "# waive B0006: why\ndef f()\n  1\nend\n"),
    row(Code::B0007, "def f()\n  # waive B0002: unused\n  1\nend\n"),
    row(Code::B0007, "@waive B0002, \"why\", \"soon\"\ndef f(x)\n  1\nend\n"),
    row(Code::B0007, "@waive B0002, \"why\", \"2020-01-01\"\ndef f(x)\n  1\nend\n"),
    Row { imports: &[("a/kid", "def x()\n  1\nend\n"), ("b/kid", "def x()\n  2\nend\n")], ..row(Code::B0009, "use(\"a/kid\")\nuse(\"b/kid\")\n\nkid::x\n") },
    Row { imports: &[("kagi_a", "def kagi()\n  1\nend\n")], ..row(Code::B0010, "kagi_a::zqxwv\n") },
    row(Code::B0011, "blue::zqxwv\n"),
    Row { imports: &[("tree", "def root()\n  0\nend\n"), ("tree/kid", "def x()\n  1\nend\n")], ..row(Code::B0011, "use(\"tree\")\n\ntree::kid\n") },
    Row { imports: &[("kagi_a", "def kagi()\n  1\nend\n")], ..row(Code::B0011, "use(\"kagi_a\")\n\nkagi_a::zqxwv\n") },
    Row { package: Some("kagi"), ..row(Code::B0013, "@moduledoc \"\"\"\nkagi holds one value.\n\n    kg_x #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.0\", \"kg\")\n\n@doc \"\"\"\nkg_x is one.\n\n    kg_x #=> 1\n\"\"\"\ndef kg_x()\n  1\nend\n\ntest \"kg_x\"\n  assert kg_x == 1\nend\n") },
    Row { imports: &[("kagi_a", "def kagi()\n  1\nend\n"), ("kagi_b", "def kagi()\n  2\nend\n")], ..row(Code::B0015, "use(\"kagi_a\")\nuse(\"kagi_a\", [:kagi])\n\nkagi\n") },
    Row { imports: &[("kagi_a", "def kagi()\n  1\nend\n"), ("kagi_b", "def kagi()\n  2\nend\n")], ..row(Code::B0015, "x = 1\n\nuse(\"kagi_a\")\n\nkagi_a::kagi + x\n") },
    Row { imports: &[("kagi_a", "def kagi()\n  1\nend\n"), ("kagi_b", "def kagi()\n  2\nend\n")], ..row(Code::B0015, "use(\"kagi_a\", [])\n\nkagi_a::kagi\n") },
    Row { imports: &[("kagi_a", "def kagi()\n  1\nend\n"), ("kagi_b", "def kagi()\n  2\nend\n")], ..row(Code::B0015, "use(\"kagi_a\", %i[kagi kagi])\n\nkagi\n") },
    Row { imports: &[("kagi_a", "def kagi()\n  1\nend\n"), ("kagi_b", "def kagi()\n  2\nend\n")], ..row(Code::B0015, "use({k: \"kagi_a\"})\nuse({k: \"kagi_b\"})\n\nk::kagi\n") },
    Row { imports: &[("kagi_a", "def kagi()\n  1\nend\n\ndef other()\n  2\nend\n")], ..row(Code::B0016, "use(\"kagi_a\", %i[kagi other])\n\nkagi\n") },
    Row { package: Some("kagi"), ..row(Code::B0018, "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\ndef one()\n  kagi::kagi\nend\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n") },
    Row { imports: &[("lg", "use(\"tm\")\n\nlegacy_names(\"0.1.1\", [[\"hours_of\", \"tm::hours\"]])\n\ndef day()\n  1\nend\n"), ("tm", "def hours()\n  1\nend\n")], ..row(Code::B0021, "use(\"lg\")\n\n[lg::day, lg::hours_of]\n") },
    row(Code::B0022, "legacy_names(\"0.1.1\", \"lg\")\n\nx = 1\n"),
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"soon\", \"lg\")\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", \"lg_\")\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", \"lg\")\nlegacy_names(\"0.1.1\", \"lh\")\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", [:zqxwv])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", [:hours])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), imports: &[("tm", "def hours()\n  1\nend\n")], ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nuse(\"tm\")\n\nlegacy_names(\"0.1.1\", [[\"old\", \"tm::none\"]])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", [[\"old\", \"hours\"]])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", [[\"old\", \"lg::hours\"]])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), imports: &[("tm", "def hours()\n  1\nend\n")], ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nuse(\"tm\")\n\nlegacy_names(\"0.1.1\", [[\"hours\", \"tm::hours\"]])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", [[\"old\", \"lg::zqxwv\", \"x\"]])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", [[\"hours\", \"lg::hours\", \"x\"]])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), imports: &[("tm", "def hours()\n  1\nend\n")], ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nuse(\"tm\")\n\nlegacy_names(\"0.1.1\", [[\"old\", \"tm::hours\"], [\"old\", \"tm::hours\"]])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), imports: &[("tm", "def hours()\n  1\nend\n")], ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nuse(\"tm\")\n\nlegacy_names(\"0.1.1\", [[\"old\", \"tm::hours\"]])\nlegacy_names(\"0.1.1\", [[\"older\", \"tm::hours\"]])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", [[\"old\", \"zz::none\"]])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", \"lg\")\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n\n@doc \"\"\"\nlg_hours is two.\n\n    lg_hours #=> 2\n\"\"\"\ndef lg_hours()\n  2\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", %i[upcase upcase])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n\n@doc \"\"\"\nupcase is one.\n\n    upcase #=> 1\n\"\"\"\ndef upcase()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", [:upcase])\nlegacy_names(\"0.1.1\", [:upcase])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n\n@doc \"\"\"\nupcase is one.\n\n    upcase #=> 1\n\"\"\"\ndef upcase()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", [:read])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n\n@doc \"\"\"\nread is one.\n\n    read #=> 1\n\"\"\"\ndef read()\n  1\nend\n") },
    row(Code::B0024, "#!/usr/bin/env -S blue run --allow network,process\n\nx = 1\n"),
    Row { package: Some("kagi_b"), bluefile: Some("package(\"kagi_b\", \"0.1.1\")\n\nneeds(\"kagi_a\", \"^0.1\")\n"), imports: &[("kagi_a", "def kagi()\n  1\nend\n")], ..row(Code::B0019, "@moduledoc \"\"\"\nkagi_b holds the key.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi\"\n  assert kagi == 1\nend\n") },
    row(Code::B0024, "def f()\n    1\nend\n"),
    row(Code::B0040, "def addOne(x)\n  x + 1\nend\n\ndef add_one(x)\n  x + 2\nend\n"),
    row(Code::B0041, "def getenv(_name, fallback)\n  fallback\nend\n\ndef go(n)\n  n\nend\n\nif getenv(\"GO_MAIN\", \"\") == \"1\"\n  go\nend\n"),
    row(Code::B0041, "def getenv(_name, fallback)\n  fallback\nend\n\ndef main()\n  2\nend\n\ndef go()\n  1\nend\n\nif getenv(\"GO_MAIN\", \"\") == \"1\"\n  go\nend\n"),
    row(Code::B0041, "def getenv(_name, fallback)\n  fallback\nend\n\ndef go()\n  1\nend\n\ndef twice()\n  go + go\nend\n\nif getenv(\"GO_MAIN\", \"\") == \"1\"\n  go\nend\n"),
    row(Code::B0043, "def ro_argv()\n  []\nend\n\ndef ro_end()\n  0\nend\n\ndef ro_check()\n  ro_end\nend\n"),
    row(Code::B0043, "def ro_count(xs)\n  count(xs)\nend\n\ndef ro_argv()\n  []\nend\n\ndef ro_check()\n  ro_count(ro_argv)\nend\n"),
    Row { imports: &[("danpen", "def fragment(name, spec)\n  [name, spec]\nend\n")], ..row(Code::B0048, "use(\"danpen\")\n\ncard = danpen::fragment(:user_card, {on: \"User\", fields: [:id]})\n\npage = danpen::fragment(:profile, {on: \"Query\", fields: [{user: [\"...user_card\"]}]})\n\ndef user_card(user: UserCard)\n  user.id\nend\n\ndef profile(data: Profile)\n  data.user.id\nend\n") },
    Row { imports: &[("danpen", "def fragment(name, spec)\n  [name, spec]\nend\n")], ..row(Code::B0048, "use(\"danpen\")\n\ncard = danpen::fragment(:user_card, {on: \"User\", fields: [:id]})\n\npage = danpen::fragment(:profile, {on: \"Query\", fields: [{user: [:name]}]})\n\ndef profile(data: Profile)\n  data.user.id\nend\n") },
    Row { imports: &[("danpen", "def fragment(name, spec)\n  [name, spec]\nend\n")], ..row(Code::B0049, "use(\"danpen\")\n\npage = danpen::fragment(:profile, {on: \"Query\", fields: [{user: [:id, \"...user_card\"]}]})\n") },
    Row { imports: &[("danpen", "def fragment(name, spec)\n  [name, spec]\nend\n")], frontend: Some("{types: {\"User\" => {\"id\" => \"ID\", \"name\" => \"String\"}}, enums: {\"Tone\" => [\"WARM\", \"COOL\"]}}\n"), ..row(Code::B0050, "use(\"danpen\")\n\ncard = danpen::fragment(:user_card, {on: \"Usr\", fields: [:id]})\n") },
    Row { imports: &[("danpen", "def fragment(name, spec)\n  [name, spec]\nend\n")], frontend: Some("{types: {\"User\" => {\"id\" => \"ID\", \"name\" => \"String\"}}, enums: {\"Tone\" => [\"WARM\", \"COOL\"]}}\n"), ..row(Code::B0050, "use(\"danpen\")\n\ncard = danpen::fragment(:user_card, {on: \"User\", fields: %i[id zqxwv]})\n") },
    Row { imports: &[("gamen", "def labels(set, entries)\n  {labels: set, entries:}\nend\n")], frontend: Some("{types: {\"User\" => {\"id\" => \"ID\", \"name\" => \"String\"}}, enums: {\"Tone\" => [\"WARM\", \"COOL\"]}}\n"), ..row(Code::B0050, "use(\"gamen\")\n\nt = gamen::labels(:Zqx, {WARM: \"Warm\"})\n") },
    Row { imports: &[("gamen", "def labels(set, entries)\n  {labels: set, entries:}\nend\n")], frontend: Some("{types: {\"User\" => {\"id\" => \"ID\", \"name\" => \"String\"}}, enums: {\"Tone\" => [\"WARM\", \"COOL\"]}}\n"), ..row(Code::B0050, "use(\"gamen\")\n\nt = gamen::labels(:Tone, {WARM: \"Warm\", COOL: \"Cool\", ZQX: \"Z\"})\n") },
    row(Code::B0053, "def put()\n  assoc({a: 1}, :b, 2)\n  1\nend\n"),
    Row { package: Some("kagi"), ..row(Code::B0056, "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nThe value, one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi\"\n  assert kagi == 1\nend\n") },
    Row { package: Some("kagi"), ..row(Code::B0058, "@moduledoc \"\"\"\nkagi holds one value.\n\nUse it.\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi\"\n  assert kagi == 1\nend\n") },
    Row { package: Some("kagi"), ..row(Code::B0059, "@moduledoc \"\"\"\nTODO\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi\"\n  assert kagi == 1\nend\n") },
    row(Code::B0061, "def prepared(opts)\n  checked(opts, [:vars])\n  opts[:other]\nend\n\nprepared({vars: 1})\n"),
    row(Code::B0061, "def prepared(opts)\n  opts[:vars]\nend\n\nprepared({zqxwv: 1})\n"),
    row(Code::B0069, "test \"t\", {satisfies: [:nope_1]}\n  assert true\nend\n"),
    row(Code::B0069, "test \"t\", {satisfies: [:nist]}\n  assert true\nend\n"),
    row(Code::B0069, "test \"t\", {satisfies: [:nist_ac]}\n  assert true\nend\n"),
    row(Code::B0069, "test \"t\", {satisfies: [:nist_ac_x]}\n  assert true\nend\n"),
    row(Code::B0069, "test \"t\", {target: count}\n  assert count([1]) == 1\nend\n"),
    row(Code::B0069, "test \"t\", {allow: [:zqxwv]}\n  assert true\nend\n"),
    row(Code::B0072, "def one()\n  1\nend\n\none(2)\n"),
    row(Code::B0072, "def pair(a, b)\n  [a, b]\nend\n\npair(1, 2, 3)\n"),
    row(Code::B0073, "def f(name)\n  use(name)\nend\n"),
    row(Code::B0079, "record point(x, y)\np = point({x: 1, z: 2})\n"),
    row(Code::B0079, "record point(x: Int, y: Int)\npoint(\"a\", 2)\n"),
    row(Code::B0079, "record point(x, y)\npoint({x: 1})\n"),
    row(Code::B0079, "record point(x, y)\n\ndef f(p: point)\n  p.zqx\nend\n"),
    row(Code::B0079, "record point(x, y)\npoint(1, 2, 3)\n"),
    row(Code::B0080, "def f(xs)\n  [return xs]\nend\n"),
    row(Code::B0080, "return 1\n"),
    Row { package: Some("kagi"), ..row(Code::B0088, "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi runs\"\nend\n") },
    Row { package: Some("kagi"), ..row(Code::B0089, "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi\"\n  kagi\n  assert true\nend\n") },
    Row { package: Some("kagi"), ..row(Code::B0096, "@moduledoc \"\"\"\nkagi runs when enabled.\n\n    kagi({enabled: true}, 1) #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi answers n when enabled.\n\n    kagi({enabled: true}, 1) #=> 1\n\"\"\"\ndef kagi(cfg, n)\n  if cfg[:enabled]\n    n\n  else\n    0\n  end\nend\n\ntest \"kagi\"\n  assert kagi({enabled: true}, 1) == 1\nend\n") },
    Row { package: Some("kagi"), role: Some("service-without-access"), bluefile: Some("package(\"kagi\", \"0.1.1\")\n\nname = \"kagi\"\n\nservice(name, {program: \"witness.b\", repository: \"registry.example/kagi\", port: 8080})\n"), ..row(Code::B0099, "@moduledoc \"\"\"\nkagi answers.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi\", {kind: :e2e}\n  assert kagi == 1\nend\n") },
    Row { role: Some("gate"), bluefile: Some("package(\"kagi\", \"0.1.1\")\n\nname = \"kagi\"\n\ncheck(name, \"witness.b\", [\"witness.b\"])\n"), ..row(Code::B0092, "def gate()\n  1\nend\n\ntest \"gate\"\n  assert gate == 1\nend\n") },
    row(Code::B0102, "def probe(x)\n  f = () -> x\n  x = 2\n  [f(), x]\nend\n"),
    row(Code::B0028, "def f(xs, n)\n  xs[n]\nend\n\nx = [1]\nx.f(0)\n"),
    row(Code::B0103, "comment(1 + 1)\n"),
    row(Code::B0103, "comment(\"a\\nb\")\n"),
    row(Code::B0103, "comment(\"a\", \"b\")\n"),
    Row { imports: &[("tree/kid", "def x()\n  1\nend\n")], ..row(Code::B0074, "use(\"kid\")\n\nkid::x\n") },
    Row { package: Some("app"), imports: &[("tree/kid", "def x()\n  1\nend\n")], bluefile: Some("package(\"app\", \"0.1.1\")\n\nneeds(\"kid\", \"^0.1\")\n"), ..row(Code::B0074, "@moduledoc \"\"\"\napp holds x.\n\n    app #=> 1\n\"\"\"\n\nuse(\"kid\", [:x])\n\n@doc \"\"\"\napp is x.\n\n    app #=> 1\n\"\"\"\ndef app()\n  x\nend\n\ntest \"app\"\n  assert app == 1\nend\n") },
    row(Code::B0006, "def f(x)\n  x\n"),
    row(Code::B0006, "f(1"),
    row(Code::B0006, "x = 1\u{200b}\n"),
    row(Code::B0006, "x = 1; y = 2\n"),
    row(Code::B0006, "x = 1 ~ 2\n"),
    row(Code::B0006, "x = $a\n"),
    row(Code::B0006, "x = \"a #{b\"\n"),
    row(Code::B0006, "x = \"abc\n"),
    row(Code::B0006, "x = \"abc\\"),
    row(Code::B0006, "x = \"\\u41\"\n"),
    row(Code::B0006, "x = \"\\u{41\"\n"),
    row(Code::B0006, "x = \"\\u{zz}\"\n"),
    row(Code::B0006, "x = \"\\u{d800}\"\n"),
    row(Code::B0006, "x = \"\\q\"\n"),
    row(Code::B0006, "@docs \"x\"\ndef f()\n  1\nend\n"),
    row(Code::B0006, "@doc \"\"\"x\"\"\"\ndef f()\n  1\nend\n"),
    row(Code::B0006, "@doc \"\"\"\nx\ndef f()\n  1\nend\n"),
    row(Code::B0006, "  @doc \"\"\"\n x\n  \"\"\"\ndef f()\n  1\nend\n"),
    row(Code::B0006, "x = %w[a b\n"),
    row(Code::B0006, "x = 99999999999999999999999\n"),
    row(Code::B0006, "@waive B0001 \"x\"\n"),
    row(Code::B0006, "@proof \"x\"\n"),
    row(Code::B0006, "@proof \"x\"\nx = 1\n"),
    row(Code::B0006, "def f()\n  1\nend\n\n@moduledoc \"x\"\n"),
    row(Code::B0006, "def f()\n  1\nend\n\n@doc \"x\"\n"),
    row(Code::B0006, "@doc \"x\"\nputs(1)\n"),
    row(Code::B0006, "puts \"a\"\n"),
    row(Code::B0006, "f(1) f(2)\n"),
    row(Code::B0006, "map(xs) do |x| x end\n"),
    row(Code::B0006, "map(xs) { x }\n"),
    row(Code::B0006, "if a\n  1\nelse if b\n  2\nend\n"),
    row(Code::B0006, "[a, b] + 1 = c\n"),
    row(Code::B0006, "[a, b] == \n"),
    row(Code::B0006, "struct P\n  x\nend\n"),
    row(Code::B0006, "class P\nend\n"),
    row(Code::B0006, "def f()\n  record p(x)\nend\n"),
    row(Code::B0006, "def f()\n  union s\n    a(x: Int)\n  end\nend\n"),
    row(Code::B0006, "union s?\n  a(x: Int)\nend\n"),
    row(Code::B0006, "union s\n  1\nend\n"),
    row(Code::B0006, "union s\n  s(x: Int)\nend\n"),
    row(Code::B0006, "union s\n  a(x: Int)\n  a(y: Int)\nend\n"),
    row(Code::B0006, "record p?(x)\n"),
    row(Code::B0006, "record p()\n"),
    row(Code::B0006, "record p(1)\n"),
    row(Code::B0006, "record p(x?)\n"),
    row(Code::B0006, "record p(x, x)\n"),
    row(Code::B0006, "x = \"a #{1 +} b\"\n"),
    row(Code::B0006, "f = lambda(x) x end\n"),
    row(Code::B0006, "def f()\n  @waive B0001 \"x\"\n  1\nend\n"),
    row(Code::B0006, "def f()\n  @proof \"x\"\n  1\nend\n"),
    row(Code::B0006, "def f()\n  @doc \"x\"\n  1\nend\n"),
    row(Code::B0006, "x = and b\n"),
    row(Code::B0006, "x = ::f\n"),
    row(Code::B0006, "rescue e\n"),
    row(Code::B0006, "x = ensure\n"),
    row(Code::B0006, "do\n"),
    row(Code::B0006, "end\n"),
    row(Code::B0006, "x = )\n"),
    row(Code::B0006, "x = \n"),
    row(Code::B0006, "x = 1 +\n"),
    row(Code::B0006, "x = end::f\n"),
    row(Code::B0006, "x = a::1\n"),
    row(Code::B0006, "x = a::if::b\n"),
    row(Code::B0006, "x = a.if\n"),
    row(Code::B0006, "x = a.1b\n"),
    row(Code::B0006, "f(*a, b)\n"),
    row(Code::B0006, "f(a: 1)\n"),
    row(Code::B0006, "case a\nwhen [x, *1]\n  1\nend\n"),
    row(Code::B0006, "case a\n  b\nwhen 1\n  2\nend\n"),
    row(Code::B0006, "case a\nend\n"),
    row(Code::B0006, "def f(1)\nend\n"),
    row(Code::B0006, "x = fn(1) 1 end\n"),
    row(Code::B0006, "def f(*1)\n  1\nend\n"),
    row(Code::B0006, "def f(a?, b)\n  1\nend\n"),
    row(Code::B0006, "def f(*a, b)\n  1\nend\n"),
    row(Code::B0006, "def f(a?, *b)\n  1\nend\n"),
    row(Code::B0006, "test foo\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", 1\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {kind: :unit, kind: :e2e}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {target: \"x\"}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {kind: :x}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {owes: :x}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {foo: 1}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {satisfies: 1}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {satisfies: [\"x\"]}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {satisfies: []}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {satisfies: %i[nist_ac_6 nist_ac_6]}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {allow: 1}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {allow: []}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {allow: [1]}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {fakes: 1}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {fakes: []}\n  1\nend\n"),
    row(Code::B0006, "test \"a\", {fakes: [1]}\n  1\nend\n"),
    row(Code::B0006, "defmacro 1(x)\n  x\nend\n"),
    row(Code::B0006, "defmacro m(x: Int)\n  x\nend\n"),
    row(Code::B0006, "defmacro m(x) -> Int\n  x\nend\n"),
    row(Code::B0006, "begin\n  1\nend\n"),
    row(Code::B0006, "begin\n  1\nrescue e\n  2\nrescue :a\n  3\nend\n"),
    row(Code::B0006, "begin\n  1\nrescue :a, 1\n  3\nend\n"),
    row(Code::B0006, "begin\n  1\nrescue :a as 1\n  3\nend\n"),
    row(Code::B0006, "begin\n  1\nrescue\n  3\nend\n"),
    row(Code::B0006, "begin\n  1\nensure\n  2\nrescue e\n  3\nend\n"),
    row(Code::B0006, "def 1()\n  1\nend\n"),
    row(Code::B0006, "def if()\n  1\nend\n"),
    row(Code::B0006, "def f(end)\n  1\nend\n"),
    row(Code::B0006, "def f(x: 1)\n  x\nend\n"),
    row(Code::B0006, "def f() -> 1\n  x\nend\n"),
    row(Code::B0006, "case a\nwhen [*x, y]\n  1\nend\n"),
    row(Code::B0006, "case a\nwhen [x, x]\n  1\nend\n"),
    row(Code::B0006, "1 = x\n"),
    row(Code::B0006, "[1, b](c) = x\n"),
    row(Code::B0006, "x = [*a]\n"),
    row(Code::B0006, "x = 1\nf(g(x)?)\n"),
    row(Code::B0006, "x = %w[a, b]\n"),
    row(Code::B0006, "def f(x)\n  return 1\n  x\nend\n"),
    row(Code::B0006, "f(1 2)\n"),
    row(Code::B0006, "x = [1 2]\n"),
    row(Code::B0006, "x = {a 1}\n"),
    row(Code::B0006, "x = a[1\n"),
    row(Code::B0006, "if a then 1 end\n"),
    row(Code::B0006, "if a\n  1\nelif b\n  2\nend\n"),
    row(Code::B0006, "x = a ? 1 : 2\n"),
    row(Code::B0006, "x += 1\n"),
    row(Code::B0006, "x = {\"a\": 1}\n"),
    row(Code::B0006, "x = 'a'\n"),
    row(Code::B0006, "x = 1 // 2\n"),
    row(Code::B0006, "x = (1) -> 2\n"),
    row(Code::B0006, "@x = 1\n"),
    row(Code::B0006, "x = 1.2.3\n"),
    row(Code::B0006, "x = :\n"),
    row(Code::B0006, "x = %q[a]\n"),
    row(Code::B0006, "for x in xs\n  x\nend\n"),
    row(Code::B0006, "while a\n  b\nend\n"),
    row(Code::B0006, "import foo\n"),
    row(Code::B0006, "when 1\n"),
    row(Code::B0006, "nil = 1\n"),
    row(Code::B0006, "x = if\n"),
    row(Code::B0006, "@proof :tested\n"),
    row(Code::B0006, "@proof \"x\"\ndef f()\n  1\nend\n"),
    row(Code::B0006, "@proof :tested, 1\ndef f()\n  1\nend\n"),
    row(Code::B0006, "@proof :tested\nf(1)\n"),
    row(Code::B0006, "x = 1\n\u{feff}y = 2\n"),
    row(Code::B0006, "{\"a\" => b} = 1\n"),
    row(Code::B0006, "[a, b].c = 1\n"),
    row(Code::B0006, "{a: 1, b: 2}[:a] = 1\n"),
    row(Code::B0006, "def f()\n  @doc \"\"\"\n  x\n  \"\"\"\n  1\nend\n"),
    row(Code::B0006, "def f()\n  1\nend\n\n@moduledoc \"\"\"\nx\n\"\"\"\n"),
    row(Code::B0006, "@doc \"\"\"\nx\n\"\"\"\nf(1)\n"),
    row(Code::B0006, "def f()\n  @proof :tested\n  1\nend\n"),
    row(Code::B0006, "@waive B0001, \"x\"\n"),
    row(Code::B0006, "@waive B0001 \"x\"\ndef f()\n  1\nend\n"),
    row(Code::B0006, "@doc \"\"\"\nx\n\"\"\"\n"),
    row(Code::B0006, "def f()\n  union s = a(x: Int) | b(y: Int)\n  1\nend\n"),
    row(Code::B0006, "union s? = a(x: Int) | b(y: Int)\n"),
    row(Code::B0006, "union s = 1 | b(y: Int)\n"),
    row(Code::B0006, "union s = s(x: Int) | b(y: Int)\n"),
    row(Code::B0006, "union s = a(x: Int) | a(y: Int)\n"),
    row(Code::B0006, "union s = a(x: Int) | b\n"),
    row(Code::B0006, "union s = a? (x: Int) | b(y: Int)\n"),
    row(Code::B0006, "[a, a] = [1, 2]\n"),
    row(Code::B0006, "f(1) = 2\n"),
    row(Code::B0006, "{a: 1} + 1 = 2\n"),
    row(Code::B0006, "[*a, b] = [1, 2]\n"),
    row(Code::B0006, "@doc \"\"\"\nx \"\"\"y\"\"\"\n\"\"\"\ndef f()\n  1\nend\n"),
    row(Code::B0006, "@doc '''\nx\n'''\ndef f()\n  1\nend\n"),
    row(Code::B0006, "@doc \"\"\"\nf is one.\n\n    f( #=> 1\n\"\"\"\ndef f()\n  1\nend\n"),
    row(Code::B0006, "@doc \"\"\"\nf is one.\n\n    f #=> 1 +\n\"\"\"\ndef f()\n  1\nend\n"),
    row(Code::B0006, "@doc \"\"\"\nf is one.\n\n    x = (\n    f #=> 1\n\"\"\"\ndef f()\n  1\nend\n"),
    row(Code::B0006, "while a\n  b\nend\n"),
    row(Code::B0006, "until a\n  b\nend\n"),
];

fn witnesses() -> impl Iterator<Item = Rule> {
    RULES.iter().copied().chain(ROWS.iter().map(Row::rule))
}

fn nested(open: &str, inner: &str, close: &str, deep: usize) -> String {
    format!("{}{inner}{}", open.repeat(deep), close.repeat(deep))
}

fn too_deep() -> Vec<String> {
    vec![
        format!("x = {}\n", nested("(", "1", ")", 300)),
        nested("if a\n", "1\n", "end\n", 300),
        nested("begin\n", "1\n", "ensure\n  nil\nend\n", 300),
    ]
}

/// The file after its first fix, again and again, until it parses.
fn parsed(world: &World, src: &str) -> Result<(), String> {
    let mut text = src.to_string();
    for _ in 0..ROUNDS {
        let found: Vec<_> = all_diagnostics(&text, world)
            .into_iter()
            .filter(|d| d.code == Code::B0006)
            .collect();
        let Some(first) = found.first() else {
            return Ok(());
        };
        let fix: &Fix = first
            .fixes
            .first()
            .ok_or_else(|| format!("no fix for `{}` in:\n{text}", first.message))?;
        let after = Repaired::of(&text, &[fix])?.after;
        if after == text {
            return Err(format!("its fix changes nothing: {}", first.message));
        }
        text = after;
    }
    Err(format!("does not parse after {ROUNDS} fixes:\n{text}"))
}

#[test]
fn every_witness_is_repaired_by_its_own_finding() {
    let mut failures = Vec::new();
    for r in ROWS {
        let rule = r.rule();
        let world = World::of(&rule);
        let fires = all_diagnostics(r.src, &world)
            .iter()
            .any(|d| d.code == r.code);
        let judged = if !fires {
            Err("does not fire on its witness".to_string())
        } else if r.code == Code::B0006 {
            parsed(&world, r.src)
        } else {
            repaired(&rule).map(|_| ())
        };
        if let Err(why) = judged {
            failures.push(format!("{} {:?}: {why}", r.code, r.src));
        }
    }
    let bare = World::of(Code::B0006.rule());
    for src in too_deep() {
        if let Err(why) = parsed(&bare, &src) {
            failures.push(format!(
                "B0006 nested: {}",
                why.chars().take(200).collect::<String>()
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {}:\n{}",
        failures.len(),
        ROWS.len(),
        failures.join("\n")
    );
}

/// A generated table that does not read: no edit repairs it, so its fix is
/// the command that writes it again.
#[test]
fn a_generated_table_that_does_not_read_carries_its_command() {
    let r = Row {
        frontend: Some("{types: 1}\n"),
        imports: &[("danpen", "def fragment(name, spec)\n  [name, spec]\nend\n")],
        ..row(Code::B0050, "use(\"danpen\")\n\ncard = danpen::fragment(:user_card, {on: \"User\", fields: [:id]})\n")
    }
    .rule();
    let found = all_diagnostics(r.witness, &World::of(&r));
    let d = found
        .iter()
        .find(|d| d.code == Code::B0050 && d.message.contains("does not read"))
        .unwrap_or_else(|| panic!("{found:?}"));
    let fix = d.fixes.first().expect("a fix");
    assert_eq!(fix.then, Then::Run("nix run .#regen".to_string()));
    assert!(fix.edits.is_empty());
}

/// A file with thousands of findings costs a few calls of the fixers, never
/// one for each finding.
#[test]
fn a_file_of_many_findings_is_answered_in_a_few_calls() {
    let src: String = (0..3000)
        .map(|i| format!("v{i} = nosuch{i}(1)\n"))
        .collect();
    let started = std::time::Instant::now();
    let found = all_diagnostics(&src, &World::of(Code::B0006.rule()));
    let fixed = found.iter().filter(|d| !d.fixes.is_empty()).count();
    assert!(found.len() >= 3000, "{}", found.len());
    assert!(fixed >= 256, "{fixed} of {} have a fix", found.len());
    assert!(started.elapsed().as_secs() < 60, "{:?}", started.elapsed());
}

struct Place {
    at: String,
    said: Option<String>,
    shown: String,
}

/// The string literals of one call or statement.
fn literals(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut deep = 0_i32;
    let mut rest = text.chars();
    while let Some(c) = rest.next() {
        match c {
            '(' | '[' | '{' => deep += 1,
            ')' | ']' | '}' => {
                deep -= 1;
                if deep <= 0 && text.starts_with('(') {
                    return out;
                }
            }
            ';' if deep == 0 => return out,
            '"' => {
                let mut said = String::new();
                loop {
                    match rest.next() {
                        None => return out,
                        Some('"') => break,
                        Some('\\') => match rest.next() {
                            Some('\n') => rest = rest.as_str().trim_start().chars(),
                            Some('n') => said.push('\n'),
                            Some(c) => said.push(c),
                            None => return out,
                        },
                        Some(c) => said.push(c),
                    }
                }
                out.push(said);
            }
            _ => {}
        }
    }
    out
}

fn places_in(path: &Path, makers: &[&str], reads: Reads, out: &mut Vec<Place>) {
    if path.is_dir() {
        let mut files: Vec<_> = std::fs::read_dir(path)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
            .map(|e| e.expect("a directory entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "rs"))
            .collect();
        files.sort();
        for f in files {
            places_in(&f, makers, reads, out);
        }
        return;
    }
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let code = text.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    for maker in makers {
        for (i, _) in code.match_indices(maker) {
            let before = code[..i].chars().next_back().unwrap_or(' ');
            let line = code[..i].lines().last().unwrap_or("").trim_start();
            if before.is_alphanumeric()
                || before == '_'
                || line.starts_with("//")
                || line.ends_with("fn ")
            {
                continue;
            }
            let from = &code[i + maker.find('(').unwrap_or(maker.len())..];
            let place = |said: Option<String>| Place {
                at: format!("{name}:{}", code[..i].matches('\n').count() + 1),
                said,
                shown: from
                    .chars()
                    .take(80)
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
            };
            let said = literals(from).into_iter();
            match reads {
                Reads::First => out.push(place(said.into_iter().next())),
                Reads::Within => {
                    out.push(place(said.into_iter().next().map(|s| format!("{{}}{s}"))))
                }
                Reads::Every => {
                    out.extend(said.filter(|s| s.contains(' ')).map(|s| place(Some(s))))
                }
            }
        }
    }
}

/// Whether `message` is one `said` makes: its fixed parts, in order.
fn makes(said: &str, message: &str) -> bool {
    let mut parts = Vec::new();
    let mut part = String::new();
    let mut chars = said.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                part.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                part.push('}');
            }
            '{' => {
                parts.push(std::mem::take(&mut part));
                for c in chars.by_ref() {
                    if c == '}' {
                        break;
                    }
                }
            }
            c => part.push(c),
        }
    }
    parts.push(part);
    let mut at = 0;
    for (i, p) in parts.iter().enumerate() {
        let Some(found) = message[at..].find(p.as_str()) else {
            return false;
        };
        if i == 0 && found > 0 && !message.starts_with("in interpolation") {
            return false;
        }
        at += found + p.len();
    }
    true
}

#[test]
fn every_message_blue_makes_has_a_witness() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut places = Vec::new();
    for (path, makers, reads) in SOURCES {
        places_in(&crates.join(path), makers, *reads, &mut places);
    }
    assert!(places.len() > PLACES, "only {} places read", places.len());
    let mut raised = BTreeSet::new();
    for r in witnesses() {
        let world = World::of(&r);
        for src in [Some(r.witness), r.fixes].into_iter().flatten() {
            raised.extend(all_diagnostics(src, &world).into_iter().map(|d| d.message));
        }
    }
    raised.insert("the generated schema table t does not read: w".to_string());
    let bare = World::of(Code::B0006.rule());
    for src in too_deep() {
        raised.extend(all_diagnostics(&src, &bare).into_iter().map(|d| d.message));
    }
    let missing: Vec<String> = places
        .iter()
        .filter(|p| match &p.said {
            Some(said) => {
                !UNREACHED.iter().any(|(m, _)| m == said) && !raised.iter().any(|m| makes(said, m))
            }
            None => !PASSED_ON
                .iter()
                .any(|(file, shown)| p.at.starts_with(file) && p.shown.starts_with(shown)),
        })
        .map(|p| format!("{}: {}", p.at, p.said.as_deref().unwrap_or(&p.shown)))
        .collect();
    assert!(
        missing.is_empty(),
        "{} messages have no witness:\n{}",
        missing.len(),
        missing.join("\n")
    );
}
