#![cfg(feature = "heapless")]

#[path = "support/door.rs"]
mod door;

use door::{run, run_in, run_with, Ran};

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
fn a_function_that_does_not_lower_runs_on_the_walker_and_its_neighbour_runs_natively() {
    each(|door| {
        let src = "def double(n)\n  n * 2\nend\n\ndef main()\n  p = spawn(() -> 1, [])\n  write_stdout(to_s(double(21)))\nend\n";
        let (native, _) = agree(door, "nolower", src);
        assert_eq!(native.code, Some(0), "{}", native.stderr);
        assert_eq!(native.stdout, "42");
        assert_eq!(native.receipt["answered"], 1, "{}", native.receipt);
        let declines = native.receipt["declines"].to_string();
        assert!(
            declines.contains("%root/main has a refused path: the IR does not lower `spawn` yet"),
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

#[test]
fn a_rescue_catches_natively_and_binds_what_the_walker_binds() {
    each(|door| {
        let src = "def inner(n)\n  10 / n\nend\n\ndef safe(n)\n  begin\n    inner(n)\n  rescue e\n    e.message\n  end\nend\n\ndef kind(n)\n  begin\n    raise(:too_big, \"#{n} is past 3\")\n  rescue e\n    [e.kind, e.message]\n  end\nend\n\ndef twice(n)\n  begin\n    begin\n      10 / n\n    rescue e\n      20 / n\n    end\n  rescue f\n    -1\n  end\nend\n\ndef quiet(n)\n  (10 / n) rescue 0\nend\n\ndef main()\n  write_stdout(to_s([safe(0), safe(5), kind(7), twice(0), twice(2), quiet(0), quiet(5)]))\nend\n";
        let (native, walker) = agree(door, "rescue", src);
        assert_eq!(native.code, Some(0), "{}", native.stderr);
        assert_eq!(native.stdout, walker.stdout);
        assert!(
            native.stdout.contains("division by zero"),
            "{}",
            native.stdout
        );
        let admitted = native.constructs();
        for f in ["%root/safe", "%root/kind", "%root/twice", "%root/quiet"] {
            assert!(admitted.contains(&f), "{f} in {admitted:?}");
        }
        assert_eq!(native.receipt["declined"], 0, "{}", native.receipt);
    });
}

#[test]
fn an_effect_before_a_caught_error_runs_once_and_an_uncaught_one_still_leaves() {
    each(|door| {
        let src = "def step(n)\n  begin\n    write_stdout(\"before \")\n    10 / n\n  rescue e\n    write_stdout(\"handled \")\n    0\n  end\nend\n\ndef main()\n  write_stdout(to_s(step(0)))\n  write_stdout(to_s(10 / 0))\nend\n";
        let (native, _) = agree(door, "effects", src);
        assert_eq!(native.code, Some(1), "{}", native.stderr);
        assert_eq!(native.stdout, "before handled 0");
        assert!(
            native.stderr.contains("division by zero"),
            "{}",
            native.stderr
        );
    });
}

fn staged(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("blue-withheld-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dist = root.join("bidamas");
    let put = |p: std::path::PathBuf, text: &str| {
        std::fs::create_dir_all(p.parent().expect("a parent")).expect("mkdir");
        std::fs::write(p, text).expect("write");
    };
    put(
        dist.join("stampy/Bluefile"),
        "package(\"stampy\", \"0.1.0\")\n",
    );
    put(
        dist.join("stampy/stampy.b"),
        "def home()\n  getenv(\"BLUE_WITHHELD_PROBE\", \"unset\")\nend\n\ndef twice(n)\n  n * 2\nend\n",
    );
    let locked = std::process::Command::new(env!("CARGO_BIN_EXE_blue"))
        .env("BLUE_PATH", &dist)
        .arg("lock")
        .arg(dist.join("stampy"))
        .output()
        .expect("blue lock");
    assert!(
        locked.status.success(),
        "{}",
        String::from_utf8_lossy(&locked.stderr)
    );
    put(
        root.join("app/main.b"),
        "use(\"stampy\")\n\ndef main()\n  write_stdout(to_s(stampy::twice(21)))\n  write_stdout(stampy::home())\nend\n",
    );
    root
}

fn held_run(
    root: &std::path::Path,
    door: &str,
    allow: &str,
) -> (std::process::Output, serde_json::Value) {
    held_run_cached(root, door, allow, None)
}

fn held_run_cached(
    root: &std::path::Path,
    door: &str,
    allow: &str,
    cache: Option<&std::path::Path>,
) -> (std::process::Output, serde_json::Value) {
    let receipt = root.join(format!("door-{door}-{allow}.json"));
    let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_blue"));
    match cache {
        Some(dir) => cmd.env("BLUE_CODE_CACHE", dir),
        None => cmd.env_remove("BLUE_CODE_CACHE"),
    };
    let out = cmd
        .env("BLUE_PATH", root.join("bidamas"))
        .env("BLUE_WITHHELD_PROBE", "here")
        .env("BLUE_MEMO", "off")
        .env_remove("BLUE_DOOR")
        .args([
            "run",
            "--quiet",
            "--allow",
            allow,
            "--door",
            door,
            "--door-receipt",
        ])
        .arg(&receipt)
        .arg(root.join("app/main.b"))
        .output()
        .expect("blue run");
    let receipt = std::fs::read_to_string(&receipt)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(serde_json::Value::Null);
    (out, receipt)
}

#[test]
fn a_function_reaching_a_withheld_capability_is_never_compiled_and_a_granted_one_is() {
    each(|door| {
        let root = staged(door);
        let (out, receipt) = held_run(&root, door, "none");
        let stderr = String::from_utf8_lossy(&out.stderr);
        let (walker, _) = held_run(&root, "walker", "none");
        assert_ne!(out.status.code(), Some(0), "{stderr}");
        assert_eq!(out.status.code(), walker.status.code(), "{stderr}");
        assert_eq!(out.stdout, walker.stdout);
        assert_eq!(String::from_utf8_lossy(&out.stdout), "42", "{stderr}");
        assert!(
            stderr.contains("reaches the host (environment)"),
            "{stderr}"
        );
        let declines = receipt["declines"].to_string();
        assert!(
            declines.contains("reaches `getenv`, under environment, which this run withholds"),
            "{receipt}"
        );
        assert!(receipt["answered"].as_u64().unwrap_or(0) >= 2, "{receipt}");

        let (out, receipt) = held_run(&root, door, "environment");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{stderr}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), "42here", "{stderr}");
        assert_eq!(receipt["declined"], 0, "{receipt}");
        assert!(receipt["answered"].as_u64().unwrap_or(0) >= 3, "{receipt}");
        let _ = std::fs::remove_dir_all(root);
    });
}

fn objects(dir: &std::path::Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "o"))
                .map(|p| {
                    let name = p
                        .file_name()
                        .expect("a name")
                        .to_string_lossy()
                        .into_owned();
                    (name, std::fs::read(&p).expect("read object"))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn fresh_cache(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("blue-code-cache-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_stored_object_is_linked_by_a_later_run_and_a_damaged_one_is_emitted_again() {
    each(|door| {
        if door != "llvm" {
            return;
        }
        let cache = fresh_cache("linked");
        let walker = run("cached", SHAPES, "walker");
        let first = run_in(
            "cached",
            SHAPES,
            door,
            &[],
            &[("BLUE_CODE_CACHE", &cache)],
            &[],
        );
        assert_eq!(first.code, Some(0), "{}", first.stderr);
        assert_eq!(first.stdout, walker.stdout);
        let emitted = first.receipt["objects"]["emitted"]
            .as_u64()
            .expect("emitted");
        assert!(emitted >= 4, "{}", first.receipt);
        assert_eq!(first.receipt["objects"]["linked"], 0, "{}", first.receipt);
        let stored = objects(&cache);
        assert_eq!(stored.len() as u64, emitted, "{stored:?}");

        let second = run_in(
            "cached",
            SHAPES,
            door,
            &[],
            &[("BLUE_CODE_CACHE", &cache)],
            &[],
        );
        assert_eq!(second.code, Some(0), "{}", second.stderr);
        assert_eq!(second.stdout, walker.stdout);
        assert_eq!(
            second.receipt["objects"]["linked"], emitted,
            "{}",
            second.receipt
        );
        assert_eq!(
            second.receipt["objects"]["emitted"], 0,
            "{}",
            second.receipt
        );
        assert_eq!(second.receipt["answered"], first.receipt["answered"]);
        assert_eq!(second.receipt["declined"], 0, "{}", second.receipt);

        for (name, bytes) in &stored {
            let mut damaged = bytes.clone();
            let last = damaged.len() - 1;
            damaged[last] ^= 0xff;
            std::fs::write(cache.join(name), damaged).expect("damage");
        }
        let third = run_in(
            "cached",
            SHAPES,
            door,
            &[],
            &[("BLUE_CODE_CACHE", &cache)],
            &[],
        );
        assert_eq!(third.code, Some(0), "{}", third.stderr);
        assert_eq!(third.stdout, walker.stdout);
        assert_eq!(third.receipt["objects"]["linked"], 0, "{}", third.receipt);
        assert_eq!(
            third.receipt["objects"]["emitted"], emitted,
            "{}",
            third.receipt
        );
        assert_eq!(
            objects(&cache),
            stored,
            "LLVM emits the same bytes for the same key"
        );
    });
}

#[test]
fn an_object_stored_under_one_withheld_set_is_never_linked_under_another() {
    each(|door| {
        if door != "llvm" {
            return;
        }
        let root = staged("cache-key");
        let cache = fresh_cache("withheld");
        let (out, granted) = held_run_cached(&root, door, "environment", Some(&cache));
        assert_eq!(String::from_utf8_lossy(&out.stdout), "42here");
        assert_eq!(granted["objects"]["linked"], 0, "{granted}");
        let (_, again) = held_run_cached(&root, door, "environment", Some(&cache));
        assert_eq!(
            again["objects"]["linked"], granted["objects"]["emitted"],
            "{again}"
        );
        assert_eq!(again["objects"]["emitted"], 0, "{again}");
        let (out, withheld) = held_run_cached(&root, door, "none", Some(&cache));
        assert_eq!(String::from_utf8_lossy(&out.stdout), "42");
        assert_eq!(withheld["objects"]["linked"], 0, "{withheld}");
        assert!(
            withheld["objects"]["emitted"].as_u64().unwrap_or(0) >= 1,
            "{withheld}"
        );
    });
}

#[test]
fn the_native_door_takes_llvm_and_falls_back_to_cranelift_where_llvm_is_absent() {
    each(|_| {});
    let walker = run("dispatch", SHAPES, "walker");
    let both = run("dispatch", SHAPES, "native");
    assert_eq!(both.code, Some(0), "{}", both.stderr);
    assert_eq!(both.stdout, walker.stdout);
    assert_eq!(both.receipt["door"], "native", "{}", both.receipt);
    assert_eq!(both.receipt["answered"], 8, "{}", both.receipt);
    assert_eq!(both.receipt["declined"], 0, "{}", both.receipt);
    let cranelift_only = run_with("dispatch", SHAPES, "native", &["BLUE_LIBLLVM"], &[]);
    assert_eq!(cranelift_only.code, Some(0), "{}", cranelift_only.stderr);
    assert_eq!(cranelift_only.stdout, walker.stdout);
    assert_eq!(
        cranelift_only.receipt["answered"], 8,
        "{}",
        cranelift_only.receipt
    );
    assert_eq!(
        cranelift_only.receipt["declined"], 0,
        "{}",
        cranelift_only.receipt
    );
    let llvm_only = run_with("dispatch", SHAPES, "llvm", &["BLUE_LIBLLVM"], &[]);
    assert_eq!(llvm_only.receipt["declined"], 8, "{}", llvm_only.receipt);
}

#[test]
fn and_and_or_never_run_an_operand_the_walker_skips() {
    each(|door| {
        let src = "def tail_is_z(parts)\n  length(parts) == 1 or first(rest(parts)) == \"z\"\nend\n\ndef positive_head(xs)\n  length(xs) > 0 and first(xs) > 0\nend\n\ndef main()\n  write_stdout(to_s([tail_is_z([\"x\"]), tail_is_z([\"x\", \"z\"]), positive_head([]), positive_head([3])]))\nend\n";
        let (native, _) = agree(door, "shortcircuit", src);
        assert_eq!(native.code, Some(0), "{}", native.stderr);
        assert_eq!(native.stdout, "[true, true, false, true]");
        assert_eq!(native.receipt["declined"], 0, "{}", native.receipt);
        assert!(
            native.receipt["answered"].as_u64().unwrap_or(0) >= 5,
            "{}",
            native.receipt
        );
    });
}
