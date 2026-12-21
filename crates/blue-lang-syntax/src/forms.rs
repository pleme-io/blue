//! The surface forms, one row each: how a form is written, the tatara-lisp
//! tree it lowers to, and one line on what it means.
//!
//! This is the table `blue reference` prints as the grammar card. A reference
//! written by hand next to a parser drifts the first time the parser changes;
//! here every row's `example` is parsed by the real parser in
//! `every_form_lowers_as_its_row_says`, and the tree must be exactly
//! `lowers_to`. So a row that stops being true is a red build, not a stale
//! document.
//!
//! Operators live in [`crate::parse::INFIX`] and reserved words in
//! [`crate::parse::SURFACE_KEYWORDS`] / [`crate::parse::BLOCK_KEYWORDS`],
//! each with its own line; this table holds the forms that are neither.

/// One surface form.
#[derive(Clone, Copy, Debug)]
pub struct Form {
    /// The form as an author writes it. Parsed by the gate.
    pub example: &'static str,
    /// The tree `example` parses to, as `Sexp`'s `Display` prints it.
    pub lowers_to: &'static str,
    /// One line for a reader.
    pub doc: &'static str,
}

/// Every surface form that is not an operator or a keyword.
pub const FORMS: &[Form] = &[
    Form {
        example: "42",
        lowers_to: "42",
        doc: "An Int. Six or more digits are grouped by threes, 1_000_000; fewer are not (B0033).",
    },
    Form {
        example: "3.5",
        lowers_to: "3.5",
        doc: "A Float.",
    },
    Form {
        example: "\"text\"",
        lowers_to: "\"text\"",
        doc: "A string. Escapes: \\n, \\t, \\r, \\f, \\b, \\v, \\a, \\e, \\0, \\\", \\\\, \\u{1b}; a character a reader cannot see is always escaped (B0033).",
    },
    Form {
        example: "\"n = #{n}!\"",
        lowers_to: "(concat (concat \"n = \" n) \"!\")",
        doc: "Interpolation: any expression inside `#{…}`, rendered with to_s. A literal `#{` is written `\"#\\u{7b}\"`, as the formatter prints it (B0033).",
    },
    Form {
        example: ":done",
        lowers_to: ":done",
        doc: "A keyword: a name as a value. Like a name, it may end in `?` or `!`: `:pair?`, `:save!`.",
    },
    Form {
        example: "[1, \"a\"]",
        lowers_to: "(list 1 \"a\")",
        doc: "A list. `xs[i]` reads position i, counting from 0, and is nil past either end; it is the one spelling of `nth(i, xs)` (B0066).",
    },
    Form {
        example: "%w[a b]",
        lowers_to: "(list \"a\" \"b\")",
        doc: "A list of strings, one per word, separated by spaces. The formatter writes any literal list of two or more such strings this way. Only [ ] delimits it, and a word holds no , \" ' # \\ [ ].",
    },
    Form {
        example: "%i[a b]",
        lowers_to: "(list :a :b)",
        doc: "A list of keywords, one per name: [:a, :b], written this way from two names on.",
    },
    Form {
        example: "{a: 1, \"k\" => 2}",
        lowers_to: "(hash-map :a 1 \"k\" 2)",
        doc: "A map. `a:` is the keyword key :a; `=>` takes any key. Read a keyword key as `m[:k]`, the one spelling of `get(m, :k)` (B0066), and a key held in a variable as `get(m, k)`; extend with `assoc(m, k, v)`.",
    },
    Form {
        example: "xs[0]",
        lowers_to: "(nth 0 xs)",
        doc: "A read by brackets: `xs[0]` is position 0, nil past either end, and `m[:k]` is the key :k, nil when absent; the one spelling of `nth(0, xs)` and `get(m, :k)` (B0066). A key held in a variable is read with `get(m, k)`, since `m[k]` reads a position.",
    },
    Form {
        example: "{a:, b:}",
        lowers_to: "(hash-map :a a :b b)",
        doc: "A map whose values are the variables of the same names: `{a:}` is `{a: a}`, written the short way (B0046). Mix it with `{a:, n: 1}`.",
    },
    Form {
        example: "{**a, b: 1}",
        lowers_to: "(blue-merge (blue-splice a) (hash-map :b 1))",
        doc: "A map that inherits every key of a map, `**a`, and lets a later entry override it. nil spreads as an empty map; anything else that is not a map is a type error. The map sibling of the splat `*xs`.",
    },
    Form {
        example: "f(x, **a, b: 1)",
        lowers_to: "(f x (blue-kwargs (blue-splice a) (hash-map :b 1)))",
        doc: "A call whose last argument is the map built from `**` spreads and entries, `f(x, {**a, b: 1})` without the braces. Entries after a `**` are the call's last argument, so it cannot also carry a splat `*xs`.",
    },
    Form {
        example: "a::b::c(x)",
        lowers_to: "(a/b/c x)",
        doc: "A qualified name, as deep as the levels of a bidama go: `a::b::c` is `c` in level `a/b`. Its full path is its one spelling, whatever the `use` (B0076). One symbol in the tree.",
    },
    Form {
        example: "record point(x, y: Int)",
        lowers_to: "(blue-record point point? :x (:y Int))",
        doc: "A named structure, at a file's top level: point(1, 2) and point({x: 1, y: 2}) construct one, refusing a missing or unknown field at check and at run time, point?(v) is its predicate, p.x reads a field, point(**p, x: 3) is an updated copy. A value is a map carrying its name: == includes the name, and it crosses JSON as {\"$record\": \"point(x,y)\", ...}. A map whose keys no longer match that name, after assoc or a spread, is a plain map. A field type is Int, Float, Str, Bool, Sym, Nil, Map, List(T) or a record, checked at construction. struct and class are refused, naming this.",
    },
    Form {
        example: "union shape = circle(r: Float) | rect(w: Float, h: Float)",
        lowers_to: "(blue-union shape shape? (blue-record circle circle? (:r Float)) (blue-record rect rect? (:w Float) (:h Float)))",
        doc: "A closed set of records, at a file's top level: each arm is a record with all a record gives (constructor, predicate, field reads, JSON), and shape?(v) is true for a value of any arm. A case whose `when` arms test a union's records and that has no `else` names every arm, or the check stage refuses it (B0081), naming the arms it misses. An arm may start a line with `|`. union stays a free name everywhere else.",
    },
    Form {
        example: "x = 5",
        lowers_to: "(define x 5)",
        doc: "A binding, only as a statement. There is no `let`; a binding lasts to the end of its body.",
    },
    Form {
        example: "x = f(y)?",
        lowers_to: "(define x (blue-try (f y)))",
        doc: "`?` after a call takes a result (kyohi's declared `result` union, built by kyohi::ok and kyohi::refused, or the map {ok: true, value: v} / {ok: false, refusal: r}) or an option (umu::some, umu::none): a refusal or a none is returned from the function at once, through a guard `return`; otherwise the expression is the value. It ends a statement of a def body, `x = f(y)?` or `f(y)?`; anywhere else it is a parse error. Any other value raises :usage.",
    },
    Form {
        example: "[a, *rest] = xs",
        lowers_to: "(blue-bind (list a (blue-splice rest)) xs)",
        doc: "A destructuring binding, only as a statement: a list pattern `[a, b]` or a map pattern `{name:}` on the left binds each name it holds. A value that does not fit raises :pattern, naming the pattern; it never binds nil. The same patterns destructure in a `when`.",
    },
    Form {
        example: "case s\nwhen rect(w, h)\n  w * h\nwhen [x, *rest]\n  rest\nwhen {name:}\n  name\nend",
        lowers_to: "(let ((case-subject s)) (cond ((equal? case-subject (rect w h)) (* w h)) ((equal? case-subject (list x (blue-splice rest))) rest) ((equal? case-subject (hash-map :name name)) name) (else ())))",
        doc: "A `when` pattern destructures: rect(w, h) matches a record of the program by position, [x, *rest] a list of at least one, {name:} a map or record holding :name. Inside a pattern a name binds, `_` matches anything and a literal compares with ==. A pattern with no name in it compares by value, as before. rect(w, h) covers the arm rect for B0081; rect(w, 1) does not.",
    },
    Form {
        example: "f(x, y)",
        lowers_to: "(f x y)",
        doc: "A call. This is the one form the formatter writes, except for a function that takes no parameters: that is called by its bare name, `now_ms`, never `now_ms()` (B0023), and passed as a value as `() -> now_ms`.",
    },
    Form {
        example: "f(a, *xs)",
        lowers_to: "(apply f a xs)",
        doc: "A splat: the list's elements are the call's last arguments. The one spelling of apply(f, a, xs) with f a name (B0042).",
    },
    Form {
        example: "(x) -> x * 2",
        lowers_to: "(lambda (x) (* x 2))",
        doc: "An anonymous function of one expression, a value: `map((x) -> x * 2, xs)`, and `() -> now_ms` for one that takes nothing. A body over several lines is `fn(x)`, its statements and `end`; a one-line `fn … end` is written as the arrow (B0024).",
    },
    Form {
        example: "(a, *rest) -> rest",
        lowers_to: "(lambda (a &rest rest) rest)",
        doc: "A rest parameter: `*name` last in a def, fn or arrow parameter list collects the remaining arguments into a list, the signature-side sibling of the call-side splat. A call passes every fixed parameter and any number more.",
    },
    Form {
        example: "def f(a, b?)\n  b\nend",
        lowers_to: "(define (f a &optional b) b)",
        doc: "An optional parameter: `name?` after the required ones in a def is nil when the call leaves it out. A call passes every required parameter and up to the optional ones; more raises, naming the range. A required or rest parameter cannot follow an optional one.",
    },
    Form {
        example: "cap.status",
        lowers_to: "(blue-field cap :status)",
        doc: "A field read: a map's keyword or string key, a keyed list such as exec_capture's result or a parsed JSON object, or an error's kind, message, data, cause or trace. A missing field raises naming the fields there are; `m[:k]` reads one that may be absent, nil when it is.",
    },
    Form {
        example: "x == nil",
        lowers_to: "(blue-field x :nil?)",
        doc: "A nil test: x.nil? is true of nil and of nothing else. Read, and written x.nil?, from nil?(x), x == nil and nil == x (B0047).",
    },
    Form {
        example: "(x.f)(y)",
        lowers_to: "((blue-field x :f) y)",
        doc: "A call of the function the field f holds: the field is read, then called. x.f(y) reads two ways, the call f(x, y) or this one, so it is refused in every door, naming both (B0028).",
    },
    Form {
        example: "xs |> f(a)",
        lowers_to: "(f xs a)",
        doc: "A pipe: the value becomes the FIRST argument. Read, and written f(xs, a) (B0028). map(f, xs) is function-first: xs |> map(f) is map(xs, f), an error.",
    },
    Form {
        example: "not x",
        lowers_to: "(not x)",
        doc: "Negation; `!x` is read and written `not x` (B0025).",
    },
    Form {
        example: "-x",
        lowers_to: "(- 0 x)",
        doc: "Unary minus. The formatter writes 0 - x as -x.",
    },
    Form {
        example: "use(\"retsu\")",
        lowers_to: "(use \"retsu\")",
        doc: "Import a level and every level below it. A definition is reached by its full path, `retsu::first`, or bare where the `use` lists it, `use(\"retsu\", [:first])` (B0012). Where a level is found: docs/NAMESPACES.md.",
    },
    Form {
        example: "raise(:parse, \"bad row\")",
        lowers_to: "(raise :parse \"bad row\")",
        doc: "Raise an error; raise(:k, \"m\", {data: d, cause: e}) attaches data and the error it wraps, raise(e) raises e again. throw(error(…)) is read as this (B0037).",
    },
    Form {
        example: "risky(x) rescue fallback",
        lowers_to: "(try (risky x) (catch (_) fallback))",
        doc: "The value of risky(x), or fallback when it raises. It binds loosest of all, level with |>, and the two read left to right: `-2 rescue 0 |> abs()` is 2: the pipe takes the value of the whole rescue, and blue writes it `abs(-2 rescue 0)` (B0028).",
    },
    Form {
        example: "begin\n  risky(x)\nrescue :timeout as e\n  wait(e)\nend",
        lowers_to: "(try (risky x) (catch (rescued-error) (cond ((blue-rescues? rescued-error :timeout) (let ((e rescued-error)) (wait e))) (else (blue-reraise rescued-error)))))",
        doc: "Catch by kind, binding the error; `rescue e` (last) catches every error, an unmatched kind raises again, and `ensure` runs on both paths. A def body takes the same clauses without begin.",
    },
    Form {
        example: "test \"isolated\", {satisfies: [:nist_ac_6], target: parse}\n  assert parse(1)\nend",
        lowers_to: "(deftest \"isolated\" (blue-test-meta (hash-map :satisfies (list :nist_ac_6) :target parse)) (blue-assert '(parse 1) (parse 1)))",
        doc: "A test that declares the controls it verifies, each a catalog keyword (:nist_ac_6 is NIST_SP_800_53R5_AC_6, B0069), and the definition it targets. `blue test --facts` hands both, with each one's def_hash, to tameshi. It may also declare `kind:` (one of :unit, :property, :snapshot, :contract, :integration, :rendering, :e2e), `allow:` (the host capabilities it runs held to) and `fakes:`. Written satisfies, target, kind, allow, fakes, each list sorted (B0068).",
    },
    Form {
        example: "@doc \"\"\"\ninc adds one to a number.\n\n    inc(1) #=> 2\n\"\"\"\ndef inc(n)\n  n + 1\nend",
        lowers_to: "(blue-doc \"inc adds one to a number.\\n\\n    inc(1) #=> 2\" (define (inc n) (+ n 1)))",
        doc: "Documents the definition below it: one sentence of intent starting with its name, then an indented example whose `expr #=> value` lines `blue test` runs as tests. A heredoc: no escapes, no interpolation. Everything else about a definition is derived (B0056–B0060).",
    },
    Form {
        example: "@moduledoc \"\"\"\nkazu holds the number verbs.\n\n    kazu::clamp(9, 1, 5) #=> 5\n\"\"\"",
        lowers_to: "(blue-moduledoc \"kazu holds the number verbs.\\n\\n    kazu::clamp(9, 1, 5) #=> 5\")",
        doc: "Documents a whole file, a bidama: its purpose and one whole example. The first form of the file.",
    },
    Form {
        example: "@proof :off, \"a hash wraps on purpose\"\ndef mix(h, x)\n  h * 31 + x\nend",
        lowers_to: "(blue-proof :off \"a hash wraps on purpose\" (define (mix h x) (+ (* h 31) x)))",
        doc: "Declares the proof posture of the def below it, or over the `@moduledoc` of the whole file: :off, :audit (`blue check` and `blue test` list the def's goals) or :strict (a goal no proof fills refuses the def, by name; its siblings still run). The nearest declaration wins: def, file, the Bluefile's `proof(mode)`, then the implicit default. One weaker than the posture around it says why. Out of def_hash, like `@waive`.",
    },
];

#[cfg(test)]
mod tests {
    use super::FORMS;
    use crate::parse::{
        keyword_doc, parse_program_documented, BLOCK_KEYWORDS, INFIX, SURFACE_KEYWORDS,
    };

    fn lowered(src: &str) -> String {
        parse_program_documented(src)
            .unwrap_or_else(|e| panic!("`{src}` does not parse: {e}"))
            .iter()
            .map(|f| f.to_sexp().to_string())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Red run, 2026-09-29: changing the pipe row's `lowers_to` to
    /// `(f a xs)` failed with "`xs |> f(a)` lowers to (f xs a), and its row
    /// says (f a xs)".
    #[test]
    fn every_form_lowers_as_its_row_says() {
        for form in FORMS {
            let got = lowered(form.example);
            assert_eq!(
                got, form.lowers_to,
                "`{}` lowers to {got}, and its row says {}",
                form.example, form.lowers_to
            );
        }
    }

    /// Red run, 2026-09-29: emptying the `"%"` row's doc failed with
    /// "the operator `%` has no doc"; deleting the `"case"` arm of
    /// `keyword_doc` failed with "the keyword `case` has no doc".
    #[test]
    fn every_operator_and_keyword_is_described() {
        for op in INFIX {
            assert!(
                !op.doc.trim().is_empty(),
                "the operator `{}` has no doc",
                op.op
            );
        }
        for word in SURFACE_KEYWORDS.iter().chain(BLOCK_KEYWORDS) {
            assert!(
                !keyword_doc(word).trim().is_empty(),
                "the keyword `{word}` has no doc"
            );
        }
        for form in FORMS {
            assert!(
                !form.doc.trim().is_empty(),
                "the form `{}` has no doc",
                form.example
            );
        }
    }
}
