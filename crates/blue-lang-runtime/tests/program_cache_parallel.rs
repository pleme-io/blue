use std::collections::HashMap;
use std::sync::{Condvar, LazyLock, Mutex};
use std::time::Duration;

use blue_lang_runtime::check_cache::{self, CheckStore};
use blue_lang_runtime::def_hash::DefHash;
use blue_lang_runtime::pipeline;
use blue_lang_runtime::program_cache;
use blue_lang_runtime::timings;
use blue_lang_runtime::uses::Entry;

#[derive(Default)]
struct Loads {
    now: usize,
    most: usize,
}

#[derive(Default)]
struct Overlapping {
    buckets: Mutex<HashMap<DefHash, HashMap<[u8; 32], Vec<u8>>>>,
    loads: Mutex<Loads>,
    joined: Condvar,
}

impl CheckStore for Overlapping {
    fn load(&self, bucket: &DefHash) -> HashMap<[u8; 32], Vec<u8>> {
        let mut loads = self.loads.lock().unwrap();
        loads.now += 1;
        loads.most = loads.most.max(loads.now);
        self.joined.notify_all();
        let (mut loads, _) = self
            .joined
            .wait_timeout_while(loads, Duration::from_millis(200), |l| l.now < 2)
            .unwrap();
        loads.now -= 1;
        drop(loads);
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

static STORE: LazyLock<Overlapping> = LazyLock::new(Overlapping::default);

fn program(defs: usize) -> String {
    let mut text = String::new();
    for i in 0..defs {
        text.push_str(&format!(
            "def step{i}(x)\n  [x + {i}, x * 2, \"s{i}\", :k{i}]\nend\n\n"
        ));
    }
    text.push_str("def main()\n  step0(1)\nend\n");
    text
}

fn recalled(path: &std::path::Path, text: &str) -> bool {
    timings::enable();
    let lp = blue_lang_pkg::load_path::LoadPath::new([path.parent().unwrap().to_path_buf()]);
    pipeline::compile(
        Entry {
            path: Some(path),
            text,
        },
        &lp,
        None,
        None,
    )
    .expect("compiles");
    timings::report()
        .lines()
        .any(|l| l.split_whitespace().collect::<Vec<_>>() == ["recalled", "1"])
}

#[test]
fn a_recall_loads_the_parts_of_a_large_program_together() {
    let _ = check_cache::install(&*STORE, [9; 32]);
    program_cache::install(true);
    let dir = std::env::temp_dir().join(format!("blue-program-parallel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("big.b");
    let text = program(14000);
    std::fs::write(&path, &text).unwrap();

    assert!(!recalled(&path, &text));
    *STORE.loads.lock().unwrap() = Loads::default();
    assert!(recalled(&path, &text));
    let most = STORE.loads.lock().unwrap().most;
    assert!(
        most >= 2,
        "a recall loaded its parts one at a time (at most {most} at once)"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
