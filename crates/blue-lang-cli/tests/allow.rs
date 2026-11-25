use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod support;

fn blue() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_blue"));
    c.env_remove("BLUE_PATH")
        .env_remove("BLUE_CONFIG")
        .env_remove("BLUE_TIER")
        .env_remove("BLUE_LANG");
    c
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("blue-allow-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir.canonicalize().expect("canonical scratch dir")
}

fn put(path: &Path, text: &str) {
    std::fs::write(path, text).expect("write fixture");
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

const READS: &str =
    "def main()\n  write_stdout(\"before\\n\")\n  write_stdout(read_file(first(argv)))\nend\n";

#[test]
fn without_allow_a_run_has_every_capability() {
    let dir = scratch("unrestricted");
    let file = dir.join("reads.b");
    put(&file, READS);
    put(&dir.join("data"), "data\n");
    let o = blue().arg(&file).arg(dir.join("data")).output().unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(out(&o), "before\ndata\n");
}

#[test]
fn allow_none_refuses_a_host_name_before_anything_runs() {
    let dir = scratch("none");
    let file = dir.join("reads.b");
    put(&file, READS);
    put(&dir.join("data"), "data\n");
    for args in [
        vec!["run", "--quiet", "--allow", "none"],
        vec!["--allow", "none"],
        vec!["--allow", "clock"],
    ] {
        let o = blue()
            .args(&args)
            .arg(&file)
            .arg(dir.join("data"))
            .output()
            .unwrap();
        assert!(!o.status.success(), "{args:?}: {}", out(&o));
        assert_eq!(out(&o), "", "{args:?}: nothing ran");
        assert!(
            err(&o).contains("`read_file` reaches the host (filesystem)")
                && err(&o).contains("--allow filesystem"),
            "{args:?}: {}",
            err(&o)
        );
    }
}

#[test]
fn allow_names_the_capability_the_run_may_use() {
    let dir = scratch("granted");
    let file = dir.join("reads.b");
    put(&file, READS);
    put(&dir.join("data"), "data\n");
    for grant in [
        &["--allow", "filesystem", "--allow", "environment"][..],
        &["--allow", "host"],
    ] {
        let o = blue()
            .args(grant)
            .arg(&file)
            .arg(dir.join("data"))
            .output()
            .unwrap();
        assert!(o.status.success(), "{grant:?}: {}", err(&o));
        assert_eq!(out(&o), "before\ndata\n");
    }
    let o = blue()
        .args(["--allow", "filesystem"])
        .arg(&file)
        .arg(dir.join("data"))
        .output()
        .unwrap();
    assert!(!o.status.success());
    assert!(
        err(&o).contains("`argv` reaches the host (environment)"),
        "{}",
        err(&o)
    );
}

#[test]
fn an_unknown_capability_is_refused_by_name() {
    let dir = scratch("unknown");
    let file = dir.join("reads.b");
    put(&file, READS);
    let o = blue()
        .args(["--allow", "disk"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(!o.status.success());
    assert!(err(&o).contains("--allow disk"), "{}", err(&o));
}

#[test]
fn a_host_name_reached_through_a_bidama_is_refused_where_it_is_called() {
    let dir = scratch("bidama");
    let file = dir.join("via.b");
    put(
        &file,
        "use(\"shisutemu\", [:read_or])\n\ndef main()\n  write_stdout(\"before\\n\")\n  write_stdout(read_or(\"/etc/hosts\", \"\"))\nend\n",
    );
    let o = blue()
        .args(["--allow", "none"])
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(77), "{}", out(&o));
    assert_eq!(out(&o), "before\n");
    assert!(
        err(&o).contains("capability breach: `is_file?` reaches the host (filesystem)"),
        "{}",
        err(&o)
    );
}

#[test]
fn no_rescue_swallows_a_breach() {
    let dir = scratch("rescue");
    for (name, body) in [
        (
            "inline",
            "  v = read_or(\"/etc/hosts\", \"\") rescue \"swallowed\"\n  write_stdout(v)\n",
        ),
        (
            "catch-all",
            "  v = begin\n    read_or(\"/etc/hosts\", \"\")\n  rescue _\n    \"swallowed\"\n  end\n  write_stdout(v)\n",
        ),
        (
            "ensure",
            "  v = begin\n    read_or(\"/etc/hosts\", \"\")\n  rescue e\n    \"swallowed #{e.message}\"\n  ensure\n    write_stdout(\"ensure ran\\n\")\n  end\n  write_stdout(v)\n",
        ),
    ] {
        let file = dir.join(format!("{name}.b"));
        put(
            &file,
            &format!(
                "use(\"shisutemu\", [:read_or])\n\ndef main()\n  write_stdout(\"before\\n\")\n{body}end\n"
            ),
        );
        let o = blue()
            .args(["--allow", "none"])
            .arg(&file)
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(77), "{name}: {}{}", out(&o), err(&o));
        assert_eq!(out(&o), "before\n", "{name}: nothing after the breach ran");
        assert!(err(&o).contains("capability breach"), "{name}: {}", err(&o));
        let granted = blue()
            .args(["--allow", "filesystem"])
            .arg(&file)
            .output()
            .unwrap();
        assert!(granted.status.success(), "{name}: {}", err(&granted));
        assert!(!out(&granted).contains("swallowed"), "{name}: {}", out(&granted));
    }
}

#[test]
fn a_breach_in_a_spawned_process_ends_it_and_its_monitor_sees_why() {
    let dir = scratch("spawned");
    let file = dir.join("spawns.b");
    put(
        &file,
        "use(\"shisutemu\", [:read_or])\n\ndef reader(parent)\n  send(parent, read_or(\"/etc/hosts\", \"\") rescue \"swallowed\")\nend\n\ndef main()\n  pid = spawn(reader, [self])\n  monitor(pid)\n  write_stdout(to_s(receive(:_, 5000)))\nend\n",
    );
    let o = blue()
        .args(["--allow", "none"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains(":down"), "{}", out(&o));
    assert!(
        out(&o).contains(":fatal") && out(&o).contains("capability-breach"),
        "{}",
        out(&o)
    );
    assert!(!out(&o).contains("swallowed"), "{}", out(&o));
    let o = blue()
        .args(["--allow", "filesystem"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert!(!out(&o).contains(":fatal"), "{}", out(&o));
}

#[cfg(unix)]
#[test]
fn a_shebang_states_the_capabilities_of_its_script() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("shebang");
    let script = dir.join("tool");
    put(
        &script,
        "#!/usr/bin/env -S blue --allow none\nwrite_stdout(\"#{read_file(\"/etc/hosts\")}\")\n",
    );
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let bin = Path::new(env!("CARGO_BIN_EXE_blue")).parent().unwrap();
    let path = std::env::join_paths(std::iter::once(bin.to_path_buf()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .unwrap();
    let o = support::run_fresh_script(|| {
        let mut c = Command::new(&script);
        c.env("PATH", &path)
            .env_remove("BLUE_PATH")
            .env_remove("BLUE_CONFIG")
            .env_remove("BLUE_TIER");
        c
    });
    assert!(!o.status.success(), "{}", out(&o));
    assert!(
        err(&o).contains("`read_file` reaches the host"),
        "{}",
        err(&o)
    );
}

#[cfg(unix)]
fn every_door(script: &Path, data: &Path, ambient: bool) -> Vec<(&'static str, Output)> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let bin = Path::new(env!("CARGO_BIN_EXE_blue")).parent().unwrap();
    let path = std::env::join_paths(std::iter::once(bin.to_path_buf()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .unwrap();
    let held = |mut c: Command| {
        c.env("PATH", &path)
            .env_remove("BLUE_PATH")
            .env_remove("BLUE_CONFIG")
            .env_remove("BLUE_TIER")
            .env_remove("BLUE_LANG")
            .env_remove("BLUE_SCRIPTS");
        if ambient {
            c.env("BLUE_SCRIPTS", "ambient");
        }
        c
    };
    let doors: [(&'static str, &[&str]); 3] = [
        ("blue FILE", &[]),
        ("blue run FILE", &["run"]),
        ("blue run --quiet FILE --", &["run", "--quiet"]),
    ];
    let mut out: Vec<(&'static str, Output)> = doors
        .into_iter()
        .map(|(door, before)| {
            let mut c = held(Command::new(env!("CARGO_BIN_EXE_blue")));
            c.args(before).arg(script);
            if !before.is_empty() {
                c.arg("--");
            }
            (door, c.arg(data).output().unwrap())
        })
        .collect();
    out.push((
        "./FILE",
        support::run_fresh_script(|| {
            let mut c = held(Command::new(script));
            c.arg(data);
            c
        }),
    ));
    out
}

#[cfg(unix)]
#[test]
fn a_script_is_held_to_its_line_one_on_every_door_and_ambient_is_the_off_switch() {
    let dir = scratch("line-one");
    let data = dir.join("data");
    put(&data, "data\n");
    let script = dir.join("reads.b");
    put(
        &script,
        "#!/usr/bin/env -S blue --allow environment\ndef main()\n  write_stdout(read_file(first(argv)))\nend\n",
    );
    for (door, o) in every_door(&script, &data, false) {
        assert!(!o.status.success(), "{door}: {}", out(&o));
        assert!(
            err(&o).contains(
                "`read_file` reaches the host (filesystem), which its line 1 does not allow; add `--allow filesystem` to line 1 to grant it"
            ),
            "{door}: {}",
            err(&o)
        );
        assert!(!out(&o).contains("data"), "{door}: {}", out(&o));
    }
    for (door, o) in every_door(&script, &data, true) {
        if door == "./FILE" {
            assert!(!o.status.success(), "{door}: {}", out(&o));
            assert!(
                err(&o).contains("`read_file` reaches the host"),
                "{door}: {}",
                err(&o)
            );
        } else {
            assert!(o.status.success(), "{door}: {}", err(&o));
            assert!(out(&o).contains("data"), "{door}: {}", out(&o));
        }
    }
}

#[cfg(unix)]
#[test]
fn a_declared_script_is_never_looser_than_an_undeclared_one() {
    let dir = scratch("declared-none");
    let data = dir.join("data");
    put(&data, "data\n");
    for shebang in [
        "#!/usr/bin/env -S blue --allow none",
        "#!/usr/bin/env -S blue",
    ] {
        let script = dir.join("home.b");
        put(
            &script,
            &format!("{shebang}\ndef main()\n  write_stdout(getenv(\"HOME\"))\nend\n"),
        );
        for (door, o) in every_door(&script, &data, false) {
            assert!(!o.status.success(), "{shebang} {door}: {}", out(&o));
            assert!(
                err(&o).contains("`getenv` reaches the host (environment)"),
                "{shebang} {door}: {}",
                err(&o)
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn a_line_one_blue_cannot_read_is_refused_alike_on_every_door() {
    let dir = scratch("unreadable");
    let data = dir.join("data");
    put(&data, "data\n");
    let script = dir.join("disk.b");
    put(
        &script,
        "#!/usr/bin/env -S blue --allow disk\ndef main()\n  write_stdout(\"ran\")\nend\n",
    );
    for (door, o) in every_door(&script, &data, false) {
        assert!(!o.status.success(), "{door}: {}", out(&o));
        assert!(!out(&o).contains("ran"), "{door}: {}", out(&o));
        assert!(
            err(&o).contains("--allow disk: the host capabilities are host, none, process"),
            "{door}: {}",
            err(&o)
        );
    }
}

#[cfg(unix)]
#[test]
fn a_line_one_word_blue_cannot_spell_is_refused_on_every_door_and_kept_as_written() {
    let dir = scratch("unspellable");
    let data = dir.join("data");
    put(&data, "data\n");
    for words in ["--allow :", "--allow=:", "--allow ,", "--allow --quiet"] {
        let script = dir.join("odd.b");
        let written =
            format!("#!/usr/bin/env -S blue {words}\ndef main()\n  write_stdout(\"ran\")\nend\n");
        put(&script, &written);
        for (door, o) in every_door(&script, &data, false) {
            assert!(!o.status.success(), "{words} {door}: {}", out(&o));
            assert!(!out(&o).contains("ran"), "{words} {door}: {}", out(&o));
            assert_eq!(
                std::fs::read_to_string(&script).unwrap(),
                written,
                "{words} {door}: {}",
                err(&o)
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn a_comment_on_line_one_ends_its_words_on_every_door_and_stays_as_written() {
    let dir = scratch("comment");
    let data = dir.join("data");
    put(&data, "data\n");
    let shebang = "#!/usr/bin/env -S blue --allow environment # reads  its argument";
    let echoes = dir.join("echoes.b");
    let echoed = format!("{shebang}\ndef main()\n  write_stdout(first(argv))\nend\n");
    put(&echoes, &echoed);
    for (door, o) in every_door(&echoes, &data, false) {
        assert!(o.status.success(), "{door}: {}", err(&o));
        assert!(
            out(&o).starts_with(&data.display().to_string()),
            "{door}: {}",
            out(&o)
        );
    }
    assert_eq!(std::fs::read_to_string(&echoes).unwrap(), echoed);
    let reads = dir.join("reads.b");
    let read = format!("{shebang}\ndef main()\n  write_stdout(read_file(first(argv)))\nend\n");
    put(&reads, &read);
    for (door, o) in every_door(&reads, &data, false) {
        assert!(!o.status.success(), "{door}: {}", out(&o));
        assert!(
            err(&o).contains(
                "`read_file` reaches the host (filesystem), which its line 1 does not allow; add `--allow filesystem` to line 1 to grant it"
            ),
            "{door}: {}",
            err(&o)
        );
    }
    assert_eq!(std::fs::read_to_string(&reads).unwrap(), read);
    let o = blue()
        .args(["fmt", "--check"])
        .arg(&echoes)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
}

#[test]
fn the_flag_only_narrows_what_line_one_grants_and_each_refusal_names_its_own_fix() {
    let dir = scratch("meet");
    let data = dir.join("data");
    put(&data, "data\n");
    let script = dir.join("reads.b");
    put(
        &script,
        &format!(
            "#!/usr/bin/env -S blue --allow filesystem --allow clock\ndef main()\n  write_stdout(read_file({:?}))\nend\n",
            data.display().to_string()
        ),
    );
    let o = blue()
        .env_remove("BLUE_SCRIPTS")
        .args(["--allow", "host"])
        .arg(&script)
        .arg(&data)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(out(&o), "data\n");
    let o = blue()
        .env_remove("BLUE_SCRIPTS")
        .args(["--allow", "clock"])
        .arg(&script)
        .arg(&data)
        .output()
        .unwrap();
    assert!(!o.status.success(), "{}", out(&o));
    assert!(
        err(&o).contains("which this run does not allow; pass --allow filesystem to grant it"),
        "{}",
        err(&o)
    );
    let held = dir.join("held.b");
    put(
        &held,
        "#!/usr/bin/env -S blue --allow environment\ndef main()\n  write_stdout(read_file(first(argv)))\nend\n",
    );
    let o = blue()
        .env_remove("BLUE_SCRIPTS")
        .args(["--allow", "host"])
        .arg(&held)
        .arg(&data)
        .output()
        .unwrap();
    assert!(!o.status.success(), "{}", out(&o));
    assert!(
        err(&o).contains("which its line 1 does not allow; add `--allow filesystem` to line 1"),
        "{}",
        err(&o)
    );
}

#[test]
fn every_allow_help_and_refusal_lists_every_host_capability_in_its_one_spelling() {
    let snake: Vec<String> = blue_lang_waku::Capability::host_effects()
        .into_iter()
        .map(|c| c.label().replace('-', "_"))
        .collect();
    let listed = format!("host, none, {}", snake.join(", "));
    for door in [
        &["run", "--help"][..],
        &["test", "--help"],
        &["eval", "--help"],
    ] {
        let o = blue().args(door).output().unwrap();
        let help = out(&o).split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(help.contains(&listed), "{door:?}: {help}");
    }
    let dir = scratch("listed");
    let file = dir.join("x.b");
    put(&file, "write_stdout(\"ran\")\n");
    let o = blue()
        .args(["run", "--allow", "disk"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(!out(&o).contains("ran"), "{}", out(&o));
    assert!(
        err(&o).contains(&format!("--allow disk: the host capabilities are {listed}")),
        "{}",
        err(&o)
    );
}
