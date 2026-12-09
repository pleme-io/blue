//! With feature `embedded`, compile `bidamas/` (the standard distribution)
//! into `$OUT_DIR/embedded.rs`: every `<pkg>/Bluefile` and `<pkg>/*.b`,
//! sorted, as `include_str!` of its absolute path, so an edit re-runs the
//! build, with a row per level below each package. A dev build (`PROFILE`
//! debug) compiles in only the checkout's `bidamas/` path, `LIVE`, and reads
//! the same rows from it when it runs, so an edit to a `.b` file rebuilds no
//! Rust. Without the feature the table is empty.

use std::fmt::Write as _;
use std::path::PathBuf;

#[path = "src/levels.rs"]
mod levels;

#[path = "src/embed_rows.rs"]
mod embed_rows;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/embed_rows.rs");
    println!("cargo:rerun-if-changed=src/levels.rs");
    let dest =
        PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("embedded.rs");
    println!("cargo:rerun-if-env-changed=BLUE_EMBED_SOURCES");
    println!("cargo:rerun-if-env-changed=BLUE_EMBED");
    let embedding = std::env::var_os("CARGO_FEATURE_EMBEDDED").is_some()
        && std::env::var("BLUE_EMBED").as_deref() != Ok("none");
    let sources = if embedding {
        pinned_sources()
    } else {
        Vec::new()
    };
    let mut out = String::from("pub const COMPILED: &[Package] = &[\n");
    let mut live = None;
    let mut shapes = None;
    let mut programs = Vec::new();
    if embedding {
        (live, shapes, programs) = embed(&mut out, &sources);
    }
    out.push_str("];\npub const PROGRAMS: &[(&str, &str)] = &[\n");
    for f in programs {
        println!("cargo:rerun-if-changed={}", f.display());
        writeln!(
            out,
            "    ({:?}, include_str!({:?})),",
            f.file_name().unwrap().to_string_lossy(),
            f.display().to_string()
        )
        .unwrap();
    }
    out.push_str("];\n");
    let shapes = shapes.map_or_else(
        || "None".to_string(),
        |p: PathBuf| format!("Some(include_str!({:?}))", p.display().to_string()),
    );
    writeln!(out, "pub const WORD_SHAPES: Option<&str> = {shapes};").unwrap();
    writeln!(out, "pub const LIVE: Option<&str> = {live:?};").unwrap();
    let live_sources: Vec<String> = if live.is_some() { sources } else { Vec::new() };
    writeln!(out, "pub const LIVE_SOURCES: &[&str] = &{live_sources:?};").unwrap();
    std::fs::write(dest, out).expect("write embedded.rs");
}

fn pinned_sources() -> Vec<String> {
    match std::env::var("BLUE_EMBED_SOURCES") {
        Ok(roots) => roots
            .split(':')
            .filter(|r| !r.is_empty())
            .map(str::to_string)
            .collect(),
        Err(_) => locked_sources(),
    }
}

fn locked_sources() -> Vec<String> {
    let lock = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../Bluefile.lock");
    println!("cargo:rerun-if-changed={}", lock.display());
    let Ok(text) = std::fs::read_to_string(&lock) else {
        return Vec::new();
    };
    let Ok(doc) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    let Some(declared) = doc["manifest"]["sources"].as_object() else {
        return Vec::new();
    };
    declared
        .iter()
        .filter_map(|(name, source)| {
            let store = doc["sources"][name]["storePath"].as_str()?;
            let root = PathBuf::from(store).join(source["dir"].as_str().unwrap_or(""));
            root.is_dir().then(|| root.display().to_string())
        })
        .collect()
}

/// One table row per package of the checkout's `bidamas/` and of each pinned
/// source root, or, for a dev build, none and the path the rows are read
/// from when it runs.
fn embed(out: &mut String, sources: &[String]) -> (Option<String>, Option<PathBuf>, Vec<PathBuf>) {
    let manifest = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"),
    );
    // cargo runs this from the crate's directory; nix's buildRustCrate, which
    // substrate hands the whole workspace, runs it from the workspace root.
    // Both see the same `bidamas/`, so both binaries carry the same packages.
    let root = [manifest.join("../../bidamas"), manifest.join("bidamas")]
        .into_iter()
        .find(|r| r.is_dir())
        .unwrap_or_else(|| {
            panic!(
                "blue-lang-pkg: no bidamas/ beside {} or two levels up; the standard distribution would be empty. A nix build of this crate as a git dependency needs the whole repository as its source (substrate: [package.metadata.substrate] sources)",
                manifest.display()
            )
        });
    if std::env::var("PROFILE").as_deref() == Ok("debug") {
        let root = root.canonicalize().unwrap_or(root);
        return (Some(root.display().to_string()), None, Vec::new());
    }
    println!("cargo:rerun-if-changed={}", root.display());
    let shapes = std::iter::once(root.clone())
        .chain(sources.iter().map(PathBuf::from))
        .map(|r| r.join("zenbu").join("word-shapes.tsv"))
        .find(|f| f.is_file())
        .map(|f| f.canonicalize().unwrap_or(f));
    if let Some(f) = &shapes {
        println!("cargo:rerun-if-changed={}", f.display());
    }
    let programs = embed_rows::programs(&root)
        .into_iter()
        .map(|f| f.canonicalize().unwrap_or(f))
        .collect();
    let mut rows: Vec<_> = std::iter::once(root)
        .chain(sources.iter().map(PathBuf::from))
        .flat_map(|r| embed_rows::rows(&r))
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    for (level, bluefile, level_files) in rows {
        println!("cargo:rerun-if-changed={}", bluefile.display());
        writeln!(
            out,
            "    ({level:?}, include_str!({:?}), &[",
            bluefile.display().to_string()
        )
        .unwrap();
        for f in level_files {
            println!("cargo:rerun-if-changed={}", f.display());
            writeln!(
                out,
                "        ({:?}, include_str!({:?})),",
                embed_rows::label(&level, &f),
                f.display().to_string()
            )
            .unwrap();
        }
        out.push_str("    ]),\n");
    }
    (None, shapes, programs)
}
