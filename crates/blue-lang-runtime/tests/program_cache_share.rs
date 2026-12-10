use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

use blue_lang_runtime::check_cache::{self, CheckStore};
use blue_lang_runtime::def_hash::DefHash;
use blue_lang_runtime::pipeline;
use blue_lang_runtime::program_cache;
use blue_lang_runtime::timings;
use blue_lang_runtime::uses::Entry;

const SHARE: usize = 16 << 20;

#[derive(Default)]
struct Shared {
    buckets: Mutex<HashMap<DefHash, Vec<([u8; 32], Vec<u8>)>>>,
    offered: Mutex<usize>,
}

impl Shared {
    fn offered(&self) -> usize {
        *self.offered.lock().unwrap()
    }

    fn forget_largest(&self) -> usize {
        let mut buckets = self.buckets.lock().unwrap();
        let size = |e: &Vec<([u8; 32], Vec<u8>)>| e.iter().map(|(_, v)| v.len()).sum::<usize>();
        let Some(largest) = buckets.iter().max_by_key(|(_, e)| size(e)).map(|(b, _)| *b) else {
            return 0;
        };
        buckets.remove(&largest).map_or(0, |e| size(&e))
    }
}

impl CheckStore for Shared {
    fn load(&self, bucket: &DefHash) -> HashMap<[u8; 32], Vec<u8>> {
        self.buckets
            .lock()
            .unwrap()
            .get(bucket)
            .map(|e| e.iter().cloned().collect())
            .unwrap_or_default()
    }

    fn append(&self, bucket: &DefHash, entries: &[([u8; 32], Vec<u8>)]) {
        *self.offered.lock().unwrap() += entries.iter().map(|(_, v)| v.len()).sum::<usize>();
        let mut buckets = self.buckets.lock().unwrap();
        let held = buckets.entry(*bucket).or_default();
        let mut size: usize = held.iter().map(|(_, v)| v.len()).sum();
        for (k, v) in entries {
            if size + v.len() > SHARE {
                break;
            }
            size += v.len();
            held.push((*k, v.clone()));
        }
    }
}

static STORE: LazyLock<Shared> = LazyLock::new(Shared::default);

fn program(defs: usize) -> String {
    let mut text = String::new();
    let pad = "p".repeat(600);
    for i in 0..defs {
        text.push_str(&format!(
            "def step{i}(x)\n  [x + {i}, x * 2, \"s{i}{pad}\", :k{i}]\nend\n\n"
        ));
    }
    text.push_str("def main()\n  step0(1)\nend\n");
    text
}

fn compiled(path: &PathBuf, text: &str) -> (usize, bool) {
    timings::enable();
    let lp = blue_lang_pkg::load_path::LoadPath::new([path.parent().unwrap().to_path_buf()]);
    let out = pipeline::compile(
        Entry {
            path: Some(path),
            text,
        },
        &lp,
        None,
        None,
    )
    .expect("compiles");
    let hit = timings::report()
        .lines()
        .any(|l| l.split_whitespace().collect::<Vec<_>>() == ["recalled", "1"]);
    (out.erased.len(), hit)
}

#[test]
fn a_program_larger_than_one_buckets_share_is_recalled_and_a_lost_part_is_rewritten() {
    let _ = check_cache::install(&*STORE, [7; 32]);
    program_cache::install(true);
    let dir = std::env::temp_dir().join(format!("blue-program-share-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("big.b");
    let text = program(14000);
    std::fs::write(&path, &text).unwrap();

    let (cold, cold_hit) = compiled(&path, &text);
    assert!(
        STORE.offered() > SHARE,
        "the program's stored form fits one share, so this test proves nothing"
    );
    let (warm, warm_hit) = compiled(&path, &text);
    assert!(!cold_hit);
    assert!(
        warm_hit,
        "a program whose stored form is larger than one bucket may hold was not recalled"
    );
    assert_eq!(warm, cold);

    assert!(
        STORE.forget_largest() < SHARE,
        "no part is as large as a share"
    );
    let (_, lost) = compiled(&path, &text);
    let (_, again) = compiled(&path, &text);
    assert!(!lost, "a program with a lost part was recalled");
    assert!(again, "a lost part was not written again");
    let _ = std::fs::remove_dir_all(&dir);
}
