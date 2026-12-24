use std::path::PathBuf;
use std::process::Command;

fn blue() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_blue"));
    c.env_remove("BLUE_PATH")
        .env_remove("BLUE_DOOR")
        .env_remove("BLUE_NATIVE")
        .env_remove("BLUE_CACHE_SHARED")
        .env_remove("BLUE_CODE_CACHE")
        .env("BLUE_MEMO", "off");
    c
}

pub struct Ran {
    pub stdout: String,
    pub stderr: String,
    pub code: Option<i32>,
    pub receipt: serde_json::Value,
}

impl Ran {
    pub fn constructs(&self) -> Vec<&str> {
        self.receipt["constructs"]
            .as_array()
            .expect("the door lists what it admits")
            .iter()
            .filter_map(|v| v.as_str())
            .collect()
    }
}

pub fn run(name: &str, src: &str, door: &str) -> Ran {
    run_with(name, src, door, &[], &[])
}

pub fn run_with(name: &str, src: &str, door: &str, unset: &[&str], extra: &[&str]) -> Ran {
    run_in(name, src, door, unset, &[], extra)
}

pub fn run_in(
    name: &str,
    src: &str,
    door: &str,
    unset: &[&str],
    set: &[(&str, &std::path::Path)],
    extra: &[&str],
) -> Ran {
    let dir = std::env::temp_dir().join(format!("blue-native-door-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let program: PathBuf = dir.join(format!("{name}.b"));
    std::fs::write(&program, src).expect("write program");
    let receipt = dir.join(format!("door-{door}.json"));
    let mut cmd = blue();
    for v in unset {
        cmd.env_remove(v);
    }
    for (k, v) in set {
        cmd.env(k, v);
    }
    let out = cmd
        .args(["run", "--quiet", "--door", door, "--door-receipt"])
        .arg(&receipt)
        .args(extra)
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
