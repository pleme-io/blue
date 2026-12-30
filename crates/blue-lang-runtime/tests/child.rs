#![cfg(all(feature = "host", unix))]

use tatara_lisp_eval::Value;

fn run(src: &str) -> String {
    let v = blue_lang_runtime::run(src)
        .unwrap_or_else(|e| panic!("{src}\n{e}"))
        .value;
    match v {
        Value::Str(s) => s.to_string(),
        other => format!("{other:?}"),
    }
}

const UNTIL: &str = "
def until_ended(c, left)
  e = exec_ended(c)
  if e != nil or left == 0
    e
  else
    sleep_ms(10)
    until_ended(c, left - 1)
  end
end
";

#[test]
fn a_child_answers_twice_before_its_stdin_closes() {
    let got = run("
c = exec_open(\"cat\")
one = tcp_write(c.stdin, \"one\")
net_wait([[c.stdout, :read]], 5000)
a = bytes_text(tcp_read(c.stdout, 16))
two = tcp_write(c.stdin, \"two\")
net_wait([[c.stdout, :read]], 5000)
b = bytes_text(tcp_read(c.stdout, 16))
\"#{a} #{b} #{exec_ended(c.child).nil?}\"
");
    assert_eq!(got, "one two true");
}

#[test]
fn closing_stdin_is_the_end_of_input_the_child_reads() {
    let got = run(&format!(
        "{UNTIL}
c = exec_open(\"cat\")
tcp_close(c.stdin)
tcp_close(c.stdin)
e = until_ended(c.child, 500)
\"#{{e.status}} #{{e.signal.nil?}} #{{tcp_read(c.stdout, 1).nil?}}\"
"
    ));
    assert_eq!(got, "0 true true");
}

#[test]
fn a_signal_is_told_apart_from_an_exit_status() {
    let got = run(&format!(
        "{UNTIL}
c = exec_open(\"sleep\", \"60\")
exec_ok?(\"kill\", \"-TERM\", to_s(c.pid))
e = until_ended(c.child, 500)
again = exec_ended(c.child)
\"#{{e.status}} #{{e.signal}} #{{again.signal}}\"
"
    ));
    assert_eq!(got, "-1 15 15");
}

#[test]
fn a_child_nobody_holds_is_ended_with_its_group() {
    let got = run("
def leader()
  c = exec_open(\"sleep\", \"60\")
  c.pid
end
pid = leader
exec_ok?(\"kill\", \"-0\", to_s(pid))
");
    assert_eq!(got, "Bool(false)");
}

#[test]
fn a_child_starts_in_its_folder_with_only_the_variables_it_is_given() {
    let got = run(&format!(
        "{UNTIL}
c = exec_open({{dir: \"/\", alone: true, env: [[\"A\", \"1\"]]}}, \"/bin/sh\", \"-c\", \"pwd; echo $A$HOME\")
until_ended(c.child, 500)
bytes_text(tcp_read(c.stdout, 64))
"
    ));
    assert_eq!(got, "/\n1\n");
    let e = blue_lang_runtime::run("exec_open({dir: 1}, \"true\")")
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(e.contains("dir: is a path"), "{e}");
}

#[test]
fn merged_streams_keep_the_order_they_were_written_in() {
    let got = run(&format!(
        "{UNTIL}
c = exec_open({{merged: true}}, \"/bin/sh\", \"-c\", \"printf a; printf b >&2; printf c\")
until_ended(c.child, 500)
got = bytes_text(tcp_read(c.stdout, 64))
\"#{{got}} #{{c.stderr.nil?}} #{{tcp_read(c.stdout, 1).nil?}}\"
"
    ));
    assert_eq!(got, "abc true true");
}

#[test]
fn a_command_that_cannot_start_says_the_machines_reason() {
    let e = blue_lang_runtime::run("exec_open(\"/nowhere/at/all\")")
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(e.contains("os error 2"), "{e}");
}

#[test]
fn a_closed_stdin_refuses_a_write() {
    let e = blue_lang_runtime::run(
        "c = exec_open(\"cat\")\ntcp_close(c.stdin)\ntcp_write(c.stdin, \"x\")",
    )
    .err()
    .map(|e| e.to_string())
    .unwrap_or_default();
    assert!(e.contains("the connection is closed"), "{e}");
}
