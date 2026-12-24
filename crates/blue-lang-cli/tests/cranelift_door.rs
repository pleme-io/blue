#![cfg(feature = "heapless")]

#[path = "support/door.rs"]
mod door;

use door::{run, Ran};

fn agree(name: &str, src: &str) -> (Ran, Ran) {
    let native = run(name, src, "cranelift");
    let walker = run(name, src, "walker");
    assert_eq!(
        native.code, walker.code,
        "{}\n{}",
        native.stderr, walker.stderr
    );
    assert_eq!(native.stdout, walker.stdout);
    assert_eq!(native.stderr, walker.stderr);
    assert_eq!(native.receipt["door"], "cranelift", "{}", native.receipt);
    (native, walker)
}

const SHAPES: &str = "record point(x: Int, y: Int)\n\nunion shape = circle(r: Int) | rect(w: Int, h: Int)\n\ndef area(s)\n  case s\n  when circle(r)\n    3 * r * r\n  when rect(w, h)\n    w * h\n  end\nend\n\ndef gcd(a, b)\n  if b == 0\n    a\n  else\n    gcd(b, a % b)\n  end\nend\n\ndef describe(p)\n  m = {x: p.x, y: p.y, sum: p.x + p.y}\n  \"#{m[:x]},#{m[:y]} sums to #{m[:sum]}\"\nend\n\ndef main()\n  p = point(3, 4)\n  shapes = [circle(2), rect(3, 5)]\n  write_stdout(to_s([area(shapes[0]), area(shapes[1]), gcd(1071, 462), describe(p), point?(p), length(shapes)]))\nend\n";

#[test]
fn the_cranelift_door_answers_named_functions_and_agrees_with_the_walker() {
    let (native, _) = agree("shapes", SHAPES);
    assert_eq!(native.code, Some(0), "{}", native.stderr);
    assert_eq!(native.stdout, "[12, 15, 21, \"3,4 sums to 7\", true, 2]");
    let admitted = native.constructs();
    for f in ["%root/area", "%root/gcd", "%root/describe", "%root/main"] {
        assert!(admitted.contains(&f), "{f} in {admitted:?}");
    }
    assert_eq!(native.receipt["answered"], 8, "{}", native.receipt);
    assert_eq!(native.receipt["declined"], 0, "{}", native.receipt);
}

#[test]
fn an_error_raised_under_compiled_code_reads_as_the_walkers_and_its_effect_ran_once() {
    let src = "def ratio(x)\n  write_stdout(\"before \")\n  10 / x\nend\n\ndef main()\n  write_stdout(to_s(ratio(0)))\nend\n";
    let (native, _) = agree("ratio", src);
    assert_eq!(native.code, Some(1));
    assert_eq!(native.stdout, "before ");
    assert!(
        native.stderr.contains("division by zero"),
        "{}",
        native.stderr
    );
    assert!(native.stderr.contains("at ratio ("), "{}", native.stderr);
    assert_eq!(native.receipt["answered"], 2, "{}", native.receipt);
}

#[test]
fn a_raise_keeps_its_kind_message_and_options() {
    let src = "def check(n)\n  if n > 3\n    raise(:too_big, \"#{n} is past 3\", {data: n})\n  else\n    n\n  end\nend\n\ndef main()\n  write_stdout(to_s(check(2)))\n  write_stdout(to_s(check(7)))\nend\n";
    let (native, _) = agree("check", src);
    assert_eq!(native.code, Some(1));
    assert_eq!(native.stdout, "2");
    assert!(
        native.stderr.contains("too_big: 7 is past 3"),
        "{}",
        native.stderr
    );
}

#[test]
fn tail_recursion_past_the_native_depth_runs_on_the_walker_without_overflowing() {
    let src = "def count(n, acc)\n  if n == 0\n    acc\n  else\n    count(n - 1, acc + 1)\n  end\nend\n\ndef main()\n  write_stdout(to_s(count(100_000, 0)))\nend\n";
    let (native, _) = agree("count", src);
    assert_eq!(native.code, Some(0), "{}", native.stderr);
    assert_eq!(native.stdout, "100000");
    let declined = native.receipt["declined"].as_u64().unwrap_or(0);
    assert!(declined >= 1, "{}", native.receipt);
}

#[test]
fn a_function_that_makes_a_closure_runs_on_the_walker_and_the_rest_is_compiled() {
    let src = "def add(a, b)\n  a + b\nend\n\ndef main()\n  n = 3\n  write_stdout(to_s(map((x) -> add(x, n), [1, 2])))\nend\n";
    let (native, _) = agree("closure", src);
    assert_eq!(native.code, Some(0), "{}", native.stderr);
    assert_eq!(native.stdout, "[4, 5]");
    assert_eq!(native.receipt["answered"], 2, "{}", native.receipt);
    assert_eq!(native.receipt["declined"], 1, "{}", native.receipt);
}

#[test]
fn a_program_that_does_not_lower_runs_on_the_walker_and_says_why() {
    let src = "def main()\n  x = begin\n    raise(:bad, \"no\")\n  rescue _e\n    1\n  end\n  write_stdout(to_s(x))\nend\n";
    let (native, _) = agree("nolower", src);
    assert_eq!(native.code, Some(0), "{}", native.stderr);
    assert_eq!(native.receipt["answered"], 0);
    assert!(
        native.receipt["why"]
            .as_str()
            .is_some_and(|w| w.contains("the cranelift baseline is empty")),
        "{}",
        native.receipt
    );
}
