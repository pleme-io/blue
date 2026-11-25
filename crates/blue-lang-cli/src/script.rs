//! `blue FILE [ARGS…]`: a file is a program.
//!
//! The bare-file rule. When the first argument
//! is not a subcommand and names a script, the command line is rewritten to
//!
//! ```text
//! blue run --quiet FILE -- ARGS…
//! ```
//!
//! before clap sees it, so a bare file and `blue run` are one door: the same
//! load path, the same canonical-source rule, the same exit codes. A script is
//! a `.b` path (missing or not, so a typo is reported as a missing file rather
//! than an unknown subcommand) or an existing file whose first line is a
//! shebang naming `blue` (`#!/usr/bin/env blue`). Every argument after FILE
//! reaches the program verbatim, dashes and `--` included, as the operating
//! system passes them to an interpreter.
//!
//! **A subcommand wins.** `blue test` is the subcommand even beside a file
//! named `test`; `blue ./test` runs the file, since no subcommand name holds a
//! path separator.
//!
//! **A bare file is quiet.** `blue run` prints the program's final value,
//! which is what a person evaluating a file wants to see. A script is a
//! command, and a command's output is what it writes: `python x.py`, `ruby
//! x.rb` and `elixir x.exs` print nothing of their own, and `mkBlueApp`
//! already passes `--quiet` so an installed blue program never ends with a
//! stray `nil`. A file run through its shebang is that same installed
//! program, so the bare form takes the same flag. The value is one
//! `blue run FILE` away.

use std::ffi::OsString;
use std::path::Path;

/// The argument vector clap should parse: `argv` itself, or, when its first
/// argument is a script, the `run --quiet` form of it.
pub fn route(argv: Vec<OsString>, cli: &clap::Command) -> Vec<OsString> {
    let words: Vec<&str> = argv.iter().skip(1).map_while(|a| a.to_str()).collect();
    let mut at = 0;
    while let Some((_, taken)) = blue_lang_syntax::shebang::allow_word(&words[at..]) {
        at += taken;
    }
    if words.get(at) == Some(&"--allow") {
        return argv;
    }
    let Some(allow) = argv.get(1..=at).map(<[OsString]>::to_vec) else {
        return argv;
    };
    let at = at + 1;
    let Some(first) = argv.get(at) else {
        return argv;
    };
    let Some(name) = first.to_str() else {
        return argv;
    };
    let subcommand = name == "help" || cli.find_subcommand(name).is_some();
    if name.starts_with('-') || subcommand || !is_script(Path::new(name)) {
        return argv;
    }
    let mut out = Vec::with_capacity(argv.len() + 3);
    out.push(argv[0].clone());
    out.extend(["run", "--quiet"].map(OsString::from));
    out.extend(allow);
    out.push(first.clone());
    out.push(OsString::from("--"));
    out.extend(argv.into_iter().skip(at + 1));
    out
}

/// Whether `path` is a blue program to run: a `.b` path, or a file whose
/// first line is a blue shebang.
fn is_script(path: &Path) -> bool {
    if path.extension().is_some_and(|e| e == "b") {
        return true;
    }
    path.is_file() && std::fs::read(path).is_ok_and(|bytes| is_blue_shebang(&bytes))
}

pub fn is_blue_shebang(text: &[u8]) -> bool {
    blue_lang_syntax::shebang::is_blue(text)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Declaration {
    Plain,
    Undeclared,
    Allows(Vec<blue_lang_waku::Capability>),
    Unreadable(String),
}

pub fn declaration(text: &str) -> Declaration {
    use blue_lang_syntax::shebang::Declared;
    match blue_lang_syntax::shebang::declared(text) {
        Declared::NotAScript => Declaration::Plain,
        Declared::Undeclared => Declaration::Undeclared,
        Declared::Allows(names) => match crate::repl::granted(&names) {
            Ok(caps) => Declaration::Allows(caps),
            Err(why) => Declaration::Unreadable(why),
        },
        Declared::Unreadable(why) => Declaration::Unreadable(why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    fn routed(args: &[&str]) -> Vec<String> {
        let argv = args.iter().map(OsString::from).collect();
        route(argv, &crate::Cli::command())
            .into_iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn a_b_file_runs_quietly_with_its_arguments_verbatim() {
        assert_eq!(
            routed(&["blue", "x.b", "-q", "--", "a"]),
            ["blue", "run", "--quiet", "x.b", "--", "-q", "--", "a"]
        );
    }

    #[test]
    fn allow_before_the_file_holds_the_script_to_those_capabilities() {
        assert_eq!(
            routed(&[
                "blue",
                "--allow",
                "filesystem",
                "--allow=clock",
                "x.b",
                "--allow",
                "a"
            ]),
            [
                "blue",
                "run",
                "--quiet",
                "--allow",
                "filesystem",
                "--allow=clock",
                "x.b",
                "--",
                "--allow",
                "a"
            ]
        );
        assert_eq!(routed(&["blue", "--allow"]), ["blue", "--allow"]);
        assert_eq!(
            routed(&["blue", "--allow", "none", "test", "x.b"]),
            ["blue", "--allow", "none", "test", "x.b"]
        );
    }

    #[test]
    fn an_empty_argument_vector_is_left_to_clap() {
        assert!(route(Vec::new(), &crate::Cli::command()).is_empty());
    }

    #[test]
    fn subcommands_flags_and_other_files_are_left_to_clap() {
        for args in [
            &["blue"][..],
            &["blue", "test", "x.b"],
            &["blue", "help"],
            &["blue", "--version"],
            &["blue", "Cargo.toml"],
        ] {
            assert_eq!(routed(args), args, "{args:?}");
        }
    }

    #[test]
    fn line_one_is_a_typed_declaration_read_by_the_grant_grammar() {
        use blue_lang_waku::Capability;
        assert_eq!(declaration("x = 1\n"), Declaration::Plain);
        assert_eq!(
            declaration("#!/usr/bin/env blue\n"),
            Declaration::Undeclared
        );
        assert_eq!(
            declaration("#!/usr/bin/env -S blue --allow none\n"),
            Declaration::Allows(vec![])
        );
        assert_eq!(
            declaration("#!/usr/bin/env -S blue --allow environment --allow=kernel-bpf\n"),
            Declaration::Allows(vec![Capability::Environment, Capability::KernelBpf])
        );
        for unreadable in [
            "#!/usr/bin/env -S blue --allow disk\n",
            "#!/usr/bin/env -S blue --allow filesystem,process\n",
            "#!/usr/bin/env -S blue --allow network filesystem\n",
        ] {
            assert!(
                matches!(declaration(unreadable), Declaration::Unreadable(_)),
                "{unreadable}"
            );
        }
    }
}
