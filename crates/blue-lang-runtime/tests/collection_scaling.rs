//! Building a collection in a `reduce` is linear, not quadratic (G7).
//!
//! blue overrides `append` and `cdr` (for its `[]`-not-nil semantics), so the
//! persistent `List` upstream is only reached if those overrides share
//! structure too; this gate reads the path a blue program actually takes.
//!
//! Measured with the release binary (blue at tatara-lisp 0.3.64 against 0.4),
//! reduce over 10k / 20k / 40k elements: `append(acc, [x])` 0.14 / 0.55 /
//! 2.49 s user -> 0.01 / 0.01 / 0.03 s; `assoc(acc, x, x)` 0.23 / 0.95 /
//! 3.98 s -> 0.01 / 0.03 / 0.07 s.
//!
//! Red run, recorded 2026-09-30: with blue's `append` restored to extending a
//! `Vec` with every operand's elements: `append scales as 15.9x for 4x the
//! elements` (5k 0.48 s, 20k 7.70 s in debug).

use blue_lang_runtime::alloc::{allocations, Counting};

#[global_allocator]
static ALLOC: Counting = Counting;

fn bytes(src: &str) -> u64 {
    let before = allocations().expect("this binary installs the counting allocator");
    blue_lang_runtime::run(src).expect("runs");
    allocations()
        .expect("this binary installs the counting allocator")
        .since(before)
        .bytes
}

#[test]
fn reduce_builds_lists_and_maps_in_linear_time() {
    let list = |n: usize| {
        format!("xs = reduce(fn(acc, x) append(acc, [x]) end, [], range({n}))\nlength(xs)")
    };
    let map = |n: usize| {
        format!("m = reduce(fn(acc, x) assoc(acc, x, x) end, {{}}, range({n}))\nget(m, 7)")
    };
    for (what, src) in [
        ("append", &list as &dyn Fn(usize) -> String),
        ("assoc", &map),
    ] {
        let floor = bytes(&src(0));
        let small = bytes(&src(5_000)).saturating_sub(floor);
        let large = bytes(&src(20_000)).saturating_sub(floor);
        assert!(small > 0, "{what}: building 5k elements allocated nothing");
        let ratio = large as f64 / small as f64;
        println!("{what}: 5k {small} B, 20k {large} B, ratio {ratio:.1}");
        assert!(
            ratio < 8.0,
            "{what} allocates {ratio:.1}x the bytes for 4x the elements"
        );
    }
}
