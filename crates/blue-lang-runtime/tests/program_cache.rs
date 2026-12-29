use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use blue_lang_runtime::check_cache::{self, CheckStore};
use blue_lang_runtime::def_hash::DefHash;
use blue_lang_runtime::inputs::Inputs;
use blue_lang_runtime::pipeline::{self, Compiled, RunError};
use blue_lang_runtime::program_cache;
use blue_lang_runtime::timings;
use blue_lang_runtime::uses::{Entry, Loader};

#[derive(Default)]
struct Memory {
    buckets: Mutex<HashMap<DefHash, HashMap<[u8; 32], Vec<u8>>>>,
}

impl CheckStore for Memory {
    fn load(&self, bucket: &DefHash) -> HashMap<[u8; 32], Vec<u8>> {
        self.buckets
            .lock()
            .unwrap()
            .get(bucket)
            .cloned()
            .unwrap_or_default()
    }

    fn append(&self, bucket: &DefHash, entries: &[([u8; 32], Vec<u8>)]) {
        self.buckets
            .lock()
            .unwrap()
            .entry(*bucket)
            .or_default()
            .extend(entries.iter().filter(|(_, v)| v.len() <= SHARE).cloned());
    }
}

const SHARE: usize = 16 << 20;

static STORE: LazyLock<Memory> = LazyLock::new(Memory::default);

static SERIAL: Mutex<()> = Mutex::new(());

fn installed() -> std::sync::MutexGuard<'static, ()> {
    let held = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _ = check_cache::install(&*STORE, [3; 32]);
    program_cache::install(true);
    held
}

fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("blue-program-cache-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, text) in files {
        write(&root, path, text);
    }
    root
}

fn write(root: &Path, path: &str, text: &str) {
    let at = root.join(path);
    std::fs::create_dir_all(at.parent().expect("a parent")).expect("mkdir");
    std::fs::write(at, text).expect("write");
}

fn recalled<T>(f: impl FnOnce() -> T) -> (T, bool) {
    timings::enable();
    let out = f();
    let hit = timings::report()
        .lines()
        .any(|l| l.split_whitespace().collect::<Vec<_>>() == ["recalled", "1"]);
    (out, hit)
}

fn compiled(entry: &Path, text: &str, loader: &dyn Loader) -> (Compiled, bool) {
    let entry = Entry {
        path: Some(entry),
        text,
    };
    let (out, hit) = recalled(|| pipeline::compile(entry, loader, None, None));
    (out.expect("compiles"), hit)
}

fn ran(entry: &Path, text: &str, loader: &dyn Loader) -> (Result<String, String>, bool) {
    let entry = Entry {
        path: Some(entry),
        text,
    };
    let (out, hit) = recalled(|| pipeline::run_in_surface(entry, Inputs::new(), loader, None));
    (
        out.map(|r| format!("{:?}", r.value))
            .map_err(|e| e.to_string()),
        hit,
    )
}

fn bidama(name: &str, body: &str) -> [(String, String); 2] {
    [
        (
            format!("{name}/Bluefile"),
            format!("package(\"{name}\", \"0.1.0\")\n"),
        ),
        (format!("{name}/{name}.b"), body.to_string()),
    ]
}

fn root_of(name: &str, bidamas: &[[(String, String); 2]]) -> PathBuf {
    let files: Vec<(&str, &str)> = bidamas
        .iter()
        .flatten()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    tree(name, &files)
}

const ENTRY: &str = "use(\"pcdouble\", [:twice])\n\ndef main()\n  twice(21)\nend\n";

#[test]
fn an_unchanged_program_with_imports_is_recalled_whole_and_runs_the_same() {
    let _held = installed();
    let root = root_of(
        "same",
        &[bidama("pcdouble", "def twice(x)\n  x * 2\nend\n")],
    );
    let entry = root.join("main.b");
    let lp = blue_lang_pkg::load_path::LoadPath::new([root.clone()]);

    let (cold, cold_hit) = compiled(&entry, ENTRY, &lp);
    let (warm, warm_hit) = compiled(&entry, ENTRY, &lp);
    assert!(!cold_hit, "the first compile found a program it never kept");
    assert!(
        warm_hit,
        "the second compile of an unchanged program was not recalled"
    );
    assert_eq!(warm.erased, cold.erased);
    assert_eq!(warm.lowered, cold.lowered);
    assert_eq!(warm.main, cold.main);
    assert_eq!(warm.program.forms(), cold.program.forms());
    assert_eq!(
        format!("{:?}", warm.program.files()),
        format!("{:?}", cold.program.files())
    );
    assert_eq!(
        format!("{:?}", warm.program.imports()),
        format!("{:?}", cold.program.imports())
    );

    let (first, _) = ran(&entry, ENTRY, &lp);
    let (second, hit) = ran(&entry, ENTRY, &lp);
    assert!(hit);
    assert_eq!(first, Ok("Int(42)".to_string()));
    assert_eq!(second, first);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_program_larger_than_one_stored_entry_is_kept_in_pieces_and_recalled() {
    let _held = installed();
    let root = tree("large", &[]);
    let entry = root.join("main.b");
    let text = format!(
        "# {}\ndef main()\n  41 + 1\nend\n",
        "x".repeat(SHARE + (1 << 20))
    );
    let lp = blue_lang_pkg::load_path::LoadPath::new([root.clone()]);
    let (cold, cold_hit) = compiled(&entry, &text, &lp);
    let (warm, warm_hit) = compiled(&entry, &text, &lp);
    assert!(!cold_hit);
    assert!(
        warm_hit,
        "a program whose source is larger than one stored entry was not recalled"
    );
    assert_eq!(warm.erased, cold.erased);
    assert_eq!(
        format!("{:?}", warm.program.files()),
        format!("{:?}", cold.program.files())
    );
}

#[test]
fn a_runtime_error_from_a_recalled_program_names_the_same_place() {
    let _held = installed();
    let root = root_of(
        "raise",
        &[bidama(
            "pcraise",
            "def boom(x)\n  raise(:bad, \"no #{x}\")\nend\n",
        )],
    );
    let entry = root.join("main.b");
    let text = "use(\"pcraise\", [:boom])\n\ndef main()\n  boom(1)\nend\n";
    let lp = blue_lang_pkg::load_path::LoadPath::new([root.clone()]);
    let (cold, cold_hit) = ran(&entry, text, &lp);
    let (warm, warm_hit) = ran(&entry, text, &lp);
    assert!(!cold_hit);
    assert!(warm_hit);
    let cold = cold.expect_err("raises");
    assert!(cold.contains("pcraise.b"), "{cold}");
    assert_eq!(warm, Err(cold));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_edited_dependency_is_a_miss_and_runs_the_edit() {
    let _held = installed();
    let root = root_of("edit", &[bidama("pcedit", "def twice(x)\n  x * 2\nend\n")]);
    let entry = root.join("main.b");
    let text = "use(\"pcedit\", [:twice])\n\ndef main()\n  twice(21)\nend\n";
    let lp = blue_lang_pkg::load_path::LoadPath::new([root.clone()]);
    assert_eq!(ran(&entry, text, &lp).0, Ok("Int(42)".to_string()));
    assert!(ran(&entry, text, &lp).1);
    write(&root, "pcedit/pcedit.b", "def twice(x)\n  x * 3\nend\n");
    let (edited, hit) = ran(&entry, text, &lp);
    assert!(!hit, "a changed dependency was recalled");
    assert_eq!(edited, Ok("Int(63)".to_string()));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_file_that_shadows_a_use_after_the_first_run_is_a_miss() {
    let _held = installed();
    let later = root_of("shadow-first", &[]);
    let root = root_of(
        "shadow-second",
        &[bidama("pcshadow", "def twice(x)\n  x * 2\nend\n")],
    );
    let entry = root.join("main.b");
    let text = "use(\"pcshadow\", [:twice])\n\ndef main()\n  twice(21)\nend\n";
    let roots = format!("{}:{}", later.display(), root.display());
    let lp = blue_lang_pkg::load_path::Environment::from_vars(
        std::ffi::OsStr::new(&roots),
        std::ffi::OsStr::new(""),
    )
    .load_path(None);
    assert_eq!(ran(&entry, text, &lp).0, Ok("Int(42)".to_string()));
    assert!(ran(&entry, text, &lp).1);
    for (path, body) in bidama("pcshadow", "def twice(x)\n  x * 5\nend\n") {
        write(&later, &path, &body);
    }
    let (shadowed, hit) = ran(&entry, text, &lp);
    assert!(
        !hit,
        "a program was recalled past a file that now shadows its use"
    );
    assert_eq!(shadowed, Ok("Int(105)".to_string()));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&later);
}

#[test]
fn a_setting_prepare_reads_is_part_of_the_key() {
    let _held = installed();
    let root = root_of(
        "setting",
        &[bidama("pcfold", "def twice(x)\n  x * 2\nend\n")],
    );
    let entry = root.join("main.b");
    let text = "use(\"pcfold\", [:twice])\n\ndef double(x)\n  x * 2\nend\n\ndef four()\n  double(2)\nend\n\ndef main()\n  twice(four)\nend\n";
    let lp = blue_lang_pkg::load_path::LoadPath::new([root.clone()]);
    let (folded, _) = compiled(&entry, text, &lp);
    assert!(compiled(&entry, text, &lp).1);
    std::env::set_var("BLUE_FOLD", "off");
    let (unfolded, hit) = compiled(&entry, text, &lp);
    std::env::remove_var("BLUE_FOLD");
    assert!(
        !hit,
        "a run under BLUE_FOLD=off recalled the folded program"
    );
    assert_ne!(unfolded.erased, folded.erased, "the fixture folds nothing");
    assert!(compiled(&entry, text, &lp).1);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_text_the_formatter_kept_is_known_canonical_and_no_other_is() {
    let _held = installed();
    let text = "def kept_as_written()\n  1\nend\n";
    assert!(!program_cache::known_canonical(text));
    program_cache::mark_canonical(text);
    assert!(program_cache::known_canonical(text));
    assert!(!program_cache::known_canonical(
        "def kept_as_written()\n  2\nend\n"
    ));
}

#[test]
fn a_program_that_fails_its_check_fails_every_run() {
    let _held = installed();
    let root = root_of("fails", &[]);
    let entry = root.join("main.b");
    let text = "def main()\n  nowhere_defined(1)\nend\n";
    let lp = blue_lang_pkg::load_path::LoadPath::new([root.clone()]);
    let mut seen = Vec::new();
    for _ in 0..3 {
        let entry = Entry {
            path: Some(&entry),
            text,
        };
        let (out, hit) = recalled(|| pipeline::run_in_surface(entry, Inputs::new(), &lp, None));
        assert!(!hit, "a failed program was recalled");
        match out {
            Err(RunError::Types(errors)) => seen.push(errors),
            other => panic!("a failing program ran: {:?}", other.map(|r| r.value)),
        }
    }
    assert!(seen.windows(2).all(|w| w[0] == w[1]), "{seen:?}");
    let _ = std::fs::remove_dir_all(&root);
}

fn laid_out(entry: &Path, text: &str, loader: &dyn Loader, gives: &str) -> bool {
    let ran = std::cell::Cell::new(false);
    let out: Result<String, ()> = program_cache::resolved_layout(entry, text, loader, |l| {
        ran.set(true);
        let _ = l.load("pcdouble");
        Ok(gives.to_string())
    });
    assert_eq!(out, Ok(if ran.get() { gives } else { text }.to_string()));
    ran.get()
}

#[test]
fn a_canonical_layout_is_recalled_until_a_dependency_answers_differently() {
    let _held = installed();
    let root = root_of(
        "layout",
        &[bidama("pcdouble", "def twice(x)\n  x * 2\nend\n")],
    );
    let entry = root.join("main.b");
    let lp = blue_lang_pkg::load_path::LoadPath::new([root.clone()]);
    assert!(laid_out(&entry, ENTRY, &lp, ENTRY));
    assert!(
        !laid_out(&entry, ENTRY, &lp, ENTRY),
        "an unchanged file was laid out again"
    );
    write(&root, "pcdouble/pcdouble.b", "def twice(x)\n  x + x\nend\n");
    assert!(
        laid_out(&entry, ENTRY, &lp, ENTRY),
        "a changed dependency was not seen"
    );
    assert!(!laid_out(&entry, ENTRY, &lp, ENTRY));
    let messy = "def main()\n  1\nend\n";
    assert!(laid_out(&entry, messy, &lp, "def main\n  1\nend\n"));
    assert!(
        laid_out(&entry, messy, &lp, "def main\n  1\nend\n"),
        "a rewrite was kept as canonical"
    );
    program_cache::install(false);
    assert!(
        laid_out(&entry, ENTRY, &lp, ENTRY),
        "the cache answered while off"
    );
    program_cache::install(true);
    let _ = std::fs::remove_dir_all(&root);
}

struct Silent;

impl blue_lang_runtime::observe::CallObserver for Silent {
    fn enter(
        &self,
        _call: &blue_lang_runtime::observe::Call<'_>,
        _args: &[tatara_lisp_eval::Value],
    ) -> Option<tatara_lisp_eval::Value> {
        None
    }

    fn leave(
        &self,
        _call: &blue_lang_runtime::observe::Call<'_>,
        _exit: blue_lang_runtime::observe::Exit<'_>,
    ) {
    }
}

fn identity_of(entry: &Path, text: &str, loader: &dyn Loader) -> Option<[u8; 32]> {
    let seen = std::cell::Cell::new(None);
    pipeline::run_observed(
        Entry {
            path: Some(entry),
            text,
        },
        Inputs::new(),
        loader,
        None,
        |w| {
            seen.set(w.identity);
            std::sync::Arc::new(Silent)
        },
    )
    .expect("runs");
    seen.get()
}

#[test]
fn a_value_derived_from_a_kept_program_is_derived_once_and_read_on_every_recall() {
    let _held = installed();
    let root = root_of(
        "derived",
        &[bidama("pcdouble", "def twice(x)\n  x * 2\nend\n")],
    );
    let entry = root.join("main.b");
    let lp = blue_lang_pkg::load_path::LoadPath::new([root.clone()]);
    let derives = std::cell::Cell::new(0);
    let derive = || {
        derives.set(derives.get() + 1);
        b"targets".to_vec()
    };

    let cold = identity_of(&entry, ENTRY, &lp).expect("a kept program has an identity");
    let warm = identity_of(&entry, ENTRY, &lp).expect("a recalled program has an identity");
    assert_eq!(cold, warm);
    assert_eq!(program_cache::derived(&cold, "t", derive), b"targets");
    assert_eq!(program_cache::derived(&warm, "t", derive), b"targets");
    assert_eq!(derives.get(), 1);
    let _ = program_cache::derived(&warm, "u", derive);
    assert_eq!(derives.get(), 2);

    let edited = ENTRY.replace("21", "20");
    let other = identity_of(&entry, &edited, &lp).expect("kept");
    assert_ne!(other, cold);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_kept_program_chooses_its_door_once_while_the_names_it_asked_answer_the_same() {
    let _held = installed();
    let forms = tatara_lisp::read_spanned("(define (f x) (g x)) (f 1)").expect("reads");
    let identity = [41u8; 32];
    let asked = std::cell::Cell::new(0);
    let bound = |n: &str| {
        asked.set(asked.get() + 1);
        n == "g"
    };
    let first = blue_lang_runtime::door::choose_kept(&forms, &bound, Some(&identity));
    let walks = blue_lang_runtime::door::walks();
    let again = blue_lang_runtime::door::choose_kept(&forms, &bound, Some(&identity));
    assert_eq!(again, first);
    assert_eq!(blue_lang_runtime::door::walks(), walks);
    assert_eq!(first, blue_lang_runtime::door::choose(&forms, &bound));
    assert!(asked.get() > 0);

    let unbound = |_: &str| false;
    let changed = blue_lang_runtime::door::choose_kept(&forms, &unbound, Some(&identity));
    assert_eq!(changed, blue_lang_runtime::door::choose(&forms, &unbound));
    assert_ne!(changed, first);
}

#[test]
fn the_vm_door_runs_a_program_without_copying_it() {
    let run_on = |executor| {
        pipeline::run_framed_on(
            Entry {
                path: None,
                text: "def f(x)\n  x + 1\nend\n\ndef main()\n  f(41)\nend\n",
            },
            Inputs::new(),
            &blue_lang_runtime::uses::NoLoader,
            None,
            None,
            &blue_lang_runtime::Account::default(),
            executor,
        )
        .expect("runs")
        .value
        .to_string()
    };
    let walked = run_on(pipeline::Executor::Walker);
    let before = pipeline::program_copies();
    assert_eq!(run_on(pipeline::Executor::Vm), walked);
    assert_eq!(pipeline::program_copies(), before);
}

#[test]
fn the_vm_door_compiles_a_program_that_names_no_macro_without_expanding_it() {
    let run_on = |executor| {
        pipeline::run_framed_on(
            Entry {
                path: None,
                text: "def f(x)\n  x + 1\nend\n\ndef main()\n  [f(41), f(1)]\nend\n",
            },
            Inputs::new(),
            &blue_lang_runtime::uses::NoLoader,
            None,
            None,
            &blue_lang_runtime::Account::default(),
            executor,
        )
        .expect("runs")
        .value
        .to_string()
    };
    let walked = run_on(pipeline::Executor::Walker);
    let before = pipeline::program_expansions();
    assert_eq!(run_on(pipeline::Executor::Vm), walked);
    assert_eq!(pipeline::program_expansions(), before);
}

#[test]
fn a_hosted_program_is_recalled_and_its_frame_still_refuses() {
    let _held = installed();
    let budget = || tatara_lisp_eval::vm::Budget {
        fuel: Some(1_000_000),
        max_depth: None,
        quantum: None,
    };
    let load = |text: &str, permits: &dyn Fn(&str) -> bool| {
        blue_lang_runtime::hosted::load_hosted_in_frame(
            Entry { path: None, text },
            &blue_lang_runtime::uses::NoLoader,
            &mut (),
            |_| {},
            permits,
            budget(),
        )
        .map(|mut h| {
            h.call_budgeted("answer", Vec::new(), &mut (), budget())
                .map(|v| format!("{v:?}"))
                .map_err(|e| e.to_string())
        })
        .map_err(|e| e.to_string())
    };
    let text = "def answer()\n  length([4, 5, 6])\nend\n";
    let (first, hit) = recalled(|| load(text, &|_| true));
    assert!(!hit, "nothing was kept yet");
    let (second, hit) = recalled(|| load(text, &|_| true));
    assert!(hit, "the same program is recalled");
    assert_eq!(first, second);
    assert_eq!(second, Ok(Ok("Int(3)".to_string())));
    let (refused, _) = recalled(|| load(text, &|name| name != "length"));
    assert!(refused.unwrap_err().contains("length"));
}
