use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn blue() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_blue"));
    c.env_remove("BLUE_PATH")
        .env_remove("BLUE_CONFIG")
        .env_remove("BLUE_TIER")
        .env_remove("BLUE_MEMO")
        .env_remove("BLUE_DOOR")
        .env_remove("BLUE_WITNESS");
    c
}

fn dir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("blue-door-test-{name}"));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("scratch dir");
    p
}

fn write(dir: &Path, rel: &str, src: &str) -> PathBuf {
    let p = dir.join(rel);
    std::fs::write(&p, src).expect("write fixture");
    p
}

fn door_of(receipt: &Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(receipt).expect("the door receipt")).expect("door JSON")
}

fn run_with(file: &Path, receipt: &Path, env: Option<(&str, &str)>) -> Output {
    let mut c = blue();
    if let Some((k, v)) = env {
        c.env(k, v);
    }
    c.arg("run")
        .arg("--door-receipt")
        .arg(receipt)
        .arg(file)
        .output()
        .expect("spawn blue")
}

const AGREED: &str = "def fib(n)\n  if n < 2\n    n\n  else\n    fib(n - 1) + fib(n - 2)\n  end\nend\n\ndef main()\n  [fib(15), count([1, 2, 3]), \"#{fib(5)}\"]\nend\n";

const DISAGREEING: &str = "def main()\n  g = (x) -> x\n  g(1)\nend\n";

#[test]
fn a_program_of_agreed_constructs_runs_on_the_vm_with_the_walkers_output() {
    let d = dir("agreed");
    let file = write(&d, "agreed.b", AGREED);
    let auto = run_with(&file, &d.join("auto"), Some(("BLUE_MEMO", "off")));
    assert!(
        auto.status.success(),
        "{}",
        String::from_utf8_lossy(&auto.stderr)
    );
    let door = door_of(&d.join("auto"));
    assert_eq!(door["door"], "vm", "{door}");
    assert!(door["why"].as_str().unwrap().contains("agreed"), "{door}");
    let walker = run_with(&file, &d.join("walker"), Some(("BLUE_DOOR", "walker")));
    assert!(walker.status.success());
    assert_eq!(door_of(&d.join("walker"))["door"], "walker");
    assert_eq!(auto.stdout, walker.stdout);
    assert_eq!(String::from_utf8_lossy(&auto.stdout), "[610, 3, 5]\n");
}

#[test]
fn a_program_using_a_disagreeing_construct_falls_back_and_names_its_row() {
    let d = dir("disagreeing");
    let file = write(&d, "disagreeing.b", DISAGREEING);
    let out = run_with(&file, &d.join("r"), None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let door = door_of(&d.join("r"));
    assert_eq!(door["door"], "walker", "{door}");
    let why = door["why"].as_str().unwrap();
    assert!(why.contains("fn.arity") && why.contains("G19"), "{why}");
}

const CLOSURES: &str = "def main()\n  f = (x) -> x\n  write_stdout(\n    to_s(\n      [\n        [f] == [f],\n        f == f,\n        {k: f} == {k: f},\n        length(distinct([f, f])),\n        member?(f, [f]),\n        procedure?(f),\n        foreign?(f),\n        eq?(f, f)\n      ]\n    )\n  )\nend\n";

#[test]
fn a_closure_is_itself_on_every_door() {
    let d = dir("closures");
    let file = write(&d, "closures.b", CLOSURES);
    let mut outs = Vec::new();
    for (name, env) in [
        ("auto", None),
        ("walker", Some(("BLUE_DOOR", "walker"))),
        ("vm", Some(("BLUE_DOOR", "vm"))),
    ] {
        let out = run_with(&file, &d.join(name), env);
        assert!(
            out.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        outs.push((name, String::from_utf8_lossy(&out.stdout).into_owned()));
    }
    for (name, out) in &outs {
        assert_eq!(
            out, "[true, true, true, 1, true, true, false, true]nil\n",
            "{name}"
        );
    }
    let door = door_of(&d.join("auto"));
    assert_eq!(door["door"], "vm", "{door}");
}

#[test]
fn a_call_through_a_value_stays_on_the_walker_and_a_lambda_argument_takes_the_vm() {
    let d = dir("values");
    let through = write(&d, "through.b", "def f(a, b)\n  a\nend\n\ng = f\ng(1, 2)\n");
    let out = run_with(&through, &d.join("t"), None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(door_of(&d.join("t"))["why"]
        .as_str()
        .unwrap()
        .contains("fn.arity"));
    let lambda = write(&d, "lambda.b", "map((x) -> x * 2, [1, 2])\n");
    let out = run_with(&lambda, &d.join("l"), None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let door = door_of(&d.join("l"));
    assert_eq!(door["door"], "vm", "{door}");
}

#[test]
fn the_door_is_named_under_timings_and_the_memo_holds_it_to_the_walker() {
    let d = dir("timings");
    let file = write(&d, "agreed.b", AGREED);
    let out = blue()
        .env("BLUE_MEMO", "off")
        .arg("run")
        .arg("--timings")
        .arg(&file)
        .output()
        .expect("spawn");
    assert!(String::from_utf8_lossy(&out.stderr).contains("door     vm"));
    let out = blue()
        .env("BLUE_MEMO", "process")
        .arg("run")
        .arg("--door-receipt")
        .arg(d.join("m"))
        .arg(&file)
        .output()
        .expect("spawn");
    assert!(out.status.success());
    let door = door_of(&d.join("m"));
    assert_eq!(door["door"], "walker");
    assert!(door["why"].as_str().unwrap().contains("memo"));
}

#[test]
fn a_fault_on_the_vm_runs_again_on_the_walker_with_its_place_and_its_output_once() {
    let d = dir("fault");
    let file = write(
        &d,
        "fault.b",
        "def boom(n)\n  if n == 0\n    raise(:boom, \"at the bottom\")\n  else\n    boom(n - 1)\n  end\nend\n\nwrite_stdout(\"before\\n\")\nboom(3)\n",
    );
    let out = run_with(&file, &d.join("r"), None);
    assert!(!out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "before\n");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("fault.b:3:"), "{err}");
    let door = door_of(&d.join("r"));
    assert_eq!(door["door"], "walker", "{door}");
    assert!(
        door["why"].as_str().unwrap().contains("vm raised"),
        "{door}"
    );
}

#[test]
fn a_program_that_reaches_the_host_stays_on_the_walker() {
    let d = dir("host");
    let file = write(&d, "host.b", "length(getenv(\"HOME\") or \"\")\n");
    let out = run_with(&file, &d.join("r"), None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let door = door_of(&d.join("r"));
    assert_eq!(door["door"], "walker", "{door}");
    assert!(
        door["why"].as_str().unwrap().contains("host effect"),
        "{door}"
    );
}

const IMPURE_TREE: &str = "def noisy(n)\n  if n < 2\n    write_stdout(\"x\")\n    n\n  else\n    noisy(n - 1) + noisy(n - 2)\n  end\nend\n\nwrite_stdout(to_s(noisy(6)))\n";

const TAIL: &str = "def down(n, acc)\n  if n == 0\n    acc\n  else\n    down(n - 1, acc + n)\n  end\nend\n\nwrite_stdout(to_s(down(100, 0)))\n";

#[test]
fn a_pure_definition_that_repeats_its_own_calls_is_planned_onto_the_memo_when_asked() {
    let d = dir("planned");
    let file = write(&d, "planned.b", AGREED);
    let planned = run_with(&file, &d.join("planned"), Some(("BLUE_MEMO", "plan")));
    assert!(
        planned.status.success(),
        "{}",
        String::from_utf8_lossy(&planned.stderr)
    );
    let door = door_of(&d.join("planned"));
    assert_eq!(door["door"], "walker", "{door}");
    assert!(
        door["why"]
            .as_str()
            .unwrap()
            .contains("the memo answers `fib`"),
        "{door}"
    );
    let off = run_with(&file, &d.join("off"), Some(("BLUE_MEMO", "off")));
    assert_eq!(door_of(&d.join("off"))["door"], "vm");
    assert_eq!(planned.stdout, off.stdout);
}

#[test]
fn the_memo_is_off_until_a_program_asks_for_it() {
    let d = dir("unasked");
    let file = write(&d, "unasked.b", AGREED);
    let ran = run_with(&file, &d.join("unasked"), None);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let door = door_of(&d.join("unasked"));
    assert_eq!(door["door"], "vm", "{door}");
    assert!(
        !door["why"].as_str().unwrap_or("").contains("the memo"),
        "{door}"
    );
}

#[test]
fn an_effect_or_a_single_self_call_keeps_the_vm() {
    let d = dir("unplanned");
    for (name, src, out) in [
        ("impure", IMPURE_TREE, "xxxxxxxxxxxxx8nil\n"),
        ("tail", TAIL, "5050nil\n"),
    ] {
        let file = write(&d, &format!("{name}.b"), src);
        let ran = run_with(&file, &d.join(name), None);
        assert!(
            ran.status.success(),
            "{}",
            String::from_utf8_lossy(&ran.stderr)
        );
        let door = door_of(&d.join(name));
        assert_eq!(door["door"], "vm", "{name}: {door}");
        assert_eq!(String::from_utf8_lossy(&ran.stdout), out, "{name}");
    }
}

#[test]
fn a_repeating_definition_in_a_used_package_does_not_plan_the_memo() {
    let d = dir("imported");
    std::fs::create_dir_all(d.join("lib/rec")).expect("package dir");
    write(&d, "lib/rec/Bluefile", "package(\"rec\", \"0.1.0\")\n");
    write(
        &d,
        "lib/rec/rec.b",
        "def fib(n)\n  if n < 2\n    n\n  else\n    fib(n - 1) + fib(n - 2)\n  end\nend\n\ndef twice(n)\n  n * 2\nend\n",
    );
    let file = write(
        &d,
        "main.b",
        "use(\"rec\", [:twice])\n\ndef main()\n  twice(21)\nend\n",
    );
    let lib = d.join("lib");
    let ran = run_with(
        &file,
        &d.join("r"),
        Some(("BLUE_PATH", lib.to_str().unwrap())),
    );
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let door = door_of(&d.join("r"));
    assert_eq!(door["door"], "vm", "{door}");
}

const EVAL_LOCAL: &str = "def main()\n  q = quote\n    1 + 2\n  end\n  write_stdout(\"A \")\n  write_stdout(\"eval=#{eval(q)} \")\n  write_stdout(\"B#{line_break}\")\n  :finished\nend\n";

const OTHER_BYTES: &str = "def main()\n  q = quote\n    1 + 2\n  end\n  r = eval(q) rescue :vm\n  write_stdout(\"#{r}#{line_break}\")\n  eval(q)\nend\n";

const CHILD_THEN_RAISE: &str = "def main()\n  me = self\n\n  spawn(\n    fn()\n      write_stdout(\"child line#{line_break}\")\n      send(me, :done)\n    end\n  )\n\n  receive()\n  write_stdout(\"main got done#{line_break}\")\n  raise(:boom, \"main fails after the child wrote\")\nend\n";

fn the_vm_alone_raises(file: &Path, d: &Path) {
    let vm = run_with(file, &d.join("vm"), Some(("BLUE_DOOR", "vm")));
    assert!(
        !vm.status.success() && String::from_utf8_lossy(&vm.stderr).contains("unbound symbol `q`"),
        "the fixture needs a raise only the vm makes, and eval of a local no longer raises there: give it another construct the vm misses\n{}",
        String::from_utf8_lossy(&vm.stderr)
    );
}

#[test]
fn a_vm_raise_the_walker_does_not_make_ends_as_the_walker_ends() {
    let d = dir("vm-only-raise");
    let file = write(&d, "eval_local.b", EVAL_LOCAL);
    the_vm_alone_raises(&file, &d);
    let auto = run_with(&file, &d.join("auto"), None);
    let walker = run_with(&file, &d.join("walker"), Some(("BLUE_DOOR", "walker")));
    assert_eq!(
        String::from_utf8_lossy(&auto.stdout),
        "A eval=3 B\n:finished\n",
        "{}",
        String::from_utf8_lossy(&auto.stderr)
    );
    assert_eq!(auto.stdout, walker.stdout);
    assert_eq!(auto.stderr, walker.stderr);
    assert_eq!(auto.status.code(), walker.status.code());
    let why = door_of(&d.join("auto"))["why"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        why.contains("ended clean") && why.contains("unbound symbol"),
        "{why}"
    );
}

#[test]
fn a_vm_raise_after_bytes_the_walker_would_not_write_ends_with_door_divergence() {
    let d = dir("divergence");
    let file = write(&d, "other.b", OTHER_BYTES);
    the_vm_alone_raises(&file, &d);
    let auto = run_with(&file, &d.join("auto"), None);
    assert_eq!(auto.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&auto.stdout), "vm\n");
    let err = String::from_utf8_lossy(&auto.stderr);
    assert!(
        err.contains("door_divergence") && err.contains("--door walker"),
        "{err}"
    );
    let door = door_of(&d.join("auto"));
    assert!(
        door["why"].as_str().unwrap().contains("door_divergence"),
        "{door}"
    );
}

#[test]
fn a_vm_fault_writes_a_spawned_processs_output_once() {
    let d = dir("child-once");
    let file = write(&d, "child.b", CHILD_THEN_RAISE);
    let auto = run_with(&file, &d.join("auto"), None);
    assert!(!auto.status.success());
    assert_eq!(
        String::from_utf8_lossy(&auto.stdout),
        "child line\nmain got done\n"
    );
    let err = String::from_utf8_lossy(&auto.stderr);
    assert!(
        err.contains("child.b:") && err.contains("main fails after the child wrote"),
        "{err}"
    );
    let door = door_of(&d.join("auto"));
    assert!(
        door["why"].as_str().unwrap().contains("the same error"),
        "{door}"
    );
}

fn run_into_one_file(
    file: &Path,
    receipt: &Path,
    both: &Path,
    env: Option<(&str, &str)>,
) -> String {
    let out = std::fs::File::create(both).expect("the shared output file");
    let mut c = blue();
    if let Some((k, v)) = env {
        c.env(k, v);
    }
    let status = c
        .arg("run")
        .arg("--door-receipt")
        .arg(receipt)
        .arg(file)
        .stdout(out.try_clone().expect("a second handle"))
        .stderr(out)
        .status()
        .expect("spawn blue");
    assert!(status.success());
    String::from_utf8(std::fs::read(both).expect("the shared output")).expect("utf-8")
}

#[test]
fn an_empty_write_flushes_on_every_door_as_on_the_walker() {
    let d = dir("empty-flush");
    let file = write(
        &d,
        "flush.b",
        "def main()\n  display(\"a\")\n  write_stdout(\"\")\n  write_stderr(\"b\")\n  :done\nend\n",
    );
    let walker = run_into_one_file(
        &file,
        &d.join("w"),
        &d.join("w.out"),
        Some(("BLUE_DOOR", "walker")),
    );
    assert_eq!(walker, "\"a\"b:done\n");
    let auto = run_into_one_file(&file, &d.join("a"), &d.join("a.out"), None);
    assert_eq!(door_of(&d.join("a"))["door"], "vm");
    assert_eq!(auto, walker);
}
