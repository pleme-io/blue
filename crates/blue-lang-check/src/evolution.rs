//! **blue evolves at full speed, and every break it causes fixes itself.**
//!
//! The operator's rule (2026-10-23): *"the more we write blue, the easier it
//! should be to write blue."* A pin means nobody has to upgrade, so a new rule
//! or a retired word may break working code — on one condition: the upgrade
//! that brings the break also brings its fix, and the error names the one
//! command that applies it. A break without a fixer is a gap in blue, fixed in
//! blue, never in the consumer (`docs/COMPOUNDING.md`).
//!
//! Two typed switches live here, both read from the environment: `BLUE_FORM`
//! by every door (`run`, `test`, `check`, every bidama build), and
//! `BLUE_LAYOUT` by the doors that compile an entry, `run`, `profile`,
//! `trace`, `test` and `bundle`:
//!
//! | variable | values | default | what it decides |
//! |---|---|---|---|
//! | `BLUE_FORM` | `own`, `none`, `all` | `own` | whose form this blue judges: the entry's only, nobody's (a build under a consumer's blue), or every file's |
//! | `BLUE_LAYOUT` | `judge`, `rewrite` | the door's ([`CompileDoor::layout`]): `judge` for `test` and `bundle`, `rewrite` for `run`, `profile` and `trace`; `check` reads neither and writes nothing | what a compile door does with a non-canonical entry: refuse it naming `blue fmt --write`, or rewrite it in place |
//!
//! **Form is what a machine fix can change.** A rule whose fix is
//! [`FixKind::Machine`] preserves meaning by its row's contract, so a violation
//! is a fact about how a file is written, never about what it computes. Form
//! is the producer's, judged by the blue the producer pins; meaning is
//! everyone's. A consumer never fails because a dependency is written for
//! another blue.

use crate::rules::{Code, FixKind, Severity, RULES};

/// Whose form this blue judges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FormJudge {
    /// The entry file's form; every loaded dependency compiles as written.
    #[default]
    Own,
    /// No file's form: meaning only. What a bidama build runs, since a
    /// consumer's blue may build a producer's bidama.
    None,
    /// Every file's form, dependencies included: the importer judges.
    All,
}

impl FormJudge {
    pub const ENV: &'static str = "BLUE_FORM";

    /// # Errors
    ///
    /// A value that is not `own`, `none` or `all`, named with the legal ones.
    pub fn parse(value: Option<&str>) -> Result<Self, String> {
        match value {
            None | Some("" | "own") => Ok(Self::Own),
            Some("none") => Ok(Self::None),
            Some("all") => Ok(Self::All),
            Some(other) => Err(format!(
                "{}={other} is not a form judge; it is one of own, none, all",
                Self::ENV
            )),
        }
    }

    /// # Errors
    ///
    /// As [`FormJudge::parse`].
    pub fn from_env() -> Result<Self, String> {
        Self::parse(std::env::var(Self::ENV).ok().as_deref())
    }

    /// Is a diagnostic of `code`, in the entry file or in a dependency,
    /// reported under this judge?
    #[must_use]
    pub fn reports(self, code: Code, in_entry: bool) -> bool {
        if !is_form(code) {
            return true;
        }
        match self {
            Self::All => true,
            Self::Own => in_entry,
            Self::None => false,
        }
    }

    /// Is the layout of a file judged under this judge?
    #[must_use]
    pub const fn judges_layout(self, in_entry: bool) -> bool {
        match self {
            Self::All => true,
            Self::Own => in_entry,
            Self::None => false,
        }
    }
}

/// What a compile door does with a non-canonical entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    /// Refuse it, naming `blue fmt --write`: `blue test` and `blue bundle`,
    /// which never write a file.
    #[default]
    Judge,
    /// Rewrite it in place, then compile it: `blue run`'s door, and every
    /// door's until 2026-10-23.
    Rewrite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompileDoor {
    Run,
    Profile,
    Trace,
    Test,
    Bundle,
}

impl CompileDoor {
    #[must_use]
    pub const fn verb(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Profile => "profile",
            Self::Trace => "trace",
            Self::Test => "test",
            Self::Bundle => "bundle",
        }
    }

    #[must_use]
    pub const fn layout(self) -> Layout {
        match self {
            Self::Run | Self::Profile | Self::Trace => Layout::Rewrite,
            Self::Test | Self::Bundle => Layout::Judge,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    Compile(CompileDoor),
    Check,
}

impl Door {
    pub const ALL: [Self; 6] = [
        Self::Compile(CompileDoor::Run),
        Self::Compile(CompileDoor::Profile),
        Self::Compile(CompileDoor::Trace),
        Self::Compile(CompileDoor::Test),
        Self::Compile(CompileDoor::Bundle),
        Self::Check,
    ];

    #[must_use]
    pub const fn verb(self) -> &'static str {
        match self {
            Self::Compile(door) => door.verb(),
            Self::Check => "check",
        }
    }

    #[must_use]
    pub const fn layout(self) -> Option<Layout> {
        match self {
            Self::Compile(door) => Some(door.layout()),
            Self::Check => None,
        }
    }
}

fn named_doors(layout: Option<Layout>) -> String {
    let names: Vec<String> = Door::ALL
        .iter()
        .filter(|d| d.layout() == layout)
        .map(|d| format!("`blue {}`", d.verb()))
        .collect();
    match names.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

#[must_use]
pub fn compile_doors() -> String {
    format!(
        "{} format a writable entry in place and say so, and {} refuse it naming `blue fmt --write`; `{env}=judge` or `{env}=rewrite` overrides either",
        named_doors(Some(Layout::Rewrite)),
        named_doors(Some(Layout::Judge)),
        env = Layout::ENV,
    )
}

#[must_use]
pub fn doors() -> String {
    format!(
        "{}. {} reports it and writes nothing, and `blue check --fix` writes it.",
        compile_doors(),
        named_doors(None),
    )
}

#[must_use]
pub fn layout_help() -> String {
    "`blue fmt --write FILE` writes it, and `blue explain B0024` names what each door does with it"
        .to_string()
}

impl Layout {
    pub const ENV: &'static str = "BLUE_LAYOUT";

    /// `None` when unset: the door's own default.
    ///
    /// # Errors
    ///
    /// A value that is not `judge` or `rewrite`.
    pub fn parse(value: Option<&str>) -> Result<Option<Self>, String> {
        match value {
            None | Some("") => Ok(None),
            Some("judge") => Ok(Some(Self::Judge)),
            Some("rewrite") => Ok(Some(Self::Rewrite)),
            Some(other) => Err(format!(
                "{}={other} is not a layout policy; it is one of judge, rewrite",
                Self::ENV
            )),
        }
    }

    /// # Errors
    ///
    /// As [`Layout::parse`].
    pub fn from_env() -> Result<Option<Self>, String> {
        Self::parse(std::env::var(Self::ENV).ok().as_deref())
    }

    /// `BLUE_LAYOUT` when set, else `door`'s default.
    #[must_use]
    pub fn for_door(door: Self) -> Self {
        Self::from_env().ok().flatten().unwrap_or(door)
    }
}

/// Is `code` a form rule: one whose fix preserves meaning and edits only
/// the file it is reported in? Three machine-fixable rules are meaning: B0012,
/// because the runtime's namespaces do not bind a name a file reaches only
/// through another file's `use`, so the violating program does not run; and
/// B0019 and B0092, whose fixes edit the Bluefile, because a needs list is what
/// a closure delivers and a stage is what a gate waits for.
#[must_use]
pub fn is_form(code: Code) -> bool {
    code.rule().fix == FixKind::Machine && !MEANING.contains(&code)
}

const MEANING: &[Code] = &[Code::B0012, Code::B0019, Code::B0092];

/// The one command that fixes `d` in `file`, when blue ships a fixer for
/// it: its rule's, or the machine-applicable fix the diagnostic carries (a
/// closed bridge or a retired word, read from the producer's ledger).
#[must_use]
pub fn fix_command(d: &crate::Diagnostic, file: &str) -> Option<String> {
    let carried = d
        .fixes
        .iter()
        .any(|f| f.applicability == crate::Applicability::MachineApplicable);
    if (Code::B0024..=Code::B0035).contains(&d.code) {
        Some(format!("blue fmt --write {file}"))
    } else if carried || written_by_the_door(d.code) {
        Some(format!("blue check --fix {file}"))
    } else {
        None
    }
}

/// The line a person reads under a finding in `file`: what its first fix
/// does, and whether `--fix` writes it or the author does.
#[must_use]
pub fn fix_line(d: &crate::Diagnostic, file: &str) -> Option<String> {
    let command = fix_command(d, file);
    match d.fixes.first() {
        Some(fix) => Some(said(fix, command)),
        None => command,
    }
}

/// [`fix_line`] of a project rule's finding, whose fix `--fix` writes when it
/// is machine-applicable.
#[must_use]
pub fn project_fix_line(fixes: &[crate::Fix], file: &str) -> Option<String> {
    let fix = fixes.first()?;
    let command = (fix.applicability == crate::Applicability::MachineApplicable)
        .then(|| format!("blue check --fix {file}"));
    Some(said(fix, command))
}

pub const SUGGESTED: &str = "a suggestion: --fix writes it only once proved";

fn said(fix: &crate::Fix, command: Option<String>) -> String {
    let then = match &fix.then {
        crate::Then::Nothing => String::new(),
        crate::Then::Relock => ", then run blue lock".to_string(),
        crate::Then::Run(what) => format!(", then run {what}"),
    };
    match command {
        Some(command) => format!("{}; run {command}", fix.message),
        None => format!("{}{then} ({SUGGESTED})", fix.message),
    }
}

/// Does `blue check --fix` repair `code` with no edit on its diagnostic: the
/// formatter rewrites it, or the door writes the Bluefile (B0019)?
#[must_use]
pub fn written_by_the_door(code: Code) -> bool {
    code == Code::B0019
        || (code.rule().fix == FixKind::Machine
            && code >= Code::B0023
            && !(Code::B0056..=Code::B0060).contains(&code)
            && !(Code::B0076..=Code::B0078).contains(&code)
            && code != Code::B0101
            && code != Code::B0104)
}

/// An evolution rule whose fix `blue check --fix` does not apply, and why a
/// person reads it first.
#[derive(Clone, Copy, Debug)]
pub struct Gap {
    pub code: Code,
    pub why: &'static str,
}

/// Every evolution rule (one brought in over an existing corpus, its row's
/// `ratchet`) that blocks a program and whose fix is a suggestion. Closing a
/// row is writing a fix that keeps the program's meaning.
pub const GAPS: &[Gap] = &[
    Gap {
        code: Code::B0013,
        why: "the stripped name is written in the file; its callers in other files follow by `blue migrate --strip`",
    },
    Gap {
        code: Code::B0014,
        why: "each stripped name is written in the file; their callers in other files follow by `blue migrate --strip`",
    },
    Gap {
        code: Code::B0016,
        why: "a `use` nothing reaches and a listed name nothing reads each carry their removal; the matching `needs` in the Bluefile is taken out by hand",
    },
    Gap {
        code: Code::B0017,
        why: "a definition written twice, word for word, loses its copy; of two that differ one is renamed, and which one the callers mean a person says",
    },
    Gap {
        code: Code::B0071,
        why: "the definition gets a new name; which name is a person's to choose",
    },
    Gap {
        code: Code::B0072,
        why: "the call gets an argument that stops until a person says it",
    },
    Gap {
        code: Code::B0020,
        why: "the value is read from the level's nearest definition; which one is meant a person says",
    },
    Gap {
        code: Code::B0022,
        why: "a declaration rewritten or taken out changes which old names still answer, which its producer reads first",
    },
    Gap {
        code: Code::B0048,
        why: "an undeclared read has two repairs, declare the field or move the read into the component that declares it; the declaration is offered as a suggestion",
    },
    Gap {
        code: Code::B0059,
        why: "the doc is written with its example; its intent is the one thing no source holds, so a person says it",
    },
    Gap {
        code: Code::B0052,
        why: "the root fragment is composed from the text; which components read its fields a person says",
    },
    Gap {
        code: Code::B0090,
        why: "a test that names a definition says what it must answer, which a person chooses",
    },
    Gap {
        code: Code::B0091,
        why: "a test that expects a refusal names the input that causes it, which a person chooses",
    },
    Gap {
        code: Code::B0093,
        why: "an assertion that reads code says what the code must answer, which a person chooses",
    },
    Gap {
        code: Code::B0094,
        why: "a test that builds an arm says what its consumers must answer for it, which a person chooses",
    },
    Gap {
        code: Code::B0095,
        why: "a call with or without an optional argument says what each shape answers, which a person chooses",
    },
    Gap {
        code: Code::B0096,
        why: "a test of a flag off says what off must do, which a person chooses",
    },
    Gap {
        code: Code::B0098,
        why: "the read becomes a field of a settei core model; its bounds and its doc are the author's to say",
    },
    Gap {
        code: Code::B0099,
        why: "the row declares the access its program is seen to use; what the service may reach is its author's to confirm",
    },
    Gap {
        code: Code::B0102,
        why: "the name moves into a cell; a read that may be another binding's is a person's to confirm",
    },
];

/// The evolution rules that block a program: ratcheted, error severity.
pub fn evolution_errors() -> impl Iterator<Item = Code> {
    RULES
        .iter()
        .filter(|r| r.ratchet.is_some() && r.severity == Severity::Error)
        .map(|r| r.code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_evolution_error_ships_its_fixer_or_is_a_named_gap() {
        let mut naked = Vec::new();
        for code in evolution_errors() {
            let fixed = code.rule().fix == FixKind::Machine;
            let gap = GAPS.iter().any(|g| g.code == code);
            if !fixed && !gap {
                naked.push(code.as_str());
            }
            assert!(
                !(fixed && gap),
                "{code} ships a fixer and is still a gap row"
            );
        }
        assert!(
            naked.is_empty(),
            "evolution breaks with no machine fix and no gap row: {naked:?}"
        );
        for g in GAPS {
            assert!(
                evolution_errors().any(|c| c == g.code),
                "{} is a gap row and not an evolution error",
                g.code
            );
        }
    }

    #[test]
    fn todays_breaks_name_their_command() {
        let at = |code| crate::Diagnostic::new(code, String::new(), tatara_lisp::Span::new(0, 0));
        assert_eq!(
            fix_command(&at(Code::B0024), "x.b").as_deref(),
            Some("blue fmt --write x.b")
        );
        for code in [Code::B0019, Code::B0036, Code::B0047, Code::B0068] {
            assert_eq!(
                fix_command(&at(code), "x.b").as_deref(),
                Some("blue check --fix x.b"),
                "{code}"
            );
        }
        for code in [Code::B0010, Code::B0011, Code::B0012, Code::B0102] {
            assert_eq!(fix_command(&at(code), "x.b"), None, "{code}");
        }
        let carried = at(Code::B0011).with_fix(crate::Fix {
            then: crate::Then::Nothing,
            claim: crate::Claim::Open,
            message: String::new(),
            edits: Vec::new(),
            applicability: crate::Applicability::MachineApplicable,
        });
        assert_eq!(
            fix_command(&carried, "x.b").as_deref(),
            Some("blue check --fix x.b")
        );
    }

    #[test]
    fn the_form_judge_reports_form_only_where_it_judges() {
        assert!(FormJudge::Own.reports(Code::B0015, true));
        assert!(!FormJudge::Own.reports(Code::B0015, false));
        assert!(!FormJudge::None.reports(Code::B0047, true));
        assert!(FormJudge::All.reports(Code::B0015, false));
        assert!(
            FormJudge::Own.reports(Code::B0012, false),
            "B0012 is meaning"
        );
        for judge in [FormJudge::Own, FormJudge::None, FormJudge::All] {
            assert!(judge.reports(Code::B0001, false), "{judge:?} hides meaning");
        }
    }

    #[test]
    fn the_layout_rule_names_what_every_door_does() {
        let collapse = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let explained = collapse(Code::B0024.rule().explanation);
        assert!(
            explained.contains(&collapse(&doors())),
            "B0024's explanation does not say what the door table says:\n{}",
            doors()
        );
        for door in Door::ALL {
            assert!(
                doors().contains(&format!("`blue {}`", door.verb())),
                "{door:?}"
            );
        }
    }

    #[test]
    fn a_switch_value_outside_its_set_is_refused() {
        assert_eq!(FormJudge::parse(None), Ok(FormJudge::Own));
        assert!(FormJudge::parse(Some("some")).is_err());
        assert_eq!(Layout::parse(Some("rewrite")), Ok(Some(Layout::Rewrite)));
        assert_eq!(Layout::parse(None), Ok(None));
        assert!(Layout::parse(Some("yes")).is_err());
    }
}
