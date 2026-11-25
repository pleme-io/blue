use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Declared {
    NotAScript,
    Undeclared,
    Allows(Vec<String>),
    Unreadable(String),
}

#[must_use]
pub fn is_blue(text: &[u8]) -> bool {
    words_after_blue(text).is_some()
}

#[must_use]
pub fn allow_word<'a>(words: &[&'a str]) -> Option<(&'a str, usize)> {
    match words {
        ["--allow", cap, ..] if !cap.starts_with('-') => Some((cap, 2)),
        [word, ..] => word.strip_prefix("--allow=").map(|cap| (cap, 1)),
        [] => None,
    }
}

#[must_use]
pub fn declared(text: &str) -> Declared {
    let Some((words, _)) = words_after_blue(text.as_bytes()) else {
        return Declared::NotAScript;
    };
    let words: Vec<&str> = words.split_whitespace().collect();
    let mut names = Vec::new();
    let mut any = false;
    let mut after_allow = false;
    let mut at = 0;
    while at < words.len() {
        if let Some((cap, taken)) = allow_word(&words[at..]) {
            if spelled_names(cap).is_empty() {
                return Declared::Unreadable(format!(
                    "`{}` names no capability",
                    words[at..at + taken].join(" ")
                ));
            }
            if cap.contains(',') {
                return Declared::Unreadable(format!(
                    "`--allow {cap}` names several capabilities in one word; blue writes `{}`",
                    one_each(cap.split(','))
                ));
            }
            names.push(cap.to_string());
            any = true;
            after_allow = true;
            at += taken;
        } else if words[at] == "--allow" {
            return Declared::Unreadable("`--allow` names no capability".to_string());
        } else if after_allow && !words[at].starts_with('-') {
            let listed: Vec<&str> = words[at..]
                .iter()
                .take_while(|w| !w.starts_with('-'))
                .copied()
                .collect();
            return Declared::Unreadable(format!(
                "`{}` follows an `--allow` without its own; blue writes `{}`",
                listed.join(" "),
                one_each(names.iter().map(String::as_str).chain(listed))
            ));
        } else {
            after_allow = false;
            at += 1;
        }
    }
    if any {
        Declared::Allows(names)
    } else {
        Declared::Undeclared
    }
}

#[must_use]
pub fn canonical(text: &str) -> Option<String> {
    let line = text.split('\n').next()?;
    let (words, comment) = words_after_blue(line.as_bytes())?;
    let head = &line[..line.len() - words.len() - comment.len()];
    let words: Vec<&str> = words.split_whitespace().collect();
    let mut out: Vec<String> = Vec::new();
    let mut after_allow = false;
    let mut at = 0;
    while at < words.len() {
        if let Some((cap, taken)) = allow_word(&words[at..]) {
            let named = spelled_names(cap);
            after_allow = !named.is_empty();
            if after_allow {
                out.extend(named.iter().map(|n| format!("--allow {n}")));
            } else {
                out.extend(words[at..at + taken].iter().map(|w| (*w).to_string()));
            }
            at += taken;
        } else if after_allow && !words[at].starts_with('-') {
            out.extend(
                spelled_names(words[at])
                    .iter()
                    .map(|n| format!("--allow {n}")),
            );
            at += 1;
        } else {
            out.push(words[at].to_string());
            after_allow = false;
            at += 1;
        }
    }
    let comment = comment.trim_end();
    let fixed = std::iter::once(head.trim_end())
        .chain(out.iter().map(String::as_str))
        .chain((!comment.is_empty()).then_some(comment))
        .collect::<Vec<_>>()
        .join(" ");
    (fixed != line).then(|| format!("{fixed}{}", &text[line.len()..]))
}

fn spelled(name: &str) -> String {
    name.trim_start_matches(':').replace('-', "_")
}

fn spelled_names(word: &str) -> Vec<String> {
    word.split(',')
        .map(spelled)
        .filter(|n| !n.is_empty())
        .collect()
}

fn one_each<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    names
        .into_iter()
        .flat_map(spelled_names)
        .map(|n| format!("--allow {n}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn words_after_blue(text: &[u8]) -> Option<(&str, &str)> {
    let rest = text.strip_prefix(b"#!")?;
    let line = rest.split(|b| *b == b'\n').next().unwrap_or_default();
    let line = std::str::from_utf8(line).ok()?;
    let (line, comment) = uncommented(line);
    let mut offset = 0;
    for word in line.split_inclusive(char::is_whitespace) {
        offset += word.len();
        let bare = word.trim_end();
        if Path::new(bare).file_name().is_some_and(|n| n == "blue") {
            return Some((&line[offset..], comment));
        }
    }
    None
}

fn uncommented(line: &str) -> (&str, &str) {
    let mut starts_a_word = true;
    for (at, c) in line.char_indices() {
        if starts_a_word && c == '#' {
            return line.split_at(at);
        }
        starts_a_word = c.is_whitespace();
    }
    (line, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shebang_names_blue_as_the_program_or_an_argument() {
        for yes in [
            "#!/usr/bin/env blue\n1",
            "#!/usr/bin/env -S blue\n",
            "#!/nix/store/x-blue/bin/blue",
            "#!/usr/bin/env -S blue --allow clock\n",
        ] {
            assert!(is_blue(yes.as_bytes()), "{yes}");
        }
        for no in [
            "#!/usr/bin/env bluez\n",
            "#!/bin/sh\nblue x.b\n",
            "# blue\n",
            "",
        ] {
            assert!(!is_blue(no.as_bytes()), "{no}");
        }
    }

    #[test]
    fn line_one_declares_none_some_or_nothing_and_a_plain_file_is_no_script() {
        assert_eq!(declared("x = 1\n"), Declared::NotAScript);
        assert_eq!(declared("#!/bin/sh\n"), Declared::NotAScript);
        assert_eq!(declared("#!/usr/bin/env blue\n"), Declared::Undeclared);
        assert_eq!(declared("#!/usr/bin/env -S blue\n"), Declared::Undeclared);
        assert_eq!(
            declared("#!/usr/bin/env -S blue --allow none\n"),
            Declared::Allows(vec!["none".into()])
        );
        assert_eq!(
            declared("#!/usr/bin/env -S blue --allow environment --allow=clock\nx\n"),
            Declared::Allows(vec!["environment".into(), "clock".into()])
        );
        assert_eq!(
            declared("#!/usr/bin/env -S blue run --quiet --allow kernel_bpf\n"),
            Declared::Allows(vec!["kernel_bpf".into()])
        );
    }

    #[test]
    fn a_list_in_one_word_or_after_one_allow_is_unreadable_and_names_the_one_spelling() {
        let Declared::Unreadable(why) =
            declared("#!/usr/bin/env -S blue --allow filesystem,process\n")
        else {
            panic!("a comma list reads");
        };
        assert!(
            why.contains("`--allow filesystem --allow process`"),
            "{why}"
        );
        let Declared::Unreadable(why) =
            declared("#!/usr/bin/env -S blue --allow host process clock-x\n")
        else {
            panic!("a space list reads");
        };
        assert!(
            why.contains("`--allow host --allow process --allow clock_x`"),
            "{why}"
        );
        assert!(matches!(
            declared("#!/usr/bin/env -S blue --allow\n"),
            Declared::Unreadable(_)
        ));
    }

    #[test]
    fn the_canonical_line_one_gives_each_capability_its_own_allow_in_snake_case() {
        for (written, want) in [
            (
                "#!/usr/bin/env -S blue --allow filesystem,process\nx\n",
                "#!/usr/bin/env -S blue --allow filesystem --allow process\nx\n",
            ),
            (
                "#!/usr/bin/env -S blue --allow host process clock filesystem\n",
                "#!/usr/bin/env -S blue --allow host --allow process --allow clock --allow filesystem\n",
            ),
            (
                "#!/usr/bin/env -S blue --allow=kernel-bpf  --allow :clock\n",
                "#!/usr/bin/env -S blue --allow kernel_bpf --allow clock\n",
            ),
        ] {
            assert_eq!(canonical(written).as_deref(), Some(want), "{written}");
            assert_eq!(canonical(want), None, "{want}");
            assert!(matches!(declared(want), Declared::Allows(_)), "{want}");
        }
        for unchanged in [
            "#!/usr/bin/env -S blue --allow environment\nx\n",
            "#!/usr/bin/env blue\n",
            "#!/bin/sh --allow a,b\n",
            "x = 1\n",
            "",
        ] {
            assert_eq!(canonical(unchanged), None, "{unchanged}");
        }
    }

    #[test]
    fn a_word_from_hash_on_is_a_comment_as_env_s_reads_it_and_the_rewrite_keeps_it() {
        assert_eq!(
            declared("#!/usr/bin/env -S blue --allow environment # reads HOME\nx\n"),
            Declared::Allows(vec!["environment".into()])
        );
        assert_eq!(
            declared("#!/usr/bin/env -S blue # --allow network\n"),
            Declared::Undeclared
        );
        assert_eq!(
            declared("#!/usr/bin/env -S blue --allow clock#x\n"),
            Declared::Allows(vec!["clock#x".into()])
        );
        assert_eq!(
            declared("#!/usr/bin/env python3 # --allow a,b blue\n"),
            Declared::NotAScript
        );
        for kept in [
            "#!/usr/bin/env -S blue --allow environment # reads HOME\nx\n",
            "#!/usr/bin/env -S blue # a tool, --allow a,b\n",
            "#!/usr/bin/env python3 # --allow a,b blue\n",
        ] {
            assert_eq!(canonical(kept), None, "{kept}");
        }
        let fixed = "#!/usr/bin/env -S blue --allow filesystem --allow process # keep  this\nx\n";
        assert_eq!(
            canonical("#!/usr/bin/env -S blue --allow filesystem,process   # keep  this \nx\n")
                .as_deref(),
            Some(fixed)
        );
        assert_eq!(canonical(fixed), None);
        assert_eq!(
            declared(fixed),
            Declared::Allows(vec!["filesystem".into(), "process".into()])
        );
    }

    #[test]
    fn the_allow_word_is_one_grammar_for_argv_and_line_one() {
        assert_eq!(allow_word(&["--allow", "clock", "x.b"]), Some(("clock", 2)));
        assert_eq!(allow_word(&["--allow=clock", "x.b"]), Some(("clock", 1)));
        assert_eq!(allow_word(&["--allow"]), None);
        assert_eq!(allow_word(&["--allow", "--quiet", "x.b"]), None);
        assert_eq!(allow_word(&["x.b"]), None);
        assert_eq!(allow_word(&[]), None);
    }

    #[test]
    fn a_word_blue_cannot_spell_stays_as_written_and_a_second_pass_changes_nothing() {
        let line = |words: &str| format!("#!/usr/bin/env -S blue {words}\n");
        for (written, once) in [
            ("--allow :", None),
            ("--allow=:", None),
            ("--allow ::", None),
            ("--allow ,", None),
            ("--allow=", None),
            ("--allow --quiet", None),
            ("--allow : clock", None),
            ("--allow clock :", Some("--allow clock")),
            ("--allow clock,:", Some("--allow clock")),
            (
                "--allow host process,clock",
                Some("--allow host --allow process --allow clock"),
            ),
        ] {
            let written = line(written);
            let once = once.map(line);
            assert_eq!(canonical(&written), once, "{written}");
            let fixed = once.unwrap_or_else(|| written.clone());
            assert_eq!(canonical(&fixed), None, "{fixed}");
        }
        for refused in [
            "--allow :",
            "--allow=:",
            "--allow ::",
            "--allow ,",
            "--allow=",
            "--allow --quiet",
            "--allow : clock",
        ] {
            let Declared::Unreadable(why) = declared(&line(refused)) else {
                panic!("{refused} reads");
            };
            assert!(why.ends_with("names no capability"), "{refused}: {why}");
        }
        for listed in [
            "--allow clock :",
            "--allow clock,:",
            "--allow host process,clock",
            "--allow filesystem,process",
        ] {
            let Declared::Unreadable(why) = declared(&line(listed)) else {
                panic!("{listed} reads");
            };
            let fixed = canonical(&line(listed)).expect(listed);
            let words = fixed
                .trim_end()
                .strip_prefix("#!/usr/bin/env -S blue ")
                .expect(listed);
            assert!(
                why.ends_with(&format!("blue writes `{words}`")),
                "{listed}: {why}"
            );
        }
    }
}
