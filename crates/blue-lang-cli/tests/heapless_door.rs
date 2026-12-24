#![cfg(feature = "heapless")]

use std::path::PathBuf;
use std::process::Command;

fn blue() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_blue"));
    c.env_remove("BLUE_PATH")
        .env_remove("BLUE_DOOR")
        .env_remove("BLUE_NATIVE")
        .env_remove("BLUE_CACHE_SHARED")
        .env("BLUE_MEMO", "off");
    c
}

struct Ran {
    stdout: String,
    stderr: String,
    code: Option<i32>,
    receipt: serde_json::Value,
}

fn run(name: &str, src: &str, door: &str) -> Ran {
    let dir = std::env::temp_dir().join(format!(
        "blue-heapless-door-{name}-{door}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let program: PathBuf = dir.join(format!("{name}.b"));
    std::fs::write(&program, src).expect("write program");
    let receipt = dir.join("door.json");
    let out = blue()
        .args(["run", "--quiet", "--door", door, "--door-receipt"])
        .arg(&receipt)
        .arg(&program)
        .output()
        .expect("spawn blue run");
    let receipt = std::fs::read_to_string(&receipt)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(serde_json::Value::Null);
    Ran {
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        code: out.status.code(),
        receipt,
    }
}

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
    let zone: Vec<&str> = native.receipt["constructs"]
        .as_array()
        .expect("the zone is listed")
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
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
    let zone: Vec<&str> = native.receipt["constructs"]
        .as_array()
        .expect("the zone is listed")
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(zone.contains(&"%root/fact_of"), "{zone:?}");
}
