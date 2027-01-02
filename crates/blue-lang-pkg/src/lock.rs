//! `Bluefile.lock` — blue's evaluation of a Bluefile, committed so nix can read
//! it without running blue.
//!
//! ## Why a committed file, and not nix calling blue
//!
//! Nix cannot run blue at evaluation time without import-from-derivation, and
//! this repo has already paid for IFD once (`CLAUDE.md`, the
//! `Cargo.gen.lock` section: a `.drv` whose validity is store-state
//! dependent). So the answer is the one that repo already reached: **commit the
//! evaluated form, and gate its freshness.** blue calls nix (to pin sources);
//! nix never calls blue.
//!
//! Before this file, `bidamas/mk-bidama.nix` re-derived each package's
//! dependencies by splitting the manifest text on `needs("` — and a computed
//! `needs` was invisible to it, measured on 2026-08-02 as a facade closure of 17
//! packages where blue resolved 18, with nothing going red. That scrape is
//! deleted; nix reads `manifest.needs` from here.
//!
//! ## The shape
//!
//! ```text
//! { "schema": 1,
//!   "bluefile_b3": "b3:…",           Inputs::hash_of(Bluefile) — no second hash
//!   "manifest": { "schema": 1, "name", "version", "needs": {name: range},
//!                 "when", "sources", "packages", "runs", "tools",
//!                 "checks", "apps", "catalog" },
//!   "sources": { name: { "url", "rev", "narHash" } } }
//! ```
//!
//! `manifest` is exactly what `blue bluefile --json` prints. Both carry a
//! schema so that P0's layout fields join as a read, not a break.
//!
//! ## Honest tier
//!
//! **Eval- and CI-caught, never unrepresentable** — the tier `Cargo.gen.lock`
//! carries, for the same reason. Nothing stops a stale lock being committed; it
//! cannot pass [`confirm`], which `blue bluefile --confirm` runs and the
//! `bidama-locks-fresh` flake check runs over every package.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use std::path::{Path, PathBuf};

use crate::bluefile::{read_bluefile, when_label, Bluefile, BluefileError, Project};
use crate::needs::NeedsError;
use crate::registry::{is_flakehub, FlakeHub, Refusal, Touroku};
use crate::version::Range;

/// The lock file, beside the Bluefile it locks.
pub const LOCK_FILE: &str = "Bluefile.lock";

/// The layout of [`Lock`]. Bump when a field changes meaning or disappears;
/// ADDING a field is not a bump — a reader ignores what it does not ask for.
pub const LOCK_SCHEMA: u32 = 1;

/// The layout of [`ManifestRecord`], under the same rule.
pub const MANIFEST_SCHEMA: u32 = 1;

/// A Bluefile's evaluation as data: what `blue bluefile --json` prints and
/// what `Bluefile.lock` carries under `manifest`.
///
/// Strings, not blue's own types: this is read by nix, which knows nothing of
/// `Range`. Ranges are recorded in their canonical `Display` form, so two
/// spellings of one range lock identically.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestRecord {
    pub schema: u32,
    pub name: String,
    pub version: String,
    /// `{dependency: range}`.
    pub needs: BTreeMap<String, String>,
    /// The posture floor's `when`, as the Bluefile spells it. `anytime` when
    /// undeclared — the floor starts at the top.
    pub when: String,
    /// Every §5.5 word, flattened so each is a top-level key. Flattened rather
    /// than listed field by field so a word added to [`Project`] is recorded
    /// with no second edit here.
    #[serde(flatten)]
    pub project: Project,
}

impl ManifestRecord {
    /// The record of an evaluated Bluefile.
    #[must_use]
    pub fn of(bluefile: &Bluefile) -> Self {
        Self::with_needs(bluefile, &bluefile.manifest.needs)
    }

    #[must_use]
    pub fn with_needs(bluefile: &Bluefile, needs: &BTreeMap<String, Range>) -> Self {
        ManifestRecord {
            schema: MANIFEST_SCHEMA,
            name: bluefile.name.clone(),
            version: bluefile.version.to_string(),
            needs: needs
                .iter()
                .map(|(name, range)| (name.clone(), range.to_string()))
                .collect(),
            when: when_label(bluefile.floor.when).to_string(),
            project: bluefile.project.clone(),
        }
    }
}

/// A source pinned to one revision of one tree.
///
/// `narHash` keeps nix's spelling because nix reads it verbatim —
/// `builtins.fetchTree` takes exactly this pair.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub url: String,
    pub rev: String,
    #[serde(rename = "narHash")]
    pub nar_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetch: Option<String>,
    #[serde(rename = "storePath", default, skip_serializing_if = "Option::is_none")]
    pub store_path: Option<String>,
}

/// The whole lock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    pub schema: u32,
    /// `Inputs::hash_of` over the Bluefile's bytes.
    pub bluefile_b3: String,
    pub manifest: ManifestRecord,
    /// One pin per `source(...)`, keyed by the source's name.
    pub sources: BTreeMap<String, Pin>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub refused: BTreeMap<String, String>,
    /// The verified capability lattice, when the root declares a `ceiling`
    /// or a `virtualize` provider ([`crate::capabilities`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<crate::capabilities::CapabilityRecord>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub contents: BTreeMap<String, String>,
}

/// How `blue lock` asks for a source's pin.
///
/// **The seam that keeps tests off the network.** The real implementation
/// (in `blue-lang-cli`) runs `nix flake prefetch --json <url>`; a test supplies
/// canned output. Either way the answer is the command's raw JSON, so the
/// by-key read in [`pin_of`] is exercised by both.
pub trait Prefetch {
    /// The JSON `nix flake prefetch --json <url>` prints.
    fn prefetch(&self, url: &str) -> Result<String, Box<dyn std::error::Error + Send + Sync>>;

    /// What `git ls-remote <remote> <wanted>` prints: how a `github:` source's
    /// ref becomes a commit with no REST call ([`crate::github_source`]).
    fn ls_remote(
        &self,
        remote: &str,
        wanted: &str,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>>;
}

/// Why a lock could not be written.
#[derive(Debug, thiserror::Error)]
pub enum LockError {
    #[error(transparent)]
    Bluefile(#[from] BluefileError),
    /// The ref a source names could not be read over git. Never answered
    /// with the pin the lock already holds.
    #[error("source `{name}` ({url}): `git ls-remote {remote} {wanted}` failed: {cause}")]
    Resolve {
        name: String,
        url: String,
        remote: String,
        wanted: String,
        #[source]
        cause: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("source `{name}` ({url}): `git ls-remote {remote}` names no `{wanted}`")]
    NoSuchRef {
        name: String,
        url: String,
        remote: String,
        wanted: String,
    },
    /// nix answered a revision other than the one asked for, as it does when
    /// it serves a cached fetch after a refused one.
    #[error("source `{name}` ({url}): asked nix for {asked} and it answered {got}")]
    RevDisagrees {
        name: String,
        url: String,
        asked: String,
        got: String,
    },
    #[error("source `{name}` ({url}): prefetch failed: {cause}")]
    Prefetch {
        name: String,
        url: String,
        #[source]
        cause: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("source `{name}` ({url}): the prefetch output is not JSON: {cause}")]
    PrefetchJson {
        name: String,
        url: String,
        #[source]
        cause: serde_json::Error,
    },
    /// The prefetch output has no string where the pin is read from. Named by
    /// its JSON pointer, because the fix is to look at that key.
    #[error("source `{name}` ({url}): the prefetch output has no string at `{key}`")]
    MissingKey {
        name: String,
        url: String,
        key: &'static str,
    },
    /// Two keys that name the same NAR hash disagree — nix's output is not the
    /// shape this reader was written against, and guessing would pin the wrong
    /// tree.
    #[error(
        "source `{name}` ({url}): `{NAR_HASH}` is `{top}` but `{LOCKED_NAR_HASH}` is `{locked}`"
    )]
    NarHashDisagrees {
        name: String,
        url: String,
        top: String,
        locked: String,
    },
    #[error("could not serialize the lock: {0}")]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Needs(#[from] NeedsError),
    #[error(transparent)]
    Capability(#[from] crate::capabilities::CapabilityError),
    #[error("cannot read {path}: {error}")]
    Read { path: String, error: String },
    #[error("source `{name}` ({url}) pinned at {rev}: {why}")]
    SourceTree {
        name: String,
        url: String,
        rev: String,
        why: String,
    },
    #[error("the floor is blind: source(s) {} have no fetched tree, and reading the project without them failed: {cause}", .refused.join(", "))]
    BlindFloor { refused: Vec<String>, cause: String },
}

pub struct SourceTrees(Vec<std::path::PathBuf>);

impl SourceTrees {
    pub fn fetched(bf: &Bluefile, pins: &BTreeMap<String, Pin>) -> Result<Self, LockError> {
        let mut roots = Vec::new();
        for (name, source) in &bf.project.sources {
            let Some(pin) = pins.get(name).filter(|p| p.url == source.url) else {
                continue;
            };
            let refuse = |why: String| LockError::SourceTree {
                name: name.clone(),
                url: source.url.clone(),
                rev: pin.rev.clone(),
                why,
            };
            let store = pin
                .store_path
                .as_deref()
                .ok_or_else(|| refuse("the fetch named no store path".to_string()))?;
            let root = Path::new(store).join(&source.dir);
            if !root.is_dir() {
                return Err(refuse(format!(
                    "the fetched tree has no directory {}",
                    root.display()
                )));
            }
            roots.push(root);
        }
        Ok(Self(roots))
    }

    #[must_use]
    pub fn roots(&self) -> &[std::path::PathBuf] {
        &self.0
    }
}

/// Where the pin's revision lives in `nix flake prefetch --json` output.
pub const REV: &str = "/locked/rev";

/// Where the pin's NAR hash lives.
///
/// **Top-level `hash`, not `locked.narHash`, and that is measured.** On nix
/// 2.31.5 (2026-09-23), `nix flake prefetch --json github:pleme-io/blue`
/// prints `locked` as `{lastModified, owner, repo, rev, type}` — no `narHash`
/// at all — with the NAR hash at the top level under `hash`. Older nix also
/// emits `locked.narHash`; where it does, [`pin_of`] requires the two to agree
/// rather than preferring one.
pub const NAR_HASH: &str = "/hash";

/// The older location of the same hash, cross-checked when present.
pub const LOCKED_NAR_HASH: &str = "/locked/narHash";

/// Read a pin out of `nix flake prefetch --json` output, **by key**.
///
/// JSON pointers, never positions: a nix release that adds, removes or
/// reorders a field changes nothing here unless it moves one of these two.
pub fn pin_of(name: &str, url: &str, json: &str) -> Result<Pin, LockError> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|cause| LockError::PrefetchJson {
            name: name.to_string(),
            url: url.to_string(),
            cause,
        })?;
    let at = |key: &'static str| -> Result<String, LockError> {
        value
            .pointer(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| LockError::MissingKey {
                name: name.to_string(),
                url: url.to_string(),
                key,
            })
    };
    let rev = at(REV)?;
    let nar_hash = at(NAR_HASH)?;
    if let Some(locked) = value
        .pointer(LOCKED_NAR_HASH)
        .and_then(serde_json::Value::as_str)
    {
        if locked != nar_hash {
            return Err(LockError::NarHashDisagrees {
                name: name.to_string(),
                url: url.to_string(),
                top: nar_hash,
                locked: locked.to_string(),
            });
        }
    }
    Ok(Pin {
        url: url.to_string(),
        rev,
        nar_hash,
        version: None,
        fetch: None,
        store_path: value
            .pointer(STORE_PATH)
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
    })
}

/// The quarantined tests of the entry file, by test name, from the nearest
/// project above it whose lock holds a `quarantine` naming the file.
#[must_use]
pub fn quarantines_of(entry: &Path) -> Vec<(String, crate::bluefile::Quarantine)> {
    let Ok(entry) = std::fs::canonicalize(entry) else {
        return Vec::new();
    };
    for dir in entry.ancestors().skip(1) {
        if let Ok(text) = std::fs::read_to_string(dir.join(LOCK_FILE)) {
            if let Ok(lock) = serde_json::from_str::<Lock>(&text) {
                let found: Vec<_> = lock
                    .manifest
                    .project
                    .quarantines
                    .into_iter()
                    .filter_map(|(key, q)| {
                        let (file, name) = key.split_once("::")?;
                        std::fs::canonicalize(dir.join(file))
                            .is_ok_and(|p| p == entry)
                            .then(|| (name.to_string(), q))
                    })
                    .collect();
                if !found.is_empty() {
                    return found;
                }
            }
        }
        if dir.join(".git").exists() {
            break;
        }
    }
    Vec::new()
}

/// The `check` rows the lock in `dir` records, by name; `None` when `dir`
/// holds no lock blue can read.
#[must_use]
pub fn locked_checks(dir: &Path) -> Option<BTreeMap<String, crate::bluefile::Check>> {
    let text = std::fs::read_to_string(dir.join(LOCK_FILE)).ok()?;
    let lock: Lock = serde_json::from_str(&text).ok()?;
    Some(lock.manifest.project.checks)
}

pub fn locked_needs(dir: &Path) -> Option<BTreeMap<String, Range>> {
    let text = std::fs::read_to_string(dir.join(LOCK_FILE)).ok()?;
    let lock: Lock = serde_json::from_str(&text).ok()?;
    Some(
        lock.manifest
            .needs
            .into_iter()
            .filter_map(|(k, r)| Range::parse(&r).ok().map(|r| (k, r)))
            .collect(),
    )
}

#[must_use]
pub fn frontend_of(entry: &Path) -> Option<blue_lang_runtime::uses::Frontend> {
    let entry = std::fs::canonicalize(entry).ok()?;
    let mut fallback = None;
    for dir in entry.ancestors().skip(1) {
        if let Ok(text) = std::fs::read_to_string(dir.join(LOCK_FILE)) {
            if let Ok(lock) = serde_json::from_str::<Lock>(&text) {
                let project = &lock.manifest.project;
                for frontend in project.frontends.values() {
                    let table = frontend.schema.as_ref().and_then(|schema| {
                        project
                            .generated
                            .values()
                            .find(|g| g.inputs.iter().any(|i| i == schema))
                            .and_then(|g| {
                                let path = dir.join(&g.output);
                                std::fs::read_to_string(&path)
                                    .ok()
                                    .map(|t| (path.display().to_string(), t))
                            })
                    });
                    let view = frontend.views.iter().any(|v| {
                        std::fs::canonicalize(dir.join(v)).is_ok_and(|v| entry.starts_with(v))
                    });
                    if view {
                        return Some(blue_lang_runtime::uses::Frontend { table, view });
                    }
                    if fallback.is_none() && table.is_some() {
                        fallback = Some(blue_lang_runtime::uses::Frontend { table, view });
                    }
                }
            }
        }
        if dir.join(".git").exists() {
            break;
        }
    }
    fallback
}

/// What the file `is_entry` answers for is to `project`: the program of each
/// row that names it.
#[must_use]
pub fn roles_in(
    project: &crate::bluefile::Project,
    is_entry: &dyn Fn(&str) -> bool,
) -> Vec<blue_lang_runtime::uses::Role> {
    use blue_lang_runtime::uses::Role;
    let mut roles: Vec<Role> = project
        .generated
        .iter()
        .filter(|(_, g)| is_entry(&g.program))
        .map(|(n, _)| Role::Generator(n.clone()))
        .collect();
    for (n, s) in project
        .services
        .iter()
        .filter(|(_, s)| is_entry(&s.program))
    {
        roles.push(Role::Service(n.clone()));
        if s.access_defaulted {
            roles.push(Role::ServiceWithoutAccess(n.clone()));
        }
        if s.cache.is_some() {
            roles.push(Role::Binding(n.clone(), "cache".to_string()));
        }
        if !s.schema.is_empty() {
            roles.push(Role::Binding(n.clone(), "schema".to_string()));
        }
    }
    roles.extend(
        project
            .checks
            .iter()
            .filter(|(_, c)| is_entry(&c.file))
            .map(|(n, c)| Role::Gate(n.clone(), c.stage.clone())),
    );
    roles
}

/// What the entry file is to the nearest project above it whose lock names
/// it: the program of each `generate`, `service` and `check` row, and each
/// binding of such a service.
#[must_use]
pub fn roles_of(entry: &Path) -> Vec<blue_lang_runtime::uses::Role> {
    named_by(entry).map_or_else(Vec::new, |(_, roles)| roles)
}

/// Whether a git repository or a locked project holds `entry`.
#[must_use]
pub fn kept(entry: &Path) -> bool {
    let whole = std::fs::canonicalize(entry).or_else(|_| std::path::absolute(entry));
    whole.is_ok_and(|p| {
        p.ancestors()
            .skip(1)
            .any(|d| d.join(".git").exists() || d.join(LOCK_FILE).is_file())
    })
}

/// The directory of the nearest project above `entry` whose lock names it,
/// and what it is to that project.
#[must_use]
pub fn named_by(entry: &Path) -> Option<(PathBuf, Vec<blue_lang_runtime::uses::Role>)> {
    let canonical = std::fs::canonicalize(entry).ok()?;
    let written = std::path::absolute(entry).unwrap_or_else(|_| entry.to_path_buf());
    let entry = canonical;
    let dirs: Vec<&Path> = written
        .ancestors()
        .skip(1)
        .take_while(|d| !d.join(".git").exists())
        .chain(entry.ancestors().skip(1))
        .collect();
    for dir in dirs {
        if let Ok(text) = std::fs::read_to_string(dir.join(LOCK_FILE)) {
            if let Ok(lock) = serde_json::from_str::<Lock>(&text) {
                let project = &lock.manifest.project;
                let is_entry =
                    |p: &str| std::fs::canonicalize(dir.join(p)).is_ok_and(|p| p == entry);
                let roles = roles_in(project, &is_entry);
                if !roles.is_empty() {
                    return Some((dir.to_path_buf(), roles));
                }
            }
        }
        if dir.join(".git").exists() {
            break;
        }
    }
    None
}

/// The path the lock above `entry` names it by, and the image repository of
/// the service row that does, empty for a `check` row's program.
#[must_use]
pub fn row_of(entry: &Path) -> Option<(String, String)> {
    let (dir, _) = named_by(entry)?;
    let entry = std::fs::canonicalize(entry).ok()?;
    let text = std::fs::read_to_string(dir.join(LOCK_FILE)).ok()?;
    let project = serde_json::from_str::<Lock>(&text).ok()?.manifest.project;
    let is_entry = |p: &str| std::fs::canonicalize(dir.join(p)).is_ok_and(|p| p == entry);
    let service = project
        .services
        .values()
        .find(|s| is_entry(&s.program))
        .map(|s| (s.program.clone(), s.repository.clone()));
    service.or_else(|| {
        let row = project.checks.values().find(|c| is_entry(&c.file))?;
        Some((row.file.clone(), String::new()))
    })
}

fn read_text(path: &Path) -> Result<Option<String>, LockError> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(LockError::Read {
            path: path.display().to_string(),
            error: e.to_string(),
        }),
    }
}

fn bluefile_at(dir: &Path) -> Result<(String, Bluefile), LockError> {
    let path = dir.join(crate::MANIFEST_FILE);
    let src = read_text(&path)?.ok_or_else(|| LockError::Read {
        path: path.display().to_string(),
        error: "no such file".to_string(),
    })?;
    let bf = read_bluefile(&src)?;
    Ok((src, bf))
}

fn derived_needs(dir: &Path, bf: &Bluefile) -> Result<BTreeMap<String, Range>, NeedsError> {
    let loader = crate::load_path::LoadPath::for_dir(dir).unpinned();
    crate::needs::derive(dir, bf, &loader)
}

pub fn manifest_at(dir: &Path) -> Result<ManifestRecord, LockError> {
    let (_, bf) = bluefile_at(dir)?;
    let needs = derived_needs(dir, &bf)?;
    Ok(ManifestRecord::with_needs(&bf, &needs))
}

pub fn lock_dir(dir: &Path, prefetch: &dyn Prefetch) -> Result<Lock, LockError> {
    lock_dir_with(dir, prefetch, None, false).map(|(lock, _)| lock)
}

pub fn lock_dir_with(
    dir: &Path,
    prefetch: &dyn Prefetch,
    flakehub: Option<&dyn FlakeHub>,
    keep: bool,
) -> Result<(Lock, Vec<String>), LockError> {
    let (src, bf) = bluefile_at(dir)?;
    let previous =
        read_text(&dir.join(LOCK_FILE))?.and_then(|t| serde_json::from_str::<Lock>(&t).ok());
    let registry = crate::load_path::LoadPath::for_dir(dir);
    let pinned = pin_sources(
        &bf,
        prefetch,
        &Resolve {
            flakehub,
            loader: &registry,
            previous: previous.as_ref(),
            keep,
        },
    )?;
    let trees = SourceTrees::fetched(&bf, &pinned.sources)?;
    let loader = crate::load_path::LoadPath::for_fetched(dir, &trees).unpinned();
    let blind = |cause: LockError| -> LockError {
        if pinned.refused.is_empty() {
            cause
        } else {
            LockError::BlindFloor {
                refused: pinned.refused.keys().cloned().collect(),
                cause: cause.to_string(),
            }
        }
    };
    let needs = crate::needs::derive(dir, &bf, &loader).map_err(|e| blind(e.into()))?;
    if crate::load_path::bidama_of(&bf).is_some() {
        let absent: Vec<String> = needs
            .keys()
            .filter(|n| loader.select(n).found.is_none())
            .cloned()
            .collect();
        if !absent.is_empty() {
            return Err(blind(
                NeedsError {
                    bluefile: dir.join(crate::MANIFEST_FILE),
                    unused: Vec::new(),
                    absent,
                }
                .into(),
            ));
        }
    }
    let capabilities =
        crate::capabilities::check_dir(dir, &bf, &loader).map_err(|e| blind(e.into()))?;
    let notes = pinned.notes.clone();
    let mut lock = pinned.into_lock(&src, &bf, &needs);
    lock.capabilities = capabilities;
    if bf.project.verifies("contents") {
        lock.contents = resolved_contents(dir, &loader, needs.keys().cloned())?;
    }
    Ok((lock, notes))
}

pub fn resolved_contents(
    dir: &Path,
    loader: &crate::load_path::LoadPath,
    needs: impl IntoIterator<Item = String>,
) -> Result<BTreeMap<String, String>, LockError> {
    use blue_lang_runtime::uses::Loader;
    let own = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let mut queue: Vec<String> = needs.into_iter().collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut out = BTreeMap::new();
    while let Some(name) = queue.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(found) = loader.resolve(&name) else {
            continue;
        };
        let at = found.canonicalize().unwrap_or(found);
        if at.starts_with(&own) {
            continue;
        }
        let root = crate::content::root(&at).map_err(|e| LockError::Read {
            path: e.path,
            error: e.error,
        })?;
        out.insert(name.clone(), root);
        queue.extend(loader.needs(&name, None).unwrap_or_default());
    }
    Ok(out)
}

pub fn locked_contents(dir: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(dir.join(LOCK_FILE))
        .ok()
        .and_then(|t| serde_json::from_str::<Lock>(&t).ok())
        .map(|l| l.contents)
        .unwrap_or_default()
}

pub struct Resolve<'a> {
    pub flakehub: Option<&'a dyn FlakeHub>,
    pub loader: &'a dyn blue_lang_runtime::uses::Loader,
    pub previous: Option<&'a Lock>,
    pub keep: bool,
}

fn refusal(kind: &str, why: String) -> Refusal {
    Refusal {
        kind: kind.to_string(),
        why,
    }
}

fn resolve_flakehub(
    name: &str,
    url: &str,
    prefetch: &dyn Prefetch,
    flakehub: &dyn FlakeHub,
    touroku: &mut Touroku,
) -> Result<Pin, Refusal> {
    let judge = |e: crate::registry::RegistryError| refusal("judge", format!("{name}: {e}"));
    let request = touroku.request(url).map_err(judge)??;
    let answer = flakehub.get(&request.api);
    let credential = flakehub.credential();
    let resolved = touroku
        .flakehub_pin(name, url, &answer, credential.as_deref())
        .map_err(judge)??;
    let json = prefetch.prefetch(&resolved.fetch).map_err(|e| {
        refusal(
            "unavailable",
            format!("{name}: prefetch of {}: {e}", resolved.fetch),
        )
    })?;
    let pin =
        pin_of(name, &resolved.fetch, &json).map_err(|e| refusal("unreadable", e.to_string()))?;
    if pin.rev != resolved.revision {
        return Err(refusal(
            "disagrees",
            format!(
                "{name}: FlakeHub names revision {} and the fetched tree is {}",
                resolved.revision, pin.rev
            ),
        ));
    }
    let fetch = serde_json::from_str::<serde_json::Value>(&json)
        .ok()
        .and_then(|v| {
            v.pointer(LOCKED_URL)
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or(resolved.fetch);
    Ok(Pin {
        url: url.to_string(),
        rev: pin.rev,
        nar_hash: pin.nar_hash,
        version: Some(resolved.version),
        fetch: Some(fetch),
        store_path: pin.store_path,
    })
}

pub const LOCKED_URL: &str = "/locked/url";

pub const STORE_PATH: &str = "/storePath";

pub fn confirm_dir(dir: &Path) -> Result<Freshness, LockError> {
    let (src, bf) = bluefile_at(dir)?;
    let Some(lock_text) = read_text(&dir.join(LOCK_FILE))? else {
        return Ok(Freshness::Stale {
            reason: Staleness::Missing,
        });
    };
    let recorded = serde_json::from_str::<Lock>(&lock_text)
        .ok()
        .and_then(|l| l.capabilities);
    if !crate::capabilities::consistent(&bf, recorded.as_ref()) {
        return Ok(Freshness::Stale {
            reason: Staleness::Capabilities,
        });
    }
    if bf.project.verifies("contents") {
        let recorded = serde_json::from_str::<Lock>(&lock_text)
            .map(|l| l.contents)
            .unwrap_or_default();
        let loader = crate::load_path::LoadPath::for_dir(dir);
        let needs = derived_needs(dir, &bf).map(|n| n.into_keys().collect::<Vec<_>>());
        let now = resolved_contents(dir, &loader, needs.unwrap_or_default())?;
        let moved: Vec<String> = recorded
            .keys()
            .chain(now.keys())
            .filter(|n| recorded.get(*n) != now.get(*n))
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        if !moved.is_empty() {
            return Ok(Freshness::Stale {
                reason: Staleness::Contents { moved },
            });
        }
    }
    let lock_text = Some(lock_text);
    match derived_needs(dir, &bf) {
        Ok(needs) => confirm(&src, &needs, lock_text.as_deref()),
        Err(e) => Ok(Freshness::Stale {
            reason: Staleness::Needs {
                unused: e.unused,
                absent: e.absent,
            },
        }),
    }
}

/// Evaluate a Bluefile and pin its sources — what `blue lock` writes.
pub fn lock(
    bluefile_src: &str,
    needs: &BTreeMap<String, Range>,
    prefetch: &dyn Prefetch,
) -> Result<Lock, LockError> {
    let loader = crate::load_path::LoadPath::default();
    lock_with(
        bluefile_src,
        needs,
        prefetch,
        &Resolve {
            flakehub: None,
            loader: &loader,
            previous: None,
            keep: false,
        },
    )
    .map(|(lock, _)| lock)
}

pub fn lock_with(
    bluefile_src: &str,
    needs: &BTreeMap<String, Range>,
    prefetch: &dyn Prefetch,
    resolve: &Resolve<'_>,
) -> Result<(Lock, Vec<String>), LockError> {
    let bluefile = read_bluefile(bluefile_src)?;
    let pinned = pin_sources(&bluefile, prefetch, resolve)?;
    let notes = pinned.notes.clone();
    Ok((pinned.into_lock(bluefile_src, &bluefile, needs), notes))
}

struct Pinned {
    sources: BTreeMap<String, Pin>,
    refused: BTreeMap<String, String>,
    notes: Vec<String>,
}

impl Pinned {
    fn into_lock(
        self,
        bluefile_src: &str,
        bluefile: &Bluefile,
        needs: &BTreeMap<String, Range>,
    ) -> Lock {
        Lock {
            schema: LOCK_SCHEMA,
            bluefile_b3: blue_lang_runtime::Inputs::hash_of(bluefile_src.as_bytes()),
            manifest: ManifestRecord::with_needs(bluefile, needs),
            sources: self.sources,
            refused: self.refused,
            capabilities: None,
            contents: BTreeMap::new(),
        }
    }
}

/// Pin one source. A `github:` source resolves its ref with `git ls-remote`
/// and is fetched at that commit, so neither step spends REST quota and a
/// failure is an error naming the source, never the lock's old pin; any
/// other URL is prefetched as written.
pub fn pin_source(name: &str, url: &str, prefetch: &dyn Prefetch) -> Result<Pin, LockError> {
    let fetched = |at: &str| {
        prefetch.prefetch(at).map_err(|cause| LockError::Prefetch {
            name: name.to_string(),
            url: url.to_string(),
            cause,
        })
    };
    let Some(gh) = crate::github_source::GithubSource::parse(url) else {
        return pin_of(name, url, &fetched(url)?);
    };
    let asked = match &gh.rev {
        Some(rev) => rev.clone(),
        None => {
            let (remote, wanted) = (gh.remote(), gh.wanted().to_string());
            let out = prefetch
                .ls_remote(&remote, &wanted)
                .map_err(|cause| LockError::Resolve {
                    name: name.to_string(),
                    url: url.to_string(),
                    remote: remote.clone(),
                    wanted: wanted.clone(),
                    cause,
                })?;
            crate::github_source::head_of(&out, &wanted).ok_or(LockError::NoSuchRef {
                name: name.to_string(),
                url: url.to_string(),
                remote,
                wanted,
            })?
        }
    };
    let pin = pin_of(name, url, &fetched(&gh.at(&asked))?)?;
    if pin.rev != asked {
        return Err(LockError::RevDisagrees {
            name: name.to_string(),
            url: url.to_string(),
            asked,
            got: pin.rev,
        });
    }
    Ok(pin)
}

fn pin_sources(
    bluefile: &Bluefile,
    prefetch: &dyn Prefetch,
    resolve: &Resolve<'_>,
) -> Result<Pinned, LockError> {
    let mut sources = BTreeMap::new();
    let mut refused = BTreeMap::new();
    let mut notes = Vec::new();
    let mut touroku: Option<Result<Touroku, String>> = None;
    for (name, source) in &bluefile.project.sources {
        if is_flakehub(&source.url) {
            let outcome = match resolve.flakehub {
                None => Err(refusal(
                    "unavailable",
                    format!("{name}: this blue lock has no FlakeHub seam"),
                )),
                Some(flakehub) => match touroku
                    .get_or_insert_with(|| Touroku::load(resolve.loader).map_err(|e| e.to_string()))
                {
                    Ok(t) => resolve_flakehub(name, &source.url, prefetch, flakehub, t),
                    Err(e) => Err(refusal("judge", format!("{name}: {e}"))),
                },
            };
            match outcome {
                Ok(pin) => {
                    sources.insert(name.clone(), pin);
                }
                Err(r) => {
                    let kept = resolve
                        .previous
                        .and_then(|p| p.sources.get(name))
                        .filter(|p| p.url == source.url);
                    if let Some(pin) = kept {
                        notes.push(format!("{r}; kept the locked {}", pin.rev));
                        sources.insert(name.clone(), pin.clone());
                    } else {
                        notes.push(format!("{r}; refused, no pin to keep"));
                        refused.insert(name.clone(), r.to_string());
                    }
                }
            }
            continue;
        }
        let kept = resolve
            .previous
            .filter(|_| resolve.keep)
            .and_then(|p| p.sources.get(name))
            .filter(|p| p.url == source.url);
        let pin = match kept {
            Some(pin) => keep_pin(name, pin, prefetch)?,
            None => pin_source(name, &source.url, prefetch)?,
        };
        sources.insert(name.clone(), pin);
    }
    Ok(Pinned {
        sources,
        refused,
        notes,
    })
}

/// The pin of source `name` with its tree on this machine: as it is when its
/// store path is present, fetched again at the pinned revision when the
/// store path is gone (a garbage collection, a new machine). The revision
/// must come back unchanged, so the tree is the one the lock pins.
pub fn restore_pin(name: &str, pin: &Pin, prefetch: &dyn Prefetch) -> Result<Pin, LockError> {
    keep_pin(name, pin, prefetch)
}

fn keep_pin(name: &str, pin: &Pin, prefetch: &dyn Prefetch) -> Result<Pin, LockError> {
    let present = pin
        .store_path
        .as_deref()
        .is_some_and(|s| Path::new(s).is_dir());
    let Some(gh) = crate::github_source::GithubSource::parse(&pin.url).filter(|_| !present) else {
        return Ok(pin.clone());
    };
    let fetched = prefetch
        .prefetch(&gh.at(&pin.rev))
        .map_err(|cause| LockError::Prefetch {
            name: name.to_string(),
            url: pin.url.clone(),
            cause,
        })?;
    let again = pin_of(name, &pin.url, &fetched)?;
    if again.rev != pin.rev {
        return Err(LockError::RevDisagrees {
            name: name.to_string(),
            url: pin.url.clone(),
            asked: pin.rev.clone(),
            got: again.rev,
        });
    }
    Ok(again)
}

/// The one rendering of a lock or a manifest record: pretty, keys in
/// `BTreeMap` order, one trailing newline. One door, so `blue lock` and
/// `blue bluefile --json` cannot print the same record two ways.
pub fn render<T: Serialize>(value: &T) -> Result<String, serde_json::Error> {
    let mut out = serde_json::to_string_pretty(value)?;
    out.push('\n');
    Ok(out)
}

/// Whether a committed lock is blue's evaluation of the Bluefile beside it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Freshness {
    Fresh,
    Stale { reason: Staleness },
}

impl Freshness {
    #[must_use]
    pub fn is_fresh(&self) -> bool {
        matches!(self, Freshness::Fresh)
    }
}

/// Why a lock is not fresh. Each arm says what to look at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Staleness {
    #[error("there is no {LOCK_FILE} beside the Bluefile")]
    Missing,
    #[error("{LOCK_FILE} is not a lock: {error}")]
    Unreadable { error: String },
    #[error("{LOCK_FILE} has schema {recorded:?}; this blue writes {expected}")]
    Schema {
        recorded: Option<u64>,
        expected: u32,
    },
    /// The Bluefile changed after the lock was written. The common case.
    #[error("the Bluefile hashes to {computed}, and the lock records {recorded}")]
    Hash { recorded: String, computed: String },
    /// Same bytes, different evaluation: the lock was edited by hand, or the
    /// blue that wrote it evaluated the manifest differently.
    #[error("the recorded manifest differs from blue's evaluation at: {}", .differing.join(", "))]
    Manifest { differing: Vec<String> },
    /// The pins do not cover exactly the declared sources, or a pin is for a
    /// different URL than the source declares.
    #[error("sources: unpinned {unpinned:?}, stray {stray:?}, pinned to another url {moved:?}")]
    Sources {
        unpinned: Vec<String>,
        stray: Vec<String>,
        moved: Vec<String>,
    },
    #[error("{}", crate::needs::refusal(unused, absent))]
    Needs {
        unused: Vec<String>,
        absent: Vec<String>,
    },
    /// The capability lattice the lock records is not the one the packages
    /// verify to now.
    #[error("the recorded capabilities do not state the Bluefile's allow, virtualize, floors and bounds, or their floors do not fit the ceiling or the definitions recorded for them; run `blue lock`")]
    Capabilities,
    #[error("the content roots the lock records under verify(:contents) are not what {} hash to now; run `blue lock` to accept them", .moved.join(", "))]
    Contents { moved: Vec<String> },
}

/// Check a committed lock against the Bluefile beside it, **offline**.
///
/// The `b3` comparison is `gen confirm`'s `sha256(Cargo.lock)` check with
/// blue's own hash. The manifest comparison is what makes this more than a
/// hash check: a lock whose bytes match but whose manifest was edited, or was
/// written by a blue that evaluated differently, is stale too — compared as
/// JSON values, so an extra or missing key counts. Pins cannot be re-fetched
/// offline; what is checked is that they cover exactly the declared sources.
///
/// `lock_text` is `None` when there is no lock file.
pub fn confirm(
    bluefile_src: &str,
    needs: &BTreeMap<String, Range>,
    lock_text: Option<&str>,
) -> Result<Freshness, LockError> {
    let stale = |reason| Ok(Freshness::Stale { reason });
    let Some(text) = lock_text else {
        return stale(Staleness::Missing);
    };
    // Untyped first, so a lock from a future schema says so rather than
    // failing to parse as this one.
    let recorded: serde_json::Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => {
            return stale(Staleness::Unreadable {
                error: e.to_string(),
            })
        }
    };
    let schema = recorded.get("schema").and_then(serde_json::Value::as_u64);
    if schema != Some(u64::from(LOCK_SCHEMA)) {
        return stale(Staleness::Schema {
            recorded: schema,
            expected: LOCK_SCHEMA,
        });
    }
    let lock: Lock = match serde_json::from_value(recorded.clone()) {
        Ok(l) => l,
        Err(e) => {
            return stale(Staleness::Unreadable {
                error: e.to_string(),
            })
        }
    };

    let computed = blue_lang_runtime::Inputs::hash_of(bluefile_src.as_bytes());
    if lock.bluefile_b3 != computed {
        return stale(Staleness::Hash {
            recorded: lock.bluefile_b3,
            computed,
        });
    }

    let bluefile = read_bluefile(bluefile_src)?;
    let evaluated = serde_json::to_value(ManifestRecord::with_needs(&bluefile, needs))?;
    let written = recorded
        .get("manifest")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    if written != evaluated {
        return stale(Staleness::Manifest {
            differing: differing_keys(&written, &evaluated),
        });
    }

    let declared = &bluefile.project.sources;
    let unpinned: Vec<String> = declared
        .keys()
        .filter(|n| !lock.sources.contains_key(*n) && !lock.refused.contains_key(*n))
        .cloned()
        .collect();
    let stray: Vec<String> = lock
        .sources
        .keys()
        .chain(lock.refused.keys())
        .filter(|n| !declared.contains_key(*n))
        .cloned()
        .collect();
    let moved: Vec<String> = lock
        .sources
        .iter()
        .filter(|(n, pin)| declared.get(*n).is_some_and(|s| s.url != pin.url))
        .map(|(n, _)| n.clone())
        .collect();
    if !(unpinned.is_empty() && stray.is_empty() && moved.is_empty()) {
        return stale(Staleness::Sources {
            unpinned,
            stray,
            moved,
        });
    }
    Ok(Freshness::Fresh)
}

/// The top-level keys two manifest records disagree on — the part of a
/// `Manifest` staleness a reader acts on.
fn differing_keys(a: &serde_json::Value, b: &serde_json::Value) -> Vec<String> {
    match (a.as_object(), b.as_object()) {
        (Some(a), Some(b)) => {
            let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
            keys.into_iter()
                .filter(|k| a.get(*k) != b.get(*k))
                .cloned()
                .collect()
        }
        _ => vec!["manifest".to_string()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(src: &str) -> BTreeMap<String, Range> {
        read_bluefile(src)
            .map(|b| b.manifest.needs)
            .unwrap_or_default()
    }

    fn lock(src: &str, p: &dyn Prefetch) -> Result<Lock, LockError> {
        super::lock(src, &rows(src), p)
    }

    fn confirm(src: &str, text: Option<&str>) -> Result<Freshness, LockError> {
        super::confirm(src, &rows(src), text)
    }

    #[test]
    #[cfg(unix)]
    fn a_generator_reached_through_a_symlinked_input_keeps_its_role() {
        use blue_lang_runtime::uses::Role;
        let base = std::env::temp_dir().join(format!("blue-linked-roles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let store = base.join("store");
        let root = base.join("root");
        std::fs::create_dir_all(store.join("a-gen")).unwrap();
        std::fs::create_dir_all(store.join("b-lock")).unwrap();
        std::fs::create_dir_all(&root).unwrap();
        let src = "package(\"p\", \"0.1.0\")\ngenerate(\"g\", \"out.txt\", \"gen/g.b\")\n";
        let text = render(&lock(src, &canned()).expect("lock")).expect("render");
        std::fs::write(store.join("b-lock").join(LOCK_FILE), text).unwrap();
        std::fs::write(store.join("a-gen/g.b"), "def x()\n  1\nend\n").unwrap();
        std::os::unix::fs::symlink(store.join("a-gen"), root.join("gen")).unwrap();
        std::os::unix::fs::symlink(store.join("b-lock").join(LOCK_FILE), root.join(LOCK_FILE))
            .unwrap();
        let roles = roles_of(&root.join("gen/g.b"));
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(roles, vec![Role::Generator("g".into())]);
    }

    #[test]
    fn a_check_program_s_role_carries_the_stage_its_row_declares() {
        use blue_lang_runtime::uses::Role;
        let root = std::env::temp_dir().join(format!("blue-gate-roles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join("gen")).unwrap();
        let src = "package(\"p\", \"0.1.0\")\ncheck(\"land\", \"gen/land.b\", {stage: :push})\ncheck(\"docs\", \"gen/docs.b\")\n";
        let text = render(&lock(src, &canned()).expect("lock")).expect("render");
        std::fs::write(root.join(LOCK_FILE), text).unwrap();
        for f in ["gen/land.b", "gen/docs.b", "gen/other.b"] {
            std::fs::write(root.join(f), "def x()\n  1\nend\n").unwrap();
        }
        assert_eq!(
            roles_of(&root.join("gen/land.b")),
            vec![Role::Gate("land".into(), Some("push".into()))]
        );
        assert_eq!(
            roles_of(&root.join("gen/docs.b")),
            vec![Role::Gate("docs".into(), None)]
        );
        assert_eq!(roles_of(&root.join("gen/other.b")), Vec::<Role>::new());
        assert_eq!(
            locked_checks(&root).map(|c| c.keys().cloned().collect::<Vec<_>>()),
            Some(vec!["docs".to_string(), "land".to_string()])
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_lock_whose_needs_disagree_with_the_derived_set_is_stale() {
        let text = render(&lock(WITH_SOURCE, &canned()).expect("lock")).expect("render");
        let mut derived = rows(WITH_SOURCE);
        derived.insert("moji".to_string(), Range::parse("^0.1").unwrap());
        let verdict = super::confirm(WITH_SOURCE, &derived, Some(&text)).expect("confirm");
        assert_eq!(
            verdict,
            Freshness::Stale {
                reason: Staleness::Manifest {
                    differing: vec!["needs".to_string()]
                }
            }
        );
    }

    /// A prefetcher that answers from a table and records nothing else — the
    /// network is never touched. `ls-remote <remote> <wanted>` keys the
    /// answer to a ref lookup.
    struct Canned(BTreeMap<&'static str, String>);

    impl Prefetch for Canned {
        fn prefetch(&self, url: &str) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
            self.0
                .get(url)
                .cloned()
                .ok_or_else(|| String::from("no canned answer for this url").into())
        }

        fn ls_remote(
            &self,
            remote: &str,
            wanted: &str,
        ) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
            self.0
                .get(format!("ls-remote {remote} {wanted}").as_str())
                .cloned()
                .ok_or_else(|| String::from("no canned answer for this remote").into())
        }
    }

    const BLUE_REV: &str = "03ae6ac5c7b38a8bb82cea5cc92c8ab237750d27";
    const BLUE_AT_REV: &str = "github:pleme-io/blue/03ae6ac5c7b38a8bb82cea5cc92c8ab237750d27";
    const BLUE_HEAD: &str = "ls-remote https://github.com/pleme-io/blue.git HEAD";

    /// The exact shape nix 2.31.5 printed for `github:pleme-io/blue` on
    /// 2026-09-23 — `locked` carries no `narHash`.
    const PREFETCH_2_31: &str = r#"{"hash":"sha256-83hQT5WB0TIJVH71DYQAdCX4PYNKucSmJRvk5LkflzQ=","locked":{"lastModified":1790187679,"owner":"pleme-io","repo":"blue","rev":"03ae6ac5c7b38a8bb82cea5cc92c8ab237750d27","type":"github"},"original":{"owner":"pleme-io","repo":"blue","type":"github"},"storePath":"/nix/store/zrhpyzzbmqg622gk1xx9sj03lvmymbrp-source"}"#;

    const WITH_SOURCE: &str = "package(\"proj\", \"0.1.0\")\n\
        needs(\"kazu\", \"^0.1\")\n\
        source(\"blue\", \"github:pleme-io/blue\", \"bidamas\")\n\
        packages(\"bidamas\")\n";

    fn canned() -> Canned {
        Canned(BTreeMap::from([
            (BLUE_AT_REV, PREFETCH_2_31.to_string()),
            (BLUE_HEAD, format!("{BLUE_REV}\tHEAD\n")),
        ]))
    }

    #[test]
    fn a_github_source_resolves_over_git_and_is_fetched_at_that_commit() {
        let lock = lock(WITH_SOURCE, &canned()).expect("lock");
        assert_eq!(lock.sources["blue"].rev, BLUE_REV);
        assert_eq!(lock.sources["blue"].url, "github:pleme-io/blue");
    }

    #[test]
    fn a_source_whose_ref_git_cannot_read_is_an_error_never_a_kept_pin() {
        let unresolved = Canned(BTreeMap::from([
            ("github:pleme-io/blue", PREFETCH_2_31.to_string()),
            (BLUE_AT_REV, PREFETCH_2_31.to_string()),
        ]));
        let err = lock(WITH_SOURCE, &unresolved).expect_err("no ls-remote");
        assert!(
            matches!(err, LockError::Resolve { ref name, ref wanted, .. } if name == "blue" && wanted == "HEAD"),
            "got {err}"
        );
    }

    #[test]
    fn a_ref_the_remote_does_not_have_is_an_error() {
        let src = WITH_SOURCE.replace("github:pleme-io/blue", "github:pleme-io/blue/gone");
        let none = Canned(BTreeMap::from([(
            "ls-remote https://github.com/pleme-io/blue.git gone",
            format!("{BLUE_REV}\trefs/heads/x/gone\n"),
        )]));
        let err = lock(&src, &none).expect_err("no such ref");
        assert!(
            matches!(err, LockError::NoSuchRef { ref wanted, .. } if wanted == "gone"),
            "got {err}"
        );
    }

    #[test]
    fn nix_answering_another_commit_than_asked_is_refused() {
        let moved = "1111111111111111111111111111111111111111";
        let stale = Canned(BTreeMap::from([
            (BLUE_HEAD, format!("{moved}\tHEAD\n")),
            (
                "github:pleme-io/blue/1111111111111111111111111111111111111111",
                PREFETCH_2_31.to_string(),
            ),
        ]));
        let err = lock(WITH_SOURCE, &stale).expect_err("stale fetch");
        assert!(
            matches!(err, LockError::RevDisagrees { ref asked, ref got, .. } if asked == moved && got == BLUE_REV),
            "got {err}"
        );
    }

    #[test]
    fn a_source_that_names_its_commit_is_fetched_without_a_ref_lookup() {
        let src = WITH_SOURCE.replace("github:pleme-io/blue", BLUE_AT_REV);
        let only_fetch = Canned(BTreeMap::from([(BLUE_AT_REV, PREFETCH_2_31.to_string())]));
        assert_eq!(
            lock(&src, &only_fetch).expect("lock").sources["blue"].rev,
            BLUE_REV
        );
    }

    #[test]
    fn a_pin_is_read_by_key_from_real_prefetch_output() {
        let pin = pin_of("blue", "github:pleme-io/blue", PREFETCH_2_31).expect("pin");
        assert_eq!(pin.rev, "03ae6ac5c7b38a8bb82cea5cc92c8ab237750d27");
        assert_eq!(
            pin.nar_hash,
            "sha256-83hQT5WB0TIJVH71DYQAdCX4PYNKucSmJRvk5LkflzQ="
        );
        assert_eq!(pin.url, "github:pleme-io/blue");
    }

    /// **By key, not by position.** The same facts with every key reordered, an
    /// unknown field added, and the older `locked.narHash` present and
    /// agreeing: the pin is identical.
    #[test]
    fn a_pin_survives_reordered_and_extra_keys() {
        let shuffled = r#"{"storePath":"/nix/store/zrhpyzzbmqg622gk1xx9sj03lvmymbrp-source","newField":[1,2,3],
            "locked":{"type":"github","narHash":"sha256-83hQT5WB0TIJVH71DYQAdCX4PYNKucSmJRvk5LkflzQ=","rev":"03ae6ac5c7b38a8bb82cea5cc92c8ab237750d27","repo":"blue"},
            "hash":"sha256-83hQT5WB0TIJVH71DYQAdCX4PYNKucSmJRvk5LkflzQ="}"#;
        assert_eq!(
            pin_of("blue", "github:pleme-io/blue", shuffled).expect("pin"),
            pin_of("blue", "github:pleme-io/blue", PREFETCH_2_31).expect("pin")
        );
    }

    #[test]
    fn a_missing_rev_is_named_by_its_key() {
        let err = pin_of("blue", "u", r#"{"hash":"sha256-x","locked":{}}"#).expect_err("no rev");
        assert!(
            matches!(err, LockError::MissingKey { key: REV, .. }),
            "got {err}"
        );
        let err = pin_of("blue", "u", r#"{"locked":{"rev":"abc"}}"#).expect_err("no hash");
        assert!(
            matches!(err, LockError::MissingKey { key: NAR_HASH, .. }),
            "got {err}"
        );
    }

    #[test]
    fn two_disagreeing_nar_hashes_are_refused_not_chosen_between() {
        let err = pin_of(
            "blue",
            "u",
            r#"{"hash":"sha256-a","locked":{"rev":"r","narHash":"sha256-b"}}"#,
        )
        .expect_err("disagree");
        assert!(
            matches!(err, LockError::NarHashDisagrees { .. }),
            "got {err}"
        );
    }

    #[test]
    fn a_lock_pins_every_source_and_records_the_evaluation() {
        let lock = lock(WITH_SOURCE, &canned()).expect("lock");
        assert_eq!(lock.schema, LOCK_SCHEMA);
        assert_eq!(
            lock.bluefile_b3,
            blue_lang_runtime::Inputs::hash_of(WITH_SOURCE.as_bytes())
        );
        assert_eq!(lock.manifest.name, "proj");
        assert_eq!(lock.manifest.needs["kazu"], "^0.1.0");
        assert_eq!(lock.manifest.when, "anytime");
        assert_eq!(lock.manifest.project.packages, vec!["bidamas"]);
        assert_eq!(
            lock.sources["blue"].rev,
            "03ae6ac5c7b38a8bb82cea5cc92c8ab237750d27"
        );
    }

    /// A prefetch failure names the source; it is never a lock with a hole.
    #[test]
    fn a_failed_prefetch_is_an_error_naming_the_source() {
        let resolved_only = Canned(BTreeMap::from([(BLUE_HEAD, format!("{BLUE_REV}\tHEAD\n"))]));
        let err = lock(WITH_SOURCE, &resolved_only).expect_err("no answer");
        assert!(
            matches!(err, LockError::Prefetch { ref name, .. } if name == "blue"),
            "got {err}"
        );
    }

    /// The rendered lock reads back as the same lock, and the manifest's §5.5
    /// words sit at its top level where nix reads them.
    #[test]
    fn a_rendered_lock_round_trips_and_is_confirmed_fresh() {
        let lock_value = lock(WITH_SOURCE, &canned()).expect("lock");
        let text = render(&lock_value).expect("render");
        assert!(text.ends_with('\n'));
        let back: Lock = serde_json::from_str(&text).expect("parse");
        assert_eq!(back, lock_value);
        let v: serde_json::Value = serde_json::from_str(&text).expect("value");
        assert_eq!(v["manifest"]["packages"][0], "bidamas");
        assert_eq!(
            v["sources"]["blue"]["narHash"],
            lock_value.sources["blue"].nar_hash
        );
        assert_eq!(
            confirm(WITH_SOURCE, Some(&text)).expect("confirm"),
            Freshness::Fresh
        );
    }

    #[test]
    fn no_lock_is_stale_as_missing() {
        assert_eq!(
            confirm(WITH_SOURCE, None).expect("confirm"),
            Freshness::Stale {
                reason: Staleness::Missing
            }
        );
    }

    /// **P1's second red run, as a test.** Zeroing the recorded hash makes the
    /// lock stale.
    #[test]
    fn a_zeroed_hash_is_stale() {
        let mut l = lock(WITH_SOURCE, &canned()).expect("lock");
        l.bluefile_b3 = String::from("b3:") + &"0".repeat(64);
        let verdict = confirm(WITH_SOURCE, Some(&render(&l).expect("render"))).expect("confirm");
        assert!(
            matches!(
                verdict,
                Freshness::Stale {
                    reason: Staleness::Hash { .. }
                }
            ),
            "got {verdict:?}"
        );
    }

    /// An edited Bluefile — one byte — is stale without relocking.
    #[test]
    fn an_edited_bluefile_is_stale_until_relocked() {
        let text = render(&lock(WITH_SOURCE, &canned()).expect("lock")).expect("render");
        let edited = String::from(WITH_SOURCE) + "tool(\"jq\")\n";
        assert!(!confirm(&edited, Some(&text)).expect("confirm").is_fresh());
        let relocked = render(&lock(&edited, &canned()).expect("lock")).expect("render");
        assert!(confirm(&edited, Some(&relocked))
            .expect("confirm")
            .is_fresh());
    }

    /// **The manifest half is not vacuous.** Same Bluefile bytes, the hash left
    /// intact, one dependency deleted from the recorded manifest by hand: the
    /// hash check alone would call this fresh, and nix would build a closure one
    /// package short — the 2026-08-02 failure, arriving by a different door.
    #[test]
    fn a_hand_edited_manifest_is_stale_even_with_the_right_hash() {
        let mut l = lock(WITH_SOURCE, &canned()).expect("lock");
        l.manifest.needs.clear();
        let verdict = confirm(WITH_SOURCE, Some(&render(&l).expect("render"))).expect("confirm");
        assert_eq!(
            verdict,
            Freshness::Stale {
                reason: Staleness::Manifest {
                    differing: vec!["needs".into()]
                }
            }
        );
    }

    #[test]
    fn a_pin_that_does_not_match_the_declared_sources_is_stale() {
        let mut l = lock(WITH_SOURCE, &canned()).expect("lock");
        let pin = l.sources.remove("blue").expect("pin");
        l.sources.insert("other".into(), pin);
        let verdict = confirm(WITH_SOURCE, Some(&render(&l).expect("render"))).expect("confirm");
        assert_eq!(
            verdict,
            Freshness::Stale {
                reason: Staleness::Sources {
                    unpinned: vec!["blue".into()],
                    stray: vec!["other".into()],
                    moved: vec![],
                }
            }
        );
    }

    #[test]
    fn an_unknown_key_or_a_future_schema_is_stale_not_ignored() {
        let text = render(&lock(WITH_SOURCE, &canned()).expect("lock")).expect("render");
        let mut v: serde_json::Value = serde_json::from_str(&text).expect("value");
        v["extra"] = serde_json::Value::Bool(true);
        assert!(matches!(
            confirm(WITH_SOURCE, Some(&v.to_string())).expect("confirm"),
            Freshness::Stale {
                reason: Staleness::Unreadable { .. }
            }
        ));
        let mut v: serde_json::Value = serde_json::from_str(&text).expect("value");
        v["schema"] = serde_json::Value::from(2);
        assert!(matches!(
            confirm(WITH_SOURCE, Some(&v.to_string())).expect("confirm"),
            Freshness::Stale {
                reason: Staleness::Schema { .. }
            }
        ));
    }

    /// The verdict is printed for machines as well as people.
    #[test]
    fn freshness_serializes_with_a_status_and_a_reason() {
        let v = serde_json::to_value(Freshness::Stale {
            reason: Staleness::Missing,
        })
        .expect("json");
        assert_eq!(v["status"], "stale");
        assert_eq!(v["reason"]["kind"], "missing");
        assert_eq!(
            serde_json::to_value(Freshness::Fresh).expect("json")["status"],
            "fresh"
        );
    }
}
