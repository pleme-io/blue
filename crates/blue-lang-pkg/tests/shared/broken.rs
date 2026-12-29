//! Real programs with one token left out, or one line half written: read by
//! the judge of the fixes and by the judge of the editor.

use blue_lang_check::Fix;
use blue_lang_runtime::pipeline::syntax_diagnostic;
use blue_lang_syntax::{lex, parse_program_tree, TokenKind};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Forms side by side in one program, so an `end` left out has a neighbour.
const TOGETHER: usize = 3;

/// The programs read, spread evenly over every one there is.
const PROGRAMS: usize = 400;

/// How many slips of one kind a program gives.
pub const EACH: usize = 2;

/// How many lines of a program are cut after each of their tokens.
pub const LINES: usize = 1;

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

pub fn programs() -> Vec<(String, String)> {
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

pub fn tree(text: &str) -> Option<Vec<String>> {
    let forms = parse_program_tree(text).ok()?;
    syntax_diagnostic(text)
        .is_none()
        .then(|| forms.iter().map(|f| f.to_sexp().to_string()).collect())
}

/// Each place a kind of slip can be, as the bytes left out.
pub fn slips(text: &str) -> BTreeMap<&'static str, Vec<(usize, usize)>> {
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

pub fn applied(text: &str, fix: &Fix) -> String {
    let mut edits: Vec<_> = fix.edits.iter().collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = text.to_string();
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

/// A program with one line cut after one of its tokens, the lines below kept:
/// what is on the screen while a person types. `line` is where the cut line
/// starts and `cut` where it now ends.
pub struct Half {
    pub text: String,
    pub line: usize,
    pub cut: usize,
}

pub fn halves(text: &str, lines: usize) -> Vec<Half> {
    let mut held: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut spans_lines = Vec::new();
    let start_of = |at: usize| text[..at].rfind('\n').map_or(0, |i| i + 1);
    for t in lex(text).unwrap_or_default() {
        let blank = matches!(
            t.kind,
            TokenKind::Newline | TokenKind::Comment(_) | TokenKind::Eof
        );
        if blank {
            continue;
        }
        let line = start_of(t.span.start);
        if text[t.span.start..t.span.end].contains('\n') {
            spans_lines.push(line);
            spans_lines.push(start_of(t.span.end));
        }
        held.entry(line).or_default().push(t.span.end);
    }
    held.retain(|line, ends| ends.len() > 1 && !spans_lines.contains(line));
    let step = held.len().div_ceil(lines).max(1);
    let mut out = Vec::new();
    for (line, mut ends) in held.into_iter().skip(step / 2).step_by(step) {
        ends.pop();
        let below = text[line..].find('\n').map_or(text.len(), |i| line + i);
        out.extend(ends.into_iter().map(|cut| Half {
            text: format!("{}{}", &text[..cut], &text[below..]),
            line,
            cut,
        }));
    }
    out
}
