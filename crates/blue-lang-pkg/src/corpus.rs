//! The repository's blue corpus: every `.b` file a whole-tree gate checks,
//! and the load path that resolves their imports. One walk, shared by
//! `blue census` and the check-stage corpus gate, so the two count the same
//! files.

use std::path::{Path, PathBuf};

use crate::load_path::LoadPath;

/// Distributions of conformance fixtures, relative to the root: packages
/// that violate rules ON PURPOSE (`spec/bidamas/README.md`), loaded only by
/// the conformance runner, which states what each must produce. Not corpus.
pub const FIXTURE_DISTRIBUTIONS: &[&str] = &["spec/bidamas"];

/// Directories of `.b` DATA, relative to the root: `spec/rows/*.b` are row
/// declarations (`row(…)`, `value(…)`) and `spec/gaps/gaps.b` the gap ledger
/// (`gap(…)`), whose words only the conformance runner binds, and
/// `bidamas/mokuroku/graph/*.b` are verb-graph rows (`verb(…)`, `edge(…)`)
/// that only mokuroku's reader accepts. They are formatted like every `.b`
/// file, and are not programs to check.
pub const DATA_DIRECTORIES: &[&str] = &["spec/rows", "spec/gaps", "bidamas/mokuroku/graph"];

/// The model eval's tasks (`eval/README.md`): each `hidden.b` holds tests
/// for words only a submission defines, so it checks only once
/// `eval/score.b` appends it to one. The `model-eval` flake check runs them.
pub const EVAL_TASKS: &[&str] = &["eval/tasks"];

pub const OWN_ROOT_FIXTURES: &[&str] = &[
    "nix/bidama-root-fixture",
    "nix/component-fixture",
    "nix/source-fixture",
];

/// Every `.b` file under `root`, sorted: `target/`, dot directories,
/// symlinks (a `result` into the store), [`FIXTURE_DISTRIBUTIONS`],
/// [`DATA_DIRECTORIES`] and [`EVAL_TASKS`] skipped.
#[must_use]
pub fn files(root: &Path) -> Vec<PathBuf> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.is_dir() {
                let fixture = FIXTURE_DISTRIBUTIONS
                    .iter()
                    .chain(DATA_DIRECTORIES)
                    .chain(EVAL_TASKS)
                    .chain(OWN_ROOT_FIXTURES)
                    .any(|f| p == root.join(f));
                if name == "target" || name.starts_with('.') || fixture {
                    continue;
                }
                walk(root, &p, out);
            } else if meta.is_file() && p.extension().is_some_and(|x| x == "b") {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// A load path over every distribution `files` live in (each `bidamas/`
/// ancestor), `root/bidamas` first: it is the one every project builds on,
/// then each package root `root`'s Bluefile pins as a `source`.
#[must_use]
pub fn load_path(root: &Path, files: &[PathBuf]) -> LoadPath {
    let mut roots: Vec<PathBuf> = files
        .iter()
        .filter_map(|f| {
            f.ancestors()
                .find(|a| a.file_name().is_some_and(|n| n == "bidamas"))
                .map(Path::to_path_buf)
        })
        .collect();
    roots.sort();
    roots.dedup();
    roots.sort_by_key(|r| r != &root.join("bidamas"));
    let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    for r in crate::load_path::project_roots(&root.join(crate::MANIFEST_FILE)) {
        if !roots.iter().any(|x| canon(x) == canon(&r)) {
            roots.push(r);
        }
    }
    LoadPath::over(roots)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fixture_checked_from_its_own_root_is_not_corpus() {
        let root = std::env::temp_dir().join(format!("corpus-own-root-{}", std::process::id()));
        let fixture = root.join("nix/bidama-root-fixture/naibu");
        std::fs::create_dir_all(fixture.join("soto")).unwrap();
        std::fs::write(fixture.join("naibu.b"), "import naibu/soto\n").unwrap();
        std::fs::write(fixture.join("soto/soto.b"), "").unwrap();
        for own in ["nix/component-fixture", "nix/source-fixture"] {
            let pkg = root.join(own).join("bidamas/own");
            std::fs::create_dir_all(&pkg).unwrap();
            std::fs::write(pkg.join("own.b"), "use(\"elsewhere/level\")\n").unwrap();
            std::fs::write(root.join(own).join("main.b"), "use(\"own\")\n").unwrap();
        }
        std::fs::write(root.join("kept.b"), "").unwrap();
        let found = files(&root);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, vec![root.join("kept.b")]);
    }
}
