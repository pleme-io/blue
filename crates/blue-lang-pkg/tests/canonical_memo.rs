use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex};

use blue_lang_check::evolution::{FormJudge, Layout};
use blue_lang_pkg::canonical::{admit_with, Policy, Refusal};
use blue_lang_runtime::check_cache::{self, CheckStore};
use blue_lang_runtime::def_hash::DefHash;
use blue_lang_runtime::program_cache;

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

fn judged(text: &str) -> Result<String, Refusal> {
    let policy = Policy {
        form: FormJudge::default(),
        layout: Layout::Judge,
    };
    admit_with(
        Path::new("/nowhere/entry.b"),
        text.to_string(),
        policy,
        true,
    )
}

#[test]
fn only_a_text_the_formatter_keeps_is_remembered_and_every_other_is_refused_each_time() {
    assert!(check_cache::install(&*STORE, [11; 32]));
    program_cache::install(true);

    let canonical = "def kept()\n  1\nend\n";
    assert!(!program_cache::known_canonical(canonical));
    assert_eq!(judged(canonical).ok().as_deref(), Some(canonical));
    assert!(program_cache::known_canonical(canonical));
    assert_eq!(judged(canonical).ok().as_deref(), Some(canonical));

    let bent = "def bent()\n      1\nend\n";
    for _ in 0..2 {
        assert!(
            matches!(judged(bent), Err(Refusal::NotFormatted { .. })),
            "a text the formatter changes was admitted"
        );
        assert!(!program_cache::known_canonical(bent));
    }
}
