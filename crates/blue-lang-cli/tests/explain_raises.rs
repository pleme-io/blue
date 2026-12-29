//! BD.6 of docs/BLOOD.md: `blue explain --raises FILE` prints the error kinds
//! each definition can raise, its callees' and its bidamas' included, and
//! `--kind` keeps the definitions that can raise one.

use std::process::Command;

const SOURCE: &str = "use(\"retsu\", [:first])\n\ndef read(t)\n  if t == \"\"\n    raise(:empty, \"nothing\")\n  end\n  t\nend\n\ndef safe(t)\n  read(t)\nrescue :empty\n  nil\nend\n\ndef both(t)\n  first([read(t)])\nend\n";

fn raises(name: &str, more: &[&str]) -> String {
    let dir = std::env::temp_dir().join(format!("blue-raises-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let p = dir.join(name);
    std::fs::write(&p, SOURCE).expect("write");
    let out = Command::new(env!("CARGO_BIN_EXE_blue"))
        .env_remove("BLUE_PATH")
        .args(["explain", "--raises", p.to_str().expect("utf-8")])
        .args(more)
        .output()
        .expect("spawn");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("utf-8")
}

#[test]
fn a_callees_kinds_are_its_callers_until_a_rescue_takes_them() {
    let said = raises("all.b", &[]);
    assert!(said.contains("read  raises :empty\n"), "{said}");
    assert!(said.contains("safe  raises nothing of its own\n"), "{said}");
    assert!(said.contains("both  raises :empty"), "{said}");
}

#[test]
fn one_kind_names_the_definitions_that_can_raise_it() {
    let said = raises("one.b", &["--kind", "empty"]);
    assert!(said.contains("read "), "{said}");
    assert!(!said.contains("safe "), "{said}");
}
