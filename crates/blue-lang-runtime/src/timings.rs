//! Wall time per pipeline stage, recorded only when a door asks for it.
//!
//! `blue run --timings` turns the recorder on for its thread, runs, and prints
//! [`report`] to stderr. Off, [`stage`] runs its closure and reads no clock.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use crate::alloc::Allocations;

/// One stage of a run, in the order the pipeline reaches it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    /// Reading the entry file.
    Read,
    /// The formatter, admitting the entry as canonical.
    Format,
    /// Building or forking the interpreter, stdlib included.
    Runtime,
    /// The name table the check stage resolves against.
    Names,
    /// Parsing the entry file.
    Parse,
    /// Loading, admitting and parsing every imported bidama.
    Resolve,
    /// Every rule of the check stage.
    Check,
    /// Lowering and type erasure.
    Erase,
    /// Expanding and compiling the program to the VM's bytecode.
    Compile,
    /// Evaluating the top-level forms.
    Eval,
    /// Calling `main`.
    Main,
}

impl Stage {
    /// Every stage, in pipeline order.
    pub const ALL: [Self; 11] = [
        Self::Read,
        Self::Format,
        Self::Runtime,
        Self::Names,
        Self::Parse,
        Self::Resolve,
        Self::Check,
        Self::Erase,
        Self::Compile,
        Self::Eval,
        Self::Main,
    ];

    /// The stage's name as `--timings` prints it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Format => "format",
            Self::Runtime => "runtime",
            Self::Names => "names",
            Self::Parse => "parse",
            Self::Resolve => "resolve",
            Self::Check => "check",
            Self::Erase => "erase",
            Self::Compile => "compile",
            Self::Eval => "eval",
            Self::Main => "main",
        }
    }
}

thread_local! {
    static RECORD: RefCell<Option<Vec<(Stage, Duration)>>> = const { RefCell::new(None) };
    static NESTED: RefCell<Vec<Duration>> = const { RefCell::new(Vec::new()) };
    static EVALUATED: Cell<Option<Allocations>> = const { Cell::new(None) };
    static EVALUATING: Cell<bool> = const { Cell::new(false) };
    static STEPS: Cell<Option<u64>> = const { Cell::new(None) };
    static FUSED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static FOLDED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static COUNTED: RefCell<[usize; COUNTED_ROWS.len()]> = const { RefCell::new([0; COUNTED_ROWS.len()]) };
}

/// The rows a lever counts into the report, in the order the report prints
/// them: the lists erasure indexed ([`crate::member_index`]), the
/// string-append loops it built once ([`crate::builder`]), and the
/// idempotent requests retried after a transient failure ([`crate::net`]).
pub const COUNTED_ROWS: [&str; 8] = [
    "indexed",
    "built",
    "retried",
    "parallel",
    "workers",
    "batched",
    "saturated",
    "recalled",
];

/// Add `n` to the counted row `row` of this thread's report, when it
/// records; a name that is no row is ignored.
pub fn count(row: &str, n: usize) {
    if enabled() {
        if let Some(i) = COUNTED_ROWS.iter().position(|r| *r == row) {
            COUNTED.with(|c| c.borrow_mut()[i] += n);
        }
    }
}

/// Record the chains erasure fused ([`crate::fuse`]) for this thread's
/// report, when it records.
pub fn fused(chains: &[String]) {
    if enabled() {
        FUSED.with(|f| f.borrow_mut().extend(chains.iter().cloned()));
    }
}

/// Record the definitions whose calls erasure folded ([`crate::fold`]) for
/// this thread's report, when it records.
pub fn folded(calls: &[String]) {
    if enabled() {
        FOLDED.with(|f| f.borrow_mut().extend(calls.iter().cloned()));
    }
}

/// Record the lists erasure indexed for loop membership tests
/// ([`crate::member_index`]) for this thread's report, when it records.
pub fn indexed(lists: usize) {
    count("indexed", lists);
}

/// Record the string-append loops erasure built once ([`crate::builder`])
/// for this thread's report, when it records.
pub fn built(loops: usize) {
    count("built", loops);
}

/// The definitions whose calls were folded since [`enable`].
#[must_use]
pub fn folded_calls() -> Vec<String> {
    FOLDED.with(|f| f.borrow().clone())
}

/// The chains fused since [`enable`].
#[must_use]
pub fn fused_chains() -> Vec<String> {
    FUSED.with(|f| f.borrow().clone())
}

/// Start recording on this thread, dropping anything recorded before.
pub fn enable() {
    RECORD.with(|r| *r.borrow_mut() = Some(Vec::new()));
    NESTED.with(|n| n.borrow_mut().clear());
    EVALUATED.with(|e| e.set(None));
    EVALUATING.with(|e| e.set(false));
    STEPS.with(|s| s.set(None));
    FUSED.with(|f| f.borrow_mut().clear());
    FOLDED.with(|f| f.borrow_mut().clear());
    COUNTED.with(|c| *c.borrow_mut() = [0; COUNTED_ROWS.len()]);
}

/// Charge `spent` evaluation steps to this thread's report, when it records.
pub fn steps(spent: usize) {
    if enabled() {
        let spent = u64::try_from(spent).unwrap_or(u64::MAX);
        STEPS.with(|s| s.set(Some(s.get().unwrap_or(0).saturating_add(spent))));
    }
}

/// The evaluation steps charged since [`enable`], or `None` when none were.
#[must_use]
pub fn stepped() -> Option<u64> {
    STEPS.with(Cell::get).filter(|_| enabled())
}

/// What this thread allocated inside the eval and main stages since
/// [`enable`], or `None` when it does not record, reached neither stage, or
/// the binary does not count allocations.
#[must_use]
pub fn allocated() -> Option<Allocations> {
    EVALUATED.with(Cell::get).filter(|_| enabled())
}

fn charge_evaluation(spent: Allocations) {
    EVALUATED.with(|e| {
        let had = e.get().unwrap_or_default();
        e.set(Some(Allocations {
            count: had.count.saturating_add(spent.count),
            bytes: had.bytes.saturating_add(spent.bytes),
            freed: had.freed.saturating_add(spent.freed),
        }));
    });
}

fn evaluating<T>(f: impl FnOnce() -> T) -> T {
    let outer = EVALUATING.with(|e| e.replace(true));
    let before = if outer {
        None
    } else {
        crate::alloc::allocations()
    };
    let out = f();
    if let (Some(before), Some(now)) = (before, crate::alloc::allocations()) {
        charge_evaluation(now.since(before));
    }
    EVALUATING.with(|e| e.set(outer));
    out
}

/// Whether this thread records.
#[must_use]
pub fn enabled() -> bool {
    RECORD.with(|r| r.borrow().is_some())
}

static EVALUATED_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The wall time this process has spent evaluating programs (the `eval` and
/// `main` stages), counted whether or not recording is on: the fact a run
/// reads to decide whether its program is worth native code. A wasm32 build
/// has no clock to read (`Instant::now` traps there), so it counts nothing.
#[must_use]
pub fn evaluated() -> Duration {
    Duration::from_nanos(EVALUATED_NS.load(std::sync::atomic::Ordering::Relaxed))
}

fn counted<T>(stage: Stage, f: impl FnOnce() -> T) -> T {
    if cfg!(target_arch = "wasm32") || !matches!(stage, Stage::Eval | Stage::Main) {
        return f();
    }
    let start = Instant::now();
    let out = f();
    let ns = u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
    EVALUATED_NS.fetch_add(ns, std::sync::atomic::Ordering::Relaxed);
    out
}

/// Run `f`, charging its wall time to `stage` when recording is on. A stage
/// reached inside another is charged to itself and not to the outer one.
/// Evaluation is counted always ([`evaluated`]).
pub fn stage<T>(stage: Stage, f: impl FnOnce() -> T) -> T {
    if !enabled() {
        return counted(stage, f);
    }
    NESTED.with(|n| n.borrow_mut().push(Duration::ZERO));
    let start = Instant::now();
    let out = if matches!(stage, Stage::Eval | Stage::Main) {
        counted(stage, || evaluating(f))
    } else {
        f()
    };
    let spent = start.elapsed();
    let inner = NESTED.with(|n| {
        let mut n = n.borrow_mut();
        let inner = n.pop().unwrap_or_default();
        if let Some(outer) = n.last_mut() {
            *outer += spent;
        }
        inner
    });
    RECORD.with(|r| {
        if let Some(rows) = r.borrow_mut().as_mut() {
            rows.push((stage, spent.saturating_sub(inner)));
        }
    });
    out
}

/// Each stage's total so far, in pipeline order, stages never reached left out.
#[must_use]
pub fn totals() -> Vec<(Stage, Duration)> {
    RECORD.with(|r| {
        let r = r.borrow();
        let rows = r.as_deref().unwrap_or_default();
        Stage::ALL
            .iter()
            .filter_map(|s| {
                let mine: Vec<Duration> = rows
                    .iter()
                    .filter(|(t, _)| t == s)
                    .map(|(_, d)| *d)
                    .collect();
                (!mine.is_empty()).then(|| (*s, mine.iter().sum()))
            })
            .collect()
    })
}

/// The totals as an aligned table in milliseconds, with a total row.
#[must_use]
pub fn report() -> String {
    let rows = totals();
    let all: Duration = rows.iter().map(|(_, d)| *d).sum();
    let mut out = String::new();
    for (stage, d) in rows
        .iter()
        .map(|(s, d)| (s.name(), *d))
        .chain([("total", all)])
    {
        out.push_str(&format!("{stage:<8} {:>9.3} ms\n", d.as_secs_f64() * 1e3));
    }
    if let Some(n) = stepped() {
        out.push_str(&format!("steps    {n}\n"));
    }
    if let Some(a) = allocated() {
        out.push_str(&format!("allocs   {}\nbytes    {}\n", a.count, a.bytes));
    }
    let chains = fused_chains();
    if !chains.is_empty() {
        out.push_str(&format!("fused    {} {}\n", chains.len(), chains.join(" ")));
    }
    let calls = folded_calls();
    if !calls.is_empty() {
        out.push_str(&format!("folded   {} {}\n", calls.len(), calls.join(" ")));
    }
    let counted = COUNTED.with(|c| *c.borrow());
    for (row, n) in COUNTED_ROWS.iter().zip(counted) {
        if n > 0 {
            out.push_str(&format!("{row:<8} {n}\n"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_records_nothing() {
        RECORD.with(|r| *r.borrow_mut() = None);
        assert_eq!(stage(Stage::Parse, || 7), 7);
        assert!(totals().is_empty());
    }

    #[test]
    fn on_sums_each_stage_in_pipeline_order() {
        enable();
        stage(Stage::Eval, || std::thread::sleep(Duration::from_millis(2)));
        stage(Stage::Parse, || ());
        stage(Stage::Eval, || std::thread::sleep(Duration::from_millis(2)));
        let t = totals();
        assert_eq!(
            t.iter().map(|(s, _)| *s).collect::<Vec<_>>(),
            [Stage::Parse, Stage::Eval]
        );
        assert!(t[1].1 >= Duration::from_millis(4));
        assert!(report().lines().last().unwrap().starts_with("total"));
    }

    #[test]
    fn a_binary_that_does_not_count_reports_no_allocation_rows() {
        enable();
        stage(Stage::Eval, || ());
        assert_eq!(allocated(), None);
        assert!(!report().contains("allocs"), "{}", report());
    }

    #[test]
    fn steps_are_summed_since_enable_and_reported_after_total() {
        enable();
        assert_eq!(stepped(), None);
        stage(Stage::Eval, || ());
        steps(5);
        steps(7);
        assert_eq!(stepped(), Some(12));
        let r = report();
        assert_eq!(r.lines().last(), Some("steps    12"), "{r}");
        enable();
        assert_eq!(stepped(), None);
    }

    #[test]
    fn evaluation_allocations_sum_eval_and_main_and_skip_every_other_stage() {
        enable();
        charge_evaluation(Allocations {
            count: 2,
            bytes: 10,
            freed: 0,
        });
        charge_evaluation(Allocations {
            count: 3,
            bytes: 5,
            freed: 1,
        });
        assert_eq!(
            allocated(),
            Some(Allocations {
                count: 5,
                bytes: 15,
                freed: 1
            })
        );
        assert!(
            report().contains("allocs   5\nbytes    15\n"),
            "{}",
            report()
        );
        enable();
        stage(Stage::Parse, || ());
        assert_eq!(allocated(), None);
    }

    #[test]
    fn steps_charged_while_off_are_not_kept() {
        RECORD.with(|r| *r.borrow_mut() = None);
        steps(9);
        assert_eq!(stepped(), None);
    }

    #[test]
    fn a_nested_stage_is_charged_once() {
        enable();
        stage(Stage::Read, || {
            stage(Stage::Runtime, || {
                std::thread::sleep(Duration::from_millis(20))
            });
        });
        let t = totals();
        assert_eq!(t[1].0, Stage::Runtime);
        assert!(t[0].1 < Duration::from_millis(10), "{t:?}");
    }
}
