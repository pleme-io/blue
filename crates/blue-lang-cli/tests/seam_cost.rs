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

fn reported_and_measured(name: &str, body: &str) -> (Vec<String>, u64) {
    let dir = std::env::temp_dir().join(format!("blue-seam-cost-{name}-{}", std::process::id()));
    let receipts = dir.join("receipts");
    std::fs::create_dir_all(&receipts).expect("scratch dir");
    let program = dir.join(format!("{name}.b"));
    std::fs::write(&program, format!("def main()\n{body}\nend\n")).expect("write program");
    let report = blue()
        .arg("ir")
        .arg("--cost")
        .arg(&program)
        .output()
        .expect("blue ir");
    assert!(
        report.status.success(),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    let lines = String::from_utf8_lossy(&report.stdout)
        .lines()
        .map(str::to_string)
        .collect();
    let ran = blue()
        .args(["run", "--quiet", "--allow", "host", "--receipts"])
        .arg(&receipts)
        .arg(&program)
        .output()
        .expect("blue run");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let receipt = std::fs::read_dir(&receipts)
        .expect("receipts")
        .map(|e| e.expect("entry").path())
        .find(|p| p.to_string_lossy().ends_with(".receipt.json"))
        .expect("one receipt");
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(receipt).expect("read")).expect("json");
    let measured = json["frame"]["host_io"].as_u64().expect("host_io");
    std::fs::remove_dir_all(&dir).ok();
    (lines, measured)
}

#[test]
fn a_straight_line_program_crosses_exactly_where_the_report_says() {
    for (name, body) in [
        ("none", "  write_stdout(\"a\")"),
        ("one", "  sleep_ms(1)"),
        (
            "two",
            "  sleep_ms(1)\n  write_stdout(getenv(\"HOME\", \"x\"))",
        ),
        (
            "three",
            "  sleep_ms(1)\n  sleep_ms(1)\n  getenv(\"PATH\", \"\")",
        ),
    ] {
        let (report, measured) = reported_and_measured(name, body);
        assert_eq!(report.len() as u64, measured, "{name}: {report:?}");
    }
}

#[test]
fn each_reported_crossing_names_the_path_of_every_value() {
    let (report, _) = reported_and_measured("paths", "  sleep_ms(1)\n  getenv(\"HOME\", \"x\")");
    assert_eq!(
        report,
        vec![
            "%root/main → sleep_ms (host clock): [registers(1)] → sized".to_string(),
            "%root/main → getenv (host environment): [sized, sized] → sized".to_string(),
        ]
    );
}
