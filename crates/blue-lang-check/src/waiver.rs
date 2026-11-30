//! The one escape hatch: an in-source waiver on the offending definition.
//!
//! ```text
//! # waive B0002: the parameter is part of a callback's fixed shape
//! def on_event(event, ctx)
//!   ...
//! end
//! ```
//!
//! A waiver is a comment reading `waive <CODE>: <reason>`, on its own line,
//! above a top-level form with nothing but whitespace and other comments in
//! between. It suppresses that code in that form and nowhere else. There is no
//! file-wide waiver and no global switch, so every exception is local, named
//! and justified where it is made.
//!
//! **Waived is not deleted.** A suppressed diagnostic moves to
//! [`crate::Outcome::waived`] with its waiver, so `blue check` counts it and
//! `--format json` lists it. A waiver that names no known code or gives no
//! reason is [`B0007`](crate::Code::B0007), an error; one that suppresses
//! nothing is [`B0008`](crate::Code::B0008), an error, because a stale waiver
//! would silently cover the next real violation. A rule that guards what a
//! program means (an ambiguous or unresolvable qualified name, a duplicate
//! definition) is not waivable at all: its registry row says so, and a waiver
//! naming it is B0007.
//!
//! Comments are not in the tree (the parser drops them to keep the tree
//! canonical), so waivers are read from the file's text, and attached to a
//! top-level form by position, the same way the formatter re-attaches
//! comments.

use tatara_lisp::Span;

use crate::project::{ProjectCode, ProjectWaiver};
use crate::rules::Code;
use crate::Diagnostic;

/// A parsed waiver, attached to the top-level form below it.
#[derive(Clone, Debug, PartialEq)]
pub struct Waiver {
    pub code: Code,
    pub reason: String,
    /// The comment's span, in the file it came from.
    pub span: Span,
    /// The top-level form it covers.
    pub top_level: usize,
}

/// A diagnostic a waiver suppressed.
#[derive(Clone, Debug, PartialEq)]
pub struct Waived {
    pub diagnostic: Diagnostic,
    pub waiver: Waiver,
}

/// Read the registry waivers in one file.
///
/// `text` is the file; `forms` are `(top_level index, span)` for every
/// top-level form that came from it, in source order. Returns the waivers and
/// a [`B0007`](Code::B0007) for each malformed or misplaced one. A waiver
/// naming a project code ([`crate::project::ProjectCode`]) is not this
/// stage's to judge: [`collect_project`] reads it, for the door that runs
/// project rules.
#[must_use]
pub fn collect(text: &str, forms: &[(usize, Span)]) -> (Vec<Waiver>, Vec<Diagnostic>) {
    let mut waivers = Vec::new();
    let mut malformed = Vec::new();
    for scanned in scan(text, forms) {
        match scanned {
            Scanned::Registry(w) => waivers.push(w),
            Scanned::Malformed {
                project: false,
                diagnostic,
            } => malformed.push(diagnostic),
            Scanned::Project(_) | Scanned::Malformed { project: true, .. } => {}
        }
    }
    (waivers, malformed)
}

/// Read the waivers in one file that name a project code, and a
/// [`B0007`](Code::B0007) for each of those that gives no reason.
#[must_use]
pub fn collect_project(
    text: &str,
    forms: &[(usize, Span)],
) -> (Vec<ProjectWaiver>, Vec<Diagnostic>) {
    let mut waivers = Vec::new();
    let mut malformed = Vec::new();
    for scanned in scan(text, forms) {
        match scanned {
            Scanned::Project(w) => waivers.push(w),
            Scanned::Malformed {
                project: true,
                diagnostic,
            } => malformed.push(diagnostic),
            Scanned::Registry(_) | Scanned::Malformed { project: false, .. } => {}
        }
    }
    (waivers, malformed)
}

/// One `# waive` comment, read.
enum Scanned {
    Registry(Waiver),
    Project(ProjectWaiver),
    /// `project` when the comment names a well-formed project code, so only
    /// the project door reports it.
    Malformed {
        project: bool,
        diagnostic: Diagnostic,
    },
}

fn scan(text: &str, forms: &[(usize, Span)]) -> Vec<Scanned> {
    let mut out = Vec::new();
    for c in blue_lang_syntax::comments(text) {
        let body = c.text.trim_start_matches('#').trim();
        let Some(rest) = body.strip_prefix("waive") else {
            continue;
        };
        if !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let target = forms
            .iter()
            .find(|(_, s)| s.start >= c.span.end)
            .filter(|(_, s)| only_trivia(&text[c.span.end..s.start]))
            .map(|(i, _)| *i);
        let Some(top_level) = target else {
            out.push(misplaced(c.span, forms));
            continue;
        };
        let rest = rest.trim();
        let (code_text, reason) = match rest.split_once(':') {
            Some((code, reason)) => (code.trim(), reason.trim()),
            None => (rest.split_whitespace().next().unwrap_or(""), ""),
        };
        out.push(judge(code_text, reason, None, c.span, top_level));
    }
    if !text.contains("@waive") {
        return out;
    }
    let Ok(documented) = blue_lang_syntax::parse_program_documented(text) else {
        return out;
    };
    for form in &documented {
        let Some(top_level) = forms
            .iter()
            .find(|(_, s)| s.start == form.span.start)
            .map(|(i, _)| *i)
        else {
            continue;
        };
        for w in blue_lang_syntax::doc::waivers(form) {
            let code_text = w.code.as_symbol().unwrap_or("");
            out.push(judge(
                code_text,
                w.why.trim(),
                w.until,
                w.attribute,
                top_level,
            ));
        }
    }
    out
}

fn misplaced(span: Span, forms: &[(usize, Span)]) -> Scanned {
    let within = forms
        .iter()
        .rev()
        .find(|(_, s)| s.start <= span.start)
        .map_or(0, |(i, _)| *i);
    Scanned::Malformed {
        project: false,
        diagnostic: Diagnostic::new(
            Code::B0007,
            "a waiver must sit directly above a top-level definition",
            span,
        )
        .at_top_level(within)
        .with_help("move it to the line above the `def` it waives"),
    }
}

/// Today's date, `YYYY-MM-DD` in UTC: the day an `@waive`'s end day is read
/// against.
#[must_use]
pub fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02}")
}

fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn is_day(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        && (1..=12).contains(&text[5..7].parse::<u32>().unwrap_or(0))
        && (1..=31).contains(&text[8..10].parse::<u32>().unwrap_or(0))
}

fn judge(
    code_text: &str,
    reason: &str,
    until: Option<&str>,
    span: Span,
    top_level: usize,
) -> Scanned {
    let bad = |why: String| Diagnostic::new(Code::B0007, why, span).at_top_level(top_level);
    let project = ProjectCode::parse(code_text).is_ok();
    if let Some(day) = until {
        if !is_day(day) {
            return Scanned::Malformed {
                project,
                diagnostic: bad(format!(
                    "`{day}` is not a day: a waiver ends on `YYYY-MM-DD`"
                ))
                .with_help(format!(
                    "write `@waive {code_text}, \"{reason}\", \"2027-01-31\"`"
                )),
            };
        }
        if day < today().as_str() {
            return Scanned::Malformed {
                project,
                diagnostic: bad(format!("this waiver of {code_text} ended on {day}")).with_help(
                    "fix the form it waived, or give the waiver a later day with its reason",
                ),
            };
        }
    }
    if let Ok(code) = ProjectCode::parse(code_text) {
        if reason.is_empty() {
            return Scanned::Malformed {
                project: true,
                diagnostic: bad(format!("the waiver of {code} gives no reason")).with_help(
                    format!("write `@waive {code}, \"<why this is correct here>\"`"),
                ),
            };
        }
        return Scanned::Project(ProjectWaiver {
            code,
            reason: reason.to_string(),
            span,
            top_level,
        });
    }
    let Some(code) = Code::parse(code_text) else {
        return Scanned::Malformed {
            project: false,
            diagnostic: bad(format!("`{code_text}` is not a diagnostic code")).with_help(
                "write `@waive B0001, \"<reason>\"`; `blue explain --list` lists the codes",
            ),
        };
    };
    if !code.rule().waivable {
        return Scanned::Malformed {
            project: false,
            diagnostic: bad(format!("{code} cannot be waived")).with_help(format!(
                "{code} guards what the program means, so no waiver may silence it; fix the file instead"
            )),
        };
    }
    if reason.is_empty() {
        return Scanned::Malformed {
            project: false,
            diagnostic: bad(format!("the waiver of {code} gives no reason")).with_help(format!(
                "write `@waive {code}, \"<why this is correct here>\"`"
            )),
        };
    }
    Scanned::Registry(Waiver {
        code,
        reason: reason.to_string(),
        span,
        top_level,
    })
}

fn only_trivia(between: &str) -> bool {
    between
        .lines()
        .all(|l| l.trim().is_empty() || l.trim_start().starts_with('#'))
}

/// Move every diagnostic a waiver covers out of `diagnostics` and into the
/// returned list, and report each waiver that covered nothing
/// ([`B0008`](Code::B0008)) when `report_unused(top_level)` says so.
pub fn apply(
    diagnostics: &mut Vec<Diagnostic>,
    waivers: Vec<Waiver>,
    report_unused: &dyn Fn(usize) -> bool,
) -> Vec<Waived> {
    let mut waived = Vec::new();
    for w in waivers {
        let (hit, keep): (Vec<Diagnostic>, Vec<Diagnostic>) = std::mem::take(diagnostics)
            .into_iter()
            .partition(|d| d.code == w.code && d.top_level == w.top_level);
        *diagnostics = keep;
        if hit.is_empty() {
            if report_unused(w.top_level) {
                diagnostics.push(
                    Diagnostic::new(
                        Code::B0008,
                        format!("this waiver of {} suppresses nothing", w.code),
                        w.span,
                    )
                    .at_top_level(w.top_level)
                    .with_help("delete it"),
                );
            }
            continue;
        }
        for d in hit {
            waived.push(Waived {
                diagnostic: d,
                waiver: w.clone(),
            });
        }
    }
    waived
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forms_of(src: &str) -> Vec<(usize, Span)> {
        blue_lang_syntax::parse_program_tree(src)
            .expect("parse")
            .iter()
            .enumerate()
            .map(|(i, f)| (i, f.span))
            .collect()
    }

    #[test]
    fn a_waiver_attaches_to_the_definition_below_it() {
        let src = "def a()\n  1\nend\n\n# waive B0002: fixed callback shape\ndef b(x)\n  1\nend\n";
        let (w, bad) = collect(src, &forms_of(src));
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].code, Code::B0002);
        assert_eq!(w[0].top_level, 1);
        assert_eq!(w[0].reason, "fixed callback shape");
    }

    #[test]
    fn an_attribute_waives_the_form_below_it_through_its_documentation() {
        let src = "def a()\n  1\nend\n\n@waive B0002, \"fixed callback shape\"\n@doc \"\"\"\nb.\n\"\"\"\ndef b(x)\n  1\nend\n";
        let (w, bad) = collect(src, &forms_of(src));
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(w.len(), 1);
        assert_eq!((w[0].code, w[0].top_level), (Code::B0002, 1));
        assert_eq!(w[0].reason, "fixed callback shape");
    }

    #[test]
    fn an_attribute_waives_until_its_end_day_and_not_after() {
        let held = "@waive B0002, \"r\", \"2999-12-31\"\ndef b(x)\n  1\nend\n";
        let (w, bad) = collect(held, &forms_of(held));
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(w.len(), 1);
        for (src, says) in [
            (
                "@waive B0002, \"r\", \"2000-01-01\"\ndef b(x)\n  1\nend\n",
                "ended on 2000-01-01",
            ),
            (
                "@waive B0002, \"r\", \"soon\"\ndef b(x)\n  1\nend\n",
                "is not a day",
            ),
            (
                "@waive B0002, \"\"\ndef b(x)\n  1\nend\n",
                "gives no reason",
            ),
            (
                "@waive B0006, \"r\"\ndef b(x)\n  1\nend\n",
                "cannot be waived",
            ),
        ] {
            let (w, bad) = collect(src, &forms_of(src));
            assert!(w.is_empty(), "{src:?}: {w:?}");
            assert_eq!(bad.len(), 1, "{src:?}");
            assert_eq!(bad[0].code, Code::B0007);
            assert!(bad[0].message.contains(says), "{}", bad[0].message);
        }
    }

    #[test]
    fn a_project_attribute_is_left_to_the_project_door() {
        let src = "@waive R0001, \"the law tests the predicate\"\ndef a()\n  1\nend\n";
        let (w, bad) = collect(src, &forms_of(src));
        assert!(w.is_empty() && bad.is_empty(), "{w:?} {bad:?}");
        let (pw, pbad) = collect_project(src, &forms_of(src));
        assert!(pbad.is_empty(), "{pbad:?}");
        assert_eq!((pw[0].code.as_str(), pw[0].top_level), ("R0001", 0));
    }

    #[test]
    fn today_is_the_utc_civil_day() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_788), (2026, 12, 1));
        assert!(is_day(&today()), "{}", today());
    }

    #[test]
    fn prose_mentioning_waivers_is_not_a_waiver() {
        let src = "# waivers are rare\n# waived: nothing\ndef a()\n  1\nend\n";
        let (w, bad) = collect(src, &forms_of(src));
        assert!(w.is_empty() && bad.is_empty(), "{w:?} {bad:?}");
    }

    #[test]
    fn a_waiver_without_a_reason_or_code_is_malformed() {
        for src in [
            "# waive B0001\ndef a()\n  1\nend\n",
            "# waive B0001:\ndef a()\n  1\nend\n",
            "# waive B9999: no such code\ndef a()\n  1\nend\n",
            "# waive B0006: syntax cannot be waived\ndef a()\n  1\nend\n",
        ] {
            let (w, bad) = collect(src, &forms_of(src));
            assert!(w.is_empty(), "{src:?}: {w:?}");
            assert_eq!(bad.len(), 1, "{src:?}");
            assert_eq!(bad[0].code, Code::B0007);
        }
    }

    /// A project code is the project door's: the check stage, which runs no
    /// project rule, neither reports it malformed nor collects it.
    ///
    /// Red run (2026-10-10): the `ProjectCode::parse` arm in `scan` deleted:
    /// `collect` reported `` `R0001` is not a diagnostic code `` (B0007).
    #[test]
    fn a_project_waiver_is_left_to_the_project_door() {
        let src = "# waive R0001: the law tests the predicate\ndef a()\n  1\nend\n\n# waive R0002\ndef b()\n  1\nend\n";
        let (w, bad) = collect(src, &forms_of(src));
        assert!(w.is_empty() && bad.is_empty(), "{w:?} {bad:?}");
        let (pw, pbad) = collect_project(src, &forms_of(src));
        assert_eq!(pw.len(), 1);
        assert_eq!(pw[0].code.as_str(), "R0001");
        assert_eq!(pw[0].top_level, 0);
        assert_eq!(pbad.len(), 1, "{pbad:?}");
        assert!(
            pbad[0].message.contains("R0002 gives no reason"),
            "{}",
            pbad[0].message
        );
    }

    #[test]
    fn a_waiver_inside_a_definition_is_misplaced() {
        let src = "def a(x)\n  # waive B0002: inner\n  1\nend\n";
        let (w, bad) = collect(src, &forms_of(src));
        assert!(w.is_empty());
        assert_eq!(bad.len(), 1);
        assert!(
            bad[0].message.contains("directly above"),
            "{}",
            bad[0].message
        );
    }

    #[test]
    fn apply_moves_only_the_named_code_in_the_named_form() {
        let span = Span::new(0, 1);
        let mut ds = vec![
            Diagnostic::new(Code::B0002, "a", span).at_top_level(1),
            Diagnostic::new(Code::B0002, "b", span).at_top_level(2),
            Diagnostic::new(Code::B0001, "c", span).at_top_level(1),
        ];
        let w = Waiver {
            code: Code::B0002,
            reason: "r".into(),
            span,
            top_level: 1,
        };
        let waived = apply(&mut ds, vec![w], &|_| true);
        assert_eq!(waived.len(), 1);
        assert_eq!(waived[0].diagnostic.message, "a");
        let left: Vec<&str> = ds.iter().map(|d| d.message.as_str()).collect();
        assert_eq!(left, vec!["b", "c"]);
    }

    #[test]
    fn a_waiver_that_suppresses_nothing_is_reported() {
        let span = Span::new(0, 1);
        let mut ds = Vec::new();
        let w = Waiver {
            code: Code::B0001,
            reason: "r".into(),
            span,
            top_level: 0,
        };
        let waived = apply(&mut ds, vec![w], &|_| true);
        assert!(waived.is_empty());
        assert_eq!(ds.len(), 1);
        assert_eq!(ds[0].code, Code::B0008);
    }
}
