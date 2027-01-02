//! The judges of what `blue check --fix` decides by itself
//! (docs/FIX-JUDGEMENT.md §6).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use blue_lang_check::names::Target;
use blue_lang_check::{fixes, Applicability, Code, RULES};
use blue_lang_mondou::settle::{Applied, Left, Limits, Ran, Site};
use blue_lang_pkg::load_path::LoadPath;
use blue_lang_pkg::witness::World;
use blue_lang_runtime::pipeline::{check_entry, in_entry, syntax_finding, Checked, Checking};
use blue_lang_runtime::uses::{Entry, Loader};
use blue_lang_syntax::{Span, Spanned, SpannedForm};

fn ran(checked: &Checked, steps: usize) -> Ran {
    let (passed, failed) = blue_lang_test::shown_hostless(checked, steps);
    Ran { passed, failed }
}

struct End {
    text: String,
    applied: Vec<Applied>,
    left: Vec<Left>,
    later: usize,
}

fn fixed(text: &str, loader: &dyn Loader, path: &Path) -> End {
    let site = Site {
        path: Some(path),
        loader,
        tests: Some(&ran),
        limits: Limits::default(),
        rules: &|_| 0,
    };
    let mut end = End {
        text: text.to_string(),
        applied: Vec::new(),
        left: Vec::new(),
        later: 0,
    };
    for _ in 0..64 {
        let text = end.text.clone();
        let entry = || Entry {
            path: Some(path),
            text: &text,
        };
        let syntax = syntax_finding(entry(), loader);
        let checked = match &syntax {
            Some(_) => None,
            None => match check_entry(entry(), loader, None, Checking::WithTests) {
                Ok(c) => Some(c),
                Err(_) => return end,
            },
        };
        if let Some(c) = &checked {
            let all = c.outcome.diagnostics.iter().chain(&c.outcome.census);
            let (sure, n) = fixes::apply_fixes(
                all.map(|d| (d.top_level, d.fixes.as_slice())),
                &|i| in_entry(c, i),
                &text,
            );
            if n > 0 && sure != text {
                end.text = blue_lang_fmt::format_source_lossless(&sure).unwrap_or(sure);
                continue;
            }
        }
        let pass = site
            .settle(&text, checked.as_ref(), syntax.as_ref())
            .expect("the judge of fixes answers");
        for a in &pass.applied {
            if let Some(line) = a.proof.to_string().rsplit("on line ").next().and_then(|n| {
                let digits = n.trim_end_matches(']');
                digits.parse::<usize>().ok()
            }) {
                let said = text.lines().nth(line - 1).unwrap_or_default();
                assert!(said.contains(" #=> "), "{a:?} names line {line}: {said:?}");
            }
        }
        end.applied.extend(pass.applied);
        end.left = pass.left;
        end.later = pass.later;
        match pass.text {
            Some(t) => end.text = t,
            None => return end,
        }
    }
    panic!("no end to the fixes of:\n{text}");
}

fn codes(text: &str, loader: &dyn Loader, path: &Path) -> Vec<Code> {
    let entry = Entry {
        path: Some(path),
        text,
    };
    if let Some(d) = syntax_finding(entry, loader) {
        return vec![d.code];
    }
    let entry = Entry {
        path: Some(path),
        text,
    };
    check_entry(entry, loader, None, Checking::WithTests).map_or_else(
        |_| Vec::new(),
        |c| {
            let all = c.outcome.diagnostics.iter().chain(&c.outcome.census);
            let own = all.filter(|d| in_entry(&c, d.top_level));
            own.map(|d| d.code).collect()
        },
    )
}

fn suggested() -> impl Iterator<Item = &'static blue_lang_check::Rule> {
    RULES.iter().filter(|r| {
        blue_lang_pkg::witness::repaired(r)
            .is_ok_and(|done| done.applicability == Applicability::MaybeIncorrect)
    })
}

#[test]
fn every_suggested_rule_is_settled_or_left_with_its_reason_on_its_witness() {
    let mut wrong = Vec::new();
    for r in suggested() {
        let world = World::of(r);
        let path = Path::new("witness.b");
        let end = fixed(r.witness, &world, path);
        let own: Vec<&Applied> = end.applied.iter().filter(|a| a.code == r.code).collect();
        let left: Vec<&Left> = end
            .left
            .iter()
            .filter(|l| l.finding.code == r.code)
            .collect();
        println!(
            "RULE {} {} applied {:?} left {:?}",
            r.code,
            r.slug,
            own.iter().map(|a| a.proof.kind()).collect::<Vec<_>>(),
            left.iter()
                .map(|l| (
                    l.wait.kind(),
                    l.choices
                        .iter()
                        .map(|c| c.reason.as_str())
                        .collect::<Vec<_>>()
                ))
                .collect::<Vec<_>>()
        );
        if std::env::var("SHOW").is_ok_and(|s| s.contains(r.code.as_str())) {
            println!("--- {}\n{}\n---\n{:?}", r.code, end.text, end.applied);
        }
        let gone = !codes(&end.text, &world, path).contains(&r.code);
        if own.is_empty() && left.is_empty() && !gone {
            wrong.push(format!("{}: neither applied nor left", r.code));
        }
        for never in [Code::B0007, Code::B0069, Code::B0099, Code::B0100] {
            if end.applied.iter().any(|a| a.code == never) {
                wrong.push(format!("{}: applied a fix of {never}", r.code));
            }
        }
        let again = fixed(&end.text, &world, path);
        if again.text != end.text {
            wrong.push(format!("{}: a second run changed the file", r.code));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A finding a rule only counts can be the shadow of a fault: with the call in
/// the test misspelled, the definition looks untested. The fault is repaired,
/// and no test is added for the shadow.
#[test]
fn a_counted_finding_waits_for_what_refuses_the_file() {
    let was = "@doc \"\"\"\nscore: twice a number.\n\n    score(2) #=> 4\n\"\"\"\ndef score(n)\n  n * 2\nend\n\ntest \"score doubles\"\n  assert score(3) == 6\nend\n";
    let seeded = was.replace("assert score", "assert scoer");
    let rule = RULES
        .iter()
        .find(|r| r.code == Code::B0090)
        .expect("a rule");
    let world = World::of(rule);
    let path = Path::new("witness.b");
    assert!(codes(&seeded, &world, path).contains(&Code::B0090));
    let end = fixed(&seeded, &world, path);
    assert_eq!(end.text, was, "{:?}", end.applied);
    assert!(end.applied.iter().any(|a| a.code == Code::B0001));
}

/// The program that has the evidence a rule's proof asks for, the proof, and a
/// line the program holds once it is applied.
const PROVED: &[(Code, &str, &str, &str)] = &[
    (
        Code::B0001,
        "def doubled(n)\n  n * 2\nend\n\ntest \"doubled\"\n  assert douled(2) == 4\nend\n",
        "told",
        "assert doubled(2) == 4",
    ),
    (
        Code::B0003,
        "def f(a: Int) -> Str\n  a + 1\nend\n\ntest \"f\"\n  assert f(1) == 2\nend\n",
        "told",
        "def f(a: Int) -> Int",
    ),
    (
        Code::B0004,
        "def f(s: Str) -> Int\n  s + 1\nend\n\ntest \"f\"\n  assert f(\"2\") == 3\nend\n",
        "told",
        "to_int!(s) + 1",
    ),
    (
        Code::B0005,
        "def add(a: Int, b: Int) -> Int\n  a + b\nend\n\ntest \"add\"\n  assert add(1, \"2\") == 3\nend\n",
        "told",
        "add(1, to_int!(\"2\"))",
    ),
    (
        Code::B0006,
        "def third(xs)\n  xs[2]\nend\n\ntest \"third\"\n  assert third([1, 2, 3] == 3\nend\n",
        "told",
        "third([1, 2, 3])",
    ),
    (
        Code::B0011,
        "use(\"retsu\")\n\ntest \"size\"\n  assert retsu::sizee([1]) == 1\nend\n",
        "told",
        "retsu::size([1])",
    ),
    (
        Code::B0053,
        "def put(m)\n  assoc(m, :a, 1)\n  m\nend\n\ntest \"put\"\n  assert put({b: 2}) == {b: 2, a: 1}\nend\n",
        "told",
        "m = assoc(m, :a, 1)",
    ),
    (
        Code::B0080,
        "def f(xs)\n  map((x) -> return x, xs)\nend\n\ntest \"f\"\n  assert f([1, 2]) == [1, 2]\nend\n",
        "told",
        "map((x) -> x, xs)",
    ),
    (
        Code::B0009,
        "use(\"kagi_a\", [:kagi])\nuse(\"kagi_b\", [:kagi])\n\ntest \"kagi\"\n  assert kagi == 2\nend\n",
        "told",
        "use(\"kagi_b\", [:kagi])",
    ),
    (
        Code::B0020,
        "use(\"kagi_a\")\n\ntest \"kagi\"\n  assert kagi_a + 1 == kagi_a::kagi + 1\nend\n",
        "told",
        "assert kagi_a::kagi + 1 == kagi_a::kagi + 1",
    ),
    (
        Code::B0061,
        "def prepared(opts)\n  opts[:variables]\nend\n\ntest \"prepared\"\n  assert prepared({varables: 1}) == 1\nend\n",
        "only",
        "prepared({variables: 1})",
    ),
    (Code::B0073, "path = \"retsu\"\nuse(path, [:size])\n\nsize([1])\n", "only", "use(\"retsu\", [:size])"),
    (
        Code::B0091,
        "@doc \"\"\"\nkagi gives back a count.\n\n    refused(() -> kagi(-1)) #=> :negative\n\"\"\"\ndef kagi(n)\n  if n < 0\n    raise(:negative, \"no\")\n  end\n  n\nend\n\ndef refused(f)\n  begin\n    f()\n  rescue e\n    e.kind\n  end\nend\n\ntest \"kagi\"\n  assert kagi(2) == 2\nend\n",
        "fact",
        "== :negative",
    ),
    (
        Code::B0095,
        "@doc \"\"\"\nkagi adds b when given.\n\n    kagi(1, 5) #=> 6\n\"\"\"\ndef kagi(a, b?)\n  if b.nil?\n    a\n  else\n    a + b\n  end\nend\n\ntest \"kagi\"\n  assert kagi(1) == 1\nend\n",
        "fact",
        "assert kagi(1, 5) == 6",
    ),
    (
        Code::B0096,
        "@doc \"\"\"\nkagi answers 1 when enabled.\n\n    kagi({enabled: false}) #=> 0\n\"\"\"\ndef kagi(cfg)\n  if cfg[:enabled]\n    1\n  else\n    0\n  end\nend\n\ntest \"kagi\"\n  assert kagi({enabled: true}) == 1\nend\n",
        "fact",
        "assert kagi({enabled: false}) == 0",
    ),
];

#[test]
fn a_rule_is_applied_when_the_file_holds_its_proof() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gen/proved.b");
    let mut wrong = Vec::new();
    for (code, text, proof, line) in PROVED {
        let rule = RULES.iter().find(|r| r.code == *code).expect("a rule");
        let (near, world) = (LoadPath::for_entry(&path), World::of(rule));
        let tested = *proof == "fact"
            || !rule.imports.is_empty() && !matches!(code, Code::B0011 | Code::B0073);
        let loader: &dyn Loader = if tested { &world } else { &near };
        let path = if tested {
            Path::new("witness.b")
        } else {
            &path
        };
        let before = codes(text, loader, path);
        let end = fixed(text, loader, path);
        let by = end.applied.iter().any(|a| a.proof.kind() == *proof);
        let gone = !codes(&end.text, loader, path).contains(code);
        if !by || !gone || !before.contains(code) || !end.text.contains(line) {
            wrong.push(format!(
                "{code}: found {before:?}, applied {:?}, left {:?}\n{}",
                end.applied,
                end.left
                    .iter()
                    .map(|l| (
                        l.finding.code,
                        l.choices
                            .iter()
                            .map(|c| (&c.fix.message, &c.reason))
                            .collect::<Vec<_>>()
                    ))
                    .collect::<Vec<_>>(),
                end.text
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

#[test]
fn a_repair_is_not_blamed_for_the_descriptions_a_broken_file_hid() {
    let dir = std::env::temp_dir().join(format!("blue-settle-hid-{}", std::process::id()));
    std::fs::create_dir_all(dir.join(".git")).expect("a repository");
    let path = dir.join("third.b");
    let broken =
        "def third(xs)\n  xs[2]\nend\n\ntest \"third\"\n  assert third([1, 2, 3] == 3\nend\n";
    std::fs::write(&path, broken).expect("writes the program");
    let end = fixed(broken, &LoadPath::for_entry(&path), &path);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        end.text.contains("assert third([1, 2, 3]) == 3"),
        "{}",
        end.text
    );
    let left: Vec<Code> = end.left.iter().map(|l| l.finding.code).collect();
    assert_eq!(left, [Code::B0104], "the description is still asked for");
}

/// Each of these faults hides the tests from the others.
#[test]
fn faults_that_hide_the_tests_from_each_other_are_told_together() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gen/proved.b");
    let near = LoadPath::for_entry(&path);
    let two = "def tally(words)\n  kept = filter((w) -> lenght(w) > 3, words)\n  lenght(kept)\nend\n\ndef shout(text)\n  upcas(text)\nend\n\ntest \"tally\"\n  assert tally(%w[a blue]) == 1\nend\n\ntest \"shout\"\n  assert shout(\"a\") == \"A\"\nend\n";
    let end = fixed(two, &near, &path);
    let was = two.replace("lenght", "length").replace("upcas(", "upcase(");
    assert_eq!(end.text, was, "{:?} {:?}", end.applied, end.left);
    assert_eq!(end.applied.len(), 3, "{:?}", end.applied);
    assert!(end.applied.iter().all(|a| a.proof.kind() == "told"));
}

#[test]
fn a_fault_no_test_reaches_leaves_every_fault_beside_it_to_the_person() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gen/proved.b");
    let near = LoadPath::for_entry(&path);
    for text in [
        "def tally(words)\n  lenght(words)\nend\n\ndef shout(text)\n  upcas(text)\nend\n\ntest \"tally\"\n  assert tally([\"a\", \"blue\"]) == 2\nend\n",
        "def tally(words)\n  lenght(words)\nend\n\ndef shout(text)\n  upcas(text)\nend\n",
        "def tally(words)\n  lenght(words)\nend\n\ndef shout(text)\n  upcas(text)\nend\n\ntest \"both\"\n  assert tally([\"a\"]) == 7\n  assert shout(\"a\") == \"A\"\nend\n",
    ] {
        let end = fixed(text, &near, &path);
        assert_eq!(end.text, text, "{:?}", end.applied);
        assert_eq!(end.left.iter().filter(|l| l.finding.code == Code::B0001).count(), 2);
    }
}

/// What no proof may take, whatever the tests of the file say.
#[test]
fn a_stand_in_and_a_false_example_are_left_to_the_person() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gen/proved.b");
    let near = LoadPath::for_entry(&path);
    let stand_in =
        "def pair(a, b)\n  first([a, b])\nend\n\ntest \"pair\"\n  assert pair(1) == 1\nend\n";
    let end = fixed(stand_in, &near, &path);
    assert_eq!(end.text, stand_in, "{:?}", end.applied);
    assert!(end.left.iter().any(|l| l.finding.code == Code::B0072));

    let field = "record point(x, y)\n\ntest \"point\"\n  assert point(1).x == 1\nend\n";
    let end = fixed(field, &near, &path);
    assert_eq!(end.text, field, "{:?}", end.applied);

    let rule = RULES
        .iter()
        .find(|r| r.code == Code::B0090)
        .expect("a rule");
    let world = World::of(rule);
    let lie = "@doc \"\"\"\ntwice: a number, two times.\n\n    twice(2) #=> 5\n\"\"\"\ndef twice(n)\n  n * 2\nend\n";
    let end = fixed(lie, &world, Path::new("witness.b"));
    assert!(!end.text.contains("assert"), "{:?}", end.applied);
    assert!(end.left.iter().any(|l| l.finding.code == Code::B0090));
}

/// How many faults of one kind each program is given.
const EACH: usize = 3;

/// The programs seeded, spread evenly over every one there is.
const PROGRAMS: usize = 60;

fn number(name: &str, or: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(or)
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for p in entries.filter_map(Result::ok).map(|e| e.path()) {
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|e| e == "b") {
            out.push(p);
        }
    }
}

/// The programs of this checkout, or of the folders `SETTLE_ROOTS` names.
fn corpus() -> Vec<PathBuf> {
    let mut files = Vec::new();
    match std::env::var("SETTLE_ROOTS") {
        Ok(roots) => roots
            .split(':')
            .for_each(|r| sources(Path::new(r), &mut files)),
        Err(_) => {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            for at in ["bidamas", "examples", "gen", "spec"] {
                sources(&root.join(at), &mut files);
            }
        }
    }
    files.sort();
    let step = (files.len() / number("SETTLE_PROGRAMS", PROGRAMS)).max(1);
    let these = files.into_iter().step_by(step);
    these
        .skip(number("SETTLE_FROM", 0))
        .take(number("SETTLE_TAKE", usize::MAX))
        .collect()
}

fn checked(text: &str, loader: &dyn Loader, path: &Path) -> Option<Checked> {
    let entry = Entry {
        path: Some(path),
        text,
    };
    check_entry(entry, loader, None, Checking::WithTests).ok()
}

fn nodes<'a>(node: &'a Spanned, out: &mut Vec<&'a Spanned>) {
    out.push(node);
    match &node.form {
        SpannedForm::List(kids) => kids.iter().for_each(|k| nodes(k, out)),
        SpannedForm::Quote(k)
        | SpannedForm::Quasiquote(k)
        | SpannedForm::Unquote(k)
        | SpannedForm::UnquoteSplice(k) => nodes(k, out),
        _ => {}
    }
}

fn slipped(name: &str, nth: usize) -> String {
    let mut cs: Vec<char> = name.chars().collect();
    let at = 1 + nth % (cs.len() - 2);
    if nth % 2 == 0 {
        cs.swap(at, at + 1);
    } else {
        cs.remove(at);
    }
    cs.into_iter().collect()
}

fn put(text: &str, at: Span, new: &str) -> String {
    format!("{}{new}{}", &text[..at.start], &text[at.end..])
}

/// Each kind of fault: the rule it breaks, and the program with it.
fn faults(text: &str, c: &Checked) -> BTreeMap<Code, Vec<String>> {
    let mut out: BTreeMap<Code, Vec<String>> = BTreeMap::new();
    let mut add = |code: Code, with: String| out.entry(code).or_default().push(with);
    let said = |s: Span| text.get(s.start..s.end).unwrap_or("");
    for (n, r) in c.resolve().references.iter().enumerate() {
        let plain = matches!(r.ns, Target::Def(..) | Target::Builtin(_));
        if !plain || !in_entry(c, r.top_level) || said(r.span) != r.written.replace('/', "::") {
            continue;
        }
        let (level, name) = r.written.rsplit_once('/').unwrap_or(("", &r.written));
        if name.chars().count() < 4 || !name.is_ascii() {
            continue;
        }
        let at = Span::new(r.span.end - name.len(), r.span.end);
        let code = if level.is_empty() {
            Code::B0001
        } else {
            Code::B0011
        };
        add(code, put(text, at, &slipped(name, n)));
    }
    let Ok(forms) = blue_lang_syntax::parse_program_tree(text) else {
        return out;
    };
    let mut titles: Vec<Span> = Vec::new();
    for form in &forms {
        let items = form.as_list().unwrap_or_default();
        let head = items.first().and_then(Spanned::as_symbol);
        let mut all = Vec::new();
        nodes(form, &mut all);
        if head == Some("deftest") {
            let title = items[1].span;
            if let Some(before) = titles.last() {
                add(Code::B0039, put(text, title, said(*before)));
            }
            titles.push(title);
            for code in [
                Code::B0090,
                Code::B0091,
                Code::B0094,
                Code::B0095,
                Code::B0096,
            ] {
                add(code, put(text, form.span, ""));
            }
            if items.len() == 3 {
                let at = Span::new(title.end, title.end);
                add(Code::B0097, put(text, at, ", {fakes: [:valkey]}"));
            }
        }
        for n in all {
            let Some(kids) = n.as_list() else { continue };
            let head = kids.first().and_then(Spanned::as_symbol);
            let written = said(n.span);
            if head == Some("blue-assert") {
                let Some(e) = kids.last().and_then(Spanned::as_list) else {
                    continue;
                };
                if e.len() == 3 {
                    add(Code::B0088, put(text, n.span, said(e[1].span)));
                    add(Code::B0089, put(text, e[2].span, said(e[1].span)));
                }
            }
            if kids.len() > 2
                && written.ends_with(')')
                && head.is_some_and(|h| written.starts_with(&h.replace('/', "::")))
            {
                let (a, b) = (kids[kids.len() - 2].span, kids[kids.len() - 1].span);
                if a.end <= b.start {
                    add(Code::B0072, put(text, Span::new(a.end, b.end), ""));
                    let turned = put(&put(text, b, said(a)), a, said(b));
                    add(Code::B0005, turned.clone());
                    add(Code::B0062, turned);
                }
            }
            if let (Some("define" | "define-typed"), Some(name)) =
                (head, kids.get(1).and_then(Spanned::as_symbol))
            {
                if name.contains('_')
                    && name.is_ascii()
                    && said(kids[1].span) == name
                    && !std::ptr::eq(n, form)
                {
                    let mut camel = String::new();
                    for (i, part) in name.split('_').enumerate() {
                        let (first, rest) = part.split_at(part.len().min(1));
                        camel += &if i == 0 {
                            part.to_string()
                        } else {
                            first.to_uppercase() + rest
                        };
                    }
                    let inside = said(form.span);
                    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '?' | '!' | ':');
                    let mut now = String::new();
                    let mut from = 0;
                    for (i, _) in inside.match_indices(name) {
                        let before = inside[..i].chars().next_back().is_some_and(word);
                        let after = inside[i + name.len()..].chars().next().is_some_and(word);
                        if !before && !after {
                            now += &inside[from..i];
                            now += &camel;
                            from = i + name.len();
                        }
                    }
                    now += &inside[from..];
                    add(Code::B0040, put(text, form.span, &now));
                }
            }
            if kids.len() == 4 && head == Some("define-typed") {
                let of = said(n.span);
                for (was, now) in [
                    ("-> Int", "-> Str"),
                    ("-> Str", "-> Int"),
                    ("-> Bool", "-> Str"),
                ] {
                    if let Some(i) = of.find(was) {
                        let at = Span::new(n.span.start + i, n.span.start + i + was.len());
                        add(Code::B0003, put(text, at, now));
                    }
                }
            }
        }
        if let (Some("define"), Some(signature)) =
            (head, items.get(1).filter(|s| s.as_list().is_some()))
        {
            let line = said(form.span).lines().next().unwrap_or("");
            if line.starts_with("def ") {
                let at = Span::new(form.span.start, form.span.start);
                add(
                    Code::B0017,
                    put(text, at, &format!("{line}\n  nil\nend\n\n")),
                );
            }
            let _ = signature;
        }
    }
    for (i, arrow) in text.match_indices("() -> ") {
        let name = text[i + arrow.len()..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '?' | '!'))
            .map(char::len_utf8)
            .sum::<usize>();
        let after = text[i + arrow.len() + name..].chars().next();
        if name > 0 && matches!(after, Some(',' | ')' | '\n')) {
            add(Code::B0063, put(text, Span::new(i, i + arrow.len()), ""));
        }
    }
    if text.contains(":strict") {
        for of in ["Int", "Str", "Bool", "Float"] {
            for (i, was) in text.match_indices(&format!(") -> {of}\n")) {
                add(
                    Code::B0082,
                    put(text, Span::new(i + 1, i + was.len() - 1), ""),
                );
            }
        }
    }
    let tokens = blue_lang_syntax::lex(text).unwrap_or_default();
    for t in &tokens {
        if matches!(said(t.span), ")" | "]" | "}" | "end" | ",") {
            add(Code::B0006, put(text, t.span, ""));
        }
    }
    let keys = text.match_indices(": ").filter_map(|(i, _)| {
        let start = text[..i].rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))? + 1;
        (i - start >= 4 && matches!(text.as_bytes()[start - 1], b'{' | b' '))
            .then_some(Span::new(start, i))
    });
    for (n, at) in keys.enumerate() {
        add(Code::B0061, put(text, at, &slipped(said(at), n)));
    }
    out
}

fn docs(c: &Checked) -> Vec<String> {
    let own = c
        .program
        .forms()
        .iter()
        .enumerate()
        .filter(|(i, _)| in_entry(c, *i));
    own.filter_map(|(_, f)| blue_lang_syntax::doc::documented(f).map(|(t, _)| t.to_string()))
        .collect()
}

fn definitions(c: &Checked) -> Vec<blue_lang_runtime::def_hash::Shape> {
    c.entry_written_shapes()
}

#[derive(Default)]
struct Count {
    right: usize,
    wrong: Vec<String>,
    left: usize,
}

#[derive(Default)]
struct Told {
    programs: usize,
    counts: BTreeMap<Code, Count>,
    broken: Vec<String>,
}

fn judged(path: &Path, each: usize) -> Told {
    let mut one = Told::default();
    let Ok(text) = std::fs::read_to_string(path) else {
        return one;
    };
    let loader = LoadPath::for_entry(path);
    let Some(before) = checked(&text, &loader, path).filter(|c| c.outcome.ok()) else {
        return one;
    };
    let end = fixed(&text, &loader, path);
    let Some(after) = checked(&end.text, &loader, path) else {
        one.broken.push(format!(
            "{}: does not check after its fixes",
            path.display()
        ));
        return one;
    };
    one.programs = 1;
    let (was, now) = (ran(&before, 2_000_000), ran(&after, 2_000_000));
    if !was.passed.is_subset(&now.passed) || !now.failed.is_subset(&was.failed) {
        one.broken
            .push(format!("{}: its tests changed", path.display()));
    }
    if fixed(&end.text, &loader, path).text != end.text {
        one.broken
            .push(format!("{}: a second run changed it", path.display()));
    }
    let base: BTreeSet<Code> = codes(&end.text, &loader, path).into_iter().collect();
    for (code, with) in faults(&end.text, &after) {
        if base.contains(&code) {
            continue;
        }
        let step = (with.len() / each).max(1);
        for seeded in with.iter().step_by(step).take(each) {
            if !codes(seeded, &loader, path).contains(&code) {
                continue;
            }
            let done = fixed(seeded, &loader, path);
            let count = one.counts.entry(code).or_default();
            let sure = done.applied.iter().any(|a| a.code == code);
            let Some(c) = checked(&done.text, &loader, path) else {
                if sure {
                    count
                        .wrong
                        .push(format!("{}: does not check", path.display()));
                } else {
                    count.left += 1;
                }
                continue;
            };
            let shapes =
                |c: &Checked| -> BTreeSet<_> { definitions(c).iter().map(|s| s.hash).collect() };
            let told = ran(&c, 2_000_000);
            let as_it_was = c.meaning() == after.meaning() && docs(&c) == docs(&after);
            let says_as_much = done.applied.iter().all(|a| a.proof.kind() == "fact")
                && shapes(&c) == shapes(&after)
                && told.failed.is_subset(&now.failed);
            if !sure {
                count.left += 1;
            } else if as_it_was || says_as_much {
                count.right += 1;
            } else {
                count.wrong.push(format!(
                    "{}: {:?}",
                    path.display(),
                    done.applied
                        .iter()
                        .map(|a| format!("{} {} [{}]", a.id, a.message, a.proof))
                        .collect::<Vec<_>>()
                ));
            }
        }
    }
    one
}

#[test]
fn no_fix_of_a_seeded_fault_is_wrong_and_no_program_changes_what_its_tests_say() {
    let each = number("SETTLE_EACH", EACH);
    let files = corpus();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let all = std::sync::Mutex::new(Told::default());
    std::thread::scope(|scope| {
        for _ in 0..number("SETTLE_THREADS", 4) {
            let work = || loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let Some(path) = files.get(n) else { break };
                let began = std::time::Instant::now();
                let one = judged(path, each);
                println!(
                    "READ {} {:.1}s",
                    path.display(),
                    began.elapsed().as_secs_f32()
                );
                let mut all = all.lock().expect("no judge panicked");
                all.programs += one.programs;
                all.broken.extend(one.broken);
                for (code, c) in one.counts {
                    let sum = all.counts.entry(code).or_default();
                    sum.right += c.right;
                    sum.left += c.left;
                    sum.wrong.extend(c.wrong);
                }
            };
            std::thread::Builder::new()
                .stack_size(256 << 20)
                .spawn_scoped(scope, work)
                .expect("a thread");
        }
    });
    let Told {
        programs,
        counts,
        broken,
    } = all.into_inner().expect("no judge panicked");
    println!("PROGRAMS {programs}");
    let mut wrong = Vec::new();
    for (code, c) in &counts {
        println!(
            "SEEDED {code} right {} wrong {} left {}",
            c.right,
            c.wrong.len(),
            c.left
        );
        wrong.extend(c.wrong.iter().map(|w| format!("{code} {w}")));
    }
    assert!(programs > 0, "no program was read");
    wrong.extend(broken);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What `--fix` does to every program under `SETTLE_ROOTS`, on copies in
/// memory: a line of JSON for each, for a person to count. It fails when a
/// test that passed no longer does or a second run changes a copy.
#[test]
#[ignore = "reads every program of the repositories SETTLE_ROOTS names"]
fn the_corpus_is_counted_and_no_test_of_it_changes() {
    let files = corpus();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let wrong = std::sync::Mutex::new(Vec::new());
    let one = |path: &Path| -> Option<(serde_json::Value, Vec<String>)> {
        let text = std::fs::read_to_string(path).ok()?;
        let loader = LoadPath::for_entry(path);
        let entry = Entry {
            path: Some(path),
            text: &text,
        };
        let syntax = syntax_finding(entry, &loader).is_some();
        let before = checked(&text, &loader, path);
        if before.is_none() && !syntax {
            return Some((serde_json::json!({ "file": path, "unread": true }), vec![]));
        }
        let end = fixed(&text, &loader, path);
        let after = checked(&end.text, &loader, path);
        let mut wrong = Vec::new();
        if let (Some(b), Some(a)) = (&before, &after) {
            let (was, now) = (ran(b, 2_000_000), ran(a, 2_000_000));
            if !was.passed.is_subset(&now.passed) || !now.failed.is_subset(&was.failed) {
                wrong.push(format!("{}: its tests changed", path.display()));
            }
        }
        if before.is_some() && after.is_none() {
            wrong.push(format!("{}: it no longer checks", path.display()));
        }
        if fixed(&end.text, &loader, path).text != end.text {
            wrong.push(format!("{}: a second run changed it", path.display()));
        }
        let names = |cs: Vec<Code>| cs.iter().map(|c| c.as_str()).collect::<Vec<_>>();
        let said = serde_json::json!({
            "file": path,
            "before": names(codes(&text, &loader, path)),
            "after": names(codes(&end.text, &loader, path)),
            "applied": end.applied.iter().map(|a| serde_json::json!({
                "code": a.code.as_str(), "proof": a.proof.kind(), "message": a.message,
                "evidence": a.proof.to_string(),
            })).collect::<Vec<_>>(),
            "left": end.left.iter().map(|l| serde_json::json!({
                "code": l.finding.code.as_str(), "group": l.wait.kind(),
                "choices": l.choices.len(), "counted": l.counted,
                "reason": l.choices.first().map(|c| c.reason.clone()),
            })).collect::<Vec<_>>(),
            "later": end.later,
        });
        Some((said, wrong))
    };
    std::thread::scope(|scope| {
        for _ in 0..number("SETTLE_THREADS", 4) {
            let work = || loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let Some(path) = files.get(n) else { break };
                let told = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| one(path)));
                let mut wrong = wrong.lock().expect("a list");
                match told {
                    Ok(Some((said, bad))) => {
                        println!("CORPUS {said}");
                        wrong.extend(bad);
                    }
                    Ok(None) => {}
                    Err(_) => wrong.push(format!("{}: the judge stopped", path.display())),
                }
            };
            std::thread::Builder::new()
                .stack_size(256 << 20)
                .spawn_scoped(scope, work)
                .expect("a thread");
        }
    });
    let wrong = wrong.into_inner().expect("a list");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A finding the fixers did not reach waits for the next run, never for a fact
/// the person would look for in vain.
#[test]
fn a_finding_no_fixer_was_asked_about_is_said_to_be_untried() {
    let text = "x = nosuch(1)\n";
    let path = Path::new("one.b");
    let loader = LoadPath::for_entry(path);
    let mut c = checked(text, &loader, path).expect("it reads");
    let site = Site {
        path: Some(path),
        loader: &loader,
        tests: Some(&ran),
        limits: Limits::default(),
        rules: &|_| 0,
    };
    let waits = |c: &Checked| -> Vec<&'static str> {
        let pass = site.settle(text, Some(c), None).expect("the judge answers");
        pass.left.iter().map(|l| l.wait.kind()).collect()
    };
    let was = waits(&c);
    assert!(!was.is_empty() && !was.contains(&"untried"), "{was:?}");
    for d in &mut c.outcome.diagnostics {
        d.fixes.clear();
        d.untried = true;
    }
    assert_eq!(waits(&c), vec!["untried"; was.len()]);
}

/// `n` documented definitions with no test, the first `false_ones` of them with
/// an example that says what the code does not answer.
fn untested(n: usize, false_ones: usize) -> String {
    (0..n)
        .map(|i| {
            let says = if i < false_ones { 0 } else { 2 };
            format!("@doc \"\"\"\nup{i}: one more.\n\n    up{i}(1) #=> {says}\n\"\"\"\ndef up{i}(n)\n  n + 1\nend\n\n")
        })
        .collect()
}

/// One pass over `text`: the fixes it applied, and how often it ran the tests.
fn one_pass(text: &str, proofs: usize) -> (usize, usize) {
    let rule = RULES
        .iter()
        .find(|r| r.code == Code::B0090)
        .expect("a rule");
    let world = World::of(rule);
    let path = Path::new("witness.b");
    let c = checked(text, &world, path).expect("it reads");
    let runs = std::cell::Cell::new(0);
    let tests = |c: &Checked, steps: usize| {
        runs.set(runs.get() + 1);
        ran(c, steps)
    };
    let site = Site {
        path: Some(path),
        loader: &world,
        tests: Some(&tests),
        limits: Limits {
            proofs,
            ..Limits::default()
        },
        rules: &|_| 0,
    };
    let pass = site
        .settle(text, Some(&c), None)
        .expect("the judge answers");
    (pass.applied.len(), runs.get())
}

/// The tests of a large file take seconds, so a pass asks them once of the
/// program as written and once of the copy with every fix they only have to
/// agree with. One such fix they refuse holds back itself alone.
#[test]
fn the_tests_run_once_for_all_the_fixes_they_only_have_to_agree_with() {
    assert_eq!(one_pass(&untested(12, 0), 256), (12, 2));
    assert_eq!(one_pass(&untested(12, 1), 256).0, 11);
    assert_eq!(one_pass(&untested(12, 0), 0), (0, 0), "no copy, no run");
}

/// A copy costs what the file is long, so a long file gets fewer of them, no
/// file gets none, and what a pass tried is not tried again for free.
#[test]
fn a_long_file_gets_fewer_copies() {
    let of = |bytes: usize| Limits::of(&" ".repeat(bytes)).proofs;
    assert_eq!(of(0), Limits::default().proofs);
    assert_eq!(of(4_000), Limits::default().proofs);
    assert_eq!((of(200_000), of(500_000), of(9_000_000)), (20, 8, 4));

    let text = untested(6, 0);
    assert_eq!(one_pass(&text, 4).0, 4, "past the limit a fix is left");
}

/// Programs of different shapes for the rules no seeded fault reaches: `right`
/// is a program with a fault and, under `as`, the program it was; `left` is one
/// whose fault holds no proof, so nothing may be written.
const SHAPES: &str = include_str!("settle_shapes.txt");

const SHAPED: &[Code] = &[
    Code::B0003,
    Code::B0004,
    Code::B0005,
    Code::B0009,
    Code::B0020,
    Code::B0043,
    Code::B0050,
    Code::B0053,
    Code::B0063,
    Code::B0064,
    Code::B0071,
    Code::B0073,
    Code::B0080,
    Code::B0082,
    Code::B0091,
    Code::B0095,
    Code::B0096,
];

/// The schema the shapes of B0050 select from.
const SCHEMA: &str = "{types: {\"User\" => {\"id\" => \"ID\", \"name\" => \"String\", \"email\" => \"String\"}, \"Order\" => {\"id\" => \"ID\", \"total\" => \"Int\", \"code\" => \"String\", \"cods\" => \"String\", \"buyer\" => \"User\"}}, enums: {\"Status\" => [\"OPEN\", \"CLOSED\"]}}\n";

/// Each rule `--fix` applies is right on five programs of different shape, wrong
/// on none, and leaves the one that holds no proof as it is.
#[test]
fn a_fix_gives_back_the_program_the_fault_was_put_in() {
    let near = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gen/shaped.b");
    let mut sums: BTreeMap<&str, [usize; 4]> = BTreeMap::new();
    let mut wrong = Vec::new();
    let mut sections = SHAPES.split("#### ").skip(1).peekable();
    while let Some(section) = sections.next() {
        let (head, text) = section.split_once('\n').expect("a head and a program");
        let words: Vec<&str> = head.split(' ').collect();
        let rule = RULES
            .iter()
            .find(|r| r.code.as_str() == words[0])
            .expect("a rule");
        let was = sections
            .next_if(|s| s.starts_with("as\n"))
            .map(|s| &s["as\n".len()..]);
        let mut world = World::of(rule);
        world.frontend = world.frontend.map(|_| SCHEMA);
        if words.contains(&"package") {
            world.package = Some("kagi");
        }
        let real = LoadPath::for_entry(&near);
        let (loader, path): (&dyn Loader, &Path) = if words.contains(&"world") {
            (&world, Path::new("witness.b"))
        } else {
            (&real, &near)
        };
        let sum = sums.entry(words[0]).or_default();
        let mut say = |what: &str, end: &End| {
            wrong.push(format!(
                "{} {what}\n{text}--- became\n{}--- by {:?}\n--- left {:?}",
                words[0],
                end.text,
                end.applied,
                end.left
                    .iter()
                    .map(|l| (
                        l.finding.code,
                        &l.finding.message,
                        l.choices
                            .iter()
                            .map(|c| (&c.fix.message, &c.reason))
                            .collect::<Vec<_>>()
                    ))
                    .collect::<Vec<_>>()
            ));
        };
        let end = fixed(text, loader, path);
        if !codes(text, loader, path).contains(&rule.code) {
            say("is not found", &end);
            continue;
        }
        let applied = end.applied.iter().any(|a| a.code == rule.code);
        let c = checked(&end.text, loader, path).expect("it reads");
        match was {
            Some(was) if applied && end.text == was => {
                sum[0] += 1;
                let red = ran(&c, 2_000_000).failed;
                if !red.is_empty() {
                    say("has a red test", &end);
                }
            }
            Some(_) if applied => {
                sum[1] += 1;
                say("is wrong", &end);
            }
            Some(_) => say("is not applied", &end),
            None if !end.applied.is_empty() => {
                sum[2] += 1;
                say("is applied with no proof", &end);
            }
            None => sum[3] += 1,
        }
    }
    for (code, [right, bad, taken, left]) in &sums {
        println!(
            "SHAPED {code} right {right} wrong {bad} refused {left} of {}",
            left + taken
        );
    }
    for code in SHAPED {
        let [right, _, _, left] = sums.get(code.as_str()).copied().unwrap_or_default();
        if right < 5 || left == 0 {
            wrong.push(format!(
                "{code}: {right} right and {left} refused, of 5 and 1"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// The most a fixer can claim for a fix is a fact the author wrote. Even with
/// that claim forged on its first fix, a rule on the never list stays with the
/// person, and so does a signature of `dyn`.
#[test]
fn a_claimed_proof_never_applies_what_is_a_persons() {
    let path = Path::new("witness.b");
    let mut wrong = Vec::new();
    for code in [
        Code::B0007,
        Code::B0069,
        Code::B0082,
        Code::B0099,
        Code::B0100,
    ] {
        let rule = RULES.iter().find(|r| r.code == code).expect("a rule");
        let world = World::of(rule);
        let mut c = checked(rule.witness, &world, path).expect("it reads");
        let mut own = std::mem::take(&mut c.outcome.census);
        own.append(&mut c.outcome.diagnostics);
        own.retain(|d| d.code == code);
        let entry = Entry {
            path: Some(path),
            text: rule.witness,
        };
        blue_lang_runtime::uses::repair(&world, entry, rule.package, own.iter_mut().collect());
        let mut forged = Vec::new();
        for d in &mut own {
            d.fixes.truncate(1);
            for f in &mut d.fixes {
                f.applicability = Applicability::MaybeIncorrect;
                f.claim = blue_lang_check::Claim::Fact("the example on line 1".to_string());
                forged.push(f.message.clone());
            }
        }
        c.outcome.diagnostics = own;
        let site = Site {
            path: Some(path),
            loader: &world,
            tests: Some(&ran),
            limits: Limits::default(),
            rules: &|_| 0,
        };
        let pass = site
            .settle(rule.witness, Some(&c), None)
            .expect("the judge answers");
        if forged.is_empty() || pass.applied.iter().any(|a| a.code == code) {
            wrong.push(format!("{code}: forged {forged:?}, {:?}", pass.applied));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
