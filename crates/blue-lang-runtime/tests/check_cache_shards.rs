use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use blue_lang_runtime::check_cache::{self, CheckStore};
use blue_lang_runtime::def_hash::DefHash;
use blue_lang_runtime::pipeline;
use blue_lang_runtime::uses::{Entry, NoLoader};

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

#[test]
fn a_large_file_spreads_its_check_results_over_buckets_of_bounded_size() {
    let _ = check_cache::install(&*STORE, [5; 32]);
    let defs = 5000;
    let mut text: String = (0..defs)
        .map(|i| format!("def f{i}(x)\n  x + {i}\nend\n\n"))
        .collect();
    text.push_str("def main()\n  f0(1)\nend\n");
    let entry = Entry {
        path: None,
        text: &text,
    };
    pipeline::compile(entry, &NoLoader, None, None).expect("compiles");
    let buckets = STORE.buckets.lock().unwrap();
    let sizes: Vec<usize> = buckets.values().map(HashMap::len).collect();
    let total: usize = sizes.iter().sum();
    let largest = sizes.iter().copied().max().unwrap_or(0);
    assert!(total >= 2 * defs, "the check cache kept {total} results");
    assert!(
        largest <= 3 * 2048,
        "one bucket holds {largest} of {total} results"
    );
}
