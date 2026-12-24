#![cfg(feature = "heapless")]

#[path = "support/door.rs"]
mod door;

use door::{run, run_with, Ran};

const DOORS: [&str; 2] = ["cranelift", "llvm"];

fn each(body: impl Fn(&str)) {
    assert!(
        std::env::var_os("BLUE_LIBLLVM").is_some(),
        "BLUE_LIBLLVM names no libLLVM, so the llvm door would only decline"
    );
    for door in DOORS {
        body(door);
    }
}

fn agree(door: &str, name: &str, src: &str) -> (Ran, Ran) {
    let native = run(name, src, door);
    let walker = run(name, src, "walker");
    assert_eq!(
        native.code, walker.code,
        "{}\n{}",
        native.stderr, walker.stderr
    );
    assert_eq!(native.stdout, walker.stdout);
    assert_eq!(native.stderr, walker.stderr);
    assert_eq!(native.receipt["door"], door, "{}", native.receipt);
    (native, walker)
}

const SHAPES: &str = "record point(x: Int, y: Int)\n\nunion shape = circle(r: Int) | rect(w: Int, h: Int)\n\ndef area(s)\n  case s\n  when circle(r)\n    3 * r * r\n  when rect(w, h)\n    w * h\n  end\nend\n\ndef gcd(a, b)\n  if b == 0\n    a\n  else\n    gcd(b, a % b)\n  end\nend\n\ndef describe(p)\n  m = {x: p.x, y: p.y, sum: p.x + p.y}\n  \"#{m[:x]},#{m[:y]} sums to #{m[:sum]}\"\nend\n\ndef main()\n  p = point(3, 4)\n  shapes = [circle(2), rect(3, 5)]\n  write_stdout(to_s([area(shapes[0]), area(shapes[1]), gcd(1071, 462), describe(p), point?(p), length(shapes)]))\nend\n";

#[test]
fn each_baseline_door_answers_named_functions_and_agrees_with_the_walker() {
    each(|door| {
        let (native, _) = agree(door, "shapes", SHAPES);
        assert_eq!(native.code, Some(0), "{}", native.stderr);
        assert_eq!(native.stdout, "[12, 15, 21, \"3,4 sums to 7\", true, 2]");
        let admitted = native.constructs();
        for f in ["%root/area", "%root/gcd", "%root/describe", "%root/main"] {
            assert!(admitted.contains(&f), "{f} in {admitted:?}");
        }
        assert_eq!(native.receipt["answered"], 8, "{}", native.receipt);
        assert_eq!(native.receipt["declined"], 0, "{}", native.receipt);
    });
}

#[test]
fn an_error_raised_under_compiled_code_reads_as_the_walkers_and_its_effect_ran_once() {
    each(|door| {
        let src = "def ratio(x)\n  write_stdout(\"before \")\n  10 / x\nend\n\ndef main()\n  write_stdout(to_s(ratio(0)))\nend\n";
        let (native, _) = agree(door, "ratio", src);
        assert_eq!(native.code, Some(1));
        assert_eq!(native.stdout, "before ");
        assert!(
            native.stderr.contains("division by zero"),
            "{}",
            native.stderr
        );
        assert!(native.stderr.contains("at ratio ("), "{}", native.stderr);
        assert_eq!(native.receipt["answered"], 2, "{}", native.receipt);
    });
}

#[test]
fn a_raise_keeps_its_kind_message_and_options() {
    each(|door| {
        let src = "def check(n)\n  if n > 3\n    raise(:too_big, \"#{n} is past 3\", {data: n})\n  else\n    n\n  end\nend\n\ndef main()\n  write_stdout(to_s(check(2)))\n  write_stdout(to_s(check(7)))\nend\n";
        let (native, _) = agree(door, "check", src);
        assert_eq!(native.code, Some(1));
        assert_eq!(native.stdout, "2");
        assert!(
            native.stderr.contains("too_big: 7 is past 3"),
            "{}",
            native.stderr
        );
    });
}

#[test]
fn tail_recursion_past_the_native_depth_runs_on_the_walker_without_overflowing() {
    each(|door| {
        let src = "def count(n, acc)\n  if n == 0\n    acc\n  else\n    count(n - 1, acc + 1)\n  end\nend\n\ndef main()\n  write_stdout(to_s(count(100_000, 0)))\nend\n";
        let (native, _) = agree(door, "count", src);
        assert_eq!(native.code, Some(0), "{}", native.stderr);
        assert_eq!(native.stdout, "100000");
        let declined = native.receipt["declined"].as_u64().unwrap_or(0);
        assert!(declined >= 1, "{}", native.receipt);
    });
}

#[test]
fn a_function_that_makes_a_closure_runs_on_the_walker_and_the_rest_is_compiled() {
    each(|door| {
        let src = "def add(a, b)\n  a + b\nend\n\ndef main()\n  n = 3\n  write_stdout(to_s(map((x) -> add(x, n), [1, 2])))\nend\n";
        let (native, _) = agree(door, "closure", src);
        assert_eq!(native.code, Some(0), "{}", native.stderr);
        assert_eq!(native.stdout, "[4, 5]");
        assert_eq!(native.receipt["answered"], 2, "{}", native.receipt);
        assert_eq!(native.receipt["declined"], 1, "{}", native.receipt);
    });
}

#[test]
fn a_program_that_does_not_lower_runs_on_the_walker_and_says_why() {
    each(|door| {
        let src = "def main()\n  x = begin\n    raise(:bad, \"no\")\n  rescue _e\n    1\n  end\n  write_stdout(to_s(x))\nend\n";
        let (native, _) = agree(door, "nolower", src);
        assert_eq!(native.code, Some(0), "{}", native.stderr);
        assert_eq!(native.receipt["answered"], 0);
        assert!(
            native.receipt["why"]
                .as_str()
                .is_some_and(|w| w.contains(&format!("the {door} baseline is empty"))),
            "{}",
            native.receipt
        );
    });
}

#[test]
fn the_llvm_door_with_no_libllvm_declines_every_call_and_the_program_still_runs() {
    let absent = run_with("absent", SHAPES, "llvm", &["BLUE_LIBLLVM"], &[]);
    let walker = run("absent", SHAPES, "walker");
    assert_eq!(absent.code, Some(0), "{}", absent.stderr);
    assert_eq!(absent.stdout, walker.stdout);
    assert_eq!(absent.receipt["answered"], 0, "{}", absent.receipt);
    assert_eq!(absent.receipt["declined"], 8, "{}", absent.receipt);
    let declines = absent.receipt["declines"].to_string();
    assert!(
        declines.contains("libLLVM is absent: BLUE_LIBLLVM names no library"),
        "{declines}"
    );
}

#[test]
fn a_run_recorded_under_a_baseline_door_replays_to_the_same_receipt() {
    each(|door| {
        let src = "def stamp(n)\n  [n, now_ms > 0, random_bytes(4)]\nend\n\ndef main()\n  stamp(1)\nend\n";
        let dir = std::env::temp_dir().join(format!(
            "blue-baseline-replay-{door}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let receipts = dir.join("receipts");
        let recorded = run_with(
            &format!("replay-{door}"),
            src,
            door,
            &[],
            &["--receipts", receipts.to_str().expect("utf-8"), "--record"],
        );
        assert_eq!(recorded.code, Some(0), "{}", recorded.stderr);
        assert_eq!(recorded.receipt["answered"], 2, "{}", recorded.receipt);
        let receipt = std::fs::read_dir(&receipts)
            .expect("receipts")
            .flatten()
            .map(|e| e.path())
            .find(|p| p.to_string_lossy().ends_with(".receipt.json"))
            .expect("a receipt");
        let replayed = std::process::Command::new(env!("CARGO_BIN_EXE_blue"))
            .arg("replay")
            .arg(&receipt)
            .env("BLUE_MEMO", "off")
            .output()
            .expect("spawn blue replay");
        let text = String::from_utf8_lossy(&replayed.stdout).into_owned()
            + &String::from_utf8_lossy(&replayed.stderr);
        assert_eq!(replayed.status.code(), Some(0), "{text}");
        assert!(text.contains("tape: 2 of 2 host answers read"), "{text}");
        assert!(
            text.contains("reproduced: the replayed run's receipt is the recorded run's"),
            "{text}"
        );
    });
}

#[test]
fn a_capability_the_run_withholds_is_refused_before_any_function_compiles() {
    each(|door| {
        let src = "def probe(p)\n  is_file?(p)\nend\n\ndef main()\n  probe(\"/\")\nend\n";
        let held = run_with(
            &format!("held-{door}"),
            src,
            door,
            &[],
            &["--allow", "none"],
        );
        assert_eq!(held.code, Some(1), "{}", held.stderr);
        assert!(
            held.stderr.contains(
                "`is_file?` reaches the host (filesystem), which this run does not allow"
            ),
            "{}",
            held.stderr
        );
        assert_eq!(held.receipt["answered"], 0, "{}", held.receipt);
    });
}

#[test]
fn a_builtin_passed_as_a_value_and_a_module_constant_run_natively_on_each_door() {
    each(|door| {
        let src = "LIMIT = 3\n\ndef shown(xs)\n  map(to_s, take(LIMIT, xs))\nend\n\ndef evens(xs)\n  filter(even?, xs)\nend\n\ndef main()\n  write_stdout(to_s([shown([1, 2, 3, 4]), evens([1, 2, 3, 4]), LIMIT]))\nend\n";
        let (native, _) = agree(door, "globals", src);
        assert_eq!(native.code, Some(0), "{}", native.stderr);
        assert_eq!(native.stdout, "[[\"1\", \"2\", \"3\"], [2, 4], 3]");
        let admitted = native.constructs();
        for f in ["%root/shown", "%root/evens", "%root/main"] {
            assert!(admitted.contains(&f), "{f} in {admitted:?}");
        }
        assert_eq!(native.receipt["declined"], 0, "{}", native.receipt);
    });
}
