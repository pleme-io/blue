#![cfg(feature = "heapless")]

#[path = "support/door.rs"]
mod door;

use door::run;

const SCALARS: &str = "def gcd(a, b)\n  if b == 0\n    a\n  else\n    gcd(b, a % b)\n  end\nend\n\ndef small?(a)\n  if a.nil?\n    nil\n  else\n    abs(a) < 10\n  end\nend\n\ndef main()\n  write_stdout(to_s([gcd(1071, 462), small?(-4), small?(nil), small?(99)]))\nend\n";

#[test]
fn the_heapless_door_answers_the_zone_natively_and_agrees_with_the_walker() {
    let native = run("scalars", SCALARS, "heapless");
    let walker = run("scalars", SCALARS, "walker");
    assert_eq!(native.code, Some(0), "{}", native.stderr);
    assert_eq!(native.stdout, walker.stdout);
    assert_eq!(native.stdout, "[21, true, nil, false]");
    assert_eq!(native.receipt["door"], "heapless", "{}", native.receipt);
    assert_eq!(native.receipt["answered"], 4, "{}", native.receipt);
    let zone = native.constructs();
    assert!(
        zone.contains(&"%root/gcd") && zone.contains(&"%root/small?"),
        "{zone:?}"
    );
    assert!(!zone.contains(&"%root/main"), "{zone:?}");
}

#[test]
fn recursion_past_the_native_depth_runs_on_the_walker_without_overflowing() {
    let src = "def count_down(n)\n  if n == 0\n    0\n  else\n    count_down(n - 1) + 1\n  end\nend\n\ndef main()\n  write_stdout(to_s(count_down(20_000)))\nend\n";
    let native = run("deep", src, "heapless");
    assert_eq!(native.code, Some(0), "{}", native.stderr);
    assert_eq!(native.stdout, "20000");
    assert_eq!(native.receipt["declined"], 1, "{}", native.receipt);
}

#[test]
fn an_overflow_declines_and_the_walker_raises_the_same_error() {
    let src = "def grow(n)\n  if n == 0\n    9_223_372_036_854_775_000\n  else\n    grow(n - 1) * 2\n  end\nend\n\ndef main()\n  write_stdout(to_s(grow(3)))\nend\n";
    let native = run("over", src, "heapless");
    let walker = run("over", src, "walker");
    assert_ne!(native.code, Some(0));
    assert_eq!(native.code, walker.code);
    assert_eq!(native.stdout, walker.stdout);
    assert!(
        native.stderr.contains("integer overflow in `*`"),
        "{}",
        native.stderr
    );
    assert_eq!(
        native.receipt["declined"].as_u64().map(|d| d >= 1),
        Some(true),
        "{}",
        native.receipt
    );
}

#[test]
fn a_program_that_does_not_lower_runs_on_the_walker_and_says_why() {
    let src = "def main()\n  x = begin\n    raise(:bad, \"no\")\n  rescue _e\n    1\n  end\n  write_stdout(to_s(x))\nend\n";
    let native = run("nolower", src, "heapless");
    assert_eq!(native.code, Some(0), "{}", native.stderr);
    assert_eq!(native.stdout, "1");
    assert_eq!(native.receipt["answered"], 0);
    assert!(
        native.receipt["why"]
            .as_str()
            .is_some_and(|w| w.contains("zone is empty")),
        "{}",
        native.receipt
    );
}

const TABLES: &str = "def fact_of(i)\n  t = [1, 1, 2, 6, 24, 120, 720]\n  t[i]\nend\n\ndef main()\n  write_stdout(to_s([fact_of(5), fact_of(9), fact_of(0 - 1), fact_of(0)]))\nend\n";

#[test]
fn a_frame_list_is_answered_natively_and_an_index_past_it_declines_to_the_walker() {
    let native = run("tables", TABLES, "heapless");
    let walker = run("tables", TABLES, "walker");
    assert_eq!(native.code, Some(0), "{}", native.stderr);
    assert_eq!(native.stdout, walker.stdout);
    assert_eq!(native.stdout, "[120, nil, nil, 1]");
    assert_eq!(native.receipt["answered"], 2, "{}", native.receipt);
    assert_eq!(native.receipt["declined"], 2, "{}", native.receipt);
    let zone = native.constructs();
    assert!(zone.contains(&"%root/fact_of"), "{zone:?}");
}
