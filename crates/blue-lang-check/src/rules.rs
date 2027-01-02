//! The rule registry: every diagnostic blue's check stage can produce, in one
//! table.
//!
//! **An architecture rule is a pipeline error, and lint is a view over it.**
//! Each row is a rule the check stage enforces. `blue run`, `blue test`,
//! `blue check` and every bidama build pass through that stage, so an
//! error-severity rule is a program that cannot run or build, never an optional
//! report. `blue explain CODE` prints a row; a future `blue lint` lists and
//! fixes over these same rows rather than keeping a second checker.
//!
//! A row carries:
//!
//! | field | what it is |
//! |---|---|
//! | `code` | the stable identifier, `B` + four digits. Never reused, never renumbered |
//! | `slug` | a kebab-case name for the same rule, for prose and `--format json` readers |
//! | `severity` | `Error` blocks the pipeline; `Warning` is reported and does not |
//! | `law` | the rule in one line |
//! | `explanation` | what `blue explain` prints: why the rule exists and how to comply |
//! | `witness` | a blue program that violates the rule, and nothing else |
//! | `imports` | bidamas the witness `use`s, as `(name, source)`, when the rule needs more than one file |
//! | `fix` | whether the rule offers a machine-applicable fix |
//! | `waivable` | whether `# waive CODE:` may silence it. Only a rule whose violating program still has exactly one meaning is waivable: a waiver silences a check and must never change what a program means |
//! | `ratchet` | `None` for a rule that has always held. `Some(n)` for a rule the corpus is being brought to: it is computed on every program, and reported (so enforced) only once `n` is 0; until then the census (`blue census`, `checks.namespace-census`) fails unless the corpus measures exactly `n` |
//!
//! **The ratchet is how a rule becomes an error without a switch.** A rule
//! enters the pipeline in the commit where its measured count reaches zero
//! and its row becomes `Some(0)`; nothing else activates it. Every change to
//! the count is a reviewed edit of the number. That it only goes down is
//! review-caught, not unrepresentable.
//!
//! **The witness is the red run, kept.** `every_rule_fires_on_its_witness`
//! (in `blue-lang-runtime`, where the whole check stage exists) runs each
//! witness through the pipeline and fails unless exactly that code comes out,
//! so a row cannot be added without a program that proves it can fire, and a
//! rule whose implementation stops firing turns its own row red.
//!
//! Adding a rule is one row in [`rules!`]. The macro generates [`Code`], its
//! `ALL` list and [`RULES`] from the same row, so a code without an
//! explanation, a severity, a witness or a fix does not compile: [`FixKind`]
//! has no word for a rule that cannot repair what it reports.

use std::fmt;

/// How much a diagnostic stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// The program is rejected: it does not run, test or build.
    Error,
    /// Reported; the program still runs.
    Warning,
}

impl Severity {
    /// The lowercase word, as `--format json` and the text output spell it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Whether a rule can repair what it reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixKind {
    /// Suggestions only (`maybe-incorrect`); `blue check --fix` applies one
    /// when a proof on the file holds, and lists the rest.
    Suggested,
    /// A fix that preserves meaning, which `blue check --fix` applies.
    Machine,
}

/// One row of the registry.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub code: Code,
    pub slug: &'static str,
    pub severity: Severity,
    pub law: &'static str,
    pub explanation: &'static str,
    pub witness: &'static str,
    pub imports: &'static [(&'static str, &'static str)],
    pub fix: FixKind,
    pub waivable: bool,
    pub ratchet: Option<u32>,
    pub frontend: Option<&'static str>,
    /// The bidama the witness is the source of, when the rule judges a
    /// bidama's own file (the documentation rules): the witness is checked as
    /// `<package>.b` of that bidama.
    pub package: Option<&'static str>,
    /// A program the machine-applicable fix a `Suggested` rule carries for
    /// part of its class repairs: `blue check --fix` applies it, and the
    /// rule no longer fires on the result.
    pub fixes: Option<&'static str>,
    /// The entry's role in its project when the rule judges one
    /// (`generator`, `service`, `binding`), or `kept` for a program a repository
    /// holds: the witness is checked as that program.
    pub role: Option<&'static str>,
    /// The Bluefile the witness stands beside, when the rule judges a row of
    /// one or the lock it derives: the fix may edit it, and `blue explain`
    /// shows it with the witness.
    pub bluefile: Option<&'static str>,
}

impl Rule {
    /// Is the rule enforced — reported by the check stage, so a violation
    /// cannot run or build? Always, once its census has reached zero.
    #[must_use]
    pub const fn active(&self) -> bool {
        match self.ratchet {
            None | Some(0) => true,
            Some(_) => false,
        }
    }
}

/// A row's `waivable`, `true` when unstated: the pre-namespace rules are.
macro_rules! waivable {
    () => {
        true
    };
    ($w:literal) => {
        $w
    };
}

/// A row's `ratchet`, `None` when unstated.
macro_rules! ratchet {
    () => {
        None
    };
    ($r:expr) => {
        Some($r)
    };
}

macro_rules! frontend {
    () => {
        None
    };
    ($t:literal) => {
        Some($t)
    };
}

macro_rules! package {
    () => {
        None
    };
    ($t:literal) => {
        Some($t)
    };
}

macro_rules! role {
    () => {
        None
    };
    ($t:literal) => {
        Some($t)
    };
}

macro_rules! bluefile {
    () => {
        None
    };
    ($t:literal) => {
        Some($t)
    };
}

macro_rules! fixes {
    () => {
        None
    };
    ($t:literal) => {
        Some($t)
    };
}

/// Build [`Code`], `Code::ALL` and [`RULES`] from one list of rows.
macro_rules! rules {
    ($(
        $code:ident {
            slug: $slug:literal,
            severity: $sev:ident,
            fix: $fix:ident,
            law: $law:literal,
            witness: $witness:literal,
            $(imports: [$(($pkg:literal, $src:literal)),* $(,)?],)?
            $(waivable: $waivable:literal,)?
            $(ratchet: $ratchet:expr,)?
            $(frontend: $frontend:literal,)?
            $(package: $package:literal,)?
            $(fixes: $fixes:literal,)?
            $(role: $role:literal,)?
            $(bluefile: $bluefile:literal,)?
            explanation: $expl:literal $(,)?
        }
    )*) => {
        /// A stable diagnostic code. See [`RULES`] for what each one means.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Code { $($code),* }

        impl Code {
            /// Every code, in registry order.
            pub const ALL: &'static [Code] = &[$(Code::$code),*];

            /// The code as written: `B0001`.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self { $(Code::$code => stringify!($code)),* }
            }
        }

        /// The registry, in code order.
        pub const RULES: &[Rule] = &[$(
            Rule {
                code: Code::$code,
                slug: $slug,
                severity: Severity::$sev,
                law: $law,
                explanation: $expl,
                witness: $witness,
                imports: &[$($(($pkg, $src)),*)?],
                fix: FixKind::$fix,
                waivable: waivable!($($waivable)?),
                ratchet: ratchet!($($ratchet)?),
                frontend: frontend!($($frontend)?),
                package: package!($($package)?),
                fixes: fixes!($($fixes)?),
                role: role!($($role)?),
                bluefile: bluefile!($($bluefile)?),
            }
        ),*];
    };
}

rules! {
    B0001 {
        slug: "unbound-name",
        severity: Error,
        fix: Suggested,
        law: "every name a program uses is bound: a local, a parameter, a definition, an imported bidama's definition, or a builtin",
        witness: "def f(xs)\n  lenght(xs)\nend\n",
        explanation: "\
A name is resolved against the scopes in front of it, innermost first: the
enclosing function's locals and parameters, then the file's own definitions,
then every imported bidama's definitions, then blue's builtins, macros and
special forms. A name found in none of them is unbound.

The check runs on every path through the program, including functions that
never run, so a typo in an error branch is reported before the branch is
taken. The suggestions are the in-scope names nearest by edit distance; each
names the scope it comes from. They are suggestions, not fixes: the nearest
name is not always the one you meant.

To comply, correct the spelling, bind the name, or `use` the bidama that
defines it.",
    }
    B0002 {
        slug: "unused-binding",
        severity: Warning,
        fix: Machine,
        law: "a local binding is read at least once, or its name starts with `_`",
        witness: "def f(x)\n  y = x + 1\n  x\nend\n",
        explanation: "\
A parameter, an assignment inside a function, or a binding introduced by a
`case`, which nothing reads. It is a warning, not an error: an unused binding
does not change what a program computes.

The fix renames the binding to `_name`, which says the value is deliberately
ignored and silences the warning. The fix is machine-applicable because no
reference reads the old name, so renaming the binder changes nothing else.
Deleting the binding instead is not offered, because its value may have side
effects.",
    }
    B0003 {
        slug: "return-type-mismatch",
        severity: Error,
        fix: Suggested,
        law: "a typed definition's body produces the type its signature declares",
        witness: "def f(a: Int) -> Str\n  a + 1\nend\n",
        explanation: "\
A `def` with a return annotation (`-> Str`) promises a value of that type. The
body's type is inferred from literals (a list literal is `List(T)`, a map
literal `Map(K, V)`), operators, annotated parameters, a record's constructor
and its typed fields, calls to other typed definitions, builtins whose result
is declared, and local bindings, which take the type of their value. A
signature names `Int`, `Float`, `Str`, `Bool`, `Sym`, `Nil`, `List(T)`,
`Map(K, V)`, `dyn`, or a record or union the program declares. A binding assigned in a branch,
a loop or a function, or bound twice with two types, is `dyn`; so is an `if`
whose branches disagree. `dyn` is compatible with everything. The diagnostic
points at the body, which is the part that disagrees.

To comply, change the body or the annotation. Removing the annotation removes
the check: untyped code is not analysed at all.",
    }
    B0004 {
        slug: "operand-type-mismatch",
        severity: Error,
        fix: Suggested,
        law: "an operator inside a typed definition receives operands of the type it takes",
        witness: "def f(s: Str) -> Int\n  s + 1\nend\n",
        explanation: "\
Arithmetic operators take `Int`, comparisons `<` `<=` `>` `>=` take `Int`, and
`and` `or` take `Bool`. Inside a typed definition an operand whose type is
known and different is reported at the operand itself.",
    }
    B0005 {
        slug: "argument-type-mismatch",
        severity: Error,
        fix: Suggested,
        law: "a call to a typed definition passes arguments of the declared parameter types",
        witness: "def add(a: Int, b: Int) -> Int\n  a + b\nend\n\ndef g() -> Int\n  add(1, \"two\")\nend\n",
        explanation: "\
A call to a definition whose parameters are annotated has each argument
checked against its parameter. An argument whose type is unknown (`dyn`) is
not an error: it becomes a seam, a runtime check at that point, which
`blue check` lists.

The call is checked where it is written, typed or not. In an untyped `def` or
at the top level of a file, an argument whose type is known at the call (a
literal, a list or map literal, a record built there, a call to a typed
definition or to a builtin whose result is declared) is checked against the
parameter; an argument whose type is not known there is left alone. A
parameter typed with a union takes any of its records, and one typed `Map`
takes a record.",
    }
    B0006 {
        slug: "syntax-error",
        severity: Error,
        fix: Suggested,
        law: "a file parses",
        witness: "def f(\n",
        waivable: false,
        explanation: "\
The parser could not read the file. The position is where it stopped, which is
at or after the mistake. Blue has no command calls (`f x`; write `f(x)`), no
blocks (`do |x|`; pass a function, `(x) -> x * 2`) and no keyword arguments
(`f(a: 1)`; pass a map, `f({a: 1})`).",
    }
    B0007 {
        slug: "malformed-waiver",
        severity: Error,
        fix: Suggested,
        law: "a waiver names a known, waivable code, gives a reason, and holds until a day not yet past: `@waive B0002, \"<reason>\"`",
        witness: "# waive B0001\ndef f()\n  1\nend\n",
        waivable: false,
        explanation: "\
A waiver is an `@waive` attribute directly above a top-level definition,
above its `@doc` when it has one:

    @waive B0002, \"the parameter is part of a callback's fixed shape\"
    def on_event(event, ctx)
      ...

It suppresses that one code inside that one definition, and nothing else.
There is no file-wide or global waiver. A waiver must name a code from the
registry (`blue explain --list`) and give a reason; one that does not is
itself an error, because a waiver nobody can read is a silent exception. A
third argument, `\"2027-01-31\"`, is the last day it holds (UTC); a waiver
whose day has passed, or whose day is not `YYYY-MM-DD`, is this error and
suppresses nothing. The comment `# waive B0002: reason` is read the same way
for one window (ROADMAP R26).",
    }
    B0008 {
        slug: "unused-waiver",
        severity: Error,
        fix: Suggested,
        law: "a waiver suppresses at least one diagnostic",
        witness: "# waive B0001: nothing here is unbound\ndef f()\n  1\nend\n",
        explanation: "\
A waiver whose definition no longer produces the waived code. Delete it: a
stale waiver would silently cover the next real violation of that rule, so
it is an error, not a note.",
    }
    B0009 {
        slug: "ambiguous-name",
        severity: Error,
        fix: Suggested,
        law: "a name resolves to one definition: no two namespaces in the same resolution tier define it",
        witness: "use(\"kagi_a\", [:kagi])\nuse(\"kagi_b\", [:kagi])\n\nkagi\n",
        imports: [
            ("kagi_a", "def kagi()\n  1\nend\n"),
            ("kagi_b", "def kagi()\n  2\nend\n"),
        ],
        waivable: false,
        explanation: "\
A bare name resolves by tier: a local, then the file's (or bidama's) own
definitions, then the names its `use` forms list, then builtins. The first
tier holding the name wins. When two namespaces in one tier both hold it —
two `use` forms that each list `kagi` — nothing in the program says which is
meant, and load order never picks one. A qualifier that fits two imported
levels is the same fault.

To comply, list the name from one `use` and write the other by its full path,
`use(\"kagi_a\", [:kagi])` and `kagi_b::kagi`, and write a qualifier by its full
path. Two bidamas may define one name: only a file that reaches both by one
spelling is ambiguous.",
    }
    B0010 {
        slug: "qualifier-not-imported",
        severity: Error,
        fix: Machine,
        law: "a qualified name's level is one the file `use`s or one below it: `retsu::first` needs `use(\"retsu\")`",
        witness: "def f(xs)\n  retsu::first(xs)\nend\n",
        imports: [("retsu", "def first(xs)\n  xs[0]\nend\n")],
        waivable: false,
        explanation: "\
`retsu::first` names the definition `first` of the bidama `retsu`, exactly.
The qualifier must be a bidama the file declares with `use(\"retsu\")`
(and, inside a bidama, `needs(\"retsu\", …)` in its Bluefile): a file
reaches only what it says it depends on, so no reference can work by the
accident of some other file having loaded the package.

A bidama may be a tree. `use(\"thing/sub\")` reaches that level and everything
below it, each by its full path: `thing::sub::waka::x`. A shorter tail that
starts no lower than the first step below the import, `sub::waka::x` or
`waka::x`, is the same name written another way, and B0076 writes the full
path. A tail that starts lower, `deep::x` for `thing::sub::waka::deep::x`,
reaches nothing, which is this rule: its help writes the full path, and
`blue check --fix` writes it when exactly one level the tail fits defines
the name.

To comply, add the `use` — or, if a builtin was meant, write `blue::first`.
In a script whose program has loaded the bidama, `blue check --fix` adds
`use(\"retsu\")` for you; inside a bidama the Bluefile's `needs` is yours to
write.",
    }
    B0011 {
        slug: "no-such-definition",
        severity: Error,
        fix: Suggested,
        law: "a qualified name, or a name a `use` lists, is a definition of that level",
        witness: "use(\"kagi_a\")\n\nkagi_a::kagj()\n",
        imports: [("kagi_a", "def kagi()\n  1\nend\n")],
        waivable: false,
        explanation: "\
`kazu::first(xs)` says the definition is kazu's. When kazu defines no
`first`, that is a mistake in the program, not something to fall back from:
the qualifier is exact, and nothing else is consulted. The same holds for
`use(\"kazu\", [:first])`, which lists `first` as kazu's.

The help names the bidama that does define it, if one is loaded, and the
nearest names the qualified bidama has. On a bidama with levels it also says
what the level defines and which levels sit below it, and `thing::sub` written
as a value is told it names a level. `blue::name` names a builtin, and
is checked against the interpreter's own names.",
    }
    B0012 {
        slug: "implicit-reference",
        severity: Error,
        fix: Machine,
        law: "a bare name that is another bidama's definition is one the file lists: `use(\"retsu\", [:first])`, or written `retsu::first`",
        witness: "use(\"kagi_a\")\n\nkagi\n",
        imports: [("kagi_a", "def kagi()\n  1\nend\n")],
        waivable: false,
        ratchet: 0,
        explanation: "\
Each bidama is a namespace: a bare name binds to the file's own
definitions, then the names its `use` forms list, then builtins. Under the
flat runtime before 2026-09-29, a bare `first` reached retsu's `first` from
any file that something loaded retsu into. This rule finds the references
whose meaning that change moves:

- a bare name another bidama defines that binds to nothing here (it was
  reached only through a load), always;
- a bare name that binds to a builtin, only when the defining bidama lists
  it as flat-era, `legacy_names(\"0.1.0\", [:first])`, and its version is
  inside that window. A definition not listed never changes an importer's
  bare call: the builtin answers, and nothing is refused.

The fix writes `retsu::first` when the file already `use`s retsu. When it does
not, and the file is a script, `blue check --fix` adds one `use(\"retsu\",
%i[first last])` listing every name the file reaches that way. Otherwise
add `use(\"retsu\", [:first])` (and, inside a bidama, `needs(\"retsu\", …)`
to its Bluefile). `blue migrate` makes every reference in a file explicit at
once, and proves the program's meaning unchanged.",
    }
    B0013 {
        slug: "prefixed-definition",
        severity: Error,
        fix: Suggested,
        law: "a bidama's definition does not spell its bidama: `def parse` in `moji`, never `def moji_parse`",
        witness: "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi_x #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi_x is one.\n\n    kagi_x #=> 1\n\"\"\"\ndef kagi_x()\n  1\nend\n\ntest \"kagi_x\"\n  assert kagi_x == 1\nend\n",
        ratchet: 0,
        package: "kagi",
        explanation: "\
The bidama is the namespace: callers write `moji::parse`, so `moji_parse`
says the package twice. The prefix was how blue's single namespace kept two
packages from colliding; with per-bidama namespaces it only makes names
longer.

To comply, strip the prefix and rewrite every caller (`blue migrate`). A
name that cannot lose its prefix (the stripped name is a reserved word or a
builtin the package itself uses) keeps it under a waiver saying so.",
    }
    B0014 {
        slug: "mangled-namespace",
        severity: Error,
        fix: Suggested,
        law: "a bidama does not prefix nine in ten of its definitions with one short `x_`",
        witness: "@moduledoc \"\"\"\nmangled holds eight values.\n\n    mg_a #=> 1\n\"\"\"\n\n@doc \"\"\"\nmg_a is one.\n\n    mg_a #=> 1\n\"\"\"\ndef mg_a()\n  1\nend\n\n@doc \"\"\"\nmg_b is one.\n\n    mg_b #=> 1\n\"\"\"\ndef mg_b()\n  1\nend\n\n@doc \"\"\"\nmg_c is one.\n\n    mg_c #=> 1\n\"\"\"\ndef mg_c()\n  1\nend\n\n@doc \"\"\"\nmg_d is one.\n\n    mg_d #=> 1\n\"\"\"\ndef mg_d()\n  1\nend\n\n@doc \"\"\"\nmg_e is one.\n\n    mg_e #=> 1\n\"\"\"\ndef mg_e()\n  1\nend\n\n@doc \"\"\"\nmg_f is one.\n\n    mg_f #=> 1\n\"\"\"\ndef mg_f()\n  1\nend\n\n@doc \"\"\"\nmg_g is one.\n\n    mg_g #=> 1\n\"\"\"\ndef mg_g()\n  1\nend\n\n@doc \"\"\"\nmg_h is one.\n\n    mg_h #=> 1\n\"\"\"\ndef mg_h()\n  1\nend\n",
        ratchet: 0,
        package: "mangled",
        explanation: "\
A bidama whose definitions are nearly all `q_…`, `lc_…` or `kj_…` has
built a namespace by hand, which per-bidama namespaces make unnecessary:
`kueri::join` rather than `q_join`. The threshold (eight or more
definitions, 90% sharing one prefix of one to four letters) is calibrated on
blue's own distribution, where it finds exactly the 13 hand-prefixed
bidamas; the next highest share is 60%.

To comply, strip the prefix with `blue migrate` and declare the old
spelling with `legacy_names`, so callers keep working while they move.",
    }
    B0015 {
        slug: "non-canonical-import",
        severity: Error,
        fix: Machine,
        law: "a file's `use` forms come first, one per package, sorted by package, each list sorted",
        witness: "use(\"kagi_b\")\nuse(\"kagi_a\")\n\nkagi_a::kagi\nkagi_b::kagi\n",
        imports: [
            ("kagi_a", "def kagi()\n  1\nend\n"),
            ("kagi_b", "def kagi()\n  2\nend\n"),
        ],
        ratchet: 0,
        explanation: "\
Once names are qualified or listed, where a `use` sits in a file no longer
changes what the file means, so there is one way to write the imports: every
`use` before the first other form, at most one per package, sorted by
package, and each list of names sorted without repeats. `use(\"x\", [])`
lists nothing and is written `use(\"x\")`.

Sorting a list is a machine-applicable fix, and so is sorting the `use` forms
by package when they all sit before the file's other forms and name each
package once: the forms swap places and nothing else moves. Merging two `use`
forms of one package, and moving a `use` up past a definition, are left to the
author.",
    }
    B0016 {
        slug: "unused-import",
        severity: Error,
        fix: Suggested,
        law: "every `use` is reached by something in the file, and every name it lists is read",
        witness: "use(\"kagi_a\")\n\n1\n",
        imports: [("kagi_a", "def kagi()\n  1\nend\n")],
        ratchet: 0,
        explanation: "\
A `use` nothing in the file reaches, or a listed name the file never reads,
is a dependency the program does not have. Remove it. Inside a bidama,
remove the matching `needs` from its Bluefile too (B0019 says so).

A facade that exists to depend on other packages says so with a waiver.",
    }
    B0017 {
        slug: "duplicate-definition",
        severity: Error,
        fix: Suggested,
        law: "a namespace defines a function or macro once",
        witness: "def f()\n  1\nend\n\ndef f()\n  2\nend\n",
        waivable: false,
        ratchet: 0,
        explanation: "\
Two `def f` in one namespace: the one evaluated last silently replaces the
other, so the program means whichever the author did not look at. Rename
one. A value may be rebound at the top level (`total = total + 1` in a
script); a function is defined once.",
    }
    B0018 {
        slug: "redundant-qualifier",
        severity: Error,
        fix: Machine,
        law: "a qualifier changes what its name means: not a bidama's own definition, not a listed name, not a builtin already reached bare",
        witness: "blue::length([1])\n",
        waivable: false,
        ratchet: 0,
        explanation: "\
`moji::split` inside moji, `retsu::first` in a file that lists `first` from
retsu, and `blue::length` where nothing else defines `length` all mean
exactly their bare name. One way to write a thing: the fix strips the
qualifier.",
    }
    B0019 {
        slug: "needs-mismatch",
        severity: Error,
        fix: Machine,
        law: "the bidamas a bidama `use`s are exactly the `needs` its Bluefile.lock records",
        witness: "@moduledoc \"\"\"\nkagi_b holds the key.\n\n    kagi #=> 1\n\"\"\"\n\nuse(\"kagi_a\")\n\n@doc \"\"\"\nkagi is the key of kagi_a.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  kagi_a::kagi\nend\n",
        imports: [("kagi_a", "def kagi()\n  1\nend\n")],
        waivable: false,
        ratchet: 0,
        package: "kagi_b",
        bluefile: "package(\"kagi_b\", \"0.1.1\")\n",
        explanation: "\
The lock's `needs` is what nix builds a bidama against; `use` is what its
code reaches. `blue lock DIR` derives the lock's `needs` from the bidama's
`use` forms: a Bluefile `needs` row only narrows a used package's range, and
a used package with no row takes the caret of the version the load path
resolves. So
this fires when a `use` changed after the last lock (or, with no lock, when
the Bluefile's rows disagree with the `use` forms). A `use` with no locked
`needs` compiles here and fails in the sandbox, where the package is absent.
`blue check --fix FILE` deletes any row naming an unused package and
relocks.",
    }
    B0020 {
        slug: "package-as-value",
        severity: Error,
        fix: Suggested,
        law: "a bidama's name is written as a qualifier, `retsu::first(xs)`, never as a value",
        witness: "use(\"kagi_a\")\n\nkagi_a::kagi + kagi_a / 2\n",
        imports: [("kagi_a", "def kagi()\n  1\nend\n")],
        waivable: false,
        ratchet: 0,
        explanation: "\
`retsu.first(xs)` is read as `first(retsu, xs)` (B0028), a call passing a
value named `retsu`, and `retsu / first` is a division; neither names retsu's
`first`. blue qualifies with `::`: `retsu::first(xs)`.",
    }
    B0021 {
        slug: "legacy-name",
        severity: Error,
        fix: Machine,
        law: "a renamed or moved definition is called by its new name; the old name is a bridge that closes at the next minor version",
        witness: "use(\"lg\")\n\nlg::lg_hours\n",
        imports: [("lg", "legacy_names(\"0.1.1\", \"lg\")\n\ndef hours()\n  1\nend\n")],
        waivable: false,
        ratchet: 0,
        explanation: "\
A bidama that stripped its hand-made prefix (`lc_hours` became `hours`)
declares the old spelling with `legacy_names(\"0.1.1\", \"lc\")`, so a caller
written against the old name still resolves — to the same definition, the
one `isshou::raifusaikuru::hours` names — while the bridge is open: from `since` to
the next minor version.

A reference through the bridge is this rule. Its severity is derived, never
configured: an ERROR inside the distribution the bidama ships in (the
bidama's own repository can never depend on its bridge), a WARNING for any
other caller while the window is open. Once the window closes the old name
resolves to nothing, and the unbound-name diagnostic carries the same
machine-applicable fix, read from the ledger the declaration keeps.

A definition MOVED to another bidama — a twin given one home rather than
copied — is declared the same way, by the bidama it left:
`legacy_names(\"0.1.2\", [%w[opt deeta::get_or]])`. `suugaku::kinji::opt`
then resolves to `deeta::get_or` over the same window and under the same
severity, and the fix writes the new home qualified, adding the `use` the
file lacks.",
    }
    B0022 {
        slug: "legacy-misuse",
        severity: Error,
        fix: Suggested,
        law: "a `legacy_names` declaration is one of each form per bidama, dates from a version the bidama has reached, names no name twice, and moves a name only to a definition a loaded bidama holds",
        witness: "@moduledoc \"\"\"\nlg holds the hours.\n\n    hours #=> 1\n\"\"\"\n\nlegacy_names(\"9.0.0\", \"lg\")\n\n@doc \"\"\"\nhours is one.\n\n    hours #=> 1\n\"\"\"\ndef hours()\n  1\nend\n",
        waivable: false,
        ratchet: 0,
        package: "lg",
        explanation: "\
`legacy_names` is the rename ledger: from version `since` every definition
`x` is also `prefix_x`, and a definition that kept its prefix is also its
stripped name. It must sit in a bidama, once; `since` must be a version the
bidama's Bluefile has reached (dating a rename in the future would open no
window, and re-dating it to reopen one is a one-line change a reviewer
sees); and an old or stripped name must not also be defined, which would
give two definitions one name. A moves declaration names each old name
once, the old name is no longer defined, and each new home is a bidama the
declaring one needs and a name that home defines.",
    }
    B0023 {
        slug: "bare-nullary-call",
        severity: Error,
        fix: Machine,
        law: "a call to a function that takes no parameters is written bare: `now_ms`, never `now_ms()`",
        witness: "def f()\n  1\nend\n\nf()\n",
        waivable: false,
        explanation: "\
A name that resolves to a definition or builtin with exactly zero parameters
(`def f()`, `now_ms`, `argv`) is CALLED where it is written bare, so `f` and
`f()` are one tree once resolved, and blue writes the one spelling: `f`. The
fix drops the parentheses, and `blue fmt --write` applies it to every call in
a file, interpolations included.

The rule follows resolution, never spelling. A local, a parameter or a
pattern binding named `f` is a value; a function with one or more parameters,
optional ones or a rest parameter is a value when bare and keeps `f(x)`; a
name inside a macro call's arguments or a quoted template is syntax and is
left as written. To pass a zero-parameter function itself, write
`() -> f`.

Reported for the file being compiled only: an imported package spelled the
older way means the same program, and its own build is where it is held to
the one spelling.",
    }
    B0024 {
        slug: "layout",
        severity: Error,
        fix: Machine,
        law: "a file is laid out as `blue fmt` writes it: indentation, line breaks at 80 columns, blank lines and parentheses",
        witness: "x   =   1\n",
        waivable: false,
        explanation: "\
blue has one layout, chosen for a person reading the file cold: two-space
indentation, a line broken at 80 columns after an operator or between
arguments, one blank line around a form that spans lines, parentheses only
where precedence needs them, and a call whose one argument is a literal kept
on its line. There is no option, so a file that differs from it is not yet
blue source.

A script's line 1 has one spelling too: each capability gets its own
`--allow`, in snake case, the grammar `blue` reads on its command line:
`--allow filesystem --allow process`, never `--allow filesystem,process`.
A word from `#` on is a comment, as `env -S` reads it, and is kept as
written.

`blue run`, `blue profile` and `blue trace` format a writable entry in place
and say so, and `blue test` and `blue bundle` refuse it naming `blue fmt
--write`; `BLUE_LAYOUT=judge` or `BLUE_LAYOUT=rewrite` overrides either.
`blue check` reports it and writes nothing, and `blue check --fix` writes it.
A read-only file is never written: a door that would format it refuses it,
naming the rule. The more specific spelling rules (B0025 to B0035, B0042,
B0046, B0047) are reported instead when one of them explains the difference.",
    }
    B0025 {
        slug: "logical-words",
        severity: Error,
        fix: Machine,
        law: "logic is written in words: `a and b`, `a or b`, `not x`, never `&&`, `||`, `!`",
        witness: "ready = true\nready && ready\n",
        waivable: false,
        explanation: "\
A reader who has never seen blue reads `if ready and not failed` aloud
without a lookup; `if ready && !failed` needs one, and `!` disappears beside
a name. Both spellings build the same tree, `(and ready (not failed))`, so
blue reads `&&`, `||`, `!` (and `∧`, `∨`, `¬`) and writes the words.

`and` and `or` bind as `&&` and `||` did; `not` binds tightly, as `!` did, so
`not ready and done` negates `ready` alone, never `ready and done`. A
negation that is an operand of a comparison or arithmetic is written in
parentheses, `(not a) == b`, so it can never be read the other way.",
    }
    B0026 {
        slug: "unless",
        severity: Error,
        fix: Machine,
        law: "a negated condition is written `if not c`, never `unless c`",
        witness: "done = false\nunless done\n  1\nend\n",
        waivable: false,
        explanation: "\
`unless c` is read as `if not c`: the same tree. `if not c` keeps one
conditional keyword, reads naturally with `else` and `elsif` where `unless …
else` reads backwards, and needs no second word to learn.",
    }
    B0027 {
        slug: "elsif",
        severity: Error,
        fix: Machine,
        law: "an `else` whose whole body is an `if` is written `elsif`",
        witness: "a = 1\nif a == 1\n  1\nelse\n  if a == 2\n    2\n  end\nend\n",
        waivable: false,
        explanation: "\
`else` holding only an `if … end` and `elsif` are one tree. `elsif` keeps
the chain flat, one `end` for the whole chain and every branch at the same
indentation. A comment beside the inner `if` keeps the nested spelling,
since `elsif` would leave the comment no line.",
    }
    B0028 {
        slug: "call-form",
        severity: Error,
        fix: Machine,
        law: "a call is written `f(x, y)`: `x |> f(y)` is rewritten to it, and `x.f(y)` is refused because it reads two ways",
        witness: "xs = [1]\nxs |> count\n",
        waivable: false,
        explanation: "\
`x |> f(y)` and `f(x, y)` are one tree, `(f x y)`. blue writes the call
form: the function is named first, as a reader looks for it, and a
recursive call reads forwards.

`x.name` reads the field `name`, so `x.f(y)` reads two ways: the call
`f(x, y)`, or a call of the function the field `f` holds, `(x.f)(y)`. The
parser refuses it in every door (check, run, a session, a dependency) and
names both. Only the author knows which one was meant, so the fix, `f(x, y)`,
is a suggestion; write `(x.f)(y)` for the other. Once the refusal has held, `x.f(y)`
will mean `(x.f)(y)` (ROADMAP R27).",
    }
    B0029 {
        slug: "keyword-key",
        severity: Error,
        fix: Machine,
        law: "a map key that is a keyword is written `name: value`, never `:name => value`",
        witness: "{:a => 1}\n",
        waivable: false,
        explanation: "\
`{a: 1}` and `{:a => 1}` are one tree. The label form is shorter and reads
as a record's field; `=>` stays where it is the only spelling of the key: a
string, a number, or an expression.",
    }
    B0030 {
        slug: "parameter-list",
        severity: Error,
        fix: Machine,
        law: "a definition and a lambda write their parameter list, even an empty one: `def f()`, `() -> …`, `fn() … end`",
        witness: "def f\n  1\nend\n\nf\n",
        waivable: false,
        explanation: "\
`def f` and `def f()` are one tree. The parentheses say, where the function
is defined, that it takes nothing; the call is then written bare (B0023).",
    }
    B0031 {
        slug: "operator-spelling",
        severity: Error,
        fix: Machine,
        law: "an operator or literal is written as itself, never as the call it lowers to or a typographic alias",
        witness: "not(true)\n",
        waivable: false,
        explanation: "\
`not(x)`, `and(a, b)`, `mod(a, b)`, `equal?(a, b)`, `list(1, 2)`,
`define(x, 1)` and `0 - x` build the trees `not x`, `a and b`, `a % b`,
`a == b`, `[1, 2]`, `x = 1` and `-x` build; `≠ ≤ ≥ × ÷ − ≡` are read as
`!= <= >= * / - ==`. blue writes the operator, the literal, and the ASCII
spelling a reader can type.",
    }
    B0032 {
        slug: "trailing-comma",
        severity: Error,
        fix: Machine,
        law: "no comma before a closing bracket",
        witness: "[1, 2,]\n",
        waivable: false,
        explanation: "\
A trailing comma is read and dropped: a broken list already puts each
element on its own line, so the comma adds nothing a reader needs.",
    }
    B0033 {
        slug: "literal-spelling",
        severity: Error,
        fix: Machine,
        law: "a literal is written as `blue fmt` writes its value: digits of six or more grouped `1_000_000`, an invisible character escaped `\\u{1b}`",
        witness: "1000000\n",
        waivable: false,
        explanation: "\
A number is one value however it is spelled, so it has one spelling: an
integer of six or more digits is grouped in threes (`1_000_000`), a shorter
one is not (`65535`), and a float is written as its shortest exact decimal.
A string is written with its characters, except that a quote, a backslash,
a control character, a zero-width or bidirectional mark and a no-break space
are escaped: a character a reader cannot see must not hide in source.",
    }
    B0034 {
        slug: "negated-comparison",
        severity: Error,
        fix: Machine,
        law: "a negated equality is written with the other operator: `a != b`, never `not (a == b)`",
        witness: "a = 1\nnot (a == 2)\n",
        waivable: false,
        explanation: "\
`a != b` is exactly `not (a == b)` (okite D0002), so blue reads the negation
and writes the operator: one comparison, no parentheses. `not (a != b)` is
written `a == b`.",
    }
    B0035 {
        slug: "else-nil",
        severity: Error,
        fix: Machine,
        law: "an `if`, or a `case` whose arms compare values, has no `else` whose body is empty or `nil`",
        witness: "a = 1\nif a == 1\n  1\nelse\n  nil\nend\n",
        waivable: false,
        explanation: "\
An `if` whose condition fails is already `nil`, and so is a `case` that no
arm matches, so `else nil` says nothing the reader needs. blue reads it and
drops it; an `else` holding only a comment keeps its line.

A `case` with an arm that tests a shape, `when rect?` or `when circle(r)`,
keeps an author's `else nil`: it is the explicit rest of a union's arms,
which B0081 counts, so the formatter never erases what makes the case
exhaustive.",
    }
    B0036 {
        slug: "builtin-synonym",
        severity: Error,
        fix: Machine,
        law: "a builtin with two names is called by its readable one: `first` not `car`, `rest` not `cdr` or `next`, `a % b` not `modulo`/`rem`, `boolean?` not `bool?`, `compose` not `comp`, `reduce` not `foldl`, `x != nil` not `some?(x)`, `e.kind`/`e.message` not `error_kind`/`error_message`, `if c … end` not `when(c, …)`",
        witness: "car([1])\n",
        explanation: "\
Each pair computes the same value; blue keeps the name a reader who has
never seen Lisp understands, so `car`, `cdr`, `next`, `modulo`, `rem`, `bool?`,
`comp`, `foldl`, `nil?`, `some?`, `error_kind` and `error_message` are read
and rewritten. `some?` is the one most worth losing: it reads as \"some
element\", which is `some(f, xs)`, a different word. `when(c, x, …)` is
an `if` with no `else`, so it is written `if c … end`, the tree that runs
the same.

The rule follows resolution: a program's own `car` is left alone, and where a
listed import or a local shadows the readable name, the rewrite writes
`blue::first`.",
    }
    B0037 {
        slug: "error-spelling",
        severity: Error,
        fix: Machine,
        law: "an error is raised with `raise` and caught with `rescue` by its snake_case kind: never `throw(error(…))`, `try(…, catch(…))` or `rescue :type-mismatch`",
        witness: "throw(error(:k, \"m\"))\n",
        explanation: "\
`raise(:not_found, \"no repo #{name}\")` builds and raises in one step;
`raise(:k, \"m\", {data: x, cause: e})` attaches data and the error being
wrapped, and `raise(e)` raises an error again. `throw(error(k, m))` is read
as `raise(k, m)` and `throw(x)` as `raise(x)`.

`x rescue fallback` is the value of `x`, or `fallback` when `x` raises; it
binds loosest of all. A block catches by kind and binds the error:

    begin
      fetch(url)
    rescue :timeout, :refused as e
      retry_later(e)
    rescue e
      raise(:fetch_failed, \"#{url}: #{e.message}\", {cause: e})
    ensure
      close(conn)
    end

A `def` body takes the same clauses without `begin`, which is how blue writes
a block that is a whole body. `try(x, catch(e(), h))` is read as that block,
and as `x rescue h` when it discards the error.

A kind is a keyword in snake case. The runtime's own faults are
`:type_mismatch`, `:division_by_zero`, `:integer_overflow`,
`:arity_mismatch`, `:not_callable`, `:unbound_symbol`, `:depth_exceeded`
and `:native_fn`. `rescue :type-mismatch`, the hyphenated spelling the
runtime once printed, is read as `rescue :type_mismatch`.",
    }
    B0038 {
        slug: "swallowed-error",
        severity: Error,
        fix: Suggested,
        law: "a `rescue` that catches every error and does nothing names the error `_`",
        witness: "begin\n  1\nrescue e\n  nil\nend\n",
        waivable: false,
        explanation: "\
Silencing every error is sometimes right and never something a reader
should have to discover. A catch-all whose handler is empty or `nil` must
say so: `rescue _` and `nil`, or `x rescue nil` inline. It is not fixed
automatically, because the fix would make the silence deliberate without
anyone deciding it.",
    }
    B0039 {
        slug: "duplicate-test-name",
        severity: Error,
        fix: Suggested,
        law: "the tests of a file have distinct names",
        witness: "test \"adds\"\n  assert 1 + 1 == 2\nend\n\ntest \"adds\"\n  assert 2 + 2 == 4\nend\n",
        waivable: false,
        explanation: "\
A test's name is how its failure is reported; two tests with one name make
the report ambiguous about which one failed. Rename one so each says what it
holds.",
    }
    B0040 {
        slug: "identifier-case",
        severity: Error,
        fix: Suggested,
        law: "a function, parameter or local is named in lower snake_case (`retry_count`, never `retryCount`); a top-level constant may be UPPER_SNAKE",
        witness: "def addOne(x)\n  x + 1\nend\n",
        waivable: false,
        explanation: "\
One case for names means a reader never wonders whether `retryCount` and
`retry_count` are two things. A name may end in `?` (a question) or `!` (a
warning). A top-level value binding written wholly in capitals
(`UART0 = 268_435_456`) is a constant, and reads as one. Renaming is left to
the author, because a definition's name is also its callers'.",
    }
    B0041 {
        slug: "main-guard",
        severity: Error,
        fix: Machine,
        law: "a program's entry point is `def main()`, which `blue run` calls; never a top-level `if getenv(\"X_MAIN\", \"\") == \"1\"` guard",
        witness: "def getenv(_name, fallback)\n  fallback\nend\n\ndef go()\n  1\nend\n\nif getenv(\"GO_MAIN\", \"\") == \"1\"\n  go\nend\n",
        waivable: false,
        explanation: "\
`blue run FILE` evaluates the file and then calls its `main`, if it defines
one with no parameters; `blue test`, `blue check` and a `use` never do. So a
file is a program and a library at once, with no environment variable to
set. The guard `if getenv(\"X_MAIN\", \"\") == \"1\" … end` around one call is
read as that: the fix removes it and renames the function it called to
`main`. A guard of any other shape is left for the author.",
    }
    B0042 {
        slug: "splat",
        severity: Error,
        fix: Machine,
        law: "a list passed as a call's last arguments is written `f(a, *xs)`, never `apply(f, a, xs)` with `f` a name",
        witness: "apply(max, [1, 2])\n",
        waivable: false,
        explanation: "\
`f(a, *xs)` and `apply(f, a, xs)` are one tree. The splat keeps the function
where a call names it and marks the list being spread. `apply` stays where
the function is computed by an expression.",
    }
    B0043 {
        slug: "prefixed-program",
        severity: Error,
        fix: Machine,
        law: "a program does not prefix every definition with one short `x_`: the file is the namespace",
        witness: "def ro_argv()\n  []\nend\n\ndef ro_count()\n  0\nend\n\ndef ro_check()\n  ro_count\nend\n",
        waivable: false,
        explanation: "\
A program's definitions live in the file's own namespace, so nothing they
are named can collide with a bidama's or be reached from another file:
`ro_resolve_argv`, `ro_patch_argv` and `ro_main` say `ro_` three times for
nothing. The fix strips the prefix from every definition and every use in
the file, when no stripped name is already used there or reserved; `ro_main`
becomes `main`, which `blue run` calls (B0041). A bidama's own prefix is
B0013 and B0014.",
    }
    B0044 {
        slug: "eta-reduction",
        severity: Error,
        fix: Machine,
        law: "a function that only forwards its parameters to a named function is that name: `map(describe, vs)`, never `map((v) -> describe(v), vs)`",
        witness: "def describe(v)\n  v\nend\n\ndef go(vs)\n  map((v) -> describe(v), vs)\nend\n",
        waivable: false,
        explanation: "\
`(x) -> f(x)` and `f` are the same function, and the name is shorter. The rule
fires only where the swap cannot change the program: `f` is a plain `def` of
this file taking exactly the lambda's parameters, nothing in the form rebinds
`f`, and `f` is defined before the lambda is built (an earlier form, or the
lambda sits inside a `def`). Builtins, imported names, optional or rest
parameters and a different parameter count are left as written.",
    }
    B0045 {
        slug: "redundant-conversion",
        severity: Warning,
        fix: Machine,
        law: "a conversion is not applied to a value it leaves alone: `to_s(to_s(x))` is `to_s(x)`, never the longer chain",
        witness: "def f(x)\n  to_s(to_s(x))\nend\n",
        waivable: false,
        explanation: "\
`to_s` of a string is the string, `to_int!` of an Int is the Int, and so on:
when the inner expression is a builtin call that always returns the kind the
outer conversion leaves alone (or a literal of that kind), the outer call does
nothing, and the chain is its inner expression. A chain of any length
collapses from the inside out.

Every rewrite is a row of one table, `blue_lang_check::chains::RULES`, and each
row has a soundness law in okite (`D0013`) that evaluates both sides over
generated values: same value, or the same refusal. The table is the only
source: this report, the rewrite `blue fmt --write`, `blue run`, `blue test`
and `blue check --fix` write, and the form the evaluator runs all read it, so
unformatted code runs the simplified chain too.

A row is left out when the identity fails for some value the chain can see:
`to_int(to_int(x))` is not `to_int(x)`, because `to_int` of nil refuses where
`to_int(\"abc\")` is nil. The names are builtins only: a local or a definition
called `to_s` is never rewritten.",
    }
    B0046 {
        slug: "map-pun",
        severity: Error,
        fix: Machine,
        law: "a map entry whose value is the variable of the same name is written `{name:}`, never `{name: name}`",
        witness: "name = 1\n{name: name}\n",
        waivable: false,
        explanation: "\
`{name:}` is `{name: name}`: a label with no value takes the variable of the
same name, so a map built from locals names each one once. blue reads the long
spelling and writes the short one, and a mixed map keeps its explicit values:
`{name:, size: 3}`.",
    }
    B0047 {
        slug: "nil-test",
        severity: Error,
        fix: Machine,
        law: "a nil test is written `x.nil?`, never `nil?(x)`, `x == nil` or `nil == x`, and its negation `x != nil`, never `nil != x`",
        witness: "name = 1\nname == nil\n",
        waivable: false,
        explanation: "\
`x.nil?` is true of nil and of nothing else, so the test reads as a question
put to the value. blue reads `nil?(x)`, `x == nil` and `nil == x` and writes
`x.nil?`; the three build the same answer on every value.

The opposite test is `x != nil`: blue reads `nil != x` and writes `x != nil`,
as it writes `nil == x` as `x.nil?`, and `not x.nil?` is read as written.
A program's own `nil?` is left alone. `.nil?` is never a field: a map that
holds a `nil?` key is not nil, and the key is read `m[\"nil?\"]` or
`m[:nil?]`.",
    }
    B0048 {
        slug: "undeclared-field-read",
        severity: Error,
        fix: Suggested,
        law: "a fragment ref is read only for the fields its fragment declares; a parent never reads a child's field",
        witness: "use(\"danpen\")\n\ncard = danpen::fragment(:user_card, {on: \"User\", fields: [:id]})\n\ndef user_card(user: UserCard)\n  user.name\nend\n",
        imports: [("danpen", "def fragment(name, spec)\n  [name, spec]\nend\n")],
        waivable: false,
        ratchet: 0,
        explanation: "\
A parameter whose type names a fragment receives a fragment ref:
`toriyose::danpen::fragment(:user_card, …)` declares the type `UserCard`, and
`def user_card(user: UserCard)` reads `user` through it. Only the fields the
fragment lists can be read, by `user.name` or `user[:name]`; a nested
selection gives a ref to that selection.

A field that comes in through a spread (`\"...user_card\"`) belongs to the child
fragment. The parent passes the value on to the component that declared it
and never reads the field itself: that is masking, and it is what lets a
component change its data without breaking a parent.

To comply, add the field to the fragment's `fields`, or move the read into
the component whose fragment declares it. The suggestion adds the field.",
    }
    B0049 {
        slug: "fragment-not-composed",
        severity: Error,
        fix: Machine,
        law: "a view's operation is the union of the fragments of the components it renders: a ref passed to a component comes from a selection that spreads its fragment, and every spread names a declared fragment",
        witness: "use(\"danpen\")\n\ncard = danpen::fragment(:user_card, {on: \"User\", fields: [:id]})\n\npage = danpen::fragment(:profile, {on: \"Query\", fields: [{user: [:id]}]})\n\ndef user_card(user: UserCard)\n  user.id\nend\n\ndef profile(data: Profile)\n  user_card(data.user)\nend\n",
        imports: [("danpen", "def fragment(name, spec)\n  [name, spec]\nend\n")],
        waivable: false,
        explanation: "\
Nobody writes a query. A view declares a fragment on the root type, each
component declares its own, and the view's operation is their union
(`toriyose::danpen::compose`). For the union to hold, the selection a view passes to a
component must spread that component's fragment: `{user: [\"...user_card\"]}`
before `user_card(data.user)`. Otherwise the component is handed data
fetched for somebody else.

A spread of a fragment nobody declared cannot be composed either, and is
reported at the spread.

The fix adds the spread to the selection the value comes from.",
    }
    B0050 {
        slug: "field-not-in-schema",
        severity: Error,
        fix: Suggested,
        law: "every fragment's type and field, and every `labels` enum and key, is in the frontend's schema",
        witness: "use(\"danpen\")\n\ncard = danpen::fragment(:user_card, {on: \"User\", fields: %i[id nmae]})\n",
        imports: [("danpen", "def fragment(name, spec)\n  [name, spec]\nend\n")],
        waivable: false,
        frontend: "{types: {\"User\" => {\"id\" => \"ID\", \"name\" => \"String\"}}, enums: {}}\n",
        explanation: "\
A frontend names its GraphQL SDL (`frontend(name, {schema: \"schema.graphql\"})`)
and generates a table from it (`generate(name, output, program,
[\"schema.graphql\"])`, the program calling `toriyose::danpen::table_text`). The check
stage reads that table and refuses a fragment `on:` a type the SDL lacks, a
field its type does not define, a `labels` call on an enum the SDL lacks and
a label keyed by a value the enum does not have.

`checks.generated-<name>-fresh` keeps the table equal to what the SDL makes,
so the check never judges against an old schema. A file with no frontend
around it has no table, and these checks do not run for it.

To comply, select a field the type defines (the help names the nearest), or
change the SDL and regenerate.",
    }
    B0051 {
        slug: "enum-mirror",
        severity: Error,
        fix: Suggested,
        law: "a literal list never mirrors an enum of the schema; display text is keyed by the enum with `labels`",
        witness: "TONES = %i[WARM COOL]\n",
        imports: [("gamen", "def labels(set, entries)\n  {labels: set, entries:}\nend\n")],
        frontend: "{types: {}, enums: {\"Tone\" => [\"WARM\", \"COOL\"]}}\n",
        explanation: "\
Frontend data is entity-backed: the set of values an enum holds belongs to
the backend, and a copy of it in a view goes stale the day the backend adds a
value. A literal list whose items are exactly an enum's values is that copy.

The one frontend value is a display label, keyed by the backend value:
`gamen::labels(:Tone, {WARM: \"Warm\", COOL: \"Cool\"})`. The labels are
checked against the enum (B0050), so a value the backend drops is reported
where it is labelled.

A list that only happens to equal an enum can carry a waiver with the reason.",
    }
    B0052 {
        slug: "query-text",
        severity: Error,
        fix: Suggested,
        law: "a view holds no GraphQL operation text; its operation is composed from fragments and sent by hash",
        witness: "me = \"query Me { me { id } }\"\n",
        imports: [("toriyose/danpen", "def fragment(name, spec)\n  {name:, spec:}\nend\n\ndef compose(whole, parts)\n  {whole:, parts:}\nend\n")],
        ratchet: 0,
        frontend: "{types: {\"Query\" => {\"me\" => \"User\"}, \"User\" => {\"id\" => \"ID\"}}, enums: {}}\n",
        explanation: "\
Law 3, persisted operations: each operation compiles to a hash, the browser
sends the hash, and hanabi refuses one it does not hold. No query text ships.
In a file a `frontend(...)` names as a view, a string that starts with
`query`, `mutation` or `subscription` and holds a selection is hand-written
operation text, which neither composition nor the hash table can see.

To comply, declare a fragment on the root type and let `toriyose::danpen::compose` and
`toriyose::danpen::hash` produce the operation and its id. GraphQL text in danpen's own
tests and in fixtures is not a view and is not reported.",
    }
    B0053 {
        slug: "discarded-value",
        severity: Error,
        fix: Suggested,
        law: "the value of a word that only returns a value is read: `assoc`, `append`, `to_s` and their kin are never a statement",
        witness: "def put(m)\n  assoc(m, :a, 1)\n  m\nend\n",
        waivable: true,
        explanation: "\
blue's values do not change. `assoc(m, :a, 1)` returns a new map and leaves
`m` as it was, so a line that calls it and drops the result does nothing: the
author meant `m = assoc(m, :a, 1)`, or the line is dead. Rust marks such
functions `#[must_use]`; this is the same law for the first-order words that
only return a value (`append`, `assoc`, `concat`, `cons`, `dissoc`,
`distinct`, `downcase`, `drop`, `flatten`, `join`, `range`, `remove`,
`replace`, `reverse`, `split`, `string`, `take`, `to_float`, `to_int`, `to_s`,
`trim`, `upcase`, `zip`). `map`, `filter` and `reduce` are not in the list:
the function they call may write, so dropping their value is not dead code.

It fires on a statement that is not the last of its body. A name the file
defines or lists in a `use` is that definition, not the builtin, and is not
reported. Bind the value or return it. `# waive B0053: reason` keeps a line
that is there only for the error it may raise. docs/SAFETY.md, row 2.",
    }
    B0056 {
        slug: "undocumented-definition",
        severity: Error,
        fix: Machine,
        law: "a bidama's public definition has a `@doc` whose first sentence starts with its name",
        witness: "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\ndef kagi()\n  1\nend\n",
        ratchet: 1929,
        package: "kagi",
        explanation: "\
A reader of one bidama should be proficient in it, so every definition a `use`
can name (each top-level `def`, `defmacro` and `name = value` of a bidama;
blue has no private definition) says what it is for: `@doc` above it, its
first sentence starting with the definition's name.

    @doc \"\"\"
    clamp keeps a number inside a range.

        clamp(99, 1, 10) #=> 10
    \"\"\"
    def clamp(x, lo, hi)

Only intent and examples are written. The signature, types, rung, contract
row, space, callers and refusals are derived when asked (`blue doc`, hover).

`blue check --fix` writes the `@doc` from what a source holds: the `#` block
directly above the `def`, else the verb graph row's `meaning`, else the
builtin reference line, with the simplest assertion of the file's own tests as
the example. It writes nothing it cannot source; what stays is counted by
`blue census` until the count reaches zero.",
    }
    B0057 {
        slug: "doc-without-example",
        severity: Error,
        fix: Machine,
        law: "a `@doc` holds at least one example, an indented `expr #=> value` line",
        witness: "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\"\"\"\ndef kagi()\n  1\nend\n",
        ratchet: 746,
        package: "kagi",
        explanation: "\
An example shows how a definition is called and what it answers, and blue
runs it: each indented paragraph of a `@doc` holding a line `expr #=> value`
is a test (`blue test`), its other lines run first. An example that stops
holding is a red build, not a stale snippet.

`blue check --fix` adds the shortest assertion of the file's own tests that
calls the definition and reads no local of its test.",
    }
    B0058 {
        slug: "undocumented-bidama",
        severity: Error,
        fix: Machine,
        law: "a bidama's file opens with a `@moduledoc` holding its purpose and one whole example",
        witness: "@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n",
        ratchet: 0,
        package: "kagi",
        explanation: "\
`@moduledoc` is the first form of a bidama's file: what the bidama is for,
then one whole example a reader can run in their head and `blue test` runs
for real. The mental model, invariants and see-also follow when they help.

`blue check --fix` lifts the comment block that heads the file (its first
line is the bidama's CATALOG line) into `@moduledoc`, and adds the shortest
assertion of the file's own tests as the example.",
    }
    B0059 {
        slug: "placeholder-doc",
        severity: Error,
        fix: Suggested,
        law: "a `@doc` or `@moduledoc` says something: no empty text and no placeholder (`TODO`, `TBD`, `...`)",
        witness: "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi: TODO\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n",
        ratchet: 0,
        package: "kagi",
        explanation: "\
A placeholder passes a presence check and tells the reader nothing, so it is
refused: an empty text, an intent that is only a placeholder word, or one
holding `TODO`, `FIXME`, `TBD` or `XXX`. A fake doc cannot pass.

The fix writes what the source holds, the definition's shape and its callers,
and leaves a line the test reads as not written until a person says the
intent, the one thing no source holds.",
    }
    B0060 {
        slug: "restated-doc",
        severity: Error,
        fix: Machine,
        law: "a `@doc` never restates a type, a signature or a contract field: blue derives them",
        witness: "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\nReturns: an Int.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n",
        ratchet: 0,
        package: "kagi",
        explanation: "\
One meaning, one place. The signature and types come from the checker and the
blueshift, the arguments, options, returns and raises from the contract row
(`docs/verbs/contracts.tsv`), and `blue doc` and the editor show them. A
`Returns:`, `Args:`, `@param` or `f(a) -> T` line in a `@doc` is a second copy
that drifts the day the code changes.

`blue check --fix` deletes the line; say what the definition is for instead.",
    }
    B0061 {
        slug: "undeclared-option",
        severity: Error,
        fix: Suggested,
        law: "a function's option keys are a closed set: a call passes only keys the function reads, and a `checked(opts, [...])` list declares every key the function reads",
        witness: "def prepared(opts)\n  opts[:vars]\nend\n\nprepared({variables: 1})\n",
        waivable: true,
        explanation: "\
A record parameter's keys are the keys its function reads: `opts[:k]`,
`opts.k`, and the keys of every function it passes `opts` to. A call that
passes a map literal with a key outside that set passes a value nobody reads.
The function then sees nil for the key it does read, and fails far from the
call. outou's `prepared` read `opts[:vars]` while every caller passed
`variables:`, and four of thirteen tests failed for that one silent reason
(5f25221).

A `checked(opts, %i[a b])` call declares the set, as moji's `checked` does at
run time; then a read of any other key is reported too. A parameter that
escapes (returned, stored in a value, passed to a function the checker cannot
resolve) has an open set and is not reported.

To comply, spell the key the function reads (the help names the set), or read
the new key in the function. `# waive B0061: reason` keeps one line.
docs/SAFETY.md, row 18.",
    }
    B0062 {
        slug: "argument-kind",
        severity: Error,
        fix: Suggested,
        law: "a value whose kind is known is never passed where a builtin, or the parameter it flows to, takes another kind",
        witness: "def kind_of(schema)\n  schema[:kind]\nend\n\nkind_of(\"type Query { a: Int }\")\n",
        waivable: true,
        fixes: "find((x) -> x > 1, [1, 2, 3])\n",
        explanation: "\
A builtin's signature names its parameters by kind: `m` is a map, `xs` a list,
`s` a string, `n` a number, `f` a function (`blue reference`;
`blue_lang_check::contracts::kinds_of_parameter`). A function's parameter
takes what the builtins and functions it reaches take, unless the function
tests its kind first (`string?(x)`, `map?(x)` and the other predicates).

A literal passed where another kind is taken is a type error the runtime
would raise later, far from the call. Inside a typed definition the same holds
for a parameter or a local binding whose type is inferred (B0003). danpen's `schema_of` read
`schema[:kind]` of SDL text, a string, and the error came at run time.

A builtin that takes the collection first and a function second
(`find(xs, f)`, `flat_map(xs, f)`, `group_by(xs, f)`: every signature whose
first parameter is a list or map and whose second is a function), or a
definition whose parameters take the same (`retsu::flat_map`), called with a
function literal first and a value that is not a function second is fixed by
`blue check --fix`: it swaps the two arguments. Every other case is left to
you.

To comply, pass the kind the parameter takes, or test the kind in the
function. `# waive B0062: reason` keeps one line.
docs/SAFETY.md, row 18.",
    }
    B0063 {
        slug: "nullary-as-function",
        severity: Error,
        fix: Suggested,
        law: "a zero-argument definition passed where a function is taken is written `() -> name`; a bare zero-argument name is a call",
        witness: "def pin()\n  1\nend\n\ndef gate(f)\n  f()\nend\n\ngate(pin)\n",
        waivable: true,
        explanation: "\
blue calls a zero-argument definition when its bare name is evaluated:
`now_ms` is a number, not a clock. So `gate(\"pin\", gen_pin)` runs `gen_pin`
at the call and passes its value; `gate` then calls that value and fails.
The prepush gate died this way on every push (eb8f81a).

A parameter takes a function when its function calls it (`f()`), or passes
it where a builtin or another function takes one (`map(f, xs)`). A bare
zero-argument name in that place is reported with the suggestion
`() -> name`. It changes what the line does, so `blue check --fix` applies it
only where the function does nothing with the parameter but call it: there the
bare name, which was a call, always raised. A `&name` reference form was rejected: the lambda is already the
one way to write a function value, and a second spelling would split the
corpus. `# waive B0063: reason` keeps a line that means the value.
docs/SAFETY.md, row 18.",
    }
    B0064 {
        slug: "unformatted-producer",
        severity: Error,
        fix: Suggested,
        law: "a program that writes a `.b` file writes it with `write_program`, which formats it; a producer owns the form of what it emits",
        witness: "write_file(\"gate.b\", \"x=1\")\n",
        waivable: true,
        explanation: "\
A generated program is read by people, diffed in review and checked by every
consumer. If its producer writes raw text, the first consumer that checks
form fails, far from the producer: mk-bidama.nix wrote gate.b unformatted and
bidama-collisions went red until fa7bfba formatted it (befbc13: the form is
the producer's).

`write_program(path, text)` formats `text` with blue's formatter and writes
it, and raises when the text does not parse. A `write_file` whose path is a
string ending in `.b`, an interpolation or `path_join` ending in one, or a
local bound to such a path, is reported with the suggestion `write_program`.
It changes the bytes written, so `blue check --fix` applies it only where the text is written there and parses. `blue new` writes through the formatter, and the
`blue-fmt` flake check holds every committed `.b` file canonical.
`# waive B0064: reason` keeps a line that writes a malformed program on
purpose, such as a fixture for a layout rule. docs/SAFETY.md, row 18.",
    }
    B0065 {
        slug: "newline-escape",
        severity: Error,
        fix: Machine,
        law: "text of several lines is written as its lines: `join_lines([a, b])`, `unlines([a, b])` when it ends in a newline, `line_break` alone; never a `\\n` escape in a string",
        witness: "\"a\\nb\"\n",
        waivable: false,
        explanation: "\
A `\\n` inside a string hides a line break in one line of source, and the
text it builds is read by counting escapes. blue reads the escape and writes
the lines: `\"#{message}\\n#{help}\"` is `join_lines([message, help])`,
`\"done\\n\"` is `unlines([\"done\"])`, and `\"\\n\"` alone is `line_break`.
`join_lines` renders each element as interpolation does, so a line that is
one interpolation is the expression itself, and the text built is the same.

A string inside `quote` is data and keeps its escape. Other escapes (`\\t`,
`\\\"`, `\\u{1b}`) stay as written (B0033).",
    }
    B0066 {
        slug: "index",
        severity: Error,
        fix: Machine,
        law: "a key or position is read with brackets: `m[:k]` for `get(m, :k)`, `xs[i]` for `nth(i, xs)`",
        witness: "m = {k: 1}\nget(m, :k)\n",
        waivable: false,
        explanation: "\
Indexing is notation every reader already knows (docs/OPERATORS.md). The
bracket and the word are one tree: `x[:k]` and `x[\"k\"]`, a keyword or string
literal key, read as `get(x, :k)`; any other key, `x[i]`, reads as
`nth(i, x)`. So nothing about what runs changes: a missing key is nil, a
position past either end is nil, as before.

A map read with a computed key stays `get(m, k)`, because `m[k]` is
`nth(k, m)`. `m.k` is not this: it raises when the record has no field `k`,
where `get` answers nil. The bracket must touch what it indexes; `xs [0]` is
two expressions.",
    }
    B0067 {
        slug: "name-as-string",
        severity: Error,
        fix: Machine,
        law: "a name a builtin reads as text is a keyword, not a string: `error(:kind, m)`, `json_get(doc, :field)`, `json_get_or(doc, :field, d)`",
        witness: "error(\"bad\", \"why\")\n",
        waivable: false,
        explanation: "\
A keyword is a name as a value: one character shorter than the string, and
interned, so every evaluation of `:kind` shares one value. Where a builtin
reads its argument as text, the string and the keyword are the same program,
and the keyword is the one way to write it. Each position is proven by a
conformance row (spec/rows/keywords.b):

    error(\"kind\", m)          the kind is stored as text either way
    json_get(doc, \"f\")        the field is looked up by its text
    json_get_or(doc, \"f\", d)

The rule follows resolution: a program's own `json_get`, a local or a listed
import of that name is somebody else's function and is left alone, and only a
string `:name` can spell is rewritten. Everywhere else a string and a keyword
are different values: `\"a\" == :a` is false and `{\"a\" => 1}` has a
different key from `{a: 1}`, so map keys and text are never reported.",
    }
    B0068 {
        slug: "test-declaration-order",
        severity: Error,
        fix: Machine,
        law: "a test's declaration is written `satisfies`, `target`, `kind`, `allow`, `fakes`, each list sorted: `{satisfies: %i[nist_ac_6 nist_cm_7], target: f}`",
        witness: "test \"t\", {satisfies: %i[nist_cm_7 nist_ac_6]}\n  assert true\nend\n",
        waivable: false,
        explanation: "\
A test's declaration is a set of controls and one target, so every order it
can be written in is one meaning. The parser builds one tree from all of
them: the controls sorted, `satisfies` before `target`. The tree is what the
harness reads, what `blue query` matches and what the test's `def_hash`
hashes, so two orders never give one test two identities.

`blue fmt --write`, `blue run` and `blue check --fix` write the order; the
written order changes nothing a test reports.",
    }
    B0069 {
        slug: "test-declaration",
        severity: Error,
        fix: Suggested,
        law: "a test satisfies controls the catalog table names (`:nist_ac_6` is NIST_SP_800_53R5_AC_6), targets a definition of the program and allows only host capabilities blue names",
        witness: "test \"t\", {satisfies: [:nist_zz_1]}\n  assert true\nend\n",
        waivable: false,
        explanation: "\
A test's declaration is evidence: `blue test --facts` writes each control
as the id a tameshi receipt and an OSCAL catalog name it by, and the target
as its `def_hash`. A control the table does not map has no id to write, and
a target that is a builtin or a local has no `def_hash`, so the evidence
would name nothing.

A control is `:<catalog>_<family>_<number>`, with `_<enhancement>` for a
control enhancement: `:nist_ac_6` is NIST SP 800-53 Rev. 5 AC-6, and
`:nist_ac_6_1` is AC-6(1). The table is
`blue_lang_check::controls::CATALOGS`, read by `controls::oscal_id`, the one
mapping every door uses. A target is a `def` of the file or of a bidama it
uses, written as a call would name it: `parse_token`, `moji::split`.

A test's `allow:` lists the host capabilities it runs held to, by their
labels in snake case (`:network`, `:comm_flash`); the harness holds the test
to exactly that frame, so a word that names no capability would hold it to
nothing it meant.",
    }
    B0070 {
        slug: "reimplemented-word",
        severity: Warning,
        fix: Suggested,
        law: "a definition of 12 or more nodes is not a catalogue word's shape: it uses the word, or waives this rule with its reason",
        witness: "def tally(ns)\n  reduce((acc, n) -> acc + n, 0, ns)\nend\n",
        imports: [("kazu", "def sum(xs)\n  xs\nend\n")],
        fixes: "def tally(ns)\n  reduce((acc, n) -> acc + n, 0, ns)\nend\n",
        explanation: "\
A copy of a word works, and it never gains the word's fixes. This rule reads
each definition's `shape_hash`, its tree with every local numbered, no `@doc`,
and an own callee by its hash, against the table the distribution generates
(`zenbu/word-shapes.tsv` in the distribution, one home per shape). Below
12 nodes (`Near::DEFAULT.min_size`) a shape is too small to be a word.

It is a warning: `blue check`, `blue test` and the language server report it,
and nothing stops. `blue run` does not compute it. `blue census --reuse` counts
it per package against a baseline that may only fall.

A home in a foundation bidama (kazu, kansuu, deeta, retsu, moji, kyohi, kousei,
jisho, junjo, shuugou) is the word to use, and `blue check --fix` makes the
definition forward to it. A home in a domain bidama is the wrong word to
import: move the shape down to a foundation bidama, then both use it.

A real exception is `# waive B0070: <reason>` above the definition. B0008
refuses a waiver that suppresses nothing, so one cannot outlive its copy.

This rule answers after the write. arika answers before it, from the same
table: `blue arika like FILE[:LINE]` names the word a draft already is, and
`blue arika word NAME` finds one by name (docs/ARIKA.md).",
    }
    B0071 {
        slug: "evaluator-name",
        severity: Error,
        fix: Suggested,
        law: "a definition is not named for a word the evaluator answers first: a word syntax lowers to (`list`, `concat`, `apply`, `equal?`, `mod`, `join_lines`, `unlines`, `line_break`) or a special form",
        witness: "def apply()\n  1\nend\n",
        ratchet: 0,
        explanation: "\
A definition named `size` wins: a bare `size` in the file is the definition.
Some names are different. The parser lowers syntax to `list`, `concat`, `apply`
and a few more, so the resolver leaves those heads bare; a special form is
answered before any value. A bare call under such a name reaches the builtin,
the definition never runs, and nothing reports it:

    def apply()
      1
    end

    x = apply

Here `x` is the native function and the program exits 0 having done nothing.

Rename the definition. A word only ever reached qualified (`gitto::list`) still
works, since a qualifier is exact: that case takes `# waive B0071: <reason>`
above the definition.",
    }
    B0072 {
        slug: "call-arity",
        severity: Error,
        fix: Suggested,
        law: "a call to a definition passes a number of arguments that definition takes",
        witness: "def pair(a, b)\n  [a, b]\nend\n\npair(1)\n",
        ratchet: 0,
        explanation: "\
A definition's parameters state how many arguments it takes: every required
parameter, plus up to each optional one (`opts?`), or any number past a rest
parameter. A call with another count raises when it runs, so a branch no test
reaches carries the fault until the day it runs. A rebase left
`suite_command` with four arguments after a landing gave it a fifth, in
`kernel/run.b`'s `main`, which no test calls; it was found when a real kernel
run stopped there.

Only a call whose target resolves to one definition is judged. A local of the
same name, a builtin and a spread (`f(*xs)`) are not.

To comply, pass what the definition takes. A test that shows the refusal is not
reported (`raises?`). `# waive B0072: reason` keeps one line.",
    }
    B0073 {
        slug: "computed-use",
        severity: Error,
        fix: Suggested,
        law: "a `use` names its path as a literal, so the loader and the check stage read it before the program runs",
        witness: "path = \"retsu\"\nuse(path)\n",
        explanation: "\
Imports are read before anything runs: the loader splices them, the check stage
resolves every name against them, and `blue lock` joins their capabilities. A
path held in a variable is known only once the program runs, which is too late
for all three, so there is one rule: every argument of `use` is a literal.

A `use` is written one way, a literal path with `/` and then the names it
lists:

    use(\"thing/sub\")
    use(\"thing/sub\", %i[a b])

The reader takes other literal spellings of the same imports (a path as
`\"thing::sub\"`, as symbols or spread, several children in one `use`, a
second name for a level). This rule passes each, since each is a literal, and
B0077 writes it the one way: `blue check --fix`.",
    }
    B0074 {
        slug: "moved-package",
        severity: Error,
        fix: Machine,
        law: "a bidama that moved into another bidama's tree is used by its new path; the old name is a bridge that closes at the root's next minor version",
        witness: "use(\"kid\", [:x])\n\nx\n",
        imports: [("tree/kid", "def x()\n  1\nend\n")],
        waivable: false,
        ratchet: 0,
        explanation: "\
A bidama can move into another's tree: the flat bidama `kid` becomes the
level `tree/kid`. The root it moved into declares the move in its Bluefile,
the package twin of `legacy_names`:

    legacy_packages(\"0.2.0\", [%w[kid tree/kid]])

While the bridge is open, from `since` to the root's next minor version,
`use(\"kid\")`, `use(\"kid\", [:x])` and `use(\"kid/sub\")` load the new path,
and `kid::x` reaches `tree::kid::x`, so no consumer breaks in the release that
moves it. Each such `use`, and each qualifier written through the old name, is
this rule. Its severity is derived, as B0021's is: an ERROR inside the
distribution the root ships in, a WARNING for any other caller while the
window is open, and an ERROR once it has closed. The ledger stays in the
root's Bluefile, so a closed bridge still names the move and still carries the
fix; a dependency still on the old name compiles as written, because form is
its producer's to judge.

`blue check --fix FILE` writes `use(\"tree/kid\")` and `tree::kid::x`. A bidama
whose Bluefile still `needs(\"kid\", …)` is told so at the `use`, and the same
command writes the root's row, `needs(\"tree\", \"^0.2\")`, and relocks.",
    }
    B0076 {
        slug: "non-canonical-reference",
        severity: Error,
        fix: Machine,
        law: "a qualified name is written by the full path of the level that defines it, so one definition has one spelling and `rg` finds every caller",
        witness: "use(\"tree/kid\")\n\nkid::x\n",
        imports: [("tree", "def root()\n  0\nend\n"), ("tree/kid", "def x()\n  1\nend\n")],
        waivable: false,
        ratchet: 0,
        explanation: "\
A `use` of a level brings every level below it into reach, and a reference
could name one by a tail of its path (`kid::x` after `use(\"tree\")`) or by a
second name (`k::x` after `use({k: \"tree/kid\"})`). Each is one meaning, but
several spellings of one word: a reader must know the file's imports to know
what `kid::x` is, and a search for `tree::kid::x` misses it.

One spelling: the full path, `tree::kid::x`, whatever the `use` was. A bare
name stays bare where the file lists it or the level defines it (B0018 strips
a qualifier there). `blue check --fix` writes the full path.",
    }
    B0077 {
        slug: "non-canonical-use",
        severity: Error,
        fix: Machine,
        law: "an import is written `use(\"a/b\")` or `use(\"a/b\", [:x])`: one level, its path as a slash string",
        witness: "use(%i[tree kid])\n\ntree::kid::x\n",
        imports: [("tree", "def root()\n  0\nend\n"), ("tree/kid", "def x()\n  1\nend\n")],
        waivable: false,
        ratchet: 0,
        explanation: "\
The reader accepts a path as `\"a::b\"`, `%i[a b]`, `%w[a b]` or a spread, and a
form that imports several children (`use(\"a\", %w[b c])`, `use(\"a\", {b: []})`)
or gives a level a second name (`use({s: \"a/b\"})`). Each loads the same
levels, so each is one meaning written many ways, and a reader or a search
for `use(\"a/b\")` cannot rely on one shape.

One way: one `use` per level, the path a string with `/`, then the names it
lists. `blue check --fix` writes one canonical `use` for each level the form
imported, and B0015 sorts them.",
    }
    B0078 {
        slug: "redundant-use",
        severity: Error,
        fix: Machine,
        law: "a file imports a tree once: a `use` that lists nothing, of a level below another `use` of the file, adds nothing",
        witness: "use(\"tree\")\nuse(\"tree/kid\")\n\ntree::kid::x\n",
        imports: [("tree", "def root()\n  0\nend\n"), ("tree/kid", "def x()\n  1\nend\n")],
        waivable: false,
        ratchet: 0,
        explanation: "\
A `use` of a level brings every level below it into reach, so after
`use(\"tree\")` a plain `use(\"tree/kid\")` loads nothing new: two lines say one
thing, and a reader cannot tell which one the file needs. A `use` that lists
names (`use(\"tree/kid\", [:x])`) does add something, the bare names, and stays.
`blue check --fix` removes the redundant one.",
    }
    B0079 {
        slug: "record-fields",
        severity: Error,
        fix: Suggested,
        law: "a call of a record's constructor gives every field and no other, a literal in a typed field has that type, and a typed definition reads only fields its record declares",
        witness: "record point(x, y)\npoint(1)\n",
        waivable: false,
        explanation: "\
`record point(x, y)` declares its fields, so a call that misses one, names one
it does not have, or puts a literal of the wrong type in a typed field cannot
work. The check stage refuses it, with the declaration in another bidama or in
this file:

    record point(x, y)

    point(1)
    point({x: 1, z: 2})

The check reads the resolved tree, so `geo::point(1)` is the same finding and a
local named `point` is none. A value it cannot see (a variable, a spread
`**p`) is checked when the record is built, which raises `:record` naming the
same fields: an update `point(**p, z: 2)` is refused here for `z`, and at run
time if `p` is another record. The fix names the nearest field, and gives a
missing one a value that stops until it is said; which field the call meant is
the author's, so `--fix` applies it only when a test tells them apart.

Inside a typed definition, a value whose type is the record (a parameter
`p: point`, or a binding of `point(1, 2)`) is read by its fields: `p.z` is
the same finding, and `p.y` has the field's declared type.",
    }
    B0080 {
        slug: "return-position",
        severity: Error,
        fix: Suggested,
        law: "a `return` ends a branch of an `if` or `case` that is a statement of a def body, where it is rewritten into if/else",
        witness: "def f(xs)\n  map((x) -> return x, xs)\nend\n",
        waivable: false,
        explanation: "\
Blue has no run-time `return`: a body is one expression. A guard

    def read(cs)
      s = node(cs)
      if s.why
        return s
      end
      ok(s, node(cs, s.i))
    end

is rewritten before anything runs into the `if`/`else` it stands for, so it
costs nothing and hashes as that `if`. A `return` the rewrite cannot place is
refused here, naming the form in the way: inside a `fn` (whose function would
it leave?), inside a `begin`/`rescue` block, in an argument or an assignment's
value, or at the top level of a file. Write that value as the branch instead.
Code written after a `return` in the same sequence never runs and is a parse
error. docs/GUARD-RETURN.md.",
    }
    B0081 {
        slug: "union-arms",
        severity: Error,
        fix: Suggested,
        law: "a `case` whose `when` arms test a union's records names every arm of that union, or has an `else`",
        witness: "union shape = circle(r: Float) | rect(w: Float, h: Float)\n\ncase circle(1.0)\nwhen circle?\n  :round\nend\n",
        waivable: true,
        explanation: "\
`union shape = circle(r: Float) | rect(w: Float, h: Float)` is a closed set:
every value of `shape` is a `circle` or a `rect`. A `case` that tests a value
with the union's record predicates and leaves an arm out answers `nil` for that
arm without a word, so the check stage refuses it, naming the arms it misses:

    case s
    when circle?
      3.14 * s.r * s.r
    end

Add the missing arm (`when rect?`), or an `else` when the rest is one answer
on purpose. `when shape?` covers every arm. A new arm added to the union later
is a finding at every `case` that does not handle it, which is the point of
declaring the set. Waive with `# waive B0081: reason`.",
    }
    B0082 {
        slug: "strict-signature",
        severity: Error,
        fix: Suggested,
        law: "in a `blueshift(:strict)` file every top-level function is typed: its signature annotates a parameter or its return",
        witness: "blueshift(:strict)\n\ndef twice(n)\n  n * 2\nend\n",
        waivable: true,
        explanation: "\
`blueshift(:strict)` at the top level of a file is the file's position on the
blueshift: every top-level `def` in it is at the `checked` rung, so the type
walk covers its body:

    blueshift(:strict)

    def twice(n: Int) -> Int
      n * 2
    end

A `def` with no annotation at all is refused at its name. One annotation is
enough to put the body under the checker; a parameter left bare in a typed
signature is `dyn`, and `def show(x) -> dyn` is a function that says it takes
and returns any value. A lambda and a nested `def` are not asked. The position
binds the file that declares it and nothing else: a script that `use`s a
strict bidama stays at whatever rung it is written at.
Waive one definition with `# waive B0082: reason`.",
    }
    B0083 {
        slug: "untested-effect-point",
        severity: Error,
        fix: Suggested,
        law: "a definition that names a host builtin outside the ambient set (network, process, entropy and the other non-ambient capabilities) is reached by a test of its own file declared `kind: :integration`",
        witness: "@moduledoc \"\"\"\nkagi asks the machine for the date.\n\n    1 + 1 #=> 2\n\"\"\"\n\n@doc \"\"\"\nkagi runs `date` and answers what it printed.\n\n    1 + 1 #=> 2\n\"\"\"\ndef kagi()\n  exec_capture(\"date\")\nend\n",
        package: "kagi",
        explanation: "\
An integration point is a place a program meets the world (docs/TESTING.md
section 5). A definition that names a host builtin of the network, process,
entropy, comm, mpc, storage-append, audio, display or kernel-bpf capability
is one. The filesystem, the environment and the clock are ambient: a unit test
reaches them through a scratch directory, a set variable and `now` passed in.

The test that discharges the point lives in the same file, declares its
kind and what it touches, and reaches the point, directly or through a
caller:

    test \"kagi reads a date\", {kind: :integration, allow: [:process]}
      assert kagi() != \"\"
    end

A test declared `kind: :e2e` discharges it too. The rule runs wherever tests
are checked (`blue check`, `blue test`, the language server, pre-push and
every bidama build), so the point is refused the moment it is written. A
script, a file with no bidama around it, owes nothing.

Debt is `# waive B0083: reason` above the definition. `blue census` counts
those waivers against the obligation row's `held`
(`blue_lang_check::obligations`, `point/effect`), so a new waiver and a paid
one are both reviewed edits.",
    }
    B0084 {
        slug: "untested-seam-point",
        severity: Error,
        fix: Suggested,
        law: "a definition that calls an imported word whose reach names a non-ambient host builtin is reached by a test of its own file declared `kind: :integration`",
        witness: "@moduledoc \"\"\"\nkagi asks hito for the date.\n\n    1 + 1 #=> 2\n\"\"\"\n\nuse(\"hito\", [:ask])\n\n@doc \"\"\"\nkagi answers what hito asked.\n\n    1 + 1 #=> 2\n\"\"\"\ndef kagi()\n  ask\nend\n",
        imports: [("hito", "def ask()\n  exec_capture(\"date\")\nend\n")],
        package: "kagi",
        explanation: "\
A seam is the use of a bidama word that reaches the host: the caller meets
the world through it, so the caller is an integration point of its own file
(docs/TESTING.md section 5). The rule follows the imported word's reach
through the program until it names a host builtin outside the ambient set
(B0083 lists the set).

The test that discharges the point declares `kind: :integration` (or
`kind: :e2e`), lives in the caller's file and reaches the caller. Its
outside side is a declared fake or fixture.

Debt is `# waive B0084: reason` above the definition, counted by `blue
census` against the row `point/seam`.",
    }
    B0085 {
        slug: "untested-rendering",
        severity: Error,
        fix: Suggested,
        law: "the program of a Bluefile `generate` row holds a test declared `kind: :rendering`",
        witness: "def main()\n  write_file(getenv(\"GEN_OUT\", \"out.txt\"), \"x\")\nend\n",
        role: "generator",
        explanation: "\
A `generate` row renders a file another tool reads (docs/TESTING.md section
5). Its program is the integration point: the test beside it feeds what it
renders to that consumer (`helm lint` for a chart, a schema validator for a
schema, the reader of a table) and declares it:

    test \"the page parses as the reader reads it\", {kind: :rendering}
      ...
    end

The rule reads the program's role from the lock above it, on every door that
checks tests. Debt is `# waive B0085: reason` above the file's first form,
counted by `blue census` against the row `point/rendering`.",
    }
    B0086 {
        slug: "untested-service",
        severity: Error,
        fix: Suggested,
        law: "the program of a Bluefile `service(...)` row holds a test declared `kind: :e2e`",
        witness: "def main()\n  1\nend\n",
        role: "service",
        explanation: "\
A service is the widest integration point a project has: its program answers
on a port. The test beside it starts it on loopback, asks what a client asks,
and declares `kind: :e2e`. Debt is `# waive B0086: reason` above the file's
first form, counted against the row `point/service`.",
    }
    B0087 {
        slug: "untested-binding",
        severity: Error,
        fix: Suggested,
        law: "a service whose row binds a `cache` or a `schema` holds a test of its program declared `kind: :contract`",
        witness: "def main()\n  1\nend\n\ntest \"serves\", {kind: :e2e}\n  assert main == 1\nend\n",
        role: "binding",
        explanation: "\
A binding is a shape two sides agree on: the keys a cache holds, the tables a
schema declares. The test of its kind checks the shape the program writes
against the one the row declares, and declares `kind: :contract`. Debt is
`# waive B0087: reason` above the file's first form, counted against the row
`point/binding`.",
    }
    B0088 {
        slug: "assertionless-test",
        severity: Error,
        fix: Suggested,
        law: "a test of a bidama reaches an assertion: an `assert`, an `assert_panics` or a `tesuto::snapshot`",
        witness: "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi runs\"\n  kagi\nend\n",
        package: "kagi",
        explanation: "\
A test that asserts nothing passes whatever the code answers, so it reaches
the code and proves nothing about it (docs/COVERAGE.md S1). The rule follows
the test's reach through the program: a test that calls a helper that
asserts, as a shared example does, holds. Debt is `# waive B0088: reason`
above the test, counted against the row `strength/assertion`.",
    }
    B0089 {
        slug: "tautological-assertion",
        severity: Error,
        fix: Suggested,
        law: "a test of a bidama asserts something the code could fail: never a bare literal, never one expression compared with itself",
        witness: "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi\"\n  one = kagi\n  assert one == one\nend\n",
        package: "kagi",
        explanation: "\
`assert true`, `assert 1` and `assert x == x` hold whatever the code does
(docs/COVERAGE.md S2): the assertion counts as a check and checks nothing.
A comparison of two calls, `f(1) == f(1)`, is a determinism check and is
not refused: each side runs the code.",
    }
    B0090 {
        slug: "untargeted-definition",
        severity: Error,
        fix: Suggested,
        law: "each definition of a bidama is named by a test of its file: called, referenced, or its `target:`",
        witness: "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n",
        ratchet: 3478,
        package: "kagi",
        explanation: "\
A definition reached only through a caller is tested only as far as the
caller's tests happen to drive it (docs/COVERAGE.md R2). The rule asks that a
test of the file name it: a call, a reference, or `target: name`. A doctest
does not count: it is the example, not the test. The corpus does not hold yet,
so the census counts each finding against the row's ratchet, which may only
fall; at zero the rule is an error on every door.",
    }
    B0091 {
        slug: "unexpected-raise",
        severity: Error,
        fix: Suggested,
        law: "each tag a definition of a bidama raises is named by a test of its file, the way a test expects it",
        witness: "@moduledoc \"\"\"\nkagi refuses a negative.\n\n    kagi(1) #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi gives back a count.\n\n    kagi(1) #=> 1\n\"\"\"\ndef kagi(n)\n  if n < 0\n    raise(:negative, \"no\")\n  end\n  n\nend\n\ntest \"kagi\"\n  assert kagi(2) == 2\nend\n",
        ratchet: 186,
        package: "kagi",
        explanation: "\
A refusal is behaviour: a caller relies on the tag (docs/COVERAGE.md E2). The
rule finds each `raise(:tag, …)` in a definition and asks that a test of the
file name `:tag`, as `raises?(:tag, f)` or `caught(f).kind == :tag` does.
The census counts each finding against the row's ratchet until the corpus
reaches zero.
Assert what the code answers against a value it could fail to answer. Debt
is `# waive B0089: reason` above the test, counted against the row
`strength/tautology`.",
    }
    B0092 {
        slug: "unstaged-check",
        severity: Error,
        fix: Machine,
        law: "the program of a Bluefile `check` row is gated at a declared stage: its row names `stage:` (`:push`, `:ci`, `:post_merge` or `:release`)",
        witness: "def gate()\n  1\nend\n\ntest \"gate\"\n  assert gate == 1\nend\n",
        role: "gate",
        bluefile: "package(\"kagi\", \"0.1.1\")\n\ncheck(\"kagi\", \"witness.b\", [\"witness.b\"])\n",
        explanation: "\
The pipeline is the Bluefile (docs/TESTING.md section 9): a gate is a `check`
row, and its stage says where it gates first. Every row is a nix check. A
`:push`, `:ci` or `:release` row gates every land; a `:push` row also runs
before a push (the pre-push gate list is the `:push` rows, `gen/prepush.b`),
a `:release` row before a release, and a `:post_merge` row leaves the land
and runs after the merge (`postMerge.<system>`). `blue test DIR --stage S`
runs the rows of one stage:

    check(\"land\", \"gen/land.b\", [\"gen/land.b\"], {stage: :push})

The rule reads the program's role from the lock above it, on every door that
checks tests, so a row with no stage is refused the moment its program is
checked. Debt is `# waive B0092: reason` above the file's first form,
counted by `blue census` against the row `pipeline/stage`.",
    }
    B0093 {
        slug: "unsliced-assertion",
        severity: Error,
        fix: Suggested,
        law: "each assertion of a test of a bidama reads code: its backward slice, through the test's own bindings, reaches a definition or a builtin, not only literals",
        witness: "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi\"\n  assert kagi == 1\n  two = [1, 2]\n  assert two == [1, 2]\nend\n",
        ratchet: 5,
        package: "kagi",
        explanation: "\
An assertion that reads only literals and the test's own locals bound from
them holds or fails whatever the code under test does (docs/COVERAGE.md
S3): `two = [1, 2]; assert two == [1, 2]` checks nothing the bidama
answers. The rule follows each assertion's names back through the test's
bindings; a call or reference of any definition, or of a builtin beyond the
comparisons, logic and literal shapes an assertion judges with, ends the
slice, and the assertion holds. A bare literal is B0089's.
Debt is `# waive B0093: reason` above the test, counted against the row
`strength/slice`.",
    }
    B0094 {
        slug: "unbuilt-variant",
        severity: Error,
        fix: Suggested,
        law: "each arm of a union a bidama declares is constructed by a test of its file",
        witness: "@moduledoc \"\"\"\nkagi holds a shape.\n\n    circle(1).r #=> 1\n\"\"\"\n\n@doc \"\"\"\nshape is a circle or a square.\n\n    circle(1).r #=> 1\n\"\"\"\nunion shape = circle(r) | square(s)\n\ntest \"kagi\"\n  assert circle(1).r == 1\nend\n",
        ratchet: 2,
        package: "kagi",
        explanation: "\
A union says a value is one of its arms, so a consumer answers each arm
(docs/COVERAGE.md D1). An arm no test builds is an answer no test has
seen. The rule reads the union's arms from the AST and asks that a test of
the file reference each arm's constructor. That a test consumes each arm is
the dynamic half of D1, not yet forced. Debt is `# waive B0094: reason`
above the union.",
    }
    B0095 {
        slug: "optional-shape-untested",
        severity: Error,
        fix: Suggested,
        law: "a definition with optional parameters that the tests of its file call is called with every optional argument given and with one left out",
        witness: "@moduledoc \"\"\"\nkagi adds an optional step.\n\n    kagi(1) #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi adds b when given.\n\n    kagi(1) #=> 1\n\"\"\"\ndef kagi(a, b?)\n  if b.nil?\n    a\n  else\n    a + b\n  end\nend\n\ntest \"kagi\"\n  assert kagi(1) == 1\nend\n",
        ratchet: 48,
        package: "kagi",
        explanation: "\
An optional parameter is two behaviours, the argument given and the
argument absent (docs/COVERAGE.md D2). The rule counts the arguments of each
call of the definition in the file's tests and asks for a call with every
optional argument and a call that leaves one out. A definition no test calls
is B0090's. Debt is `# waive B0095: reason` above the definition.",
    }
    B0096 {
        slug: "flag-one-state",
        severity: Error,
        fix: Suggested,
        law: "a definition that reads an `enable` or `enabled` field is tested with the flag both true and false",
        witness: "@moduledoc \"\"\"\nkagi runs when enabled.\n\n    kagi({enabled: true}) #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi answers 1 when enabled.\n\n    kagi({enabled: true}) #=> 1\n\"\"\"\ndef kagi(cfg)\n  if cfg[:enabled]\n    1\n  else\n    0\n  end\nend\n\ntest \"kagi\"\n  assert kagi({enabled: true}) == 1\nend\n",
        ratchet: 7,
        package: "kagi",
        explanation: "\
Behaviour is configured off, never deleted, so a flag is two states that
must both work: on does the thing, off does nothing (docs/COVERAGE.md C1).
The rule finds each definition that reads `:enable` or `:enabled` and asks
that the file's tests set the flag to `true` and to `false`. Debt is
`# waive B0096: reason` above the definition.",
    }
    B0097 {
        slug: "fake-without-seam",
        severity: Error,
        fix: Suggested,
        law: "a test that declares `fakes:` reaches a point a fake stands in for: an effect point, or a seam whose imported word reaches the host",
        witness: "@moduledoc \"\"\"\nkagi holds one value.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi\", {fakes: [:valkey]}\n  assert kagi == 1\nend\n",
        package: "kagi",
        explanation: "\
A fake stands in for the outside side of a seam: a store, a service, a
clock (docs/TESTING.md section 5, T6). A test that declares `fakes:` and
reaches no point that meets the host has nothing for its fake to stand in
for, so the declaration says something the test does not do. The rule
follows the test's calls, through the definitions of its file and the
bidama words it imports, to a host builtin outside the ambient set (B0083
lists the set). Debt is `# waive B0097: reason` above the test, counted
against the row `point/fake`.",
    }
    B0098 {
        slug: "raw-environment-read",
        severity: Error,
        fix: Suggested,
        law: "a bidama reads a setting through its settei core model, never `getenv` or `env_required` of a literal name",
        witness: "@moduledoc \"\"\"\nkagi reads one port.\n\n    kagi #=> \"80\"\n\"\"\"\n\n@doc \"\"\"\nkagi is the port.\n\n    kagi #=> \"80\"\n\"\"\"\ndef kagi()\n  getenv(\"KAGI_PORT\", \"80\")\nend\n\ntest \"kagi\"\n  assert kagi == \"80\"\nend\n",
        ratchet: 35,
        package: "kagi",
        explanation: "\
A setting read by hand has no type, no bounds, no doc and no other layer:
a bad value stops the run or passes unchecked, and the docs table, the
schema and `--explain` never see it (docs/CORE-MODEL.md M4). Declare the
setting as a knob of the program's model and read it through settei
(`settled`, `command`). settei itself is the one door that reads the
environment. The corpus does not hold yet, so the census counts each
finding against the row's ratchet, which may only fall.",
    }
    B0099 {
        slug: "undeclared-access",
        severity: Error,
        fix: Suggested,
        law: "the program of a `service(...)` row runs under the `access` that row declares, never the default",
        witness: "@moduledoc \"\"\"\nkagi answers.\n\n    kagi #=> 1\n\"\"\"\n\n@doc \"\"\"\nkagi is one.\n\n    kagi #=> 1\n\"\"\"\ndef kagi()\n  1\nend\n\ntest \"kagi\", {kind: :e2e}\n  assert kagi == 1\nend\n",
        ratchet: 1,
        package: "kagi",
        role: "service-without-access",
        bluefile: "package(\"kagi\", \"0.1.1\")\n\nservice(\"kagi\", {program: \"witness.b\", repository: \"registry.example/kagi\", port: 8080})\n",
        explanation: "\
A service with no `access` runs with the default effects (network, clock,
entropy, environment) and listens on its port: nothing it reaches is a
declared fact, so no NetworkPolicy, unit or kakoi profile is drawn from it
(docs/CORE-MODEL.md M3, SERVICE-ACCESS.md). Declare the effects, the egress
peers and the ports on the row. The corpus does not hold yet, so the census
counts each finding against the row's ratchet, which may only fall.",
    }
    B0100 {
        slug: "exclusive-waivers",
        severity: Error,
        fix: Suggested,
        law: "a form never waives both codes of a ratified exclusive relation: one of the two covers nothing",
        witness: "@moduledoc \"\"\"\nkagi adds an optional step.\n\n    kagi(1) #=> 1\n\"\"\"\n\n# waive B0095: the witness waives both of an exclusive pair\n# waive B0090: the witness waives both of an exclusive pair\n@doc \"\"\"\nkagi adds b when given.\n\n    kagi(1) #=> 1\n\"\"\"\ndef kagi(a, b?)\n  if b.nil?\n    a\n  else\n    a + b\n  end\nend\n\ntest \"kagi\"\n  assert kagi(1) == 1\n  assert kagi(1, 2) == 3\nend\n",
        package: "kagi",
        explanation: "\
Two obligations are exclusive when no form can owe both: the corpus never
shows them together though chance expects it, and the registry ratified the
edge (`blue_lang_check::relations`, docs/OBLIGATION-GRAPH.md). A form that
waives both waives one that covers nothing, and the one it covers is the one
the form owes. The check refuses the later waiver and drops it, so it
neither silences a finding nor reports as unused (B0008).

Keep the waiver of the code the form owes and delete the other. The pairs
are listed by `blue obligations list`; a pair configured off in the registry
is not refused.",
    }
    B0101 {
        slug: "undeclared-suspension",
        severity: Error,
        fix: Machine,
        law: "in a restricted file, a definition that can reach a suspension point is declared with `suspends(f)`",
        witness: "definput(\"schema\", \"b3:abc\")\n\ndef pause(ms: Int) -> Int\n  sleep_for(ms)\n  ms\nend\n",
        waivable: true,
        explanation: "\
A suspension point is a word a process may park in: `receive`, `sleep_for`,
`sleep_until`, `net_wait`. A definition that reaches one, directly or through
what it calls, gives up its scheduler there, so its latency and its order
against other processes are not its own (A-colour of docs/ASYNC.md).

Below `restricted` blue infers this and asks nothing. A restricted file
(every definition typed, and an input declared with `definput`) makes each
such definition visible: write `suspends(name)` after it. The finding names
the chain to the word. Reach is read from names, so a definition that only
hands a function naming `receive` to `spawn` counts too; declare it, or
`# waive B0101: reason` above it. `blue check --fix` writes the declaration
after each definition it names; it returns nil and changes nothing a program
does.",
    }
    B0102 {
        slug: "captured-rebind",
        severity: Error,
        fix: Suggested,
        law: "a name a closure reads is not defined again after the closure is made",
        witness: "def probe()\n  x = 1\n  f = () -> x\n  x = 2\n  [f(), x]\nend\n",
        waivable: true,
        ratchet: 0,
        fixes: "test \"t\"\n  x = 1\n  f = () -> x\n  x = 2\n  assert f() == 2\nend\n",
        explanation: "\
A closure on the walker and the VM reads a name when it runs, so a name
defined again after the closure is made changes what the closure sees. Flat
closures, the memory model of docs/PURE-BLUE.md (L1, M3), keep the value the
name had when the closure was made. The two meanings agree only when no
closure reads a name that changes, so a value that changes lives in a cell:
`x = cell(1)` makes it, `cell_get(x)` reads it, `cell_put(x, 2)` changes it,
and every closure reads the cell when it runs.

A name defined again with no closure reading it, or only after the last
closure that reads it, is a new value under an old name that no one can
observe; it is not refused. A parameter counts as the name's first
definition, a nested `def` as a definition, and `set!` as a later one; a
`set!` in a `while` body counts as after every closure that `while` makes,
since its next pass runs after them. A block or closure that defines the name
itself holds its own from that definition on: a read before it, or in a
branch that does not reach it, reads the outer name and counts. A closure
made inside the value of a later definition counts as made before it, even
when it runs only there (a test passed straight to `filter`); give that value
a new name, or hold the name in a cell. `blue check --fix` rewrites the name
into a cell when each definition is `x = …` in the body that owns it (a
destructured `[a, x] = …` or `{x:} = …` is not), no `set!` writes it, no code
reads the name before its first one, and every read is surely the outer name
or surely a block's own; elsewhere the cell is a suggestion, which `--fix`
leaves.
The walker and the VM agree on what such a program means, so a program that
observes a shared frame on purpose (a test that a process carries its frames
across a move) takes `# waive B0102: reason` above the definition.",
    }
    B0103 {
        slug: "comment-form",
        severity: Error,
        fix: Suggested,
        law: "a note is a `#` comment, never a call to `comment`",
        witness: "comment(\"hello\")\n",
        waivable: true,
        explanation: "\
`comment(anything)` evaluates nothing and answers `nil`, so it is a note
written as code. blue has one spelling for a note, the `#` line, which no
rule reads and no tree carries. Write the text as a `#` line above the code
it explains; where the call stood as a value, write `nil`. The rule follows
resolution, so a program's own `comment` is left alone. No fix is applied,
because only the author knows where the note belongs.",
    }
    B0104 {
        slug: "undocumented-program",
        severity: Error,
        fix: Machine,
        law: "a definition of a program that is kept has a `@doc`",
        witness: "# kagi is one.\ndef kagi()\n  1\nend\n",
        waivable: true,
        role: "kept",
        explanation: "\
A program is read by the next person who changes it, so each of its
definitions (each top-level `def`, `defmacro` and `name = value`) says what it
is for: `@doc` above it, one sentence that starts with the definition's name.

    @doc \"\"\"
    secret: The secret in a file.
    \"\"\"
    def secret(path)

An example is welcome and not owed: many programs act when they load, and a
bidama's words are the ones other files call (B0056 and B0057 hold those).

A program is kept when a git repository or a project with a Bluefile.lock
holds it. A file outside both, and a program handed over as text, is free to
say nothing. `blue check --fix` writes the `@doc` from the `#` block directly
above the definition; where there is none it offers one to fill in.",
    }
}

impl Code {
    /// This code's registry row.
    #[must_use]
    pub fn rule(self) -> &'static Rule {
        RULES
            .iter()
            .find(|r| r.code == self)
            .expect("rules! builds one row per code")
    }

    /// The severity a diagnostic with this code carries.
    #[must_use]
    pub fn severity(self) -> Severity {
        self.rule().severity
    }

    /// Parse `B0001`. `None` for anything not in the registry.
    #[must_use]
    pub fn parse(s: &str) -> Option<Code> {
        Code::ALL.iter().copied().find(|c| c.as_str() == s)
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Every code has an explanation, a law, a slug and a witness.** The
    /// macro makes each field syntactically required; this makes each one
    /// non-empty, which the macro cannot.
    ///
    /// Red run (2026-09-29): B0008's `explanation` set to `"   "`:
    /// `B0008 has an empty explanation`.
    #[test]
    fn every_code_has_an_explanation() {
        for r in RULES {
            assert!(
                !r.explanation.trim().is_empty(),
                "{} has an empty explanation",
                r.code
            );
            assert!(!r.law.trim().is_empty(), "{} has an empty law", r.code);
            assert!(!r.witness.trim().is_empty(), "{} has no witness", r.code);
            assert!(
                r.slug.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
                "{} slug `{}` is not kebab-case",
                r.code,
                r.slug
            );
        }
    }

    /// Codes are unique, ordered, and spelled `B` + four digits, so a reader
    /// can sort them and a new one has an obvious next number.
    #[test]
    fn codes_are_unique_ordered_and_well_formed() {
        let names: Vec<&str> = Code::ALL.iter().map(|c| c.as_str()).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(names, sorted, "codes must be unique and in order");
        for n in names {
            assert!(
                n.len() == 5 && n.starts_with('B') && n[1..].chars().all(|c| c.is_ascii_digit()),
                "`{n}` is not B + four digits"
            );
            assert_eq!(Code::parse(n).map(Code::as_str), Some(n));
        }
        assert_eq!(RULES.len(), Code::ALL.len());
    }

    #[test]
    fn an_unknown_code_does_not_parse() {
        assert_eq!(Code::parse("B9999"), None);
        assert_eq!(Code::parse("b0001"), None);
    }
}
