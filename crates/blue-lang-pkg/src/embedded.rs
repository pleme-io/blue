//! The standard distribution, compiled in: a [`Loader`] that needs no
//! `BLUE_PATH` and no files on disk.
//!
//! For a host embedding blue (arnes), and for the `blue` binary itself, whose
//! load path ends here (`LoadPath::with_standard`): a script with no Bluefile
//! and no `BLUE_PATH` can `use("retsu")` and get the same packages `blue`
//! resolves from the pinned distribution. Each package's Bluefile is compiled
//! in beside its source, so its `needs` and version are checked as they are
//! for a package on disk. Built by
//! `build.rs` from the checkout's `bidamas/`, so it is exactly the revision
//! the crate was built from. A registry build carries no `bidamas/`, and the
//! set is empty: check [`Standard::is_empty`] rather than assume.

use std::collections::BTreeSet;
use std::path::Path;

use blue_lang_runtime::uses::Loader;

/// One compiled-in package: its name, its Bluefile, and its `.b` files as
/// `(label, source)` pairs.
pub type Package = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

static PACKAGES: std::sync::LazyLock<Vec<Package>> = std::sync::LazyLock::new(|| match LIVE {
    Some(root) => {
        let mut all: Vec<Package> = std::iter::once(root)
            .chain(LIVE_SOURCES.iter().copied())
            .flat_map(|r| read_live(Path::new(r)))
            .collect();
        all.sort_by_key(|p| p.0);
        all
    }
    None => COMPILED.to_vec(),
});

#[must_use]
pub fn word_shapes() -> Option<String> {
    match LIVE {
        Some(root) => std::iter::once(root)
            .chain(LIVE_SOURCES.iter().copied())
            .find_map(|r| {
                std::fs::read_to_string(Path::new(r).join(blue_lang_runtime::word_shapes::FILE))
                    .ok()
            }),
        None => WORD_SHAPES.map(str::to_owned),
    }
}

#[must_use]
pub fn program(name: &str) -> Option<String> {
    match LIVE {
        Some(root) => {
            std::fs::read_to_string(Path::new(root).join(crate::embed_rows::PROGRAMS).join(name))
                .ok()
        }
        None => PROGRAMS
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| (*t).to_owned()),
    }
}

pub fn install_word_shapes() {
    blue_lang_runtime::word_shapes::provide(word_shapes);
}

fn leaked(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn read_live(root: &Path) -> Vec<Package> {
    let read = |p: &Path| leaked(std::fs::read_to_string(p).unwrap_or_default());
    crate::embed_rows::rows(root)
        .into_iter()
        .map(|(level, bluefile, files)| {
            let files: Vec<(&'static str, &'static str)> = files
                .iter()
                .map(|f| (leaked(crate::embed_rows::label(&level, f)), read(f)))
                .collect();
            (
                leaked(level),
                read(&bluefile),
                &*Box::leak(files.into_boxed_slice()),
            )
        })
        .collect()
}

static TREE_NEEDS: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, BTreeSet<String>>>,
> = std::sync::LazyLock::new(Default::default);

thread_local! {
    static TREE_PARSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn tree_needs(root: &str) -> BTreeSet<String> {
    if let Some(known) = TREE_NEEDS.lock().ok().and_then(|m| m.get(root).cloned()) {
        return known;
    }
    TREE_PARSES.with(|n| n.set(n.get() + 1));
    let below = format!("{root}/");
    let mut used = crate::needs::uses_in(
        PACKAGES
            .iter()
            .filter(|(n, _, _)| *n == root || n.starts_with(&below))
            .flat_map(|(_, _, fs)| fs.iter().map(|(_, t)| *t)),
    );
    used.remove(root);
    if let Ok(mut m) = TREE_NEEDS.lock() {
        m.insert(root.to_string(), used.clone());
    }
    used
}

/// How many bidama trees this thread has read for their `use` forms: a
/// tree is read once per process, however many of its levels a program
/// loads.
#[must_use]
pub fn tree_parses() -> usize {
    TREE_PARSES.with(std::cell::Cell::get)
}

/// The compiled-in standard distribution.
#[derive(Debug, Clone, Copy, Default)]
pub struct Standard;

impl Standard {
    /// Whether no package was compiled in (a build without `bidamas/`).
    #[must_use]
    pub fn is_empty(self) -> bool {
        PACKAGES.is_empty()
    }

    /// The package names, sorted: every bidama, without the levels below it.
    #[must_use]
    pub fn names(self) -> Vec<&'static str> {
        PACKAGES
            .iter()
            .map(|(n, _, _)| *n)
            .filter(|n| !blue_lang_syntax::is_nested(n))
            .collect()
    }

    /// Whether `name` is compiled in.
    #[must_use]
    pub fn has(self, name: &str) -> bool {
        PACKAGES.iter().any(|(n, _, _)| *n == name)
    }

    pub(crate) fn bluefile(self, name: &str) -> Option<crate::Bluefile> {
        let (_, text, _) = PACKAGES.iter().find(|(n, _, _)| *n == name)?;
        crate::read_bluefile(text).ok()
    }
}

impl Loader for Standard {
    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        PACKAGES
            .iter()
            .find(|(n, _, _)| *n == name)
            .map(|(_, _, files)| {
                files
                    .iter()
                    .map(|(l, t)| ((*l).to_owned(), (*t).to_owned()))
                    .collect()
            })
            .ok_or_else(|| {
                format!(
                    "cannot load bidama \"{name}\": not in the compiled-in standard distribution"
                )
            })
    }

    fn needs(&self, package: &str, _entry_dir: Option<&Path>) -> Option<BTreeSet<String>> {
        if !self.has(package) {
            return None;
        }
        Some(tree_needs(blue_lang_syntax::root_of(package)))
    }

    fn children(&self, name: &str) -> Vec<String> {
        let below = format!("{name}/");
        let mut out: Vec<String> = PACKAGES
            .iter()
            .filter_map(|(n, _, _)| n.strip_prefix(&below).map(|rest| (*n, rest)))
            .filter(|(_, rest)| !rest.contains('/'))
            .map(|(n, _)| n.to_string())
            .collect();
        out.sort();
        out
    }

    fn version(&self, package: &str, _entry_dir: Option<&Path>) -> Option<String> {
        Some(self.bluefile(package)?.version.to_string())
    }

    fn moved(&self, name: &str) -> Option<blue_lang_runtime::uses::PackageMove> {
        if self.has(name) {
            return None;
        }
        self.names()
            .into_iter()
            .filter_map(|root| self.bluefile(root))
            .find_map(|bf| crate::load_path::package_move(name, &bf))
    }
}

#[cfg(all(test, feature = "embedded"))]
mod tests {
    use super::*;

    #[test]
    #[cfg(debug_assertions)]
    fn every_package_of_a_pinned_source_is_served_beside_the_checkouts() {
        for root in LIVE_SOURCES {
            let names: Vec<String> = std::fs::read_dir(root)
                .expect("a pinned source root")
                .filter_map(Result::ok)
                .filter(|e| e.path().join("Bluefile").is_file())
                .filter_map(|e| e.file_name().into_string().ok())
                .collect();
            assert!(!names.is_empty(), "{root} holds no package");
            for name in names {
                assert!(Standard.has(&name), "{name} from {root} is not served");
                assert!(Standard.bluefile(&name).is_some(), "{name} has no Bluefile");
            }
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    fn a_dev_build_serves_every_root_the_lock_pins_whatever_shell_built_it() {
        let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Bluefile.lock");
        let doc: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(lock).expect("the lock")).expect("json");
        let declared = doc["manifest"]["sources"].as_object().expect("sources");
        assert!(!declared.is_empty());
        for (name, source) in declared {
            let store = doc["sources"][name]["storePath"].as_str().expect("a pin");
            let root = Path::new(store).join(source["dir"].as_str().unwrap_or(""));
            if root.is_dir() {
                assert!(
                    LIVE_SOURCES.iter().any(|r| Path::new(r) == root),
                    "{name}: {} is pinned and on this machine, and blue was built without it",
                    root.display()
                );
            }
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    fn a_dev_build_reads_the_checkout_and_compiles_no_bidama_in() {
        let generated = include_str!(concat!(env!("OUT_DIR"), "/embedded.rs"));
        assert!(LIVE.is_some(), "{generated}");
        assert!(COMPILED.is_empty());
        assert!(!generated.contains("include_str!"), "{generated}");
        let root = Path::new(LIVE.expect("live"));
        assert!(root.join("heni").join("Bluefile").is_file());
        let retsu = Standard
            .load("retsu/retsu")
            .or_else(|_| Standard.load("retsu"));
        assert!(retsu.is_ok_and(|files| files
            .iter()
            .all(|(l, t)| l.starts_with("retsu/") && !t.is_empty())));
        assert!(Standard.bluefile("retsu").is_some());
    }

    #[test]
    fn a_tree_is_read_for_its_needs_once_however_many_levels_load() {
        let (root, levels) = Standard
            .names()
            .into_iter()
            .map(|r| (r, Standard.children(r)))
            .find(|(_, levels)| levels.len() >= 2)
            .expect("a bidama with two levels");
        let before = tree_parses();
        let at_root = Standard.needs(root, None);
        assert!(at_root.is_some(), "{root}");
        for level in &levels {
            assert_eq!(Standard.needs(level, None), at_root, "{level}");
        }
        let read = tree_parses() - before;
        assert!(
            read <= 1,
            "{root} and its {} levels read the tree {read} times",
            levels.len()
        );
        assert!(Standard.needs("no-such-bidama", None).is_none());
    }

    #[test]
    fn every_row_labels_its_files_under_its_level() {
        let root = crate::load_path::distribution(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        );
        let rows = crate::embed_rows::rows(&root);
        assert!(rows.iter().any(|(level, _, _)| level == "retsu"));
        for (level, bluefile, files) in &rows {
            assert!(bluefile.ends_with("Bluefile"), "{level}");
            for f in files {
                assert_eq!(
                    crate::embed_rows::label(level, f),
                    format!("{level}/{}", f.file_name().unwrap().to_string_lossy())
                );
            }
        }
        assert!(crate::embed_rows::rows(&root.join("no-such-root")).is_empty());
    }

    #[test]
    fn the_standard_distribution_is_compiled_in_and_serves_by_name() {
        assert!(!Standard.is_empty());
        let names = Standard.names();
        assert!(
            names.contains(&"retsu") && names.contains(&"ronri"),
            "{names:?}"
        );
        assert!(names.windows(2).all(|w| w[0] < w[1]));
        let retsu = Standard.load("retsu").unwrap();
        assert!(retsu
            .iter()
            .any(|(l, t)| l == "retsu/retsu.b" && t.contains("def ")));
        assert!(Standard
            .load("no-such-bidama")
            .unwrap_err()
            .contains("no-such-bidama"));
    }

    /// A tree compiles in level by level, under its root's Bluefile. okite's
    /// laws read through `okite/rung`, so this is the real distribution.
    #[test]
    fn a_tree_is_compiled_in_level_by_level() {
        assert!(!Standard.names().iter().any(|n| n.contains('/')));
        assert_eq!(Standard.children("okite"), ["okite/rung"]);
        assert_eq!(Standard.children("okite/rung"), ["okite/rung/deep"]);
        assert!(Standard.children("retsu").is_empty());
        assert_eq!(
            Standard.version("okite/rung", None),
            Standard.version("okite", None)
        );
        let deep = Standard.load("okite/rung/deep").unwrap();
        assert!(deep
            .iter()
            .any(|(l, t)| l.ends_with("deep.b") && t.contains("deep_word")));
    }

    /// The compiled-in Bluefile is the one on disk: kazu needs nothing and
    /// shuugou needs retsu, read back from each package's own lock.
    #[test]
    fn each_package_carries_its_own_bluefile() {
        let dir = |pkg: &str| {
            crate::load_path::distribution(
                &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
            )
            .join(pkg)
        };
        for pkg in ["kazu", "shuugou"] {
            let disk =
                crate::read_bluefile(&std::fs::read_to_string(dir(pkg).join("Bluefile")).unwrap())
                    .unwrap();
            assert_eq!(Standard.version(pkg, None), Some(disk.version.to_string()));
            assert_eq!(
                Standard.needs(pkg, None),
                crate::lock::locked_needs(&dir(pkg)).map(|n| n.into_keys().collect())
            );
        }
        assert!(Standard.needs("no-such-bidama", None).is_none());
    }
}
