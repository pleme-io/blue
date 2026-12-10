use std::path::{Path, PathBuf};

use blue_lang_pkg::canonical::format_with;
use blue_lang_pkg::load_path::LoadPath;
use blue_lang_runtime::pipeline::{check_entry, Checking};
use blue_lang_runtime::uses::Entry;

const RESPELLED: &[&str] = &[
    "def f()\n  1\nend\n\ndef main()\n  f()\nend\n",
    "def g(xs)\n  car(xs)\nend\n",
    "def h(xs)\n  map((x) -> inc(x), xs)\nend\n",
    "x = fn(a)\n  # c\n  a\nend\n",
    "# waive B0036: kept as written\ndef g2(xs)\n  car(xs)\nend\n",
    "def bare_at_the_end(c)\n  if c\n    return 1\n  end\n  return\nend\n",
];

fn corpus() -> Vec<(PathBuf, String)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out: Vec<(PathBuf, String)> = ["spec", "gen"]
        .iter()
        .flat_map(|d| walk(&root.join(d)))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("b"))
        .filter_map(|p| std::fs::read_to_string(&p).ok().map(|t| (p, t)))
        .collect();
    out.sort();
    assert!(out.len() >= 100, "the corpus is missing: {}", out.len());
    for (i, text) in RESPELLED.iter().enumerate() {
        out.push((
            PathBuf::from(format!("/nonexistent/respelled{i}.b")),
            (*text).to_string(),
        ));
    }
    out
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(Result::ok)
        .map(|e| e.path())
        .flat_map(|p| if p.is_dir() { walk(&p) } else { vec![p] })
        .collect()
}

fn rendered_from_the_tree(path: &Path, src: &str) -> Result<String, String> {
    let loader = LoadPath::for_entry(path);
    let entry = Entry {
        path: Some(path),
        text: src,
    };
    let tree = check_entry(entry, &loader, None, Checking::WithTests)
        .ok()
        .and_then(|checked| checked.canonical_entry(src));
    match tree {
        Some(tree) => blue_lang_fmt::format_tree_lossless(src, &tree),
        None => blue_lang_fmt::format_source_lossless(src),
    }
    .map_err(|e| e.to_string())
}

#[test]
fn the_layout_of_an_entry_as_written_is_its_tree_rendered() {
    let mut respelled = 0;
    for (path, src) in corpus() {
        let loader = LoadPath::for_entry(&path);
        let ours = format_with(&loader, &path, &src).map_err(|e| e.to_string());
        let theirs = rendered_from_the_tree(&path, &src);
        assert_eq!(ours, theirs, "{}", path.display());
        if theirs
            .as_ref()
            .is_ok_and(|t| t.trim_end() != src.trim_end())
        {
            respelled += 1;
        }
    }
    assert!(respelled >= 3, "the corpus respells {respelled} entries");
}
