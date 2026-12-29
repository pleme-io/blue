//! Every message blue can raise has a fix. The sources are read for each
//! place a message is made, so a new one without a witness here is refused,
//! and each witness is repaired by the fix its own finding carries.

use blue_lang_check::{Code, Fix, Rule, RULES};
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

/// The files that make messages, and what makes one in them.
const SOURCES: &[(&str, &[&str])] = &[
    ("blue-lang-check/src", &["Diagnostic::new("]),
    ("blue-lang-runtime/src/pipeline.rs", &["Diagnostic::new("]),
    (
        "blue-lang-syntax/src",
        &["ParseError::new(", "self.err(", "self.error(", "fail("],
    ),
    (
        "blue-lang-check/src/names.rs",
        &["bad(", "refuse("],
    ),
    ("blue-lang-check/src/waiver.rs", &["bad("]),
    ("blue-lang-check/src/namespace_rules.rs", &["at(format!("]),
    ("blue-lang-check/src/controls.rs", &["Err("]),
];

/// Fewer places than this means the reader is blind, not that blue is quiet.
const PLACES: usize = 200;

/// The places whose message is no literal, and why another place answers.
const PASSED_ON: &[(&str, &str)] = &[];

/// The messages no program can raise a fix for, and why.
const NO_FIX: &[(&str, &str)] = &[(
    "the generated schema table {label} does not read: {why}",
    "the table is a generated file: `nix run .#regen` writes it again, and an edit to it would be undone",
)];

const ROWS: &[Row] = &[
    row(Code::B0001, "def f(xs)\n  zqxwv(xs)\nend\n"),
    row(Code::B0001, "x = zqxwv\n"),
    row(Code::B0001, "def f()\n  zqxwv + 1\nend\n"),
    row(Code::B0003, "def f() -> Int8\n  300\nend\n"),
    row(Code::B0003, "def f() -> UInt8\n  0 - 1\nend\n"),
    row(Code::B0003, "def f(a: Int) -> Int\n  [a]\nend\n"),
    row(Code::B0003, "def f() -> Int\n  () -> 1\nend\n"),
    row(Code::B0004, "def f(a: Int8, b: Int16) -> Int\n  a + b\nend\n"),
    row(Code::B0004, "def f(a: Int8) -> Int\n  a + 300\nend\n"),
    row(Code::B0004, "def f() -> Int\n  \"a\" + 1\nend\n"),
    row(Code::B0004, "def f(a: Int8, b: Int16) -> Bool\n  a < b\nend\n"),
    row(Code::B0004, "def f(a: Int8) -> Bool\n  a < 300\nend\n"),
    row(Code::B0004, "def f(s: Str) -> Bool\n  s < 1\nend\n"),
    row(Code::B0005, "def g(a: Int8) -> Int8\n  a\nend\n\ndef f()\n  g(300)\nend\n"),
    row(Code::B0005, "def g(a: Bool) -> Bool\n  a\nend\n\ndef f()\n  g(\"x\")\nend\n"),
    row(Code::B0005, "def g(a: Str) -> Str\n  a\nend\n\ndef f()\n  g(1)\nend\n"),
    row(Code::B0005, "def g(a: List) -> List\n  a\nend\n\ndef f()\n  g(1)\nend\n"),
    row(Code::B0007, "# waive nonsense: why\ndef f()\n  1\nend\n"),
    row(Code::B0007, "# waive B0006: why\ndef f()\n  1\nend\n"),
    row(Code::B0007, "def f()\n  # waive B0002: unused\n  1\nend\n"),
    row(Code::B0007, "@waive B0002, \"why\", \"soon\"\ndef f(x)\n  1\nend\n"),
    row(Code::B0007, "@waive B0002, \"why\", \"2020-01-01\"\ndef f(x)\n  1\nend\n"),
    row(Code::B0007, "# waive K0001\ndef f()\n  1\nend\n"),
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
    Row { imports: &[("kagi_a", "def kagi()\n  1\nend\n"), ("kagi_b", "def kagi()\n  2\nend\n")], ..row(Code::B0015, "use(\"kagi_a\", {as: :k})\nuse(\"kagi_b\", {as: :k})\n\nk::kagi\n") },
    Row { imports: &[("kagi_a", "def kagi()\n  1\nend\n\ndef other()\n  2\nend\n")], ..row(Code::B0016, "use(\"kagi_a\", %i[kagi other])\n\nkagi\n") },
    Row { package: Some("kagi"), ..row(Code::B0018, "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\ndef one()\n  kagi::kagi\nend\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n") },
    Row { imports: &[("lg", "use(\"tm\")\n\nlegacy_names(\"0.1.1\", {hours_of: \"tm/hours\"})\n\ndef day()\n  1\nend\n"), ("tm", "def hours()\n  1\nend\n")], ..row(Code::B0021, "use(\"lg\")\n\nlg::hours_of\n") },
    row(Code::B0022, "legacy_names(\"0.1.1\", \"lg\")\n\nx = 1\n"),
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"soon\", \"lg\")\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", \"lg_\")\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", \"lg\")\nlegacy_names(\"0.1.1\", \"lh\")\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", [:zqxwv])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", [:hours])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", {old: \"tm/none\"})\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", \"lg\")\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n\n@doc \"\"\"\nlg_hours is two.\n\n    lg_hours #=> 2\n\"\"\"\ndef lg_hours()\n  2\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", %i[upcase upcase])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n\n@doc \"\"\"\nupcase is one.\n\n    upcase #=> 1\n\"\"\"\ndef upcase()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", [:upcase])\nlegacy_names(\"0.1.1\", [:upcase])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n\n@doc \"\"\"\nupcase is one.\n\n    upcase #=> 1\n\"\"\"\ndef upcase()\n  1\nend\n") },
    Row { package: Some("lg"), bluefile: Some("package(\"lg\", \"0.1.1\")\n"), ..row(Code::B0022, "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"0.1.1\", [:count])\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n\n@doc \"\"\"\ncount is one.\n\n    count #=> 1\n\"\"\"\ndef count()\n  1\nend\n") },
    row(Code::B0024, "def f()\n    1\nend\n"),
    row(Code::B0040, "def addOne(x)\n  x + 1\nend\n\ndef add_one(x)\n  x + 2\nend\n"),
    row(Code::B0041, "def getenv(_name, fallback)\n  fallback\nend\n\ndef main()\n  2\nend\n\ndef go()\n  1\nend\n\nif getenv(\"GO_MAIN\", \"\") == \"1\"\n  go\nend\n"),
    row(Code::B0041, "def getenv(_name, fallback)\n  fallback\nend\n\ndef go()\n  1\nend\n\ndef twice()\n  go + go\nend\n\nif getenv(\"GO_MAIN\", \"\") == \"1\"\n  go\nend\n"),
    row(Code::B0043, "def ro_count(xs)\n  count(xs)\nend\n\ndef ro_argv()\n  []\nend\n\ndef ro_check()\n  ro_count(ro_argv)\nend\n"),
    Row { imports: &[("danpen", "def fragment(name, spec)\n  [name, spec]\nend\n")], ..row(Code::B0048, "use(\"danpen\")\n\ncard = danpen::fragment(:user_card, {on: \"User\", fields: [:id]})\n\npage = danpen::fragment(:profile, {on: \"Query\", fields: [{user: [:id, \"...user_card\"]}]})\n\ndef user_card(user: UserCard)\n  user.id\nend\n\ndef profile(data: Profile)\n  data.user.id\nend\n") },
    Row { imports: &[("danpen", "def fragment(name, spec)\n  [name, spec]\nend\n")], ..row(Code::B0048, "use(\"danpen\")\n\ncard = danpen::fragment(:user_card, {on: \"User\", fields: [:id]})\n\npage = danpen::fragment(:profile, {on: \"Query\", fields: [{user: %i[...user_card]}]})\n\ndef profile(data: Profile)\n  data.user.id\nend\n") },
    Row { imports: &[("danpen", "def fragment(name, spec)\n  [name, spec]\nend\n")], ..row(Code::B0049, "use(\"danpen\")\n\npage = danpen::fragment(:profile, {on: \"Query\", fields: [{user: %i[id ...user_card]}]})\n") },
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
    row(Code::B0079, "record point(x, y)\n\ndef f(p: Point)\n  p.zqx\nend\n"),
    row(Code::B0079, "record point(x, y)\npoint(1, 2, 3)\n"),
    row(Code::B0080, "def f(xs)\n  [return xs]\nend\n"),
    row(Code::B0080, "return 1\n"),
    Row { package: Some("kagi"), ..row(Code::B0088, "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi runs\"\nend\n") },
    Row { package: Some("kagi"), ..row(Code::B0089, "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi\"\n  kagi\n  assert true\nend\n") },
    Row { package: Some("kagi"), ..row(Code::B0096, "@moduledoc \"\"\"\nkagi runs when enabled.\n\n    kagi({enabled: true}, 1) #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi answers n when enabled.\n\n    kagi({enabled: true}, 1) #=> 1\n\"\"\"\ndef kagi(cfg, n)\n  if cfg[:enabled]\n    n\n  else\n    0\n  end\nend\n\ntest \"kagi\"\n  assert kagi({enabled: true}, 1) == 1\nend\n") },
    Row { role: Some("gate"), bluefile: Some("package(\"kagi\", \"0.1.1\")\n"), ..row(Code::B0092, "def gate()\n  1\nend\n\ntest \"gate\"\n  assert gate == 1\nend\n") },
    row(Code::B0102, "def probe(x)\n  f = () -> x\n  x = 2\n  [f(), x]\nend\n"),
    row(Code::B0028, "x = [1]\nx.f(2)\n"),
    row(Code::B0103, "comment(1 + 1)\n"),
    row(Code::B0103, "comment(\"a\\nb\")\n"),
    row(Code::B0103, "comment(\"a\", \"b\")\n"),
    row(Code::B0006, "def f(x)\n  x\n"),
    row(Code::B0006, "f(1"),
    row(Code::B0006, "x = 1​\n"),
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
    row(Code::B0006, "def f()\n  1\nend\n\n# waive B0001: x\n"),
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
    row(Code::B0006, "test \"a\", {kind: :unit, satisfies: %i[nist_ac_6]}\n  1\nend\n"),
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
    row(Code::B0006, "x = !a\n"),
    row(Code::B0006, "x = a ? 1 : 2\n"),
    row(Code::B0006, "x = a && b\n"),
    row(Code::B0006, "x += 1\n"),
    row(Code::B0006, "a? = 1\n"),
    row(Code::B0006, "x = {\"a\": 1}\n"),
    row(Code::B0006, "x = 'a'\n"),
    row(Code::B0006, "x = 1 // 2\n"),
    row(Code::B0006, "x = (1) -> 2\n"),
    row(Code::B0006, "x = fn x end\n"),
    row(Code::B0006, "@x = 1\n"),
    row(Code::B0006, "x = 1.2.3\n"),
    row(Code::B0006, "x = 1e999\n"),
    row(Code::B0006, "x = :\n"),
    row(Code::B0006, "x = %q[a]\n"),
    row(Code::B0006, "for x in xs\n  x\nend\n"),
    row(Code::B0006, "while a\n  b\nend\n"),
    row(Code::B0006, "import foo\n"),
    row(Code::B0006, "else\n"),
    row(Code::B0006, "when 1\n"),
    row(Code::B0006, "nil = 1\n"),
    row(Code::B0006, "x = if\n"),
    row(Code::B0006, "@proof :tested\n"),
    row(Code::B0006, "@proof \"x\"\ndef f()\n  1\nend\n"),
    row(Code::B0006, "@proof :tested, 1\ndef f()\n  1\nend\n"),
    row(Code::B0006, "@proof :tested\nx = 1\n"),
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
    row(Code::B0006, "x = 1.0e999999\n"),
    row(Code::B0006, "@doc \"\"\"\nx \"\"\"y\"\"\"\n\"\"\"\ndef f()\n  1\nend\n"),
    row(Code::B0006, "@doc '''\nx\n'''\ndef f()\n  1\nend\n"),
    row(Code::B0006, "@doc \"\"\"\nf is one.\n\n    f( #=> 1\n\"\"\"\ndef f()\n  1\nend\n"),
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
            failures.push(format!("B0006 nested: {}", why.chars().take(200).collect::<String>()));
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

struct Place {
    at: String,
    said: Option<String>,
    shown: String,
}

fn literal(text: &str) -> Option<String> {
    let mut deep = 0_i32;
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '(' => deep += 1,
            ')' => {
                deep -= 1;
                if deep == 0 {
                    return None;
                }
            }
            '"' => {
                let mut out = String::new();
                let mut rest = text[i + 1..].chars();
                loop {
                    match rest.next()? {
                        '"' => return Some(out),
                        '\\' => match rest.next()? {
                            '\n' => {
                                let left = rest.as_str().trim_start();
                                rest = left.chars();
                            }
                            'n' => out.push('\n'),
                            c => out.push(c),
                        },
                        c => out.push(c),
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn places_in(path: &Path, makers: &[&str], out: &mut Vec<Place>) {
    if path.is_dir() {
        let mut files: Vec<_> = std::fs::read_dir(path)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
            .map(|e| e.expect("a directory entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "rs"))
            .collect();
        files.sort();
        for f in files {
            places_in(&f, makers, out);
        }
        return;
    }
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let code = text
        .split("#[cfg(test)]\nmod ")
        .next()
        .unwrap_or_default();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    for maker in makers {
        for (i, _) in code.match_indices(maker) {
            let before = code[..i].chars().next_back().unwrap_or(' ');
            let line = code[..i].lines().last().unwrap_or("").trim_start();
            if before.is_alphanumeric() || before == '_' || line.starts_with("//") || line.ends_with("fn ") {
                continue;
            }
            let from = &code[i + maker.find('(').unwrap_or(0)..];
            out.push(Place {
                at: format!("{name}:{}", code[..i].matches('\n').count() + 1),
                said: literal(from),
                shown: from.chars().take(80).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" "),
            });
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
    for (path, makers) in SOURCES {
        places_in(&crates.join(path), makers, &mut places);
    }
    assert!(places.len() > PLACES, "only {} places read", places.len());
    let mut raised = BTreeSet::new();
    for r in witnesses() {
        let world = World::of(&r);
        for src in [Some(r.witness), r.fixes].into_iter().flatten() {
            raised.extend(all_diagnostics(src, &world).into_iter().map(|d| d.message));
        }
    }
    let bare = World::of(Code::B0006.rule());
    for src in too_deep() {
        raised.extend(all_diagnostics(&src, &bare).into_iter().map(|d| d.message));
    }
    let missing: Vec<String> = places
        .iter()
        .filter(|p| match &p.said {
            Some(said) => {
                !NO_FIX.iter().any(|(m, _)| m == said)
                    && !raised.iter().any(|m| makes(said, m))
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
