//! `blue check --fix` holds the copies of one finding at a time.
//!
//! Every copy it proves a fix on is a whole checked program. A pass that kept
//! them all until the last finding was judged grew by one program for each
//! proof, and a long file with many findings ran out of memory. The binary
//! counts live bytes, so the bound is measured and not timed.

use std::cell::Cell;
use std::path::Path;

use blue_lang_mondou::settle::{Limits, Ran, Site};
use blue_lang_pkg::load_path::LoadPath;
use blue_lang_runtime::alloc::{allocations, Counting};
use blue_lang_runtime::pipeline::{check_entry, Checked, Checking};
use blue_lang_runtime::uses::Entry;

#[global_allocator]
static ALLOC: Counting = Counting;

const TESTS: usize = 48;

/// The same program, with the first `faults` of its tests misspelled.
fn program(faults: usize) -> String {
    let test = |i: usize| {
        let word = if i < faults { "lengt" } else { "length" };
        format!("\ntest \"one {i}\"\n  assert {word}([{i}]) == 1\nend\n")
    };
    (0..TESTS).map(test).collect()
}

fn live() -> i64 {
    allocations().expect("this binary counts").retained()
}

struct Held {
    /// The bytes of one checked program.
    copy: i64,
    /// The most bytes the pass held past what it began with, read each time a
    /// copy is judged, and how often that was.
    most: i64,
    read: usize,
    settled: usize,
}

fn held(faults: usize) -> Held {
    let text = program(faults);
    let path = Path::new("one.b");
    let loader = LoadPath::for_entry(path);
    let entry = Entry {
        path: Some(path),
        text: &text,
    };
    let before = live();
    let checked = check_entry(entry, &loader, None, Checking::WithTests).expect("it reads");
    let copy = live() - before;
    let (most, read) = (Cell::new(0), Cell::new(0));
    let began = live();
    let tests = |c: &Checked, steps: usize| {
        most.set(most.get().max(live() - began));
        read.set(read.get() + 1);
        let (passed, failed) = blue_lang_test::shown_hostless(c, steps);
        Ran { passed, failed }
    };
    let site = Site {
        path: Some(path),
        loader: &loader,
        tests: Some(&tests),
        limits: Limits::default(),
        rules: &|_| {
            most.set(most.get().max(live() - began));
            read.set(read.get() + 1);
            0
        },
    };
    let pass = site
        .settle(&text, Some(&checked), None)
        .expect("the judge of fixes answers");
    Held {
        copy,
        most: most.get(),
        read: read.get(),
        settled: pass.applied.len() + pass.left.len(),
    }
}

/// What a finding leaves behind is its row of the answer, a small part of a
/// copy. A pass that keeps the copies holds one more for each finding.
#[test]
fn a_pass_holds_no_copy_of_a_finding_it_has_judged() {
    held(1);
    let (few, many) = (held(4), held(TESTS));
    assert_eq!((few.settled, many.settled), (4, TESTS));
    assert!(many.read >= TESTS, "read {} times", many.read);
    let each = (many.most - few.most) / i64::try_from(TESTS - 4).expect("a small number");
    let said = format!(
        "{} bytes for 4 findings, {} for {TESTS}: {each} more a finding, where a copy is {}",
        few.most, many.most, many.copy
    );
    println!("HELD {said}");
    assert!(each < many.copy / 4, "{said}");
}

/// A run of the tests gives its memory back: a pass runs them on many copies.
#[test]
fn a_run_of_the_tests_leaves_nothing_behind() {
    let text = program(0);
    let path = Path::new("one.b");
    let loader = LoadPath::for_entry(path);
    let entry = Entry {
        path: Some(path),
        text: &text,
    };
    let checked = check_entry(entry, &loader, None, Checking::WithTests).expect("it reads");
    let run = || drop(blue_lang_test::shown_hostless(&checked, 2_000_000));
    run();
    let began = live();
    (0..20).for_each(|_| run());
    let each = (live() - began) / 20;
    println!("KEPT {each} bytes by each run");
    assert!(each < 10_000, "each run keeps {each} bytes");
}
