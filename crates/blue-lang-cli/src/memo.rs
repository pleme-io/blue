//! The call memo's doors: `blue run`, `blue test` and `blue profile` can
//! answer the calls of every definition `blue-lang-mondou` proves pure from
//! a table keyed by content (`blue_lang_mondou::recall`), in process and in
//! the store under `$XDG_CACHE_HOME/blue/memo`.
//!
//! The memo is off unless a program asks for it: keying every pure call by
//! its content costs more than it saves on most programs (an upload of a
//! mesh in cabine ran past 200 s with the planner, 21.6 s without, measured
//! 2026-12-20), so its rules R2, R8 and R14 are opt-in rows of the registry.
//! `BLUE_MEMO=plan` asks `blue run` to plan the memo itself: in process
//! for a pure definition that calls itself at two or more places (rule R2),
//! and through the store, shared roots included, for a program whose pure
//! definitions already have a stored result that cost [`COSTLY`] or more to
//! compute (rule R8, [`costly`]). `BLUE_MEMO` names a mode instead: `off` turns the memo off,
//! `process` keeps the table for the run only, `on` (or `store`) also reads
//! and writes the store. `--no-memo` on a command turns
//! it off again for that command. `blue test --coverage` and `blue trace`
//! always run without it: they report what the code does, and an answered
//! call does nothing. So does a run under an execution bound other than the
//! shipped one (`BlueConfig`'s `max_call_depth`, `max_steps`): an answered
//! call takes no steps and no depth, so it would let a run the bound refuses
//! finish. A store that cannot be opened (a read-only home, a build sandbox)
//! leaves the in-process table: the run is the same either way.

use std::sync::Arc;

use blue_lang_mondou::recall::{Plan, Policy, Recall, Report};
use blue_lang_mondou::store::{self, Store};
use blue_lang_runtime::observe::{CallObserver, Definitions};

pub(crate) const ENV: &str = "BLUE_MEMO";

/// How a run is memoized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Off,
    Process,
    Store,
}

impl Mode {
    /// `BLUE_MEMO`'s value read as a mode; `None` for a value it does not
    /// name, which leaves the memo off.
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "off" | "0" | "false" | "no" | "plan" => Some(Mode::Off),
            "process" => Some(Mode::Process),
            "on" | "1" | "true" | "yes" | "store" => Some(Mode::Store),
            _ => None,
        }
    }

    pub(crate) fn persist(self) -> bool {
        self == Mode::Store
    }

    pub(crate) fn of(no_memo: bool, env: Option<&str>, cfg: &crate::config::BlueConfig) -> Self {
        if no_memo || cfg.execution_bounds() != blue_lang_runtime::ExecutionBounds::DEFAULT {
            return Mode::Off;
        }
        env.and_then(Mode::parse).unwrap_or(Mode::Off)
    }
}

/// The mode this command runs in.
pub(crate) fn mode(no_memo: bool, cfg: &crate::config::BlueConfig) -> Mode {
    Mode::of(no_memo, std::env::var(ENV).ok().as_deref(), cfg)
}

/// `mode`, or off when a project's own bounds hold the run, as the
/// operator's do in [`Mode::of`]: an answered call skips the steps and bytes
/// a bound counts.
pub(crate) fn unless_bounded(
    mode: Mode,
    bounds: Option<blue_lang_runtime::ExecutionBounds>,
) -> Mode {
    if bounds.is_some() {
        Mode::Off
    } else {
        mode
    }
}

fn store() -> Option<Arc<Store>> {
    store::open_tier("memo").map(Arc::new)
}

/// A memo over a program about to run, wrapping `inner` when a tool already
/// watches it. `persist` opens the store as well as the in-process table.
pub(crate) fn over(
    persist: bool,
    definitions: &Arc<Definitions>,
    lowered: &[blue_lang_syntax::Spanned],
    erased: &[blue_lang_syntax::Spanned],
    inner: Option<Arc<dyn CallObserver>>,
) -> Arc<Recall> {
    let plan = Plan::of(definitions, lowered, erased);
    Arc::new(Recall::new(
        Arc::clone(definitions),
        plan,
        if persist { store() } else { None },
        inner,
        Policy::default(),
    ))
}

/// Whether the program asked the planner for the memo: `BLUE_MEMO=plan`.
pub(crate) fn planner_asked(env: Option<&str>) -> bool {
    env.is_some_and(|v| v.trim().eq_ignore_ascii_case("plan"))
}

/// Whether `blue run` plans the memo itself: the program asked for it
/// (`BLUE_MEMO=plan`, no `--no-memo`) and the shipped bounds hold.
pub(crate) fn planning(no_memo: bool, cfg: &crate::config::BlueConfig) -> bool {
    !no_memo
        && planner_asked(std::env::var(ENV).ok().as_deref())
        && cfg.execution_bounds() == blue_lang_runtime::ExecutionBounds::DEFAULT
}

/// The planner `blue run` offers the pipeline: an in-process memo over the
/// program when it can cache one of the entry file's definitions that repeat
/// their own calls, named by what the author wrote. A repeating definition in
/// a used package does not plan it: the memo takes the walker and keys every
/// pure call, which slowed a program that reads XML through deeta about
/// eightfold because deeta's YAML reader recurses.
pub(crate) fn planned(
    watched: &blue_lang_runtime::pipeline::Watched<'_>,
    repeating: &[(usize, String)],
) -> Option<blue_lang_runtime::pipeline::Planned> {
    if repeating.is_empty() {
        return None;
    }
    let recall = over(
        false,
        watched.definitions,
        watched.lowered,
        watched.erased,
        None,
    );
    let name = watched
        .definitions
        .iter()
        .enumerate()
        .find(|(i, d)| {
            if !d.entry {
                return false;
            }
            let mut held = Vec::new();
            if repeating.iter().any(|(top, _)| *top == d.top_level) {
                held.push("self_overlapping");
            }
            if matches!(recall.plan().target(*i), Some(Ok(_))) {
                held.push("pure");
            }
            blue_lang_runtime::kitei::fires("R2", &held)
        })
        .map(|(_, d)| d.name.clone())?;
    Some((
        recall,
        format!(
            "the memo answers `{name}`, a pure definition that calls itself at two or more places, so its repeated calls are lookups"
        ),
    ))
}

/// The least a stored result must have cost before [`costly`] plans the
/// store-backed memo by default: the run then takes the walker, so a hit must
/// save more than leaving the VM costs.
pub(crate) const COSTLY: std::time::Duration = std::time::Duration::from_millis(20);

struct Flushing {
    recall: Arc<Recall>,
    settles: Option<(Vec<u8>, Vec<blue_lang_runtime::def_hash::TreeHash>)>,
}

impl CallObserver for Flushing {
    fn enter(
        &self,
        call: &blue_lang_runtime::observe::Call<'_>,
        args: &[tatara_lisp_eval::Value],
    ) -> Option<tatara_lisp_eval::Value> {
        self.recall.enter(call, args)
    }

    fn leave(
        &self,
        call: &blue_lang_runtime::observe::Call<'_>,
        exit: blue_lang_runtime::observe::Exit<'_>,
    ) {
        self.recall.leave(call, exit);
    }
}

impl Drop for Flushing {
    fn drop(&mut self) {
        let _ = self.recall.flush();
        if let Some((text, hashes)) = &self.settles {
            if settles(hashes) {
                store::settle(text);
            }
        }
    }
}

thread_local! {
    static ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn settles(hashes: &[blue_lang_runtime::def_hash::TreeHash]) -> bool {
    let costly = Costly::open();
    hashes.iter().all(|h| costly.results(h) == 0)
}

struct Named {
    stored: bool,
    unstored: bool,
}

impl Named {
    fn for_run(slow: bool) -> Self {
        Self {
            stored: Self::fires(true, slow),
            unstored: Self::fires(false, slow),
        }
    }

    fn fires(stored: bool, slow: bool) -> bool {
        RULE_ASKS.with(|a| a.set(a.get() + 1));
        let held: &[&str] = match (stored, slow) {
            (true, _) => &["pure", "stored_costly"],
            (false, true) => &["pure", "slow_program"],
            (false, false) => &["pure"],
        };
        blue_lang_runtime::kitei::fires("R8", held) || blue_lang_runtime::kitei::fires("R14", held)
    }

    fn of(&self, stored: bool) -> bool {
        if stored {
            self.stored
        } else {
            self.unstored
        }
    }
}

thread_local! {
    static RULE_ASKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn store_holds_anything() -> bool {
    ASKED.with(|a| a.set(a.get() + 1));
    let local = store::cache_root()
        .is_some_and(|r| std::fs::read_dir(r.join("memo")).is_ok_and(|mut d| d.next().is_some()));
    local || store::shared_roots("memo").iter().any(|r| r.is_dir())
}

fn targets(
    watched: &blue_lang_runtime::pipeline::Watched<'_>,
) -> Vec<Option<blue_lang_runtime::def_hash::TreeHash>> {
    let planned = || {
        let plan = Plan::of(watched.definitions, watched.lowered, watched.erased);
        (0..watched.definitions.iter().count())
            .map(|i| match plan.target(i) {
                Some(Ok(hash)) => Some(*hash),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let Some(identity) = watched.identity else {
        return planned();
    };
    let kept = blue_lang_runtime::program_cache::derived(&identity, "memo targets", || {
        let mut out = Vec::new();
        for t in planned() {
            match t {
                Some(hash) => {
                    out.push(1);
                    out.extend_from_slice(&hash.0);
                }
                None => out.push(0),
            }
        }
        out
    });
    let mut read = Vec::new();
    let mut rest = kept.as_slice();
    while let Some((&tag, after)) = rest.split_first() {
        match (tag, after.split_first_chunk::<32>()) {
            (0, _) => {
                read.push(None);
                rest = after;
            }
            (1, Some((hash, after))) => {
                read.push(Some(blue_lang_runtime::def_hash::TreeHash(*hash)));
                rest = after;
            }
            _ => return planned(),
        }
    }
    if read.len() == watched.definitions.iter().count() {
        read
    } else {
        planned()
    }
}

/// The store-backed memo `blue run` plans by default (rule R8 of the default
/// cascade): when the store, or a shared root, already holds a result that
/// cost [`COSTLY`] or more for one of the program's pure definitions, the run
/// answers those calls from the store and adds what it computes; otherwise
/// `None`, and the run is as before.
pub(crate) fn costly(
    watched: &blue_lang_runtime::pipeline::Watched<'_>,
    slow: bool,
    entry: &[u8],
) -> Option<blue_lang_runtime::pipeline::Planned> {
    if !slow && !store_holds_anything() {
        return None;
    }
    let targets = targets(watched);
    let opened = store()?;
    let held = opened.held();
    let mut answered = false;
    let mut hashes = Vec::new();
    let named = Named::for_run(slow);
    let mut names: Vec<String> = watched
        .definitions
        .iter()
        .enumerate()
        .filter_map(|(i, d)| {
            let Some(Some(hash)) = targets.get(i) else {
                return None;
            };
            hashes.push(*hash);
            let bucket = blue_lang_runtime::def_hash::DefHash(hash.0);
            let stored = held.contains(&bucket.hex())
                && opened
                    .load(&bucket)
                    .entries
                    .values()
                    .any(|s| s.cost >= COSTLY);
            answered |= stored;
            named.of(stored).then(|| d.name.clone())
        })
        .collect();
    if names.is_empty() {
        return None;
    }
    names.sort();
    names.dedup();
    let recall = over(
        true,
        watched.definitions,
        watched.lowered,
        watched.erased,
        None,
    );
    Some((
        Arc::new(Flushing {
            recall,
            settles: (!answered).then(|| (entry.to_vec(), hashes)),
        }),
        if answered {
            format!(
                "the store answers `{}`, whose stored results cost {} ms or more to compute",
                names.join("`, `"),
                COSTLY.as_millis()
            )
        } else {
            format!(
                "the store records the results of `{}` with their cost: this program's last run took {} ms or more",
                names.join("`, `"),
                COSTLY.as_millis()
            )
        },
    ))
}

/// Mark the program at `file` slow when this run's evaluation took
/// [`COSTLY`] or more (rule R14), so the next run records its pure results
/// with their cost, and R8 answers the costly ones from then on. Unless the
/// program asked the planner for the memo (`BLUE_MEMO=plan`), nothing is
/// marked and nothing is written.
pub(crate) fn note_slow(file: &std::path::Path, took: std::time::Duration) -> bool {
    if took < COSTLY
        || !planner_asked(std::env::var(ENV).ok().as_deref())
        || blue_lang_runtime::kitei::switched_off("R14")
    {
        return false;
    }
    std::fs::read(file).is_ok_and(|text| store::mark_slow(&text))
}

/// The store R8 answers from, opened once for any number of questions.
pub(crate) struct Costly(Option<(Arc<Store>, std::collections::HashSet<String>)>);

impl Costly {
    pub(crate) fn open() -> Self {
        Costly(store_holds_anything().then(store).flatten().map(Self::over))
    }

    fn over(store: Arc<Store>) -> (Arc<Store>, std::collections::HashSet<String>) {
        let held = store.held();
        (store, held)
    }

    /// How many results the store holds for `hash` that cost [`COSTLY`] or
    /// more: what R8 answers from on the next run.
    pub(crate) fn results(&self, hash: &blue_lang_runtime::def_hash::TreeHash) -> usize {
        self.0.as_ref().map_or(0, |(s, held)| {
            let bucket = blue_lang_runtime::def_hash::DefHash(hash.0);
            if !held.contains(&bucket.hex()) {
                return 0;
            }
            s.load(&bucket)
                .entries
                .values()
                .filter(|e| e.cost >= COSTLY)
                .count()
        })
    }
}

/// Write the run's results to the store. A failure costs the next run its
/// hits, never this run its result, so it is not an error.
pub(crate) fn finish(recall: &Recall) {
    let _ = recall.flush();
}

#[allow(clippy::cast_precision_loss)]
fn ms(d: std::time::Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// The memo's part of `blue profile`, as text.
pub(crate) fn print(report: &Report) {
    let t = report.total();
    println!(
        "memo: {} hit(s) ({} from disk), {} miss(es), {} stored, {:.2} ms saved{}",
        t.hits + t.disk_hits,
        t.disk_hits,
        t.misses,
        t.stored,
        ms(t.saved),
        if report.damaged > 0 {
            format!(", {} damaged store entr(ies) ignored", report.damaged)
        } else {
            String::new()
        }
    );
    if report.rows.is_empty() {
        return;
    }
    println!(
        "  {:>8}  {:>8}  {:>8}  {:>8}  {:>10}  {:<32}",
        "hits", "disk", "misses", "stored", "saved ms", "function"
    );
    let mut rows: Vec<_> = report.rows.iter().collect();
    rows.sort_by(|a, b| {
        b.counts
            .saved
            .cmp(&a.counts.saved)
            .then_with(|| a.name.cmp(&b.name))
    });
    for r in rows {
        let c = &r.counts;
        println!(
            "  {:>8}  {:>8}  {:>8}  {:>8}  {:>10.2}  {:<32}{}",
            c.hits,
            c.disk_hits,
            c.misses,
            c.stored,
            ms(c.saved),
            r.name,
            if c.retired { "  (stopped looking)" } else { "" }
        );
    }
}

/// The memo's part of `blue profile --json`.
pub(crate) fn json(report: &Report) -> serde_json::Value {
    let t = report.total();
    serde_json::json!({
        "hits": t.hits,
        "disk_hits": t.disk_hits,
        "misses": t.misses,
        "stored": t.stored,
        "saved_ms": ms(t.saved),
        "damaged": report.damaged,
        "store": report.store,
        "functions": report.rows.iter().map(|r| serde_json::json!({
            "name": r.name,
            "hits": r.counts.hits,
            "disk_hits": r.counts.disk_hits,
            "misses": r.counts.misses,
            "stored": r.counts.stored,
            "saved_ms": ms(r.counts.saved),
            "retired": r.counts.retired,
        })).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BlueConfig;

    #[test]
    fn the_memo_asks_its_rules_once_per_run_however_many_definitions_it_names() {
        let before = RULE_ASKS.with(std::cell::Cell::get);
        let named = Named::for_run(false);
        let chosen: Vec<bool> = (0..1000).map(|i| named.of(i % 3 == 0)).collect();
        assert_eq!(RULE_ASKS.with(std::cell::Cell::get) - before, 2);
        for stored in [true, false] {
            for slow in [true, false] {
                assert_eq!(Named::for_run(slow).of(stored), Named::fires(stored, slow));
            }
        }
        assert_eq!(chosen[0], Named::fires(true, false));
        assert_eq!(chosen[1], Named::fires(false, false));
    }

    #[test]
    fn settling_asks_the_store_once_for_every_definition() {
        let hashes: Vec<blue_lang_runtime::def_hash::TreeHash> = (0..500u16)
            .map(|i| {
                let mut b = [0u8; 32];
                b[..2].copy_from_slice(&i.to_le_bytes());
                blue_lang_runtime::def_hash::TreeHash(b)
            })
            .collect();
        let before = ASKED.with(std::cell::Cell::get);
        let _ = settles(&hashes);
        assert_eq!(ASKED.with(std::cell::Cell::get) - before, 1);
    }

    #[test]
    fn a_store_reads_only_the_buckets_it_holds() {
        let root = std::env::temp_dir().join(format!("blue-costly-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Store::open(
            &root,
            store::Identity::from_parts(&[b"costly"]),
            store::DEFAULT_MAX_BYTES,
        )
        .expect("opens");
        let held = blue_lang_runtime::def_hash::DefHash([3; 32]);
        store
            .append(&held, &[([1; 32], COSTLY, b"v".to_vec())])
            .expect("writes");
        let costly = Costly(Some(Costly::over(Arc::new(store))));
        let before = store::loads();
        let answered: usize = (0..200u8)
            .map(|i| costly.results(&blue_lang_runtime::def_hash::TreeHash([i; 32])))
            .sum();
        assert_eq!(answered, 1);
        assert_eq!(store::loads() - before, 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_memo_is_off_unless_the_environment_turns_it_on() {
        let cfg = BlueConfig::default();
        assert_eq!(Mode::of(false, None, &cfg), Mode::Off);
        assert_eq!(Mode::of(false, Some("off"), &cfg), Mode::Off);
        assert_eq!(Mode::of(false, Some("maybe"), &cfg), Mode::Off);
        assert_eq!(Mode::of(false, Some("process"), &cfg), Mode::Process);
        assert_eq!(Mode::of(false, Some(" On "), &cfg), Mode::Store);
        assert_eq!(Mode::of(false, Some("store"), &cfg), Mode::Store);
    }

    #[test]
    fn no_memo_and_a_changed_bound_turn_it_off_whatever_the_environment_says() {
        let cfg = BlueConfig::default();
        assert_eq!(Mode::of(true, Some("on"), &cfg), Mode::Off);
        let bounded = BlueConfig {
            max_steps: Some(1_000),
            ..BlueConfig::default()
        };
        assert_eq!(Mode::of(false, Some("on"), &bounded), Mode::Off);
    }
}
