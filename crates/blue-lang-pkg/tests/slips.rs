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
use blue_lang_syntax::lex;
use std::collections::BTreeMap;

#[path = "shared/broken.rs"]
mod broken;
use broken::{applied, halves, programs, slips, tree, Half, EACH, LINES};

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

/// Of a thousand states of a line half written, how many first fixes must
/// finish that line and leave every other one alone.
const FINISHED: usize = 990;

/// Whether a fix touches nothing above the cut line and takes nothing from
/// the lines below it.
fn only_finishes(fix: &Fix, half: &Half) -> bool {
    fix.edits.iter().all(|e| {
        let writes = e.span.start == e.span.end;
        e.span.start >= half.line && (writes || e.span.end <= half.cut)
    })
}

#[test]
fn the_first_fix_of_a_line_half_written_finishes_that_line() {
    let world = World::of(Code::B0006.rule());
    let (mut states, mut finished, mut parsed) = (0, 0, 0);
    for (name, text) in programs() {
        for half in halves(&text, LINES) {
            if syntax_diagnostic(&half.text).is_none() {
                continue;
            }
            states += 1;
            let (said, fixes) = fixes_of(&half.text, &world);
            let reads = |f: &Fix| tree(&applied(&half.text, f)).is_some();
            let whole = fixes.first().is_some_and(reads);
            let alone = fixes.first().is_some_and(|f| only_finishes(f, &half));
            parsed += usize::from(whole);
            if whole && alone {
                finished += 1;
                continue;
            }
            let how = if whole { "elsewhere" } else { "unread" };
            let near: Vec<&str> = half.text[half.line..].lines().take(3).collect();
            let fix = fixes.first().map_or("no fix", |f| f.message.as_str());
            println!("{how}\t{name}\t{said}\t{fix}\t{}", near.join(" ⏎ "));
        }
    }
    println!("HALF {states} | {parsed} parse | {finished} finish the line alone");
    assert!(states > 1000, "only {states} states were read");
    assert!(
        finished * 1000 >= FINISHED * states,
        "{} of {states} lines half written are not finished",
        states - finished
    );
}

#[test]
fn an_end_is_never_deleted_while_a_bracket_is_open() {
    let world = World::of(Code::B0006.rule());
    let mut wrong = Vec::new();
    for (line, right) in [
        ("map((x) -> x + 1, xs,", "map((x) -> x + 1, xs)"),
        ("[1, 2,", "[1, 2]"),
        ("{a: 1,", "{a: 1}"),
    ] {
        for (above, below) in [
            ("def g(xs)\n  ", "\nend\n"),
            ("h = ", "\n\ndef after()\n  1\nend\n"),
            ("h = ", "\n"),
        ] {
            let broken = format!("{above}{line}{below}");
            let (_, fixes) = fixes_of(&broken, &world);
            let got = fixes.first().map(|f| applied(&broken, f));
            if got.as_deref() != Some(&format!("{above}{right}{below}")) {
                wrong.push(format!("{broken}gave\n{}", got.unwrap_or_default()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn each_edit_is_offered_once() {
    let world = World::of(Code::B0006.rule());
    for broken in [
        "x = \"abc\n",
        "f(\"abc)\n",
        "f(1, 2\n",
        "def g()\n  f\n    1,\n    2\n  )\nend\n",
    ] {
        let (_, fixes) = fixes_of(broken, &world);
        let read = |f: &Fix| applied(broken, f).replace(" (", "(");
        let mut after: Vec<String> = fixes.iter().map(read).collect();
        let all = after.len();
        after.sort();
        after.dedup();
        assert_eq!(after.len(), all, "{broken}: {fixes:?}");
    }
}

#[test]
fn an_end_written_twice_is_deleted() {
    let world = World::of(Code::B0006.rule());
    let (mut slips, mut same) = (0, 0);
    for (name, text) in programs() {
        let whole = tree(&text);
        let ends: Vec<usize> = lex(&text)
            .unwrap_or_default()
            .iter()
            .filter(|t| &text[t.span.start..t.span.end] == "end")
            .map(|t| t.span.end)
            .filter(|at| text[*at..].starts_with('\n'))
            .collect();
        let step = ends.len().div_ceil(EACH).max(1);
        for at in ends.into_iter().skip(step / 2).step_by(step) {
            let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
            if text[line..at].trim() != "end" {
                continue;
            }
            let broken = format!("{}\n{}{}", &text[..at], &text[line..at], &text[at..]);
            if syntax_diagnostic(&broken).is_none() {
                continue;
            }
            slips += 1;
            let (said, fixes) = fixes_of(&broken, &world);
            let got = fixes.first().map(|f| applied(&broken, f));
            if got.as_deref().and_then(tree) == whole {
                same += 1;
                continue;
            }
            let fix = fixes.first().map_or("no fix", |f| f.message.as_str());
            println!("TWICE\t{name}\t{said}\t{fix}\t{:?}", &text[line..at]);
        }
    }
    println!("END TWICE {slips} | {same} the same program");
    assert!(slips > 100, "only {slips} were read");
    assert!(same * 1000 >= FINISHED * slips, "{same} of {slips}");
}
