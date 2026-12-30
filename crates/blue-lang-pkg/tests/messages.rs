//! Every message blue can raise has a fix. The sources are read for each
//! place a message is made, so a new one without a witness here is refused,
//! and each witness is repaired by the fix its own finding carries.

use blue_lang_check::{Code, Fix, Rule, Then, RULES};
use blue_lang_pkg::witness::{all_diagnostics, repaired, Repaired, World};
use std::collections::BTreeSet;
use std::path::Path;

#[path = "shared/rows.rs"]
mod rows;
use rows::{row, too_deep, Row, ROWS};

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
        "it is a message of a project, judged on disk: `blue-lang-cli/tests/fix_on_disk.rs`",
    ),
    (
        "expected exactly one expression, found {n}",
        "`parse_expr` is asked for one expression by a session or a test, never for a file",
    ),
];

fn witnesses() -> impl Iterator<Item = Rule> {
    RULES.iter().copied().chain(ROWS.iter().map(Row::rule))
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
    let untried = found.iter().filter(|d| d.untried).count();
    assert!(untried > 0, "a run this long stops before the end");
    assert!(found.iter().all(|d| d.fixes.is_empty() || !d.untried));
    assert!(started.elapsed().as_secs() < 60, "{:?}", started.elapsed());
}

/// What a fixer asks of a whole file is asked once for all its findings, so
/// each definition without a test in a long file has its fix in one run.
#[test]
fn a_long_file_is_read_once_for_all_its_findings() {
    let shown: String = (0..300)
        .map(|i| {
            format!("@doc \"\"\"\nd{i}: one.\n\n    d{i}(1) #=> 2\n\"\"\"\ndef d{i}(n)\n  n + 1\nend\n\n")
        })
        .collect();
    let long = format!("# {}\n", "word ".repeat(15)).repeat(2500);
    let bare: String = (0..40)
        .map(|i| format!("def bare{i}(n)\n  n + {i}\nend\n\n"))
        .collect();
    let src = format!("{shown}{long}{bare}");
    let found = all_diagnostics(&src, &World::of(Code::B0090.rule()));
    let untested: Vec<_> = found.iter().filter(|d| d.code == Code::B0090).collect();
    assert!(untested.len() >= 40, "{} of B0090", untested.len());
    let bare = untested.iter().filter(|d| d.fixes.is_empty()).count();
    let untried = found.iter().filter(|d| d.untried).count();
    assert_eq!((bare, untried), (0, 0), "of {} findings", found.len());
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
