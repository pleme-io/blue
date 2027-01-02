//! The one door to the programs blue ships as blue source
//! (`zenbu/cli/*.b`): the load path's roots first, a project's own, then
//! `BLUE_PATH`, then the distribution's `BLUE_DIST`, and last what was
//! compiled in. A blue built with nothing compiled in reads them from its
//! distribution, so every door that runs one asks here.

use std::path::{Path, PathBuf};

use crate::embed_rows::PROGRAMS;
use crate::load_path::{Environment, LoadPath};

/// A shipped program: where it says it is, the load path its `use`s resolve
/// on, and its text.
pub struct Shipped {
    pub path: String,
    pub loader: LoadPath,
    pub text: Result<String, Missing>,
}

/// No root and nothing compiled in holds the program.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("no `{name}` in blue's distribution (searched: {searched}; nothing compiled in)")]
pub struct Missing {
    pub name: String,
    pub searched: String,
}

fn held(roots: &[PathBuf], name: &str) -> Option<(usize, String)> {
    roots.iter().enumerate().find_map(|(at, r)| {
        let text = std::fs::read_to_string(r.join(PROGRAMS).join(name)).ok()?;
        Some((at, text))
    })
}

/// The program `name`, read for a run in `cwd`. Its `use`s resolve where it
/// was found: a project's own bidama of the same name is not blue's.
#[must_use]
pub fn shipped_in(environment: &Environment, cwd: Option<&Path>, name: &str) -> Shipped {
    let path = format!("bidamas/{PROGRAMS}/{name}");
    let loader = environment.load_path(cwd.map(|d| d.join(&path)).as_deref());
    let (loader, text) = match held(loader.roots(), name) {
        Some((at, text)) => (loader.seen_from(at), Some(text)),
        None => match crate::embedded::program(name) {
            Some(text) => (LoadPath::compiled_in_alone(), Some(text)),
            None => (loader, None),
        },
    };
    let text = text.ok_or_else(|| Missing {
        name: format!("{PROGRAMS}/{name}"),
        searched: loader
            .roots()
            .iter()
            .map(|r| r.display().to_string())
            .collect::<Vec<_>>()
            .join(", "),
    });
    Shipped { path, loader, text }
}

/// The program `name`, read for this process.
#[must_use]
pub fn shipped(name: &str) -> Shipped {
    shipped_in(
        &Environment::from_env(),
        std::env::current_dir().ok().as_deref(),
        name,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_distribution_root_answers_before_what_is_compiled_in() {
        let dist = std::env::temp_dir().join(format!("blue-shipped-{}", std::process::id()));
        let at = dist.join(PROGRAMS);
        std::fs::create_dir_all(&at).expect("the programs");
        std::fs::write(at.join("repair.b"), "1\n").expect("the program");
        let given = Environment::from_vars(std::ffi::OsStr::new(""), dist.as_os_str());
        let found = shipped_in(&given, None, "repair.b");
        assert_eq!(found.text.as_deref(), Ok("1\n"));
        let absent = shipped_in(&given, None, "no_such.b").text.unwrap_err();
        assert!(absent.to_string().contains("no_such.b"), "{absent}");
        assert!(
            absent.searched.contains(&dist.display().to_string()),
            "{absent}"
        );
        let _ = std::fs::remove_dir_all(dist);
    }

    #[test]
    fn a_program_resolves_its_words_where_it_was_found_not_in_the_project() {
        let base = std::env::temp_dir().join(format!("blue-shipped-own-{}", std::process::id()));
        let (own, dist) = (base.join("own"), base.join("dist"));
        for root in [&own, &dist] {
            std::fs::create_dir_all(root.join("retsu")).expect("a bidama");
            std::fs::write(root.join("retsu/retsu.b"), "def one()\n  1\nend\n").expect("writes");
        }
        let given = Environment::from_vars(own.as_os_str(), dist.as_os_str());
        let compiled_in = shipped_in(&given, None, "repair.b");
        if compiled_in.text.is_ok() {
            assert!(compiled_in.loader.roots().is_empty());
        }
        std::fs::create_dir_all(dist.join(PROGRAMS)).expect("the programs");
        std::fs::write(dist.join(PROGRAMS).join("repair.b"), "1\n").expect("the program");
        let found = shipped_in(&given, None, "repair.b").loader.resolve("retsu");
        assert!(found.is_some_and(|p| p.starts_with(&dist)));
        let _ = std::fs::remove_dir_all(base);
    }
}
