//! **One token left out, and the first fix gives the program back.** Real
//! code of the distribution, the examples and the spec, three top-level forms
//! at a time, loses one closer, `end`, quote, comma or `:`. The first fix of
//! what `blue check` then says must give a program that parses, at once, and
//! that is the program it was. A fix that parses and means something else is
//! counted apart, so a file is never called repaired because it parses.

use blue_lang_check::{Code, Fix};
use blue_lang_pkg::witness::World;
use blue_lang_runtime::pipeline::syntax_diagnostic;
use blue_lang_runtime::uses::{self, Entry};
use blue_lang_syntax::{lex, parse_program_tree, TokenKind};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Each kind of slip, and of a thousand how many must give the same program
/// back. The rest is the same mark in another place that parses as well:
/// `f(g(x, y)` was `f(g(x), y)` or `f(g(x, y))`, `xs[a + 1 rescue nil` was
/// `xs[a + 1]` or `xs[a] + 1`, and a text may end at more than one word. Only
/// the author knows which was meant.
const KINDS: [(&str, usize); 7] = [
    (")", 880),
    ("]", 930),
    ("}", 970),
    ("end", 980),
    ("\"", 920),
    (",", 980),
    (":", 970),
];

/// Of a thousand slips of one kind, how many first fixes may give a file that
/// does not parse, or repair it with something other than the lost mark.
const WRONG: usize = 10;

/// Forms side by side in one program, so an `end` left out has a neighbour.
const TOGETHER: usize = 3;

/// The programs read, spread evenly over every one there is.
const PROGRAMS: usize = 400;

/// How many slips of one kind a program gives.
const EACH: usize = 2;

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

fn programs() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for at in ["bidamas", "examples", "gen", "spec"] {
        sources(&root.join(at), &mut files);
    }
    files.sort();
    let mut all = Vec::new();
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else {
            continue;
        };
        let Ok(forms) = parse_program_tree(&text) else {
            continue;
        };
        for group in forms.chunks(TOGETHER) {
            let (Some(a), Some(b)) = (group.first(), group.last()) else {
                continue;
            };
            let Some(cut) = text.get(a.span.start..b.span.end) else {
                continue;
            };
            if tree(cut).is_some() {
                let name = f.strip_prefix(&root).unwrap_or(&f).display();
                all.push((format!("{name}+{}", a.span.start), format!("{cut}\n")));
            }
        }
    }
    let step = (all.len() / PROGRAMS).max(1);
    all.into_iter().step_by(step).collect()
}

fn tree(text: &str) -> Option<Vec<String>> {
    let forms = parse_program_tree(text).ok()?;
    syntax_diagnostic(text)
        .is_none()
        .then(|| forms.iter().map(|f| f.to_sexp().to_string()).collect())
}

/// Each place a kind of slip can be, as the bytes left out.
fn slips(text: &str) -> BTreeMap<&'static str, Vec<(usize, usize)>> {
    let mut out: BTreeMap<&str, Vec<(usize, usize)>> = BTreeMap::new();
    for t in lex(text).unwrap_or_default() {
        let (from, to) = (t.span.start, t.span.end);
        match t.kind {
            TokenKind::RParen => out.entry(")").or_default().push((from, to)),
            TokenKind::RBracket => out.entry("]").or_default().push((from, to)),
            TokenKind::RBrace => out.entry("}").or_default().push((from, to)),
            TokenKind::Comma => out.entry(",").or_default().push((from, to)),
            TokenKind::Ident(w) if w == "end" => out.entry("end").or_default().push((from, to)),
            TokenKind::Label(_) => out.entry(":").or_default().push((to - 1, to)),
            TokenKind::Str(_) | TokenKind::InterpolatedStr { .. }
                if text[from..to].starts_with('"') && !text[from..to].starts_with("\"\"\"") =>
            {
                let quotes = out.entry("\"").or_default();
                quotes.push((to - 1, to));
                quotes.push((from, from + 1));
            }
            _ => {}
        }
    }
    out
}

fn applied(text: &str, fix: &Fix) -> String {
    let mut edits: Vec<_> = fix.edits.iter().collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = text.to_string();
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

fn fixes_of(broken: &str, world: &World) -> (String, Vec<Fix>) {
    let Some(mut d) = syntax_diagnostic(broken) else {
        return Default::default();
    };
    let at = Entry {
        path: None,
        text: broken,
    };
    uses::repair(world, at, None, vec![&mut d]);
    (d.message, d.fixes)
}

/// Whether a fix writes the mark that was left out and nothing else.
fn writes(fix: &Fix, mark: &str) -> bool {
    fix.edits.len() == 1
        && fix.edits[0].span.start == fix.edits[0].span.end
        && fix.edits[0].replacement.trim() == mark
}

#[derive(Default)]
struct Count {
    slips: usize,
    parses: usize,
    same: usize,
    /// The same mark in another place that parses too: two repairs are
    /// sensible, and only the author knows which program was meant.
    either: usize,
    /// Of those, the ones whose own program is offered as a further fix.
    offered: usize,
}

#[test]
fn the_first_fix_of_a_slip_gives_the_program_back() {
    let world = World::of(Code::B0006.rule());
    let mut counts: BTreeMap<&str, Count> = BTreeMap::new();
    let mut lost = Vec::new();
    for (name, text) in programs() {
        let whole = tree(&text);
        for (kind, places) in slips(&text) {
            let step = places.len().div_ceil(EACH).max(1);
            for (from, to) in places.into_iter().step_by(step) {
                let broken = format!("{}{}", &text[..from], &text[to..]);
                if syntax_diagnostic(&broken).is_none() {
                    continue;
                }
                let c = counts.entry(kind).or_default();
                c.slips += 1;
                let (said, fixes) = fixes_of(&broken, &world);
                let trees: Vec<_> = fixes.iter().map(|f| tree(&applied(&broken, f))).collect();
                let after = trees.first().cloned().flatten();
                c.parses += usize::from(after.is_some());
                if after.is_some() && after == whole {
                    c.same += 1;
                    continue;
                }
                let how = if after.is_none() {
                    "broken"
                } else if writes(&fixes[0], kind) {
                    c.either += 1;
                    c.offered += usize::from(trees.contains(&whole));
                    "either"
                } else {
                    "other"
                };
                let line = text[..from].matches('\n').count();
                let near: Vec<&str> = broken
                    .lines()
                    .skip(line.saturating_sub(1))
                    .take(3)
                    .collect();
                let fix = fixes.first().map_or("no fix", |f| f.message.as_str());
                lost.push(format!(
                    "{how}\t{kind}\t{name}\t{said}\t{fix}\t{}",
                    near.join(" ⏎ ")
                ));
            }
        }
    }
    for l in &lost {
        println!("{l}");
    }
    println!("kind | slips | first fix parses | the same program | either (its own offered)");
    let mut low = Vec::new();
    for (k, same) in KINDS {
        let c = counts.entry(k).or_default();
        println!(
            "RATE {k} | {} | {} | {} | {} ({})",
            c.slips, c.parses, c.same, c.either, c.offered
        );
        if c.same * 1000 < same * c.slips || (c.slips - c.same - c.either) * 1000 > WRONG * c.slips
        {
            low.push(k);
        }
    }
    let slips: usize = counts.values().map(|c| c.slips).sum();
    assert!(slips > 1000, "only {slips} slips were read");
    assert!(
        low.is_empty(),
        "the first fix is wrong too often for {low:?}"
    );
}
