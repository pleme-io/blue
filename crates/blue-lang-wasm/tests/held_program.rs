use std::path::PathBuf;
use std::process::Command;

mod harness;
use harness::build_wasm;

#[test]
fn an_open_program_answers_many_texts_in_an_engine() {
    let driver = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("host/held.mjs");
    let out = Command::new("node")
        .arg(&driver)
        .arg(build_wasm())
        .output()
        .expect("spawn node, the engine under test");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && stdout.contains("ALL HELD CASES PASSED"),
        "every held case must pass:\n{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
