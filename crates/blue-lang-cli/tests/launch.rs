use std::path::PathBuf;
use std::process::Command;

fn installed(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("blue-launch-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("bin")).expect("bin");
    std::fs::create_dir_all(root.join("share/blue")).expect("share");
    std::fs::copy(env!("CARGO_BIN_EXE_blue"), root.join("bin/blue")).expect("copy blue");
    std::fs::write(
        root.join("share/blue/launch"),
        "suffix\tBLUE_LAUNCH_PROBE\t:\t/from/launch\n",
    )
    .expect("launch file");
    std::fs::write(
        root.join("probe.b"),
        "def main()\n  write_stdout(getenv(\"BLUE_LAUNCH_PROBE\", \"unset\"))\nend\n",
    )
    .expect("probe");
    root
}

fn probe(root: &PathBuf, env: &[(&str, &str)]) -> String {
    let mut c = Command::new(root.join("bin/blue"));
    c.env_remove("BLUE_LAUNCH_PROBE")
        .env_remove("BLUE_LAUNCH")
        .env_remove("BLUE_PATH")
        .env_remove("BLUE_DIST")
        .env("BLUE_TRACE_DIR", "")
        .args(["run", "--quiet", "--allow", "environment"])
        .arg(root.join("probe.b"));
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c.output().expect("blue runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn an_installed_blue_reads_its_launch_file_in_one_process() {
    let root = installed("reads");
    assert_eq!(probe(&root, &[]), "/from/launch");
    assert_eq!(
        probe(&root, &[("BLUE_LAUNCH_PROBE", "/mine")]),
        "/mine:/from/launch"
    );
    assert_eq!(probe(&root, &[("BLUE_LAUNCH", "off")]), "unset");
    let _ = std::fs::remove_dir_all(&root);
}
