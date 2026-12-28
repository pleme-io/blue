//! The Bluefile: a manifest that is a blue program.
//!
//! ```text
//! package("myapp", "0.1.0")
//! needs("gaming", "^1.2")
//! needs("audio", ">=0.4.0")
//! posture(when: "preceding")
//! ```
//!
//! ## Why evaluation rather than a second parser
//!
//! Reading this file *is* running it: `package`, `needs` and `posture` are
//! primitives installed into a blue interpreter, and what they record is the
//! manifest. There is no Bluefile grammar, no TOML dialect, and nothing that
//! can drift from the language.
//!
//! The payoff is not tidiness. It means a manifest can **compute** — a version
//! from a variable, a dependency list from a macro, a conditional dependency
//! from an `if` — using the language the project is already written in, with the
//! same formatter and the same diagnostics.
//!
//! ## The cost, and the frame that pays it
//!
//! Evaluating a manifest is executing code. That is fine for a project's own
//! Bluefile, and the same is true of `Rakefile`, `build.rs` and `setup.py`. But
//! **resolving a dependency runs the dependency's code**: `GitRegistry` reads a
//! `Bluefile` out of every package on `BLUE_PATH`, and reading it is running
//! it.
//!
//! This module used to end that paragraph with "blue's answer is the `waku`
//! frame … **and that restriction is not wired here yet.** Until it is, only
//! read Bluefiles you would run." It is wired now: [`manifest_frame`] is the
//! frame a manifest evaluates in, and [`read_bluefile`] checks the manifest's
//! forms against it **before** the interpreter sees them.
//!
//! **What that buys, stated precisely — and the previous statement of it was
//! measurably wrong.** This paragraph used to read: *"Nothing dangerous is
//! bound in the manifest interpreter today — it is `interpreter_hostless` plus
//! three recording primitives — so the manifest was safe by absence of a
//! binding."* Measured 2026-08-13, the first clause is false.
//! `interpreter_hostless` is a fork of a base built by `interpreter(&mut ())`,
//! and `interpreter` installs the sys layer under `#[cfg(feature = "sys")]` —
//! so **whenever that feature is on, "hostless" binds all 37 host primitives**,
//! `read_file` and `rm_rf` among them. `blue-lang-cli` turns it on for itself,
//! and cargo unifies features across a workspace build, so it is on for this
//! crate's own `cargo test --workspace` run.
//! `blue-lang-cli/tests/capability_surface.rs` pins that as a measurement.
//!
//! **The manifest is still safe, by the frame rather than by absence** — which
//! is why this correction matters rather than merely being tidy. The old
//! reading credited a property the build does not have and treated the frame as
//! belt-and-braces; in fact the frame is the only thing standing between a
//! third-party Bluefile and `rm_rf`. A name outside the declared vocabulary is
//! refused before the interpreter is built, so installing a capability without
//! naming it in the frame is a **failing test**, not a quiet grant.
//!
//! **Honest tier: parse-time-rejected at this boundary, and no further.** A
//! [`Bluefile`] cannot be constructed from a manifest that escapes the frame,
//! and this is its only constructor. The check itself is `check_reach` over a
//! tree — a manifest that built a name at run time and `eval`d it would be
//! outside what the tree shows, which is what `When` tracks and this does not.
//! It is not unrepresentability: the escape is a `Result::Err`, not an absent
//! code path.
//!
//! **What is still missing, so nobody cites this as more than it is.** The
//! frame is a constant blue fixes, not something a manifest declares.
//!
//! **Half of the reason it could not be declared is gone as of 2026-08-13.**
//! This paragraph said a declared `Reach` *"needs a closed capability universe
//! to declare over, and blue has none — `Reach::Only` still takes arbitrary
//! strings."* That universe now exists:
//! [`blue_lang_waku::Capability`] is closed, so `posture(reach: …)` now has an
//! enumerable vocabulary to accept and a misspelling in it would be a parse
//! failure rather than a silent grant of nothing.
//!
//! **`posture` still accepts only the `when` coordinate, and that is now a
//! plain to-do rather than a blocked design.** Accepting a `reach` means
//! deciding what a manifest keyword looks like and how a *dependency's*
//! declaration composes with the root's ceiling, which is bīdama's question,
//! not this module's. Recorded here so the next reader does not re-derive the
//! old blocker and conclude it is still there.
//!
//! ## The vocabulary is the whole build
//!
//! A blue project writes no nix. Every fact a hand-written flake used to state
//! is a word here, recorded into [`Project`] and printed by
//! `blue bluefile --json`:
//!
//! The words, each with its signature and one line on what it records, are
//! printed by `blue reference` and rendered into `docs/REFERENCE.md` from
//! [`words`]. That list replaced a table here that had already fallen one word
//! behind (`generate` was missing), which is the drift a generated reference
//! exists to end.
//!
//! The words are FACTS, never nix expressions (§5.3 stands): one engine lowers
//! them. **The table is [`WORDS`], and it is the only place a word is defined**
//! — its arity, its signature and what it records. Every call is checked
//! against it before anything is recorded, so a malformed call is a typed
//! [`Malformed`] rather than the silent drop `package` and `needs` used to
//! perform on a non-string argument.

use std::collections::btree_map::Entry;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use blue_lang_waku::{check_reach_program, Capability, Waku, When};
use serde::{Deserialize, Serialize};
use tatara_lisp_eval::ffi::Arity;
use tatara_lisp_eval::{EvalError, Interpreter, Value};

use crate::solve::Manifest;
use crate::version::{Range, Version};

/// The file a package's manifest lives in.
pub const MANIFEST_FILE: &str = "Bluefile";

/// What a Bluefile declared.
#[derive(Clone, Debug, PartialEq)]
pub struct Bluefile {
    pub name: String,
    pub version: Version,
    pub manifest: Manifest,
    /// The least frame this package needs — its bīdama floor.
    pub floor: Waku,
    /// Every other fact the project states about its build — §5.5's words.
    pub project: Project,
}

/// The project facts a Bluefile records beyond its identity, needs and floor.
///
/// **These field names ARE the JSON keys** `blue bluefile --json` prints and
/// `Bluefile.lock` carries, so the nix side reads exactly what is declared
/// here. Named things are maps keyed by the author's name — which is also the
/// name `nix build .#<name>` will use — and a second declaration of one name is
/// [`Malformed::Duplicate`], never a silent overwrite.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// `source(name, url, dir)`.
    pub sources: BTreeMap<String, Source>,
    /// `packages(dir)`, in declaration order — the order a load path searches.
    pub packages: Vec<String>,
    /// `run(name, file[, reads])`.
    pub runs: BTreeMap<String, Run>,
    /// `tool(name)`, in declaration order.
    pub tools: Vec<String>,
    /// `tool(name, platforms)`: the platforms a tool is put on PATH on; a
    /// tool with no row here is on PATH everywhere.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tool_platforms: BTreeMap<String, Vec<String>>,
    /// `check(name, file[, inputs])`.
    pub checks: BTreeMap<String, Check>,
    /// `app(name, file)`.
    pub apps: BTreeMap<String, Program>,
    /// `catalog(path)` — where the catalogue of `packages` is committed.
    pub catalog: Option<String>,
    /// `coverage(file)`: the program holding the policy `checks.test-beside`
    /// judges by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage: Option<String>,
    /// `skip(gate, why)`: default gates configured off, each with its
    /// reason.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub skips: BTreeMap<String, String>,
    /// `quarantine(test, why, until)`: a failing test held out of the
    /// verdict until a date, keyed `file::name` from the project root.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub quarantines: BTreeMap<String, Quarantine>,
    /// `generate(name, output, program)`: a committed file a blue program
    /// writes. Skipped when empty, so the locks of packages that generate
    /// nothing keep their bytes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub generated: BTreeMap<String, Generated>,
    /// `image(name, spec)`: an OCI image of one of the project's programs
    /// ([`crate::deploy`]). Skipped when empty, like `generated`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub images: BTreeMap<String, crate::deploy::Image>,
    /// `workload(name, spec)`: Kubernetes objects rendered to a committed,
    /// freshness-gated file ([`crate::deploy::render`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub workloads: BTreeMap<String, crate::deploy::Workload>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub services: BTreeMap<String, crate::deploy::Service>,
    /// `rule(code, file, def[, severity])`: the project's own check rules,
    /// keyed by code. Skipped when empty, as `generated` is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rules: BTreeMap<String, Rule>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub frontends: BTreeMap<String, crate::deploy::Frontend>,
    /// `vm_check(name, spec)`: a program run as root in a booted machine, once
    /// per kernel it names. Skipped when empty, like `generated`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub vm_checks: BTreeMap<String, crate::deploy::VmCheck>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<String>,
    /// The `blueToolchain` entry this project builds with (`toolchain("rust")`), checked
    /// against substrate's registry when the project is lowered; `None` is the default entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toolchain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub registries: BTreeMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub receipts: BTreeMap<String, Receipt>,
    /// `query(name, query)`: a code query `blue query NAME` runs, kept as the
    /// query's tatara-lisp text (`blue_lang_mondou::Query`). Skipped when
    /// empty, like `generated`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub queries: BTreeMap<String, String>,
    /// `reach(capabilities)`: the host capabilities a package declares it may
    /// reach, the bound of its floor ([`crate::capabilities`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<Vec<String>>,
    /// `allow(capabilities)`: the root's ceiling, the most host authority it
    /// grants.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow: Option<Vec<String>>,
    /// `virtualize(capability, {using:, …})`: a host capability bound to a
    /// pure provider, for the whole program or `for:` some packages, keyed by
    /// the capability's label.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub virtualized: BTreeMap<String, blue_lang_waku::Provided>,
    /// `floors(unit)`: what `blue lock` counts in each floor; the reached
    /// definitions when undeclared ([`crate::capabilities::FloorUnit`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floors: Option<crate::capabilities::FloorUnit>,
    /// `bounds({steps:, call_depth:, alloc_bytes:, dispatch_steps:})`: the root's own
    /// execution bounds, met with the operator's ([`crate::bounds`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<crate::bounds::Bounds>,
    /// `proof(mode)`: the project's proof posture (Track V, docs/RATTLE.md) —
    /// `off` the default the language ran before V, `audit` names every
    /// obligation the IR lifts without holding a run to it, `strict` refuses
    /// a program whose goals no proof fills. Declared, never global.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<String>,
    /// How many schedulers run the root's processes, as `schedulers(n)`
    /// declares; `None` runs them on one, the node's own thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedulers: Option<usize>,
    /// `legacy_packages(since, [[old, "root/level"]])`: bidamas that moved
    /// into this one's tree, keyed by their old name. A `use` of the old name
    /// loads the level while the bridge is open (B0074). Skipped when empty,
    /// like `generated`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub legacy_packages: BTreeMap<String, MovedPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify: Option<Vec<String>>,
}

impl Project {
    #[must_use]
    pub fn verifies(&self, what: &str) -> bool {
        self.verify
            .as_ref()
            .is_some_and(|v| v.iter().any(|w| w == what))
    }
}

/// Where a bidama moved, and from which version of the root it moved into.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovedPackage {
    pub since: String,
    /// The level it is now, `root/level`.
    pub to: String,
}

pub const VISIBILITIES: &[&str] = &["public", "unlisted", "private"];

pub const TIERS: &[&str] = &["foundation", "system", "toolchain"];

pub const TARGETS: &[&str] = &["host", "wasm", "bpf"];

pub const VERIFIES: &[&str] = &["contents"];

pub const TOOL_PLATFORMS: &[&str] = &["linux", "darwin"];

#[must_use]
pub fn registry_output(backend: &str) -> String {
    format!(".github/workflows/registry-{backend}.yml")
}

/// A project check rule: a blue definition `blue check` calls on every
/// top-level form of a file under the project, under a pure frame.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// The blue file that defines it, relative to the Bluefile.
    pub file: String,
    /// The definition's name in that file.
    pub def: String,
    /// `error` (the default) or `warning`.
    pub severity: String,
    /// A program that breaks it, on which `blue check` proves its fix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub witness: Option<String>,
}

/// The severities a `rule` may name, as the Bluefile spells them.
pub const RULE_SEVERITIES: &[&str] = &["error", "warning"];

/// A committed file that a blue program writes: the program writes to
/// `$GEN_OUT`, nix gates the committed copy's freshness against a fresh run,
/// and `nix run .#regen` rewrites it in place. One declaration, three uses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Generated {
    /// Where the file is committed, relative to the Bluefile.
    pub output: String,
    /// The blue program that writes it, relative to the Bluefile.
    pub program: String,
    /// The project paths the program reads, relative to the Bluefile.
    ///
    /// A generator runs alone in the store, so it can read nothing of the
    /// project unless it is named here; the engine puts exactly these paths
    /// under `$GEN_ROOT`, and `blue run` of the program (so `regen`) puts the
    /// same paths there and no others. Named rather than implied so a derivation depends on what the
    /// program reads and nothing else, and so the freshness check turns red
    /// when an input changes without the file being regenerated. Omitted from
    /// the lock when empty, so every lock written before the field is unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<String>,
}

/// A named external distribution root: where to fetch it, and which directory
/// inside it holds the packages. The pin lives in `Bluefile.lock`, not here —
/// a Bluefile states intent, the lock states the revision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub url: String,
    pub dir: String,
}

/// A program run as its own cached derivation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub file: String,
    /// The runs whose outputs this one reads. Every name must be a declared
    /// run, and the graph must be acyclic — both checked at read time.
    pub reads: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<String>,
}

/// A program a check or an app runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    pub file: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub file: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

/// The stages a `check` row may name: the earliest runner that gates on it.
/// A `push`, `ci` or `release` row is a pre-merge nix check that every land
/// builds; `push` also runs before a push, `release` before a release. A
/// `post_merge` row is a nix check that leaves the land and runs after the
/// merge (`postMerge.<system>`), the tier the row itself declares.
pub const CHECK_STAGES: &[&str] = &["push", "ci", "post_merge", "release"];

/// A quarantined test: why it is held out and the last day it may be.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quarantine {
    pub why: String,
    pub until: String,
}

/// Whether `text` is a `YYYY-MM-DD` date.
#[must_use]
pub fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        && (1..=12).contains(&text[5..7].parse::<u8>().unwrap_or(0))
        && (1..=31).contains(&text[8..10].parse::<u8>().unwrap_or(0))
}

fn quarantine_of(
    test: &str,
    why: &str,
    until: &str,
) -> Result<Quarantine, crate::deploy::SpecError> {
    use crate::deploy::SpecError;
    if !test.contains("::") {
        return Err(SpecError::Quarantine {
            reason: format!(
                "`{test}` names no test: write `file.b::test name`, the file from the project root"
            ),
        });
    }
    if why.trim().is_empty() {
        return Err(SpecError::Missing { field: "why" });
    }
    if !is_date(until) {
        return Err(SpecError::Quarantine {
            reason: format!("`until` is a date, YYYY-MM-DD, got `{until}`"),
        });
    }
    Ok(Quarantine {
        why: why.to_string(),
        until: until.to_string(),
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub controls: Vec<String>,
}

#[must_use]
pub fn is_control_id(text: &str) -> bool {
    let mut bytes = text.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_uppercase())
        && bytes.all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// The gates blue gives every project by default, which `skip(gate, why)` may
/// configure off.
pub const DEFAULT_GATES: &[&str] = &["test-beside"];

fn skip_of(gate: &str, why: &str) -> Result<(), crate::deploy::SpecError> {
    use crate::deploy::SpecError;
    if !DEFAULT_GATES.contains(&gate) {
        return Err(SpecError::UnknownField {
            field: gate.to_string(),
            allowed: DEFAULT_GATES,
        });
    }
    if why.trim().is_empty() {
        return Err(SpecError::Missing { field: "why" });
    }
    Ok(())
}

fn receipt_of(controls: Vec<String>) -> Result<Receipt, crate::deploy::SpecError> {
    use crate::deploy::SpecError;
    if controls.is_empty() {
        return Err(SpecError::Empty { field: "controls" });
    }
    let controls = controls
        .into_iter()
        .map(|c| {
            if is_control_id(&c) {
                Ok(c)
            } else {
                blue_lang_check::controls::oscal_id(&c).map_err(|why| SpecError::Control {
                    got: c.clone(),
                    why,
                })
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut seen = std::collections::BTreeSet::new();
    if let Some(twice) = controls.iter().find(|c| !seen.insert(c.as_str())) {
        return Err(SpecError::DuplicateControl {
            control: twice.clone(),
        });
    }
    Ok(Receipt { controls })
}

fn receipts_without_a_check(project: &Project) -> Vec<crate::deploy::Refusal> {
    project
        .receipts
        .keys()
        .filter(|name| !project.checks.contains_key(*name))
        .map(|name| crate::deploy::Refusal {
            word: "receipt",
            name: name.clone(),
            error: crate::deploy::SpecError::UnknownCheck {
                checks: project.checks.keys().cloned().collect(),
            },
        })
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum BluefileError {
    #[error("parse error: {0}")]
    Parse(String),
    #[error("error evaluating the Bluefile: {0}")]
    Eval(String),
    /// The manifest held more live bytes than `guest_max_alloc_bytes`:
    /// resolving a dependency evaluates its manifest, code the resolver did
    /// not write (`blue_lang_runtime::memory`).
    #[error("this Bluefile was refused: {}", memory_refusal(.limit))]
    MemoryExhausted { limit: u64 },
    /// A Bluefile with no `package(...)` call. Rejected rather than defaulted:
    /// a manifest that silently names itself `""` at version `0.0.0` resolves,
    /// and then nothing downstream can tell it apart from a real one.
    #[error("this Bluefile never calls `package(name, version)`")]
    NoPackage,
    #[error("{0}")]
    Version(#[from] crate::version::VersionError),
    #[error("`{0}` is not a recognised `when` posture (sealed, preceding, anytime)")]
    BadWhen(String),
    /// The manifest named something [`manifest_frame`] does not permit.
    ///
    /// Reported before evaluation, and carrying **every** escaping name rather
    /// than the first: a manifest author fixing one wants to see the rest, and
    /// a reviewer reading a refusal wants the whole set the package asked for.
    #[error(
        "this Bluefile names {} outside the manifest frame: {}. \
         A manifest may use the vocabulary in `blue_lang_pkg::bluefile::manifest_frame`; \
         widening it is a deliberate edit there, not something a manifest can ask for.",
        if .names.len() == 1 { "a name" } else { "names" },
        .names.join(", ")
    )]
    Escapes { names: Vec<String> },
    /// A word was called wrongly — see [`Malformed`].
    #[error("{0}")]
    Malformed(#[from] Malformed),
    /// A `run` reads a run the Bluefile never declares. The engine would have
    /// nothing to wire the edge to.
    #[error("run `{run}` reads `{missing}`, which no `run(...)` in this Bluefile declares")]
    UnknownRead { run: String, missing: String },
    /// Runs that read each other in a cycle — no order can build them.
    #[error("runs read each other in a cycle: {}", .cycle.join(" -> "))]
    RunCycle { cycle: Vec<String> },
    /// `catalog(...)` catalogues the `packages(...)` roots; with none there is
    /// nothing to catalogue, and an empty catalogue would pass its own gate.
    #[error(
        "`catalog(...)` catalogues the `packages(...)` roots, and this Bluefile declares none"
    )]
    CatalogWithoutPackages,
    /// Image or workload entries that break a rule, every one of them, each
    /// naming its entry ([`crate::deploy`]).
    #[error(
        "this Bluefile declares {} blue refuses:\n{}",
        if .refusals.len() == 1 { "an entry" } else { "entries" },
        .refusals.iter().map(|r| ["  ", &r.to_string()].concat()).collect::<Vec<_>>().join("\n")
    )]
    Refused {
        refusals: Vec<crate::deploy::Refusal>,
    },
}

/// A call to a manifest word that does not match the word's signature.
///
/// Each arm names the word, because a manifest error that says only "type
/// mismatch" sends the author hunting through every call in the file.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Malformed {
    #[error("`{word}` is called as `{signature}`; this call passes {got} argument(s)")]
    Arity {
        word: &'static str,
        signature: &'static str,
        got: usize,
    },
    #[error("`{word}`: `{param}` must be {expected}, got {got}")]
    Type {
        word: &'static str,
        param: &'static str,
        expected: &'static str,
        got: &'static str,
    },
    /// A path argument that is absolute or climbs out of the project. The
    /// engine reads every path relative to the project root, and a path that
    /// leaves it would make the build read what the project does not contain.
    #[error("`{word}`: `{param}` must be a relative path inside the project, got `{got}`")]
    Path {
        word: &'static str,
        param: &'static str,
        got: String,
    },
    #[error("`{word}` declares `{name}` twice")]
    Duplicate { word: &'static str, name: String },
    /// A `rule` code that is not a project code.
    #[error("`{word}`: {error}")]
    Code {
        word: &'static str,
        error: blue_lang_check::project::ProjectCodeError,
    },
    /// A string that cannot name a blue definition.
    #[error("`{word}`: `{param}` must be a blue definition's name, got `{got}`")]
    Name {
        word: &'static str,
        param: &'static str,
        got: String,
    },
    /// An argument outside the values the word accepts.
    #[error("`{word}`: `{param}` must be one of {}, got `{got}`", .expected.join(", "))]
    Choice {
        word: &'static str,
        param: &'static str,
        expected: &'static [&'static str],
        got: String,
    },
    /// Settings no pure provider accepts.
    #[error("`{word}`: {why}")]
    Provider { word: &'static str, why: String },
    /// Settings that declare no execution bound, or one that is not a
    /// positive integer.
    #[error("`{word}`: {why}")]
    Bounds { word: &'static str, why: String },
    /// A move that cannot mean one thing: an old name that is not one
    /// segment, a new path outside this root, a `since` the root has not
    /// reached.
    #[error("`{word}`: {why}")]
    Moved { word: &'static str, why: String },
}

/// The frame a Bluefile is evaluated in.
///
/// `When::Preceding` because a manifest is read top to bottom and nothing in it
/// should need a resident evaluator; `Where::Process` because it computes in
/// its own heap. The `Reach` is the manifest vocabulary: **four capabilities,
/// none of them a host effect**, so `imports_of(manifest_frame())` is empty and
/// a manifest opens nothing.
///
/// `Capability::Collections` joined on 2026-09-23 (P1b) for one reason:
/// `run(name, file, reads)` takes a LIST of run names, and `["a", "b"]` lowers
/// to `list`. It also grants the map constructor; both are pure, so the frame
/// still derives no import.
///
/// **The three name lists this function used to own moved into
/// [`blue_lang_waku::Capability`] when M0 closed the universe**, and the move is
/// the point rather than tidying: a vocabulary spelled out here was a set of
/// strings only this function could interpret, so nothing else could ask what a
/// frame grants. `Capability::ManifestDeclaration` still means exactly
/// `package`/`needs`/`posture`, `Capability::CoreForms` still means the
/// control-flow heads, and `Capability::Operators` is still *read from*
/// `blue_lang_syntax::INFIX` rather than copied out of it — the repo's rule that
/// `INFIX` is one table and both directions read it, now one level up.
///
/// Deliberately small. A manifest that wants `map` over a dependency list is
/// refused, and that is the design: widening the vocabulary a third party's
/// code may name is an edit to this function, reviewed once, rather than
/// something any manifest can help itself to.
#[must_use]
pub fn manifest_frame() -> Waku {
    Waku::macro_phase([
        Capability::ManifestDeclaration,
        Capability::CoreForms,
        Capability::Operators,
        Capability::Collections,
    ])
}

/// What the primitives record while the manifest runs.
#[derive(Default)]
struct Collected {
    package: Option<(String, String)>,
    needs: BTreeMap<String, String>,
    when: Option<String>,
    project: Project,
    /// The first malformed call. Recorded here as well as raised, so the typed
    /// error survives the trip through the evaluator's untyped `EvalError`.
    malformed: Option<Malformed>,
    /// Image and workload entries refused by their spec. Recorded without
    /// raising, so evaluation goes on and every refused entry is reported.
    refused: Vec<crate::deploy::Refusal>,
}

type Shared = Arc<Mutex<Collected>>;

/// One word of the manifest vocabulary.
struct Word {
    name: &'static str,
    /// How an author calls it — quoted in every arity error.
    signature: &'static str,
    /// One line for a reader: what the word declares. `blue reference` prints
    /// it; `every_word_is_described` makes an empty one a red build.
    doc: &'static str,
    min: usize,
    max: usize,
    /// What the word records. Runs only after the arity is checked, and reads
    /// its arguments through [`Call`], which types each one.
    record: fn(&Call<'_>, &mut Collected) -> Result<(), Malformed>,
}

/// **The vocabulary — the one place a manifest word is defined.**
///
/// `the_word_table_is_the_manifest_capability` pins these names against
/// `Capability::ManifestDeclaration` in both directions: a name the frame
/// grants with no row here would pass the frame and die unbound, and a row the
/// frame does not grant could never be called.
const WORDS: &[Word] = &[
    Word {
        name: "package",
        signature: "package(name, version[, visibility])",
        doc: "The project's or package's name and version; exactly once per Bluefile. `visibility` (public, unlisted or private; private when undeclared) is what every `registry` backend renders.",
        min: 2,
        max: 3,
        record: |c, into| {
            let name = c.text(0, "name")?;
            let version = c.text(1, "version")?;
            if c.args.len() > 2 {
                let visibility = c.label(2, "visibility")?;
                if !VISIBILITIES.contains(&visibility.as_str()) {
                    return Err(Malformed::Choice {
                        word: c.word,
                        param: "visibility",
                        expected: VISIBILITIES,
                        got: visibility,
                    });
                }
                into.project.visibility = Some(visibility);
            }
            set_once(&mut into.package, c.word, name.clone(), (name, version))
        },
    },
    Word {
        name: "needs",
        signature: "needs(name, range)",
        doc: "A dependency on a package and a version range (\"^0.1\"); a package's source must use() every package it needs.",
        min: 2,
        max: 2,
        record: |c, into| {
            let name = c.text(0, "name")?;
            let range = c.text(1, "range")?;
            insert_once(&mut into.needs, c.word, name, range)
        },
    },
    Word {
        name: "posture",
        signature: "posture(when)",
        doc: "The posture floor a package requires: \"sealed\", \"preceding\" or \"anytime\".",
        min: 1,
        max: 1,
        record: |c, into| {
            let when = c.label(0, "when")?;
            set_once(&mut into.when, c.word, when.clone(), when)
        },
    },
    Word {
        name: "reach",
        signature: "reach(capabilities)",
        doc: "The host capabilities a package may reach (%i[clock]): `blue lock` refuses a reach that misses one its reached definitions name. Under the root's `floors(:package)` it is the package's whole floor and must cover everything its code names.",
        min: 1,
        max: 1,
        record: |c, into| {
            let caps = c.capabilities(0, "capabilities")?;
            set_once(&mut into.project.reach, c.word, "reach".into(), caps)
        },
    },
    Word {
        name: "tier",
        signature: "tier(level)",
        doc: "Where a bidama sits in blue's core: :foundation (pure words over data), :system (the host) or :toolchain (blue's own tools). An undeclared tier is an extension, outside the core. A core bidama uses only core bidamas, and a foundation one only foundation ones.",
        min: 1,
        max: 1,
        record: |c, into| {
            let tier = c.label(0, "level")?;
            if !TIERS.contains(&tier.as_str()) {
                return Err(Malformed::Choice {
                    word: c.word,
                    param: "level",
                    expected: TIERS,
                    got: tier,
                });
            }
            set_once(&mut into.project.tier, c.word, "tier".into(), tier)
        },
    },
    Word {
        name: "target",
        signature: "target(places)",
        doc: "Where a bidama's definitions run (%i[host bpf]): :host (the blue runtime on a machine), :wasm (the blue engine component) or :bpf (inside a kernel program `bpf::compile` emits). An undeclared target is [:host]. A place named twice, or none, is refused.",
        min: 1,
        max: 1,
        record: |c, into| {
            let places = c.labels(0, "places")?;
            let bad = places.iter().find(|p| !TARGETS.contains(&p.as_str()));
            if let Some(got) = bad {
                return Err(Malformed::Choice {
                    word: c.word,
                    param: "places",
                    expected: TARGETS,
                    got: got.clone(),
                });
            }
            let mut seen = places.clone();
            seen.sort();
            seen.dedup();
            if places.is_empty() || seen.len() != places.len() {
                return Err(Malformed::Choice {
                    word: c.word,
                    param: "places",
                    expected: TARGETS,
                    got: format!("{places:?}"),
                });
            }
            set_once(&mut into.project.target, c.word, "target".into(), places)
        },
    },
    Word {
        name: "verify",
        signature: "verify(what)",
        doc: "What the root holds its dependencies to when they load (%i[contents]): :contents makes `blue lock` record the content root of every bidama the root resolves from outside its own directory (`contents` in Bluefile.lock: one BLAKE3 over every file the bidama ships), and the loader refuses a bidama whose files no longer hash to it, naming both hashes. Undeclared, nothing is recorded and nothing is compared.",
        min: 1,
        max: 1,
        record: |c, into| {
            let what = c.labels(0, "what")?;
            let mut seen = what.clone();
            seen.sort();
            seen.dedup();
            let bad = what.iter().find(|w| !VERIFIES.contains(&w.as_str()));
            if let Some(got) = bad {
                return Err(Malformed::Choice {
                    word: c.word,
                    param: "what",
                    expected: VERIFIES,
                    got: got.clone(),
                });
            }
            if what.is_empty() || seen.len() != what.len() {
                return Err(Malformed::Choice {
                    word: c.word,
                    param: "what",
                    expected: VERIFIES,
                    got: format!("{what:?}"),
                });
            }
            set_once(&mut into.project.verify, c.word, "verify".into(), what)
        },
    },
    Word {
        name: "allow",
        signature: "allow(capabilities)",
        doc: "The root's ceiling, the most host authority it grants (%i[filesystem clock]), as `--allow` grants it, with what each implies (filesystem holds storage_append, the append-only logs): every package's floor, joined, must fit under it or a provider, else `blue lock` refuses and names the path; `blue run` holds the program to it.",
        min: 1,
        max: 1,
        record: |c, into| {
            let caps = c.capabilities(0, "capabilities")?;
            set_once(&mut into.project.allow, c.word, "allow".into(), caps)
        },
    },
    Word {
        name: "floors",
        signature: "floors(unit)",
        doc: "What `blue lock` counts in a floor: :definition (the default), the host capabilities the definitions the root's code reaches name, through every package it uses; or :package, everything each package in the closure names, whole. The lock records it as the capabilities record's `unit`.",
        min: 1,
        max: 1,
        record: |c, into| {
            let label = c.label(0, "unit")?;
            let unit = crate::capabilities::FloorUnit::of_label(&label).ok_or(Malformed::Choice {
                word: c.word,
                param: "unit",
                expected: crate::capabilities::FloorUnit::LABELS,
                got: label,
            })?;
            set_once(&mut into.project.floors, c.word, "floors".into(), unit)
        },
    },
    Word {
        name: "bounds",
        signature: "bounds({steps:, call_depth:, alloc_bytes:, dispatch_steps:})",
        doc: "The root's own execution bounds, each optional and each a positive integer: `steps` a run (and each test) may take, `call_depth` nested calls alive at once, `alloc_bytes` live bytes one evaluation may hold, `dispatch_steps` the steps one message's handler in a spawn_server may take (met with the server's own spawn option). `blue lock` records them in the capabilities record; `blue run`, `blue test` and an appliance hold the program to the lesser of each and the operator's BlueConfig bound, so a project narrows a bound and never widens one.",
        min: 1,
        max: 1,
        record: |c, into| {
            let bounds = crate::bounds::Bounds::of_settings(&c.args[0])
                .map_err(|why| Malformed::Bounds { word: c.word, why })?;
            set_once(&mut into.project.bounds, c.word, "bounds".into(), bounds)
        },
    },
    Word {
        name: "proof",
        signature: "proof(mode)",
        doc: "The project's proof posture (docs/RATTLE.md, Rigor by default): `off` says nothing; `audit` makes `blue check` and `blue test` list every proof obligation the IR lifts (blue-lang-ir's goals pass) and refuse nothing; `strict` refuses each def that holds a goal no proof value fills, by name, and its siblings still run. A def the IR cannot lower yet is counted as debt, never refused. Each def resolves its posture from the nearest declaration: its own `@proof`, its file's `@proof` (over the `@moduledoc`), this row, then the implicit default (`off` until RG.9, `IMPLICIT` in zenbu/cli/rigor.b). A declaration weaker than the posture around it names why, or its def is refused.",
        min: 1,
        max: 1,
        record: |c, into| {
            let mode = c.label(0, "mode")?;
            if !matches!(mode.as_str(), "off" | "audit" | "strict") {
                return Err(c.type_error(0, "mode", "one of :off, :audit, :strict"));
            }
            set_once(&mut into.project.proof, c.word, "proof".into(), mode)
        },
    },
    Word {
        name: "schedulers",
        signature: "schedulers(n)",
        doc: "How many threads run the project's :normal processes (A6 of docs/ASYNC.md), a positive integer: 1, the default, keeps them on the node's own thread, where their interleaving is replayable; more runs their slices at once, so their order among themselves is the OS's and a program's answers stay the same only where it declares no race. `blue run` reads it; `blue test` and a script run on one.",
        min: 1,
        max: 1,
        record: |c, into| {
            let n = match &c.args[0] {
                Value::Int(n) if *n > 0 => usize::try_from(*n).unwrap_or(usize::MAX),
                _ => return Err(c.type_error(0, "n", "a positive integer")),
            };
            set_once(&mut into.project.schedulers, c.word, "schedulers".into(), n)
        },
    },
    Word {
        name: "virtualize",
        signature: "virtualize(capability, {using:, for:, …})",
        doc: "A host capability bound to a pure provider: :clock {using: :deterministic_stepped, at_ms:, step_ms:}, :entropy {using: :seeded_prng, seed:}, :filesystem {using: :in_memory_overlay} (an isolated tree on an empty base; nothing reaches the host) or {using: :null_sink} (every write dropped), :comm_flash or :comm_scavenger {using: :loopback} (frames go to an in-process queue the run's own links read; no socket), :mpc_threshold {using: :seeded, seed:} (the threshold words draw every nonce and key from a stream keyed by seed, so a run signs the same way twice), :storage_append {using: :in_memory} (the append-only logs live in memory; nothing reaches the host), :audio_out {using: :recording_sink} (every clip played is kept in memory; no device), :audio_in {using: :seeded_noise, seed:} (samples from a stream keyed by seed) or {using: :monitor} (what the run's recording sink holds, then silence), :display {using: :framebuffer} (each canvas lives in memory and canvas_pixel reads what was presented; no canvas server). `for: %w[pkg]` serves only those packages and what they use; the rest of the program gets the host or a breach. Without `for:` it serves the whole program.",
        min: 2,
        max: 2,
        record: |c, into| {
            let label = c.label(0, "capability")?;
            let cap = crate::capabilities::host_capability(&label).ok_or(Malformed::Choice {
                word: c.word,
                param: "capability",
                expected: crate::capabilities::HOST_SPELLINGS,
                got: label.clone(),
            })?;
            let provision = crate::capabilities::provision_of(cap, &c.args[1])
                .map_err(|why| Malformed::Provider { word: c.word, why })?;
            insert_once(
                &mut into.project.virtualized,
                c.word,
                cap.label().to_string(),
                provision,
            )
        },
    },
    Word {
        name: "legacy_packages",
        signature: "legacy_packages(since, [[old, \"root/level\"], …])",
        doc: "Bidamas that moved into this one's tree, the package twin of `legacy_names`: from version `since`, `use(old)` and `old::x` load the level `root/level` and are B0074, a warning outside this root's distribution until its next minor version, with the fix `blue check --fix` applies. `old` is one segment and no longer a bidama; the level is below this package. The row stays as the ledger once the bridge closes.",
        min: 2,
        max: 2,
        record: |c, into| {
            let since = c.text(0, "since")?;
            let bad = |why: String| Malformed::Moved { word: c.word, why };
            if Version::parse(&since).is_err() {
                return Err(bad(format!("`since` must be a version `a.b.c`, got `{since}`")));
            }
            for (old, to) in c.pairs(1, "moves")? {
                let to = to.replace("::", "/");
                if !blue_lang_syntax::is_one_segment(&old) {
                    return Err(bad(format!("`{old}` must be a bidama's name, one segment")));
                }
                let segments_ok = to.split('/').all(blue_lang_syntax::is_one_segment);
                if !blue_lang_syntax::is_nested(&to) || !segments_ok {
                    return Err(bad(format!(
                        "`{old}` moves to `{to}`, which is not a level `root/level`"
                    )));
                }
                insert_once(
                    &mut into.project.legacy_packages,
                    c.word,
                    old,
                    MovedPackage {
                        since: since.clone(),
                        to,
                    },
                )?;
            }
            Ok(())
        },
    },
    Word {
        name: "source",
        signature: "source(name, url, dir)",
        doc: "A named external distribution root, fetched from a flake URL and pinned in Bluefile.lock by `blue lock`.",
        min: 3,
        max: 3,
        record: |c, into| {
            let name = c.text(0, "name")?;
            let source = Source {
                url: c.text(1, "url")?,
                dir: c.path(2, "dir")?,
            };
            insert_once(&mut into.project.sources, c.word, name, source)
        },
    },
    Word {
        name: "packages",
        signature: "packages(dir)",
        doc: "A local directory whose subdirectories are packages: each is built, tested (`bidama-test-<pkg>`) and gated for collisions.",
        min: 1,
        max: 1,
        record: |c, into| push_once(&mut into.project.packages, c.word, c.path(0, "dir")?),
    },
    Word {
        name: "run",
        signature: "run(name, file[, reads[, inputs]])",
        doc: "A program run as its own cached derivation, writing into $RUN_OUT; `reads` names runs whose outputs it reads. `inputs` lists the project paths it reads, found under $GEN_ROOT.",
        min: 2,
        max: 4,
        record: |c, into| {
            let name = c.text(0, "name")?;
            let run = Run {
                file: c.path(1, "file")?,
                reads: if c.args.len() > 2 {
                    c.names(2, "reads")?
                } else {
                    Vec::new()
                },
                inputs: if c.args.len() > 3 {
                    c.paths(3, "inputs")?
                } else {
                    Vec::new()
                },
            };
            insert_once(&mut into.project.runs, c.word, name, run)
        },
    },
    Word {
        name: "tool",
        signature: "tool(name[, platforms])",
        doc: "A nixpkgs attribute put on PATH for the project's runs, checks, apps and generators. `platforms` (%i[linux] or %i[darwin]) puts it there on those platforms only; on any other the row is skipped. A platform named twice, or none, is refused.",
        min: 1,
        max: 2,
        record: |c, into| {
            let name = c.text(0, "name")?;
            if c.args.len() > 1 {
                let platforms = c.labels(1, "platforms")?;
                let mut seen = platforms.clone();
                seen.sort();
                seen.dedup();
                let bad = platforms.iter().find(|p| !TOOL_PLATFORMS.contains(&p.as_str()));
                if let Some(got) = bad {
                    return Err(Malformed::Choice {
                        word: c.word,
                        param: "platforms",
                        expected: TOOL_PLATFORMS,
                        got: got.clone(),
                    });
                }
                if platforms.is_empty() || seen.len() != platforms.len() {
                    return Err(Malformed::Choice {
                        word: c.word,
                        param: "platforms",
                        expected: TOOL_PLATFORMS,
                        got: format!("{platforms:?}"),
                    });
                }
                into.project.tool_platforms.insert(name.clone(), platforms);
            }
            push_once(&mut into.project.tools, c.word, name)
        },
    },
    Word {
        name: "check",
        signature: "check(name, file[, inputs][, {stage:, kind:}])",
        doc: "A test file run as `checks.<name>` with `blue test`. A file with no test blocks fails. `inputs` lists the project paths the tests read, found under $GEN_ROOT. The options name the row's `stage:` (`:push`, `:ci`, `:post_merge`, `:release`: the earliest runner that gates on it; a `:post_merge` row leaves the land and runs after the merge as `postMerge.<system>`, every other row is a pre-merge check; `blue test DIR --stage S` runs the rows of a stage, and the pre-push gate list is the `:push` rows) and the `kind:` of test it holds (a test kind). The program of a row that declares no stage is B0092.",
        min: 2,
        max: 4,
        record: |c, into| {
            let name = c.text(0, "name")?;
            let (inputs, options) = match (c.args.get(2), c.args.get(3)) {
                (Some(Value::Map(_)), None) => (Vec::new(), Some(2)),
                (Some(_), Some(_)) => (c.paths(2, "inputs")?, Some(3)),
                (Some(_), None) => (c.paths(2, "inputs")?, None),
                (None, _) => (Vec::new(), None),
            };
            let (stage, kind) = match options {
                Some(i) => check_options(&c, i)?,
                None => (None, None),
            };
            let check = Check {
                file: c.path(1, "file")?,
                inputs,
                stage,
                kind,
            };
            insert_once(&mut into.project.checks, c.word, name, check)
        },
    },
    Word {
        name: "app",
        signature: "app(name, file)",
        doc: "A program exposed as `nix run .#<name>`.",
        min: 2,
        max: 2,
        record: |c, into| {
            let name = c.text(0, "name")?;
            let program = Program {
                file: c.path(1, "file")?,
            };
            insert_once(&mut into.project.apps, c.word, name, program)
        },
    },
    Word {
        name: "generate",
        signature: "generate(name, output, program[, inputs])",
        doc: "A committed file and the program that writes it (to $GEN_OUT): `packages.generated-<name>` and a freshness check. `inputs` lists the project paths the program reads, found under $GEN_ROOT.",
        min: 3,
        max: 4,
        record: |c, into| {
            let name = c.text(0, "name")?;
            let generated = Generated {
                output: c.path(1, "output")?,
                program: c.path(2, "program")?,
                inputs: if c.args.len() > 3 {
                    c.paths(3, "inputs")?
                } else {
                    Vec::new()
                },
            };
            insert_once(&mut into.project.generated, c.word, name, generated)
        },
    },
    Word {
        name: "rule",
        signature: "rule(code, file, def[, severity[, witness]])",
        doc: "A project check rule: `blue check` calls the blue definition `def` in `file` on each top-level form of every file under the project, under a pure frame, and reports its findings under `code` (letters then four digits, never B); severity \"error\" (default) or \"warning\". `witness`, a line or a list of lines, is a program that breaks the rule: `blue check` proves the rule finds it and its fix clears it.",
        min: 3,
        max: 5,
        record: |c, into| {
            let code = c.text(0, "code")?;
            blue_lang_check::project::ProjectCode::parse(&code).map_err(|error| {
                Malformed::Code {
                    word: c.word,
                    error,
                }
            })?;
            let def = c.text(2, "def")?;
            if !blue_lang_syntax::is_callable_name(&def) || def.contains("::") {
                return Err(Malformed::Name {
                    word: c.word,
                    param: "def",
                    got: def,
                });
            }
            let severity = if c.args.len() > 3 {
                c.label(3, "severity")?
            } else {
                "error".to_string()
            };
            if !RULE_SEVERITIES.contains(&severity.as_str()) {
                return Err(Malformed::Choice {
                    word: c.word,
                    param: "severity",
                    expected: RULE_SEVERITIES,
                    got: severity,
                });
            }
            let rule = Rule {
                file: c.path(1, "file")?,
                def,
                severity,
                witness: (c.args.len() > 4)
                    .then(|| match &c.args[4] {
                        Value::List(_) => c.labels(4, "witness"),
                        _ => c.text(4, "witness").map(|line| vec![line]),
                    })
                    .transpose()?
                    .map(|lines| lines.join("\n") + "\n"),
            };
            insert_once(&mut into.project.rules, c.word, code, rule)
        },
    },
    Word {
        name: "catalog",
        signature: "catalog(path)",
        doc: "Where the mokuroku catalogue of the `packages` roots is committed; gated fresh.",
        min: 1,
        max: 1,
        record: |c, into| {
            let path = c.path(0, "path")?;
            set_once(&mut into.project.catalog, c.word, path.clone(), path)
        },
    },
    Word {
        name: "coverage",
        signature: "coverage(file)",
        doc: "The program that holds the project's coverage policy for `checks.test-beside`: `blue run file -- policy` prints `{entries, recorded}` (tesuto `level` and `waive` entries, and hadome `untested: <pkg> <n>` rows of recorded debt). With none, every package is held at enforce with no debt.",
        min: 1,
        max: 1,
        record: |c, into| {
            let path = c.path(0, "file")?;
            set_once(&mut into.project.coverage, c.word, path.clone(), path)
        },
    },
    Word {
        name: "toolchain",
        signature: "toolchain(entry)",
        doc: "The `blueToolchain` entry this project is built with: `toolchain(\"rust\")`. The project's flake checks the name against substrate's registry: an unknown name is refused, and an entry that is not buildable yet is refused with the plan step that unblocks it. Without it the project builds with the default entry.",
        min: 1,
        max: 1,
        record: |c, into| {
            let entry = c.text(0, "entry")?;
            set_once(&mut into.project.toolchain, c.word, entry.clone(), entry)
        },
    },
    Word {
        name: "skip",
        signature: "skip(gate, why)",
        doc: "Configures one default gate off for this project, with the reason: `skip(\"test-beside\", \"…\")`. The gate's code and its tests stay; the lock records the skip and its reason, and a gate blue does not give every project is refused.",
        min: 2,
        max: 2,
        record: |c, into| {
            let gate = c.text(0, "gate")?;
            let why = c.text(1, "why")?;
            match skip_of(&gate, &why) {
                Ok(()) => insert_once(&mut into.project.skips, c.word, gate, why),
                Err(error) => refuse(into, c.word, gate, error),
            }
        },
    },
    Word {
        name: "quarantine",
        signature: "quarantine(test, why, until)",
        doc: "Holds one failing test out of `blue test`'s verdict until a date: `quarantine(\"gen/land.b::a land waits\", \"the runner's clock skews\", \"2026-12-31\")`. The test still runs and is reported quarantined; after `until` it counts again, and a quarantined test that passes is named so its entry can go. A test is `file::name`, the file from the project root; no why or no date refuses the entry.",
        min: 3,
        max: 3,
        record: |c, into| {
            let test = c.text(0, "test")?;
            let why = c.text(1, "why")?;
            let until = c.text(2, "until")?;
            match quarantine_of(&test, &why, &until) {
                Ok(q) => insert_once(&mut into.project.quarantines, c.word, test, q),
                Err(error) => refuse(into, c.word, test, error),
            }
        },
    },
    Word {
        name: "image",
        signature: "image(name, spec)",
        doc: "An OCI image of one of the project's programs, built by nix as `packages.image-<name>` on substrate's hardened bases: distroless unless `shell` or `tools` is declared with its `reason`.",
        min: 2,
        max: 2,
        record: |c, into| {
            let name = c.text(0, "name")?;
            match crate::deploy::image_of(&name, &c.args[1]) {
                Ok(image) => insert_once(&mut into.project.images, c.word, name, image),
                Err(error) => refuse(into, c.word, name, error),
            }
        },
    },
    Word {
        name: "workload",
        signature: "workload(name, spec)",
        doc: "A Deployment (and Service) for an image, rendered to the committed file `output` (default `deploy/<name>.yaml`) and gated fresh; applying it is GitOps, `blue diff` compares it with a cluster.",
        min: 2,
        max: 2,
        record: |c, into| {
            let name = c.text(0, "name")?;
            match crate::deploy::workload_of(&name, &c.args[1]) {
                Ok(workload) => insert_once(&mut into.project.workloads, c.word, name, workload),
                Err(error) => refuse(into, c.word, name, error),
            }
        },
    },
    Word {
        name: "service",
        signature: "service(name, spec)",
        doc: "An HTTP service from one of the project's programs: its runnable closure `packages.<name>`, its image through substrate's mkHardenedImageSet, its module trio, and the committed `output` tree (default `deploy/<name>`) of a Helm chart with a generated values.schema.json, its settings' defaults and schema, and with a `schema`, its additive SQL and shinka migration; every file gated fresh.",
        min: 2,
        max: 2,
        record: |c, into| {
            let name = c.text(0, "name")?;
            match crate::deploy::service_of(&name, &c.args[1]) {
                Ok(service) => insert_once(&mut into.project.services, c.word, name, service),
                Err(error) => refuse(into, c.word, name, error),
            }
        },
    },
    Word {
        name: "frontend",
        signature: "frontend(name, spec)",
        doc: "A web frontend: `views` (the project paths of its view programs), `tokens` (the design-token program), `schema` (the GraphQL SDL its fragments are checked against) and `pwa` (true to install as a PWA). Recorded in the lock; the engine checks every path exists and records the declaration as `checks.frontend-<name>-declared` until the renderers land.",
        min: 2,
        max: 2,
        record: |c, into| {
            let name = c.text(0, "name")?;
            match crate::deploy::frontend_of(&name, &c.args[1]) {
                Ok(frontend) => insert_once(&mut into.project.frontends, c.word, name, frontend),
                Err(error) => refuse(into, c.word, name, error),
            }
        },
    },
    Word {
        name: "vm_check",
        signature: "vm_check(name, spec)",
        doc: "A program run as root in a booted virtual machine, once per kernel: `program` from the project paths in `inputs`, `kernels` a record of {package: the nixpkgs linuxPackages attribute, release: the prefix `uname -r` must carry, config: kernel options set on, env:}, `expect` the text its output must hold, `control` {program, expect} a test file that must fail in that machine, so a green run cannot be one that ran nothing, plus `params`, `tools` (nixpkgs attributes, or a `.nix` file of the project, on the machine's PATH), `env`, `memory_mb`, `cores` and `seconds`. Lowers on Linux to `packages.vm-<name>-<kernel>`, which needs KVM (`kvm` and `nixos-test` system features), so a land never boots one, and everywhere to `checks.vm-<name>-absent`, whose output says none of it ran there.",
        min: 2,
        max: 2,
        record: |c, into| {
            let name = c.text(0, "name")?;
            match crate::deploy::vm_check_of(&name, &c.args[1]) {
                Ok(check) => insert_once(&mut into.project.vm_checks, c.word, name, check),
                Err(error) => refuse(into, c.word, name, error),
            }
        },
    },
    Word {
        name: "registry",
        signature: "registry(backend, spec)",
        doc: "A registry backend the project publishes to (`sui`, `flakehub`): its workflow rendered to the committed `output` (default `.github/workflows/registry-<backend>.yml`) and gated fresh; `enabled: false` keeps it declared and off. The Bluefile and its lock stay the truth (docs/REGISTRY.md).",
        min: 2,
        max: 2,
        record: |c, into| {
            let backend = c.label(0, "backend")?;
            if !matches!(&c.args[1], Value::Map(_)) {
                return Err(c.type_error(1, "spec", "a record"));
            }
            let mut spec = blue_lang_runtime::json::value_to_json(&c.args[1]);
            if let Some(fields) = spec.as_object_mut() {
                fields
                    .entry("output")
                    .or_insert_with(|| registry_output(&backend).into());
            }
            insert_once(&mut into.project.registries, c.word, backend, spec)
        },
    },
    Word {
        name: "receipt",
        signature: "receipt(check, controls)",
        doc: "A `check` attested as `checks.<check>-receipt`: the check's own command, run under tameshi's `wrapTest`, writes and verifies a `tameshi-receipt.v1.json` that evidences each control (%i[nist_sa_11], the keywords a test's `satisfies` names, or the OSCAL id NIST_SP_800_53R5_SA_11), and the check is red unless the receipt records PASS. The target is the check's `inputs` (its BLUE_PATH when it names none), the test its program. Needs the engine's `tameshi` input.",
        min: 2,
        max: 2,
        record: |c, into| {
            let check = c.text(0, "check")?;
            let controls = c.labels(1, "controls")?;
            match receipt_of(controls) {
                Ok(receipt) => insert_once(&mut into.project.receipts, c.word, check, receipt),
                Err(error) => refuse(into, c.word, check, error),
            }
        },
    },
    Word {
        name: "query",
        signature: "query(name, query)",
        doc: "A named code query, run by `blue query NAME [PATH…]`: the query is tatara-lisp data as text, its clauses those of `blue query` (\"(reaches filesystem) (unannotated)\").",
        min: 2,
        max: 2,
        record: |c, into| {
            let name = c.text(0, "name")?;
            let text = c.text(1, "query")?;
            match blue_lang_mondou::Query::parse(&text) {
                Ok(q) => insert_once(&mut into.project.queries, c.word, name, q.source().to_string()),
                Err(e) => refuse(
                    into,
                    c.word,
                    name,
                    crate::deploy::SpecError::Query {
                        reason: e.to_string(),
                    },
                ),
            }
        },
    },
];

/// The `stage:` and `kind:` of a `check` row's options map, each refused
/// when it names no stage or no test kind, and the map refused when it holds
/// any other key.
fn check_options(c: &Call<'_>, i: usize) -> Result<(Option<String>, Option<String>), Malformed> {
    if !matches!(&c.args[i], Value::Map(_)) {
        return Err(c.type_error(i, "options", "a record"));
    }
    let spec = blue_lang_runtime::json::value_to_json(&c.args[i]);
    let fields = spec.as_object().cloned().unwrap_or_default();
    const KEYS: &[&str] = &["stage", "kind"];
    if let Some(k) = fields.keys().find(|k| !KEYS.contains(&k.as_str())) {
        return Err(Malformed::Choice {
            word: c.word,
            param: "options",
            expected: KEYS,
            got: k.clone(),
        });
    }
    let pick = |key: &'static str, allowed: &'static [&'static str]| {
        fields
            .get(key)
            .map(|v| match v.as_str() {
                Some(s) if allowed.contains(&s) => Ok(s.to_string()),
                _ => Err(Malformed::Choice {
                    word: c.word,
                    param: key,
                    expected: allowed,
                    got: v.to_string(),
                }),
            })
            .transpose()
    };
    Ok((
        pick("stage", CHECK_STAGES)?,
        pick("kind", blue_lang_syntax::TEST_KINDS)?,
    ))
}

/// Record a refused entry and let the manifest go on, so the next refused
/// entry is reported too. A second entry of a refused name is still a
/// duplicate.
fn refuse(
    into: &mut Collected,
    word: &'static str,
    name: String,
    error: crate::deploy::SpecError,
) -> Result<(), Malformed> {
    if into
        .refused
        .iter()
        .any(|r| r.word == word && r.name == name)
    {
        return Err(Malformed::Duplicate { word, name });
    }
    into.refused
        .push(crate::deploy::Refusal { word, name, error });
    Ok(())
}

/// One manifest word as a reader sees it: its name, how it is called, and
/// what it declares. What `blue reference` prints for the Bluefile.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct WordDoc {
    pub name: &'static str,
    pub signature: &'static str,
    pub doc: &'static str,
}

/// Every manifest word, in [`WORDS`] order, read from the table itself.
pub fn words() -> impl Iterator<Item = WordDoc> {
    WORDS.iter().map(|w| WordDoc {
        name: w.name,
        signature: w.signature,
        doc: w.doc,
    })
}

/// One call to a word, with typed access to its arguments.
struct Call<'a> {
    word: &'static str,
    args: &'a [Value],
}

impl Call<'_> {
    fn type_error(&self, i: usize, param: &'static str, expected: &'static str) -> Malformed {
        Malformed::Type {
            word: self.word,
            param,
            expected,
            got: self.args[i].type_name(),
        }
    }

    /// A string argument.
    fn text(&self, i: usize, param: &'static str) -> Result<String, Malformed> {
        match &self.args[i] {
            Value::Str(s) => Ok(s.to_string()),
            _ => Err(self.type_error(i, param, "a string")),
        }
    }

    /// A string or a keyword — `posture("sealed")` and `posture(:sealed)`.
    fn label(&self, i: usize, param: &'static str) -> Result<String, Malformed> {
        match &self.args[i] {
            Value::Str(s) | Value::Keyword(s) => Ok(s.to_string()),
            _ => Err(self.type_error(i, param, "a string or a keyword")),
        }
    }

    /// A string naming a path relative to the project root.
    fn path(&self, i: usize, param: &'static str) -> Result<String, Malformed> {
        let text = self.text(i, param)?;
        let p = std::path::Path::new(&text);
        let inside = !text.is_empty()
            && p.components().all(|c| {
                matches!(
                    c,
                    std::path::Component::Normal(_) | std::path::Component::CurDir
                )
            });
        if inside {
            Ok(text)
        } else {
            Err(Malformed::Path {
                word: self.word,
                param,
                got: text,
            })
        }
    }

    /// A list of strings, each a path inside the project ([`Self::path`]'s rule).
    fn paths(&self, i: usize, param: &'static str) -> Result<Vec<String>, Malformed> {
        let expected = "a list of project paths";
        let Value::List(items) = &self.args[i] else {
            return Err(self.type_error(i, param, expected));
        };
        items
            .iter()
            .map(|v| match v {
                Value::Str(_) => Call {
                    word: self.word,
                    args: std::slice::from_ref(v),
                }
                .path(0, param),
                _ => Err(self.type_error(i, param, expected)),
            })
            .collect()
    }

    /// A list of host capability labels, as keywords or strings, kept in
    /// `Capability::ALL` order without repeats.
    fn capabilities(&self, i: usize, param: &'static str) -> Result<Vec<String>, Malformed> {
        let Value::List(items) = &self.args[i] else {
            return Err(self.type_error(i, param, "a list of capabilities"));
        };
        let mut caps = std::collections::BTreeSet::new();
        for v in items.iter() {
            let label = match v {
                Value::Str(s) | Value::Keyword(s) => s.to_string(),
                _ => return Err(self.type_error(i, param, "a list of capabilities")),
            };
            caps.insert(
                crate::capabilities::host_capability(&label).ok_or(Malformed::Choice {
                    word: self.word,
                    param,
                    expected: crate::capabilities::HOST_SPELLINGS,
                    got: label,
                })?,
            );
        }
        Ok(caps.into_iter().map(|c| c.label().to_string()).collect())
    }

    fn labels(&self, i: usize, param: &'static str) -> Result<Vec<String>, Malformed> {
        let expected = "a list of strings or keywords";
        let Value::List(items) = &self.args[i] else {
            return Err(self.type_error(i, param, expected));
        };
        items
            .iter()
            .map(|v| match v {
                Value::Str(s) | Value::Keyword(s) => Ok(s.to_string()),
                _ => Err(self.type_error(i, param, expected)),
            })
            .collect()
    }

    /// A list of `[a, b]` string pairs.
    fn pairs(&self, i: usize, param: &'static str) -> Result<Vec<(String, String)>, Malformed> {
        let expected = "a list of [old, new] string pairs";
        let Value::List(items) = &self.args[i] else {
            return Err(self.type_error(i, param, expected));
        };
        items
            .iter()
            .map(|v| match v {
                Value::List(pair) => match pair.iter().collect::<Vec<_>>().as_slice() {
                    [Value::Str(a), Value::Str(b)] => Ok((a.to_string(), b.to_string())),
                    _ => Err(self.type_error(i, param, expected)),
                },
                _ => Err(self.type_error(i, param, expected)),
            })
            .collect()
    }

    /// A list of strings.
    fn names(&self, i: usize, param: &'static str) -> Result<Vec<String>, Malformed> {
        let expected = "a list of strings";
        let Value::List(items) = &self.args[i] else {
            return Err(self.type_error(i, param, expected));
        };
        items
            .iter()
            .map(|v| match v {
                Value::Str(s) => Ok(s.to_string()),
                _ => Err(self.type_error(i, param, expected)),
            })
            .collect()
    }
}

/// Record a single-valued fact, refusing a second declaration.
fn set_once<T>(
    slot: &mut Option<T>,
    word: &'static str,
    name: String,
    value: T,
) -> Result<(), Malformed> {
    if slot.is_some() {
        return Err(Malformed::Duplicate { word, name });
    }
    *slot = Some(value);
    Ok(())
}

/// Record a named fact, refusing a second declaration of the name.
fn insert_once<V>(
    map: &mut BTreeMap<String, V>,
    word: &'static str,
    name: String,
    value: V,
) -> Result<(), Malformed> {
    match map.entry(name) {
        Entry::Vacant(e) => {
            e.insert(value);
            Ok(())
        }
        Entry::Occupied(e) => Err(Malformed::Duplicate {
            word,
            name: e.key().clone(),
        }),
    }
}

/// Record an ordered fact, refusing a repeat.
fn push_once(list: &mut Vec<String>, word: &'static str, value: String) -> Result<(), Malformed> {
    if list.contains(&value) {
        return Err(Malformed::Duplicate { word, name: value });
    }
    list.push(value);
    Ok(())
}

fn memory_refusal(limit: &u64) -> String {
    blue_lang_proc::memory_refusal(*limit)
}

/// The `when` coordinate as a Bluefile spells it. Exhaustive, no wildcard —
/// the parse below reads this function rather than a second spelling table, so
/// a posture cannot be written one way and recorded another.
#[must_use]
pub fn when_label(when: When) -> &'static str {
    match when {
        When::Sealed => "sealed",
        When::Preceding => "preceding",
        When::Anytime => "anytime",
    }
}

fn parse_when(text: &str) -> Option<When> {
    [When::Sealed, When::Preceding, When::Anytime]
        .into_iter()
        .find(|w| when_label(*w) == text)
}

/// Read a Bluefile from blue source.
///
/// A manifest is a pure function of its text, so a process evaluates each
/// distinct text once: a door that walks many files of one project (`fmt
/// --check`, `check`, `run`'s formatter and pipeline) reads its Bluefile once.
pub fn read_bluefile(src: &str) -> Result<Bluefile, BluefileError> {
    static READ: std::sync::LazyLock<Mutex<std::collections::HashMap<String, Bluefile>>> =
        std::sync::LazyLock::new(Mutex::default);
    if let Some(hit) = READ.lock().ok().and_then(|m| m.get(src).cloned()) {
        return Ok(hit);
    }
    let read = evaluate_bluefile(src)?;
    if let Ok(mut m) = READ.lock() {
        m.insert(src.to_string(), read.clone());
    }
    Ok(read)
}

thread_local! {
    static EVALUATED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn evaluate_bluefile(src: &str) -> Result<Bluefile, BluefileError> {
    EVALUATED.with(|n| n.set(n.get() + 1));
    // The SPANNED door, because erasure runs on spans now. A manifest reports
    // no positions of its own, so nothing here spends them — but taking the
    // spanless door would mean lifting back to `Spanned` before evaluation,
    // and that lift is the `Span::synthetic()` stamp the pipeline just stopped
    // paying.
    let forms = blue_lang_syntax::parse_program_tree(src)
        .map_err(|e| BluefileError::Parse(e.to_string()))?;
    let collected: Shared = Arc::new(Mutex::new(Collected::default()));

    let mut interp = blue_lang_runtime::interpreter_hostless();
    install_manifest_primitives(&mut interp, &collected);
    let forms = {
        let own = blue_lang_check::Namespace::File("Bluefile".to_string());
        let mut table = blue_lang_check::NameTable::new();
        table.add_program(&forms, |_| own.clone());
        for scope in manifest_names(&interp).scopes() {
            table.push(scope.clone());
        }
        blue_lang_check::names::resolve_program(&forms, &table, &|_| own.clone())
            .call_explicit_tree(&forms)
    };

    let erased = blue_lang_runtime::erase_types(&forms);

    // THE FRAME, checked BEFORE the interpreter exists.
    //
    // Before evaluation and not during it, because the point is that a
    // manifest which names something outside the vocabulary never runs at all
    // — not that it runs until it reaches the bad call. `package("m","1.0.0")`
    // followed by an escaping call would otherwise have recorded the package
    // first.
    //
    // `check_reach_program` reads the spanless tree; the projection is the one
    // place this function throws a position away, and it throws none the
    // evaluation below needs.
    let escapes = check_reach_program(&manifest_frame(), &blue_lang_runtime::to_sexps(&erased));
    if !escapes.is_empty() {
        return Err(BluefileError::Escapes {
            names: escapes.into_iter().map(|e| e.name).collect(),
        });
    }

    let bound = blue_lang_runtime::execution_bounds().guest_max_alloc_bytes;
    let (evaluated, over) = blue_lang_runtime::memory::held_on(&mut interp, bound, |interp| {
        interp.eval_program(&erased, &mut ())
    });
    if let Some(limit) = over {
        return Err(BluefileError::MemoryExhausted { limit });
    }
    let c = std::mem::take(&mut *collected.lock().expect("manifest lock"));
    // The typed malformation first: it is the REASON evaluation stopped, and
    // the `EvalError` it travelled as is the same fact with its type erased.
    if let Some(m) = c.malformed {
        return Err(m.into());
    }
    evaluated.map_err(|e| BluefileError::Eval(e.to_string()))?;

    let (name, version_text) = c.package.ok_or(BluefileError::NoPackage)?;
    let version = Version::parse(&version_text)?;

    let mut needs = BTreeMap::new();
    for (dep, range_text) in &c.needs {
        needs.insert(dep.clone(), Range::parse(range_text)?);
    }

    // The floor starts at the TOP and is lowered by declaration — a package
    // that declares nothing needs nothing restricted. Starting at the bottom
    // would make every unannotated package demand a sealed evaluator.
    let mut floor = Waku::top();
    if let Some(w) = &c.when {
        floor.when = parse_when(w).ok_or_else(|| BluefileError::BadWhen(w.clone()))?;
    }

    check_project(&c.project)?;
    check_moves(&name, version, &c.project)?;

    let refused_images = c
        .refused
        .iter()
        .filter(|r| r.word == "image")
        .map(|r| r.name.clone())
        .collect();
    let mut refusals = c.refused;
    refusals.extend(crate::deploy::check_entries(&c.project, &refused_images));
    refusals.extend(receipts_without_a_check(&c.project));
    if !refusals.is_empty() {
        return Err(BluefileError::Refused { refusals });
    }

    Ok(Bluefile {
        name,
        version,
        manifest: Manifest { needs },
        floor,
        project: c.project,
    })
}

/// Every `legacy_packages` row moves a bidama into THIS root, from a
/// version it has reached, and never moves the root itself.
fn check_moves(name: &str, version: Version, project: &Project) -> Result<(), Malformed> {
    let bad = |why: String| Malformed::Moved {
        word: "legacy_packages",
        why,
    };
    for (old, m) in &project.legacy_packages {
        if old == name {
            return Err(bad(format!("`{old}` is this bidama's own name")));
        }
        if blue_lang_syntax::root_of(&m.to) != name {
            return Err(bad(format!(
                "`{old}` moves to `{}`, outside this bidama `{name}`",
                m.to
            )));
        }
        if Version::parse(&m.since).is_ok_and(|since| since > version) {
            return Err(bad(format!(
                "`{old}` moved in {}, and bidama `{name}` is at {version}",
                m.since
            )));
        }
    }
    Ok(())
}

/// The facts that span more than one call, checked once the whole manifest
/// has run — a `run` may read one declared further down the file.
fn check_project(project: &Project) -> Result<(), BluefileError> {
    if project.catalog.is_some() && project.packages.is_empty() {
        return Err(BluefileError::CatalogWithoutPackages);
    }
    for (name, run) in &project.runs {
        if let Some(missing) = run.reads.iter().find(|r| !project.runs.contains_key(*r)) {
            return Err(BluefileError::UnknownRead {
                run: name.clone(),
                missing: missing.clone(),
            });
        }
    }
    // Depth-first, three-coloured: `open` is the current path, so reaching an
    // open run again IS the cycle, and the path from it is what gets reported.
    fn visit<'a>(
        name: &'a str,
        runs: &'a BTreeMap<String, Run>,
        done: &mut std::collections::BTreeSet<&'a str>,
        open: &mut Vec<&'a str>,
    ) -> Option<Vec<String>> {
        if done.contains(name) {
            return None;
        }
        if let Some(at) = open.iter().position(|n| *n == name) {
            let mut cycle: Vec<String> = open[at..].iter().map(|n| (*n).to_string()).collect();
            cycle.push(name.to_string());
            return Some(cycle);
        }
        open.push(name);
        let reads = runs
            .get(name)
            .map(|r| r.reads.as_slice())
            .unwrap_or_default();
        for read in reads {
            if let Some(cycle) = visit(read, runs, done, open) {
                return Some(cycle);
            }
        }
        open.pop();
        done.insert(name);
        None
    }
    let mut done = std::collections::BTreeSet::new();
    for name in project.runs.keys() {
        if let Some(cycle) = visit(name, &project.runs, &mut done, &mut Vec::new()) {
            return Err(BluefileError::RunCycle { cycle });
        }
    }
    Ok(())
}

/// The names a manifest resolves against: the interpreter's builtins and the
/// manifest words, which are registered on a fork that `builtin_names` cannot
/// see.
fn manifest_names(interp: &Interpreter<()>) -> blue_lang_check::NameTable {
    let mut table = blue_lang_runtime::pipeline::builtin_names(interp);
    let mut scope = blue_lang_check::Scope::new(blue_lang_check::Namespace::Builtin);
    for word in WORDS {
        scope.bind(blue_lang_check::Binding {
            name: word.name.to_string(),
            kind: blue_lang_check::ScopeKind::Value,
            span: None,
            top_level: None,
            nullary: false,
        });
    }
    table.push(scope);
    table
}

/// Bind every word in [`WORDS`] into the manifest interpreter.
///
/// Registered with `Arity::Any` and checked here instead, against the word's
/// own `min`/`max`: tatara's arity refusal is an untyped `EvalError`, and the
/// whole point of the table is that a malformed call comes back as a
/// [`Malformed`] naming the word and its signature.
fn install_manifest_primitives(interp: &mut Interpreter<()>, collected: &Shared) {
    for word in WORDS {
        let slot = collected.clone();
        interp.register_fn(
            word.name,
            Arity::Any,
            move |args: &[Value], _h: &mut (), span| {
                let mut c = slot.lock().map_err(|_| {
                    EvalError::native_fn(word.name, "the manifest recorder was poisoned", span)
                })?;
                let recorded = if (word.min..=word.max).contains(&args.len()) {
                    (word.record)(
                        &Call {
                            word: word.name,
                            args,
                        },
                        &mut c,
                    )
                } else {
                    Err(Malformed::Arity {
                        word: word.name,
                        signature: word.signature,
                        got: args.len(),
                    })
                };
                match recorded {
                    Ok(()) => Ok(Value::Nil),
                    Err(m) => {
                        let raised = EvalError::native_fn(word.name, m.to_string(), span);
                        c.malformed.get_or_insert(m);
                        Err(raised)
                    }
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bluefile_text_is_evaluated_once_per_process() {
        let src = "package(\"read-once-probe\", \"0.1.0\")\n";
        let before = EVALUATED.with(std::cell::Cell::get);
        let first = read_bluefile(src).expect("reads");
        let second = read_bluefile(src).expect("reads");
        assert_eq!(first, second);
        assert_eq!(EVALUATED.with(std::cell::Cell::get) - before, 1);
    }

    #[test]
    fn every_manifest_word_resolves_without_a_suggestion_search() {
        let collected: Shared = Arc::new(Mutex::new(Collected::default()));
        let mut interp = blue_lang_runtime::interpreter_hostless();
        install_manifest_primitives(&mut interp, &collected);
        let table = manifest_names(&interp);
        let unbound: Vec<&str> = WORDS
            .iter()
            .map(|w| w.name)
            .filter(|n| !table.all().any(|(_, b)| b.name == *n))
            .collect();
        assert!(unbound.is_empty(), "unbound manifest words: {unbound:?}");
    }
    use std::collections::BTreeSet;

    const SIMPLE: &str = "package(\"myapp\", \"0.1.0\")\nneeds(\"gaming\", \"^1.2\")";

    /// **The frame did not change when its representation did — and when it
    /// grew, it grew by exactly these names.**
    ///
    /// M0 replaced three hand-written name lists in this file with three
    /// capabilities. The names are spelled out here — independently of the
    /// capability definitions — so a bundle that quietly grew or shrank moves
    /// the manifest vocabulary and fails here rather than widening what a third
    /// party's Bluefile may name.
    ///
    /// **Widened deliberately on 2026-09-23 (phase P1b):** the
    /// seven build words, and `list` plus the map constructor for
    /// `run(name, file, reads)`'s list argument. Every addition is listed by
    /// name below; nothing a host installs joined.
    #[test]
    fn the_manifest_frame_grants_exactly_the_vocabulary_it_always_did() {
        let f = manifest_frame();
        let expected: BTreeSet<&str> = ["package", "needs", "posture"]
            .into_iter()
            // P1b's words, 2026-09-23.
            .chain([
                "source", "packages", "run", "tool", "check", "app", "catalog",
            ])
            // `generate`, 2026-09-23: committed files a blue program writes.
            .chain(["generate"])
            // T-J, 2026-10-10: images and workloads (`crate::deploy`).
            .chain(["image", "workload"])
            .chain(["service"])
            // `rule`, 2026-10-10: a project's own check rules, written in blue.
            .chain(["rule"])
            .chain(["frontend"])
            .chain(["vm_check"])
            .chain(["registry"])
            .chain(["receipt"])
            .chain(["query"])
            .chain([
                "reach",
                "tier",
                "target",
                "allow",
                "virtualize",
                "floors",
                "bounds",
                "proof",
            ])
            // 2026-11-05: a bidama moved into this root's tree (B0074).
            .chain(["legacy_packages"])
            .chain(["verify"])
            // T2, 2026-11-13: the coverage policy and a default gate's skip.
            .chain(["coverage", "skip"])
            .chain(["toolchain"])
            // T8, 2026-11-14: a failing test held out of the verdict until a date.
            .chain(["quarantine"])
            // A6, 2026-11-19: how many schedulers run the project's processes.
            .chain(["schedulers"])
            // P1b's list argument, 2026-09-23 — `Capability::Collections`.
            .chain(["list", blue_lang_syntax::LOWERED_MAP])
            .chain([
                "define", "defmacro", "lambda", "let", "begin", "if", "cond", "else", "not",
            ])
            .chain([blue_lang_syntax::LOWERED_CAUGHT])
            .chain(blue_lang_syntax::INFIX.iter().map(|i| i.callee))
            .collect();

        for name in &expected {
            assert!(
                f.reach.permits(name),
                "the frame stopped permitting `{name}`"
            );
        }
        // And nothing beyond it. Checked against the whole universe rather than
        // a sample, so a fourth capability sneaking into the frame is caught.
        let granted: BTreeSet<&str> = Capability::ALL
            .into_iter()
            .filter(|c| f.reach.grants(*c))
            .flat_map(Capability::names)
            .collect();
        assert_eq!(granted, expected);

        // The manifest opens nothing: no host effect, so no import.
        assert!(blue_lang_waku::imports_of(&f).is_empty());
    }

    /// Anti-vacuity for the frame: it must actually REFUSE the host surface.
    /// A frame that permitted everything would pass every test above.
    #[test]
    fn the_manifest_frame_refuses_the_host_surface() {
        let f = manifest_frame();
        for name in ["read_file", "rm_rf", "exec_capture", "getenv", "now"] {
            assert!(!f.reach.permits(name), "the frame permits `{name}`");
        }
    }

    /// **A root declares the bidamas that moved into it** (B0074), each
    /// refused by name when it cannot mean one thing.
    ///
    /// Red run (2026-11-05), `check_moves` not called: the move to
    /// `other/bpf` and the one dated 0.3.0 read as accepted.
    #[test]
    fn a_root_declares_the_bidamas_that_moved_into_it() {
        let b = read_bluefile(
            "package(\"kaaneru\", \"0.2.0\")\nlegacy_packages(\"0.2.0\", [[\"bpf\", \"kaaneru::bpf\"], [\"asm\", \"kaaneru/bpf/asm\"]])\n",
        )
        .expect("read");
        let moved: Vec<(&str, &str, &str)> = b
            .project
            .legacy_packages
            .iter()
            .map(|(old, m)| (old.as_str(), m.to.as_str(), m.since.as_str()))
            .collect();
        assert_eq!(
            moved,
            [
                ("asm", "kaaneru/bpf/asm", "0.2.0"),
                ("bpf", "kaaneru/bpf", "0.2.0")
            ]
        );
        for (moves, why) in [
            (
                "\"0.2.0\", [[\"bpf\", \"other/bpf\"]]",
                "outside this bidama",
            ),
            ("\"0.3.0\", [[\"bpf\", \"kaaneru/bpf\"]]", "is at 0.2.0"),
            ("\"0.2.0\", [[\"kaaneru\", \"kaaneru/k\"]]", "own name"),
            ("\"0.2.0\", [[\"a/b\", \"kaaneru/b\"]]", "one segment"),
            ("\"0.2.0\", [[\"bpf\", \"kaaneru\"]]", "not a level"),
            ("\"soon\", [[\"bpf\", \"kaaneru/bpf\"]]", "a version"),
            (
                "\"0.2.0\", [[\"bpf\", \"kaaneru/bpf\"], [\"bpf\", \"kaaneru/b\"]]",
                "twice",
            ),
        ] {
            let e = read_bluefile(&format!(
                "package(\"kaaneru\", \"0.2.0\")\nlegacy_packages({moves})\n"
            ))
            .expect_err(moves)
            .to_string();
            assert!(e.contains(why), "{moves}: {e}");
        }
    }

    #[test]
    fn a_bidama_declares_its_tier_once_and_only_a_core_one() {
        let b = read_bluefile("package(\"m\", \"1.0.0\")\ntier(:foundation)").expect("read");
        assert_eq!(b.project.tier.as_deref(), Some("foundation"));
        for t in TIERS {
            let b = read_bluefile(&format!("package(\"m\", \"1.0.0\")\ntier(:{t})")).expect("read");
            assert_eq!(b.project.tier.as_deref(), Some(*t));
        }
        assert_eq!(read_bluefile(SIMPLE).expect("read").project.tier, None);
        let bad = read_bluefile("package(\"m\", \"1.0.0\")\ntier(:core)").expect_err("reject");
        assert!(bad.to_string().contains("core"), "{bad}");
        let twice = read_bluefile("package(\"m\", \"1.0.0\")\ntier(:system)\ntier(:system)")
            .expect_err("reject");
        assert!(twice.to_string().contains("tier"), "{twice}");
    }

    #[test]
    fn a_bidama_declares_where_it_runs_once_and_only_known_places() {
        let b = read_bluefile("package(\"m\", \"1.0.0\")\ntarget(%i[host bpf])").expect("read");
        assert_eq!(
            b.project.target,
            Some(vec!["host".to_string(), "bpf".to_string()])
        );
        assert_eq!(read_bluefile(SIMPLE).expect("read").project.target, None);
        for bad in [
            "target(%i[gpu])",
            "target([])",
            "target(%i[host host])",
            "target(:host)",
        ] {
            let err = read_bluefile(&format!("package(\"m\", \"1.0.0\")\n{bad}"));
            assert!(err.is_err(), "{bad} was accepted");
        }
        let twice = read_bluefile("package(\"m\", \"1.0.0\")\ntarget(%i[host])\ntarget(%i[wasm])");
        assert!(twice.is_err());
    }

    #[test]
    fn a_tool_is_scoped_to_platforms_only_when_it_names_them() {
        let b = read_bluefile(
            "package(\"p\", \"1.0.0\")\ntool(\"git\")\ntool(\"iproute2\", %i[linux])",
        )
        .expect("read");
        assert_eq!(b.project.tools, ["git", "iproute2"]);
        assert_eq!(
            b.project.tool_platforms,
            BTreeMap::from([("iproute2".to_string(), vec!["linux".to_string()])])
        );
        assert!(read_bluefile("package(\"p\", \"1.0.0\")\ntool(\"git\")")
            .expect("read")
            .project
            .tool_platforms
            .is_empty());
        for bad in [
            "tool(\"x\", %i[windows])",
            "tool(\"x\", [])",
            "tool(\"x\", %i[linux linux])",
            "tool(\"x\", :linux)",
        ] {
            let err = read_bluefile(&format!("package(\"p\", \"1.0.0\")\n{bad}"));
            assert!(err.is_err(), "{bad} was accepted");
        }
    }

    #[test]
    fn a_bluefile_declares_a_package_and_its_needs() {
        let b = read_bluefile(SIMPLE).expect("read");
        assert_eq!(b.name, "myapp");
        assert_eq!(b.version, Version::new(0, 1, 0));
        assert_eq!(b.manifest.needs["gaming"], Range::parse("^1.2").unwrap());
    }

    /// **The manifest can compute.** This is the point of the Bluefile being a
    /// blue program rather than a data format: the version comes from a
    /// function, and a data format could not express it.
    #[test]
    fn a_manifest_can_compute_its_own_values() {
        let b = read_bluefile(
            "def my_version()\n  \"2.3.4\"\nend\npackage(\"computed\", my_version())",
        )
        .expect("read");
        assert_eq!(b.version, Version::new(2, 3, 4));
    }

    /// And it can use a macro — the same expander a blue program uses, so a
    /// dependency list can be generated.
    #[test]
    fn a_manifest_can_use_a_macro() {
        let b = read_bluefile(
            "defmacro dep(n)\n  quote\n    needs(unquote(n), \"*\")\n  end\nend\n\
             package(\"m\", \"1.0.0\")\ndep(\"one\")\ndep(\"two\")",
        )
        .expect("read");
        assert_eq!(b.manifest.needs.len(), 2);
        assert!(b.manifest.needs.contains_key("one"));
        assert!(b.manifest.needs.contains_key("two"));
    }

    /// And conditionals, which is what a data format forces into a plugin.
    #[test]
    fn a_manifest_can_be_conditional() {
        let b = read_bluefile(
            "package(\"c\", \"1.0.0\")\nif 1 < 2\n  needs(\"yes\", \"*\")\nelse\n  needs(\"no\", \"*\")\nend",
        )
        .expect("read");
        assert!(b.manifest.needs.contains_key("yes"));
        assert!(!b.manifest.needs.contains_key("no"));
    }

    /// **A missing `package` is an error, not a default.** A manifest that
    /// silently names itself `""` at `0.0.0` resolves, and then nothing
    /// downstream can tell it from a real one.
    #[test]
    fn a_bluefile_with_no_package_call_is_rejected() {
        let err = read_bluefile("needs(\"a\", \"*\")").expect_err("must reject");
        assert!(matches!(err, BluefileError::NoPackage), "got {err}");
    }

    #[test]
    fn a_malformed_version_is_reported_as_a_version_error() {
        let err = read_bluefile("package(\"m\", \"not-a-version\")").expect_err("must reject");
        assert!(matches!(err, BluefileError::Version(_)), "got {err}");
    }

    #[test]
    fn a_malformed_range_is_reported() {
        let err =
            read_bluefile("package(\"m\", \"1.0.0\")\nneeds(\"a\", \"~~~\")").expect_err("reject");
        assert!(matches!(err, BluefileError::Version(_)), "got {err}");
    }

    /// **The floor starts at the top and is lowered by declaration.** A package
    /// that declares nothing needs nothing restricted; starting at the bottom
    /// would make every unannotated package demand a sealed evaluator.
    #[test]
    fn an_undeclared_posture_is_the_top_not_the_bottom() {
        let b = read_bluefile(SIMPLE).expect("read");
        assert_eq!(b.floor, Waku::top());
        assert_eq!(b.floor.when, When::Anytime);
    }

    #[test]
    fn a_declared_posture_lowers_the_floor() {
        let b = read_bluefile("package(\"m\", \"1.0.0\")\nposture(\"sealed\")").expect("read");
        assert_eq!(b.floor.when, When::Sealed);
        let b2 = read_bluefile("package(\"m\", \"1.0.0\")\nposture(:preceding)").expect("read");
        assert_eq!(b2.floor.when, When::Preceding, "a keyword works too");
    }

    /// An unknown posture is rejected rather than ignored. An ignored posture
    /// declaration is how a package comes to believe it is sealed when it is
    /// not.
    #[test]
    fn an_unknown_posture_is_rejected_not_ignored() {
        let err =
            read_bluefile("package(\"m\", \"1.0.0\")\nposture(\"whenever\")").expect_err("reject");
        assert!(matches!(err, BluefileError::BadWhen(_)), "got {err}");
    }

    #[test]
    fn a_syntax_error_in_a_bluefile_is_reported_as_one() {
        let err = read_bluefile("package(").expect_err("reject");
        assert!(matches!(err, BluefileError::Parse(_)), "got {err}");
    }

    /// A runtime error in the manifest is reported as such, not swallowed into
    /// a half-built manifest.
    ///
    /// The program has to fail *inside the frame* to reach evaluation at all —
    /// this used to be `no_such_thing()`, which the frame now refuses before
    /// the interpreter exists. It then became `needs("a")`, which is now a
    /// typed [`Malformed::Arity`] (below). Dividing by zero is an operator the
    /// frame grants failing at run time, which keeps the `Eval` arm proven
    /// reachable rather than dead behind two gates.
    #[test]
    fn a_runtime_error_in_a_bluefile_is_reported() {
        let err = read_bluefile("package(\"m\", \"1.0.0\")\nx = 1 / 0").expect_err("reject");
        assert!(matches!(err, BluefileError::Eval(_)), "got {err}");
    }

    // ── the §5.5 vocabulary: every word reads back ────────────────────────

    fn project_of(body: &str) -> Project {
        let src = String::from("package(\"p\", \"0.1.0\")\n") + body;
        read_bluefile(&src)
            .unwrap_or_else(|e| panic!("{body}: {e}"))
            .project
    }

    fn refusal_of(body: &str) -> BluefileError {
        let src = String::from("package(\"p\", \"0.1.0\")\n") + body;
        read_bluefile(&src).expect_err(body)
    }

    /// V4 (Track V, docs/RATTLE.md): the proof posture is a declared fact
    /// of the project, one of three modes, refused otherwise.
    #[test]
    fn proof_records_the_project_posture() {
        let p = project_of("proof(:audit)");
        assert_eq!(p.proof.as_deref(), Some("audit"));
        let p = project_of("proof(\"strict\")");
        assert_eq!(p.proof.as_deref(), Some("strict"));
    }

    #[test]
    fn an_unknown_proof_mode_is_refused() {
        refusal_of("proof(:bogus)");
    }

    #[test]
    fn proof_is_declared_once() {
        refusal_of("proof(:off)\nproof(:audit)");
    }

    #[test]
    fn source_records_a_named_distribution_root() {
        let p = project_of("source(\"blue\", \"github:pleme-io/blue\", \"bidamas\")");
        assert_eq!(
            p.sources["blue"],
            Source {
                url: "github:pleme-io/blue".into(),
                dir: "bidamas".into()
            }
        );
    }

    #[test]
    fn packages_records_local_roots_in_declaration_order() {
        let p = project_of("packages(\"bidamas\")\npackages(\"vendor/extra\")");
        assert_eq!(p.packages, vec!["bidamas", "vendor/extra"]);
    }

    #[test]
    fn run_records_a_program_and_the_runs_it_reads() {
        let p = project_of(
            "run(\"games\", \"src/games.b\")\nrun(\"report\", \"src/report.b\", [\"games\"])",
        );
        assert_eq!(
            p.runs["games"],
            Run {
                file: "src/games.b".into(),
                reads: vec![],
                inputs: vec![]
            }
        );
        assert_eq!(p.runs["report"].reads, vec!["games"]);
    }

    #[test]
    fn a_run_names_the_project_paths_it_reads_and_an_empty_list_leaves_the_lock_as_it_was() {
        let p = project_of(
            "run(\"facts\", \"gen/facts.b\", [], [\"bidamas\"])\nrun(\"games\", \"src/games.b\")",
        );
        assert_eq!(p.runs["facts"].inputs, vec!["bidamas"]);
        assert!(p.runs["games"].inputs.is_empty());
        let games = serde_json::to_value(&p.runs["games"]).expect("json");
        assert!(games.get("inputs").is_none(), "{games}");
        let facts = serde_json::to_value(&p.runs["facts"]).expect("json");
        assert_eq!(facts["inputs"], serde_json::json!(["bidamas"]));
    }

    /// A run may read one declared further down: the graph is checked once the
    /// whole manifest has run, not call by call.
    #[test]
    fn a_run_may_read_one_declared_later() {
        let p = project_of("run(\"b\", \"b.b\", [\"a\"])\nrun(\"a\", \"a.b\")");
        assert_eq!(p.runs["b"].reads, vec!["a"]);
    }

    #[test]
    fn tool_records_a_nixpkgs_attribute() {
        let p = project_of("tool(\"duckdb\")\ntool(\"jq\")");
        assert_eq!(p.tools, vec!["duckdb", "jq"]);
    }

    #[test]
    fn check_records_a_test_file() {
        let p = project_of("check(\"unit\", \"tests/unit.b\")");
        assert_eq!(p.checks["unit"].file, "tests/unit.b");
        assert!(p.checks["unit"].inputs.is_empty());
    }

    #[test]
    fn check_records_the_project_paths_its_tests_read() {
        let p = project_of("check(\"docs\", \"gen/docs.b\", [\"docs\", \"Bluefile.lock\"])");
        assert_eq!(p.checks["docs"].inputs, vec!["docs", "Bluefile.lock"]);
        let json = serde_json::to_string(&p.checks["docs"]).unwrap();
        assert!(json.contains("\"inputs\""));
        let bare = project_of("check(\"unit\", \"tests/unit.b\")");
        assert_eq!(
            serde_json::to_string(&bare.checks["unit"]).unwrap(),
            "{\"file\":\"tests/unit.b\"}"
        );
    }

    #[test]
    fn check_records_its_stage_and_kind_with_or_without_inputs() {
        let p = project_of(
            "check(\"land\", \"gen/land.b\", [\"gen\"], {stage: :push, kind: :unit})\ncheck(\"docs\", \"gen/docs.b\", {stage: :ci})\ncheck(\"evals\", \"gen/evals.b\", {stage: :post_merge})",
        );
        assert_eq!(p.checks["evals"].stage.as_deref(), Some("post_merge"));
        assert_eq!(p.checks["land"].stage.as_deref(), Some("push"));
        assert_eq!(p.checks["land"].kind.as_deref(), Some("unit"));
        assert_eq!(p.checks["land"].inputs, vec!["gen"]);
        assert_eq!(p.checks["docs"].stage.as_deref(), Some("ci"));
        assert!(p.checks["docs"].inputs.is_empty());
        assert_eq!(
            serde_json::to_string(&p.checks["docs"]).unwrap(),
            "{\"file\":\"gen/docs.b\",\"stage\":\"ci\"}"
        );
        for bad in [
            "check(\"x\", \"x.b\", {stage: :nightly})",
            "check(\"x\", \"x.b\", {kind: :fuzz})",
            "check(\"x\", \"x.b\", [\"x\"], {stages: :push})",
            "check(\"x\", \"x.b\", [\"x\"], [\"y\"])",
        ] {
            refusal_of(bad);
        }
    }

    #[test]
    fn app_records_a_program() {
        let p = project_of("app(\"report\", \"bin/report.b\")");
        assert_eq!(p.apps["report"].file, "bin/report.b");
    }

    #[test]
    fn catalog_records_where_the_catalogue_is_committed() {
        let p = project_of("packages(\"bidamas\")\ncatalog(\"bidamas/CATALOG.md\")");
        assert_eq!(p.catalog.as_deref(), Some("bidamas/CATALOG.md"));
    }

    /// And a manifest that says none of it records none of it — the words are
    /// additive, so every existing Bluefile reads exactly as before.
    #[test]
    fn a_bluefile_without_the_new_words_has_an_empty_project() {
        assert_eq!(
            read_bluefile(SIMPLE).expect("read").project,
            Project::default()
        );
    }

    // ── malformed calls are typed, never dropped ──────────────────────────

    /// **The fix this work owed.** `package("m", 1)` used to be dropped in
    /// silence, and the manifest then failed as `NoPackage` — an error about a
    /// call the author DID write.
    #[test]
    fn a_non_string_package_argument_is_malformed_not_dropped() {
        let err = read_bluefile("package(\"m\", 1)").expect_err("reject");
        assert!(
            matches!(
                err,
                BluefileError::Malformed(Malformed::Type {
                    word: "package",
                    param: "version",
                    expected: "a string",
                    got: "int"
                })
            ),
            "got {err}"
        );
    }

    /// `needs(1, "^1")` was the same silent drop: the package resolved with one
    /// dependency fewer than its author wrote.
    #[test]
    fn a_non_string_needs_argument_is_malformed_not_dropped() {
        let err = refusal_of("needs(1, \"^1\")");
        assert!(
            matches!(
                err,
                BluefileError::Malformed(Malformed::Type {
                    word: "needs",
                    param: "name",
                    ..
                })
            ),
            "got {err}"
        );
    }

    #[test]
    fn a_posture_that_is_neither_string_nor_keyword_is_malformed() {
        let err = refusal_of("posture(3)");
        assert!(
            matches!(
                err,
                BluefileError::Malformed(Malformed::Type {
                    word: "posture",
                    ..
                })
            ),
            "got {err}"
        );
    }

    /// Wrong arity names the word AND how it is called.
    #[test]
    fn wrong_arity_is_malformed_and_quotes_the_signature() {
        let err = refusal_of("needs(\"a\")");
        assert_eq!(
            err.to_string(),
            "`needs` is called as `needs(name, range)`; this call passes 1 argument(s)"
        );
        for body in [
            "run(\"a\")",
            "run(\"a\", \"a.b\", [], [], \"x\")",
            "source(\"a\", \"b\")",
        ] {
            assert!(
                matches!(
                    refusal_of(body),
                    BluefileError::Malformed(Malformed::Arity { .. })
                ),
                "{body}"
            );
        }
    }

    #[test]
    fn reads_must_be_a_list_of_strings() {
        for body in ["run(\"a\", \"a.b\", \"b\")", "run(\"a\", \"a.b\", [1])"] {
            assert!(
                matches!(
                    refusal_of(body),
                    BluefileError::Malformed(Malformed::Type {
                        word: "run",
                        param: "reads",
                        ..
                    })
                ),
                "{body}"
            );
        }
    }

    #[test]
    fn a_path_leaving_the_project_is_malformed() {
        for body in [
            "packages(\"../elsewhere\")",
            "check(\"c\", \"/etc/passwd\")",
            "run(\"r\", \"src/../../x.b\")",
            "catalog(\"\")",
            "generate(\"g\", \"../out.rs\", \"gen/g.b\")",
            "generate(\"g\", \"src/out.rs\", \"/tmp/g.b\")",
        ] {
            assert!(
                matches!(
                    refusal_of(body),
                    BluefileError::Malformed(Malformed::Path { .. })
                ),
                "{body}"
            );
        }
    }

    /// A second declaration is refused, not a silent overwrite of the first —
    /// including `needs`, which used to keep whichever range came last.
    #[test]
    fn a_second_declaration_of_one_name_is_refused() {
        for (body, word) in [
            ("needs(\"a\", \"^1\")\nneeds(\"a\", \"^2\")", "needs"),
            ("tool(\"jq\")\ntool(\"jq\")", "tool"),
            ("run(\"r\", \"a.b\")\nrun(\"r\", \"b.b\")", "run"),
            ("app(\"a\", \"a.b\")\napp(\"a\", \"a.b\")", "app"),
            (
                "generate(\"t\", \"a.rs\", \"a.b\")\ngenerate(\"t\", \"b.rs\", \"b.b\")",
                "generate",
            ),
            (
                "rule(\"R0001\", \"r.b\", \"a\")\nrule(\"R0001\", \"r.b\", \"b\")",
                "rule",
            ),
            ("posture(\"sealed\")\nposture(\"anytime\")", "posture"),
            ("package(\"q\", \"0.2.0\")", "package"),
        ] {
            match refusal_of(body) {
                BluefileError::Malformed(Malformed::Duplicate { word: w, .. }) => {
                    assert_eq!(w, word, "{body}")
                }
                other => panic!("{body}: expected a duplicate, got {other}"),
            }
        }
    }

    /// `generate` records the committed file and the program that writes it,
    /// keyed by the author's name: the name nix builds and gates it under.
    #[test]
    fn generate_records_a_committed_file_and_its_program() {
        let b = read_bluefile(
            "package(\"p\", \"0.1.0\")\n\
             generate(\"kigou-tables\", \"crates/s/src/kigou/tables.rs\", \"crates/s/gen/kigou.b\")",
        )
        .expect("read");
        assert_eq!(
            b.project.generated["kigou-tables"],
            Generated {
                output: "crates/s/src/kigou/tables.rs".into(),
                program: "crates/s/gen/kigou.b".into(),
                inputs: Vec::new(),
            }
        );
    }

    /// `generate`'s fourth argument names the project paths its program
    /// reads, each held to the same inside-the-project rule as every path.
    #[test]
    fn generate_records_the_inputs_its_program_reads() {
        let b = read_bluefile(
            "package(\"p\", \"0.1.0\")\n\
             generate(\"examples\", \"docs/EXAMPLES.md\", \"gen/examples.b\", [\"examples\"])",
        )
        .expect("read");
        assert_eq!(
            b.project.generated["examples"].inputs,
            vec!["examples".to_string()]
        );
        let err = refusal_of(
            "package(\"p\", \"0.1.0\")\n\
             generate(\"x\", \"x.md\", \"x.b\", [\"../outside\"])",
        );
        assert!(matches!(err, BluefileError::Malformed(_)), "got {err}");
    }

    /// No inputs, no `inputs` key: every lock written before the argument
    /// existed reads back byte-identical.
    #[test]
    fn a_generator_without_inputs_serializes_as_before() {
        let b = read_bluefile(
            "package(\"p\", \"0.1.0\")\n\
             generate(\"t\", \"t.rs\", \"t.b\")",
        )
        .expect("read");
        let v = serde_json::to_value(&b.project.generated["t"]).expect("json");
        assert!(v.get("inputs").is_none(), "{v}");
    }

    /// Red run, 2026-09-29: emptying `catalog`'s doc failed with
    /// "the word `catalog` has no doc".
    #[test]
    fn every_word_is_described() {
        for w in words() {
            assert!(!w.doc.trim().is_empty(), "the word `{}` has no doc", w.name);
            assert!(
                w.signature.starts_with(&format!("{}(", w.name)),
                "{}",
                w.signature
            );
        }
        assert_eq!(words().count(), WORDS.len());
    }

    /// A project that generates nothing serializes no `generated` key, so the
    /// word's arrival changed no existing lock's bytes.
    #[test]
    fn an_empty_generated_map_is_absent_from_the_json() {
        let b = read_bluefile("package(\"p\", \"0.1.0\")").expect("read");
        let v = serde_json::to_value(&b.project).expect("json");
        assert!(v.get("generated").is_none(), "{v}");
        assert!(v.get("rules").is_none(), "{v}");
    }

    /// `rule` records the definition and its file under the project code,
    /// `error` unless the fourth argument says `warning`.
    #[test]
    fn rule_records_a_definition_under_its_code() {
        let p = project_of(
            "rule(\"R0001\", \"rules/okite.b\", \"nil_predicate\")\n\
             rule(\"R0002\", \"rules/okite.b\", \"loud\", \"warning\")",
        );
        assert_eq!(
            p.rules["R0001"],
            Rule {
                file: "rules/okite.b".into(),
                def: "nil_predicate".into(),
                severity: "error".into(),
                witness: None,
            }
        );
        assert_eq!(p.rules["R0002"].severity, "warning");
        let p = project_of(
            "rule(\"R0001\", \"r.b\", \"f\", \"error\", \"loud(1)\")\n\
             rule(\"R0002\", \"r.b\", \"g\", \"error\", [\"def f(x)\", \"  loud(x)\", \"end\"])",
        );
        assert_eq!(p.rules["R0001"].witness.as_deref(), Some("loud(1)\n"));
        assert_eq!(
            p.rules["R0002"].witness.as_deref(),
            Some("def f(x)\n  loud(x)\nend\n")
        );
    }

    /// The code is a project code, the definition a name, the severity one of
    /// two words and the file inside the project; each refusal names its
    /// argument.
    ///
    /// Red run (2026-10-10): the `ProjectCode::parse` call in `rule`'s
    /// recorder removed: `rule("B0001", …)` was recorded, and the first case
    /// panicked with `rule("B0001", …)` read back.
    #[test]
    fn a_malformed_rule_is_refused_naming_its_argument() {
        for (body, param) in [
            ("rule(\"B0001\", \"r.b\", \"f\")", "B0001"),
            ("rule(\"r1\", \"r.b\", \"f\")", "r1"),
            ("rule(\"R0001\", \"r.b\", \"not a name\")", "def"),
            ("rule(\"R0001\", \"r.b\", \"pkg::f\")", "def"),
            ("rule(\"R0001\", \"r.b\", \"f\", \"fatal\")", "severity"),
            ("rule(\"R0001\", \"../r.b\", \"f\")", "file"),
        ] {
            let err = refusal_of(body);
            assert!(
                matches!(err, BluefileError::Malformed(_)) && err.to_string().contains(param),
                "{body}: {err}"
            );
        }
    }

    #[test]
    fn a_read_of_an_undeclared_run_is_refused() {
        let err = refusal_of("run(\"report\", \"r.b\", [\"games\"])");
        assert!(
            matches!(err, BluefileError::UnknownRead { ref run, ref missing }
                if run == "report" && missing == "games"),
            "got {err}"
        );
    }

    #[test]
    fn runs_that_read_each_other_in_a_cycle_are_refused() {
        let err = refusal_of("run(\"a\", \"a.b\", [\"b\"])\nrun(\"b\", \"b.b\", [\"a\"])");
        match err {
            BluefileError::RunCycle { cycle } => assert_eq!(cycle, vec!["a", "b", "a"]),
            other => panic!("expected a cycle, got {other}"),
        }
        assert!(matches!(
            refusal_of("run(\"a\", \"a.b\", [\"a\"])"),
            BluefileError::RunCycle { .. }
        ));
    }

    #[test]
    fn a_catalog_with_no_packages_is_refused() {
        let err = refusal_of("catalog(\"CATALOG.md\")");
        assert!(
            matches!(err, BluefileError::CatalogWithoutPackages),
            "got {err}"
        );
    }

    /// **A misspelled word is an `Escapes` refusal naming it** — P1b's gate.
    ///
    /// Red run, recorded 2026-09-23: deleting `"tool"` from
    /// `blue_lang_waku`'s `MANIFEST_NAMES` failed 5 tests here —
    /// `tool_records_a_nixpkgs_attribute` with ``this Bluefile names a name
    /// outside the manifest frame: tool``, `the_word_table_is_the_manifest_capability`
    /// with the difference `["tool"]`, `the_manifest_frame_grants_exactly_…` with
    /// ``the frame stopped permitting `tool` ``, and two tests that call `tool`
    /// incidentally — and 2 in `blue-lang-cli/tests/cli.rs`, among them
    /// `bluefile_json_reads_back_tool`. Reverted.
    #[test]
    fn a_misspelled_word_is_an_escape_naming_it() {
        match refusal_of("sourse(\"blue\", \"github:pleme-io/blue\", \"bidamas\")") {
            BluefileError::Escapes { names } => assert_eq!(names, vec!["sourse"]),
            other => panic!("expected an escape, got {other}"),
        }
    }

    /// **The word table and the frame's vocabulary are one set.** A name the
    /// frame grants with no recorder passes the frame and dies unbound; a
    /// recorder the frame does not grant can never be called. Both directions,
    /// against the capability rather than against this file.
    #[test]
    fn the_word_table_is_the_manifest_capability() {
        let table: BTreeSet<&str> = WORDS.iter().map(|w| w.name).collect();
        assert_eq!(table.len(), WORDS.len(), "a word is defined twice");
        let granted: BTreeSet<&str> = Capability::ManifestDeclaration
            .names()
            .into_iter()
            .collect();
        assert_eq!(
            table.symmetric_difference(&granted).collect::<Vec<_>>(),
            Vec::<&&str>::new(),
            "the word table and Capability::ManifestDeclaration disagree"
        );
        for w in WORDS {
            assert!(w.min <= w.max && w.max > 0, "{}", w.name);
        }
    }

    /// **Every word is a binding the manifest interpreter owns, and nothing
    /// else claims it.** The `assert` lesson: a name tatara already binds as a
    /// macro or special form beats a primitive, so a word shadowed that way
    /// would record nothing and every read-back test would go red only by luck.
    /// Asked of a real interpreter, across all three arbiters.
    #[test]
    fn every_word_is_unclaimed_by_the_runtime_and_bound_by_the_manifest() {
        let bare = blue_lang_runtime::interpreter_hostless();
        let mut manifest = blue_lang_runtime::interpreter_hostless();
        install_manifest_primitives(&mut manifest, &Shared::default());
        for w in WORDS {
            assert_eq!(
                bare.resolve_head(w.name),
                None,
                "the runtime already claims `{}`",
                w.name
            );
            assert_eq!(
                manifest.resolve_head(w.name),
                Some(tatara_lisp_eval::HeadBinding::Value),
                "`{}` is not an ordinary binding in the manifest interpreter",
                w.name
            );
        }
    }

    /// The `when` spellings round-trip through the one function both
    /// directions read.
    #[test]
    fn every_when_round_trips_through_its_label() {
        for w in [When::Sealed, When::Preceding, When::Anytime] {
            assert_eq!(parse_when(when_label(w)), Some(w));
        }
    }

    // ── the manifest frame ────────────────────────────────────────────────

    /// **The gate, red.** A manifest that names something the frame does not
    /// permit is refused, and the refusal names it.
    ///
    /// `no_such_thing()` was previously an `Eval` error — the manifest ran,
    /// recorded its package, and died at the call. That is the behaviour this
    /// changes.
    #[test]
    fn a_manifest_naming_something_outside_the_frame_is_refused() {
        let err =
            read_bluefile("package(\"m\", \"1.0.0\")\nno_such_thing()").expect_err("must refuse");
        match err {
            BluefileError::Escapes { names } => {
                assert_eq!(names, vec!["no_such_thing".to_string()])
            }
            other => panic!("expected an escape, got {other}"),
        }
    }

    /// **And it is refused BEFORE anything runs.** The escape sits after a
    /// perfectly good `package(...)`; if the check ran during evaluation the
    /// name would have been recorded first. Nothing observable survives a
    /// refused manifest.
    #[test]
    fn a_refused_manifest_never_runs_its_earlier_forms() {
        let src = "package(\"recorded\", \"1.0.0\")\nread_file(\"/etc/passwd\")";
        let err = read_bluefile(src).expect_err("must refuse");
        assert!(
            matches!(err, BluefileError::Escapes { ref names } if names == &["read_file".to_string()]),
            "got {err}"
        );
        // The whole point: there is no half-built manifest to observe. The
        // error carries no package, and `read_bluefile` is the only way to get
        // a `Bluefile`, so nothing downstream can see one.
        assert!(read_bluefile(src).is_err());
    }

    /// **Anti-vacuity.** Every Bluefile the distribution actually ships passes
    /// the frame. A frame nothing can satisfy would make the test above pass
    /// for the wrong reason, and a frame everything satisfies would make it
    /// impossible — this pins both ends against real files.
    #[test]
    fn every_bluefile_in_the_distribution_stays_inside_the_frame() {
        let root = crate::load_path::distribution(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        );
        let mut checked = 0usize;
        for entry in std::fs::read_dir(&root).expect("read bidamas") {
            let manifest = entry.expect("entry").path().join("Bluefile");
            if !manifest.is_file() {
                continue;
            }
            let src = std::fs::read_to_string(&manifest).expect("read manifest");
            read_bluefile(&src).unwrap_or_else(|e| {
                panic!("{} escaped the manifest frame: {e}", manifest.display())
            });
            checked += 1;
        }
        assert!(
            checked >= 18,
            "only {checked} manifests were checked — the corpus went missing, \
             which would make this test pass over nothing"
        );
    }

    /// The frame reads the operator table rather than copying it, so an
    /// operator added to `INFIX` is usable in a manifest with no second edit.
    #[test]
    fn the_frame_permits_every_operator_the_parser_lowers_to() {
        let frame = manifest_frame();
        for infix in blue_lang_syntax::INFIX {
            assert!(
                frame.reach.permits(infix.callee),
                "`{}` lowers to `{}`, which the manifest frame does not permit",
                infix.op,
                infix.callee
            );
        }
    }

    /// `query` keeps the query's text as tatara-lisp prints it, and refuses
    /// one that is not a query, naming the entry and what is wrong; a second
    /// refused entry is reported beside the first.
    ///
    /// Red run (2026-10-11): the recorder storing the text without
    /// `Query::parse`: the text read back as written,
    /// `"(reaches  host)   (unannotated)"`.
    #[test]
    fn query_records_its_text_and_refuses_one_that_is_not_a_query() {
        let p = project_of("query(\"host\", \"(reaches  host)   (unannotated)\")");
        assert_eq!(p.queries["host"], "(reaches host) (unannotated)");
        let err = refusal_of("query(\"a\", \"(frobnicate)\")\nquery(\"b\", \"(reaches disk)\")")
            .to_string();
        assert!(
            err.contains("query(\"a\"") && err.contains("not a clause"),
            "{err}"
        );
        assert!(
            err.contains("query(\"b\"") && err.contains("not a host capability"),
            "{err}"
        );
        let v = serde_json::to_value(project_of("tool(\"jq\")")).expect("json");
        assert!(v.get("queries").is_none(), "{v}");
    }

    /// **A default gate is configured off only by a typed skip with its
    /// reason, and the policy program is recorded.** A skip of a gate blue
    /// does not give every project, or with no reason, is refused, and its
    /// siblings stand.
    /// **A project names its toolchain entry once, and the lock carries it.** The
    /// name is checked against the registry when the project is lowered, so the
    /// lock records it as written; a project that names none records nothing.
    #[test]
    fn toolchain_records_the_entry_a_project_builds_with() {
        let p = project_of("toolchain(\"rust\")");
        assert_eq!(p.toolchain.as_deref(), Some("rust"));
        let bare =
            serde_json::to_value(project_of("check(\"docs\", \"gen/docs.b\")")).expect("json");
        assert!(bare.get("toolchain").is_none(), "{bare}");
        let err = refusal_of("toolchain(\"rust\")\ntoolchain(\"pure\")").to_string();
        assert!(err.contains("toolchain"), "{err}");
    }

    #[test]
    fn coverage_and_skip_record_the_policy_and_the_reason_a_gate_is_off() {
        let p = project_of(
            "coverage(\"gen/test-beside.b\")\nskip(\"test-beside\", \"the fixture has no packages\")",
        );
        assert_eq!(p.coverage.as_deref(), Some("gen/test-beside.b"));
        assert_eq!(p.skips["test-beside"], "the fixture has no packages");
        let bare =
            serde_json::to_value(project_of("check(\"docs\", \"gen/docs.b\")")).expect("json");
        assert!(
            bare.get("skips").is_none() && bare.get("coverage").is_none(),
            "{bare}"
        );
        let err = refusal_of("skip(\"tests\", \"w\")\nskip(\"test-beside\", \"\")").to_string();
        assert!(
            err.contains("skip(\"tests\"") && err.contains("test-beside"),
            "{err}"
        );
        assert!(err.contains("`why` is required"), "{err}");
    }

    #[test]
    fn receipt_records_its_check_and_controls_in_any_order() {
        let p = project_of(
            "receipt(\"docs\", %w[NIST_SP_800_53R5_SA_5 NIST_SP_800_53R5_SA_11])\ncheck(\"docs\", \"gen/docs.b\", [\"docs\"])",
        );
        assert_eq!(
            p.receipts["docs"].controls,
            vec!["NIST_SP_800_53R5_SA_5", "NIST_SP_800_53R5_SA_11"]
        );
        assert_eq!(
            serde_json::to_value(&p).expect("json")["receipts"],
            serde_json::json!({"docs": {"controls": ["NIST_SP_800_53R5_SA_5", "NIST_SP_800_53R5_SA_11"]}})
        );
        let bare =
            serde_json::to_value(project_of("check(\"docs\", \"gen/docs.b\")")).expect("json");
        assert!(bare.get("receipts").is_none(), "{bare}");
    }

    #[test]
    fn a_receipt_naming_no_declared_check_is_refused_and_its_siblings_are_not() {
        let err = refusal_of(
            "check(\"docs\", \"gen/docs.b\")\ncheck(\"unit\", \"t/unit.b\")\nreceipt(\"dosc\", %w[SA_11])\nreceipt(\"docs\", %w[SA_11])\nreceipt(\"unit\", [])",
        )
        .to_string();
        assert!(
            err.contains("receipt(\"dosc\"")
                && err.contains("names no `check(...)`")
                && err.contains("the checks are docs, unit"),
            "{err}"
        );
        assert!(
            err.contains("receipt(\"unit\"") && err.contains("`controls` is empty"),
            "{err}"
        );
        assert!(!err.contains("receipt(\"docs\""), "{err}");
        let none = refusal_of("receipt(\"docs\", %w[SA_11])").to_string();
        assert!(none.contains("it declares none"), "{none}");
    }

    #[test]
    fn a_receipt_with_an_empty_invalid_or_repeated_control_is_refused_naming_it() {
        let err = refusal_of(
            "check(\"a\", \"a.b\")\ncheck(\"b\", \"b.b\")\ncheck(\"c\", \"c.b\")\ncheck(\"d\", \"d.b\")\nreceipt(\"a\", [])\nreceipt(\"b\", %w[NIST_SP_800_53R5_SA_11 sa_5])\nreceipt(\"c\", %w[SA_11 SA_11])\nreceipt(\"d\", %w[_SA])",
        )
        .to_string();
        for (entry, why) in [
            ("receipt(\"a\"", "`controls` is empty"),
            ("receipt(\"b\"", "`sa_5` is neither a control id"),
            ("receipt(\"c\"", "control `SA_11` is listed twice"),
            ("receipt(\"d\"", "`_SA` is neither a control id"),
        ] {
            assert!(
                err.lines().any(|l| l.contains(entry) && l.contains(why)),
                "{entry}: {err}"
            );
        }
        assert!(matches!(
            refusal_of("check(\"a\", \"a.b\")\nreceipt(\"a\", \"SA_11\")"),
            BluefileError::Malformed(Malformed::Type {
                word: "receipt",
                param: "controls",
                ..
            })
        ));
    }

    #[test]
    fn a_receipt_names_its_controls_as_a_test_does_and_one_control_twice_is_refused() {
        let p = project_of(
            "check(\"docs\", \"gen/docs.b\")\nreceipt(\"docs\", %i[nist_sa_5 nist_sa_11])",
        );
        assert_eq!(
            p.receipts["docs"].controls,
            vec!["NIST_SP_800_53R5_SA_5", "NIST_SP_800_53R5_SA_11"]
        );
        let err = refusal_of(
            "check(\"a\", \"a.b\")\ncheck(\"b\", \"b.b\")\nreceipt(\"a\", [:nist_sa_11, \"NIST_SP_800_53R5_SA_11\"])\nreceipt(\"b\", %i[nist_zz_1])",
        )
        .to_string();
        assert!(
            err.lines().any(|l| l.contains("receipt(\"a\"")
                && l.contains("control `NIST_SP_800_53R5_SA_11` is listed twice")),
            "{err}"
        );
        assert!(
            err.lines()
                .any(|l| l.contains("receipt(\"b\"") && l.contains("`zz` is not a NIST")),
            "{err}"
        );
    }

    #[test]
    fn a_control_id_is_what_tameshi_accepts() {
        for ok in ["A", "SA_11", "NIST_SP_800_53R5_SA_5", "X9"] {
            assert!(is_control_id(ok), "{ok}");
        }
        for bad in ["", "sa_11", "_SA", "9A", "SA-11", "SA 11", "Sa"] {
            assert!(!is_control_id(bad), "{bad}");
        }
    }
}
