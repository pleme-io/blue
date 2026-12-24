//! A whole program run inside the module, its output kept in memory.
//!
//! The module still imports nothing: the embedder passes the program, its
//! arguments and its grant in memory, and reads the program's output and
//! exit status back the same way. The output reaches the answer through the
//! run's output sink, which this module points at two buffers.

use std::sync::{Arc, Mutex};

use blue_lang_runtime::door::{Sink, Stream};
use serde_json::{json, Value};

/// What a request carries: `path` names the program in its errors, `text`
/// is its source, `args` are what `argv` answers, and `allow` is the grant,
/// as `blue run --allow` names it. No `allow` runs with every capability
/// this module has, which is none that reach a host.
pub struct Request {
    pub path: String,
    pub text: String,
    pub args: Vec<String>,
    pub allow: Vec<String>,
}

impl Request {
    /// # Errors
    ///
    /// When the text is not a JSON object with a string `text`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let strings = |key: &str| -> Vec<String> {
            v.get(key)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|s| s.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        };
        Ok(Self {
            path: v
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("<program>")
                .to_string(),
            text: v
                .get("text")
                .and_then(Value::as_str)
                .ok_or("a request names its program's `text`")?
                .to_string(),
            args: strings("args"),
            allow: strings("allow"),
        })
    }
}

/// A request the module could not read.
#[must_use]
pub fn refused(why: &str) -> Value {
    json!({ "stdout": "", "stderr": format!("blue-wasm: {why}\n"), "exit": 64 })
}

/// Run the request's program and answer with its output and exit status.
#[must_use]
pub fn answer(text: &str) -> Value {
    match Request::parse(text) {
        Ok(request) => run(&request),
        Err(why) => refused(&why),
    }
}

/// Run `request` to its answer.
#[must_use]
pub fn run(request: &Request) -> Value {
    let out = Arc::new(Mutex::new([Vec::<u8>::new(), Vec::new()]));
    let into = Arc::clone(&out);
    let sink = Sink::to(move |stream, bytes, _| {
        let at = match stream {
            Stream::Stdout => 0,
            Stream::Stderr => 1,
        };
        into.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)[at]
            .extend_from_slice(bytes);
        Ok(())
    });
    blue_lang_runtime::program_args::set_program_args(request.args.clone());
    blue_lang_runtime::set_node_clock(blue_lang_runtime::ClockKind::Virtual);
    let exit = match held(&request.allow) {
        Err(why) => {
            push(&out, 1, &format!("blue-wasm: {why}\n"));
            64
        }
        Ok(hold) => {
            let account = blue_lang_runtime::Account {
                sink: Some(Arc::new(sink)),
                ..blue_lang_runtime::Account::default()
            };
            let path = std::path::Path::new(&request.path);
            match blue_lang_runtime::pipeline::run_framed_accounted(
                blue_lang_runtime::uses::Entry {
                    path: Some(path),
                    text: &request.text,
                },
                blue_lang_runtime::inputs::Inputs::new(),
                &blue_lang_runtime::uses::NoLoader,
                None,
                hold.as_ref(),
                &account,
            ) {
                Ok(_) => 0,
                Err(e) => {
                    push(&out, 1, &format!("blue-wasm: {e}\n"));
                    1
                }
            }
        }
    };
    let out = out
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    json!({
        "stdout": String::from_utf8_lossy(&out[0]),
        "stderr": String::from_utf8_lossy(&out[1]),
        "exit": exit,
    })
}

fn push(out: &Mutex<[Vec<u8>; 2]>, at: usize, text: &str) {
    out.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)[at]
        .extend_from_slice(text.as_bytes());
}

fn held(allow: &[String]) -> Result<Option<blue_lang_runtime::Hold>, String> {
    if allow.is_empty() {
        return Ok(None);
    }
    let caps = blue_lang_runtime::session::granted(allow).map_err(|e| e.to_string())?;
    let frame = blue_lang_runtime::session::frame_granting(&caps);
    Ok(Some(blue_lang_runtime::Hold {
        grantors: vec![(blue_lang_runtime::Grantor::Flag, frame.clone())],
        ..blue_lang_runtime::Hold::from(frame)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ran(text: &str, allow: &[&str]) -> Value {
        run(&Request {
            path: "t.b".to_string(),
            text: text.to_string(),
            args: vec!["a".to_string(), "b".to_string()],
            allow: allow.iter().map(|s| (*s).to_string()).collect(),
        })
    }

    #[test]
    fn a_programs_output_and_arguments_come_back_through_memory() {
        let got = ran(
            "def main()\n  write_stdout(to_s(argv))\n  write_stderr(\"two\")\nend\n",
            &[],
        );
        assert_eq!(got["stdout"], "[\"a\", \"b\"]", "{got}");
        assert_eq!(got["stderr"], "two", "{got}");
        assert_eq!(got["exit"], 0, "{got}");
    }

    #[test]
    fn a_runtime_error_exits_one_and_keeps_the_output_before_it() {
        let got = ran(
            "def main()\n  write_stdout(\"before\")\n  1 / 0\nend\n",
            &[],
        );
        assert_eq!(got["stdout"], "before", "{got}");
        assert_eq!(got["exit"], 1, "{got}");
        assert!(
            got["stderr"]
                .as_str()
                .unwrap_or("")
                .contains("division by zero"),
            "{got}"
        );
    }

    #[test]
    fn a_host_word_is_a_breach_and_a_held_run_refuses_it_before_it_runs() {
        let open = ran("def main()\n  write_stdout(\"x\")\n  now()\nend\n", &[]);
        assert_eq!(open["exit"], 1, "{open}");
        assert!(
            open["stderr"]
                .as_str()
                .unwrap_or("")
                .contains("reaches the host (clock)"),
            "{open}"
        );
        let held = ran(
            "def main()\n  write_stdout(\"x\")\n  now()\nend\n",
            &["none"],
        );
        assert_eq!(held["exit"], 1, "{held}");
        assert_eq!(held["stdout"], "", "{held}");
        assert!(
            held["stderr"]
                .as_str()
                .unwrap_or("")
                .contains("reaches the host (clock)"),
            "{held}"
        );
    }
}
