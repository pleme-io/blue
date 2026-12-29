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
        end.applied.extend(pass.applied);
        end.left = pass.left;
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
    files.into_iter().step_by(step).collect()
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
