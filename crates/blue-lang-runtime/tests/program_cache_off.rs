use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};

use blue_lang_runtime::check_cache::{self, CheckStore};
use blue_lang_runtime::def_hash::DefHash;
use blue_lang_runtime::pipeline;
use blue_lang_runtime::program_cache;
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
            .extend(entries.iter().cloned());
    }
}

static STORE: LazyLock<Memory> = LazyLock::new(Memory::default);

#[derive(Default)]
struct Counting {
    parses: AtomicUsize,
}

impl Loader for Counting {
    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        match name {
            "pcoff" => Ok(vec![(
                "pcoff/pcoff.b".into(),
                "def twice(x)\n  x * 2\nend\n".into(),
            )]),
            other => Err(format!("no bidama {other}")),
        }
    }

    fn parse(&self, src: &str) -> Result<Vec<tatara_lisp::Spanned>, blue_lang_syntax::ParseError> {
        self.parses.fetch_add(1, Ordering::SeqCst);
        blue_lang_syntax::parse_program_tree(src)
    }
}

const ENTRY: &str = "use(\"pcoff\", [:twice])\n\ndef main()\n  twice(21)\nend\n";

fn parsed(loader: &Counting) -> usize {
    let before = loader.parses.load(Ordering::SeqCst);
    let entry = Entry {
        path: Some(std::path::Path::new("/nowhere/main.b")),
        text: ENTRY,
    };
    let compiled = pipeline::compile(entry, loader, None, None).expect("compiles");
    assert_eq!(compiled.erased.len(), compiled.program.forms().len());
    loader.parses.load(Ordering::SeqCst) - before
}

#[test]
fn off_or_storeless_parses_every_run_and_on_parses_once() {
    let loader = Counting::default();

    program_cache::install(true);
    assert!(check_cache::installed().is_none());
    assert!(parsed(&loader) > 0);
    assert!(
        parsed(&loader) > 0,
        "with no store installed a run was recalled"
    );

    assert!(check_cache::install(&*STORE, [5; 32]));
    program_cache::install(false);
    assert!(parsed(&loader) > 0);
    assert!(
        parsed(&loader) > 0,
        "BLUE_PROGRAM_CACHE=off recalled a program"
    );
    let text = "def off_text()\n  1\nend\n";
    program_cache::mark_canonical(text);
    assert!(
        !program_cache::known_canonical(text),
        "off kept a canonical text"
    );

    program_cache::install(true);
    assert!(
        parsed(&loader) > 0,
        "the first run on found a program off kept"
    );
    assert_eq!(parsed(&loader), 0, "the second run on parsed again");

    program_cache::install(false);
    assert!(parsed(&loader) > 0, "off after on recalled a program");
}
