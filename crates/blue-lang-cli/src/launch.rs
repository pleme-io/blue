//! The installed launch: what a distribution sets before `blue` runs, read
//! by `blue` itself from `share/blue/launch` beside its executable, so an
//! installed `blue` is one process where a wrapper made it two.
//!
//! Each line is `suffix`, a variable, a separator and a value, split by tabs.
//! A line appends the value the way nixpkgs' `makeBinaryWrapper --suffix`
//! does ([`suffixed`]), so a `blue` that starts another `blue` reaches the
//! same environment either way. `BLUE_LAUNCH=off` reads no file.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

pub(crate) const ENV: &str = "BLUE_LAUNCH";

/// One line of a launch file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Suffix {
    pub(crate) name: String,
    pub(crate) sep: String,
    pub(crate) value: String,
}

/// The lines of a launch file; a line in another shape is skipped.
pub(crate) fn parse(text: &str) -> Vec<Suffix> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            match (
                parts.next(),
                parts.next(),
                parts.next(),
                parts.next(),
                parts.next(),
            ) {
                (Some("suffix"), Some(name), Some(sep), Some(value), None)
                    if !name.is_empty() && !sep.is_empty() =>
                {
                    Some(Suffix {
                        name: name.to_string(),
                        sep: sep.to_string(),
                        value: value.to_string(),
                    })
                }
                _ => None,
            }
        })
        .collect()
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

/// The value `existing` takes after `--suffix NAME SEP VALUE`: `value` when
/// unset; unchanged when it already ends with `value` as a whole entry; the
/// first whole entry of `value` moved to the end; else `value` appended.
pub(crate) fn suffixed(existing: Option<&OsStr>, sep: &str, value: &str) -> Option<OsString> {
    let Some(existing) = existing else {
        return Some(OsString::from(value));
    };
    let env = existing.as_bytes();
    let (sep, suffix) = (sep.as_bytes(), value.as_bytes());
    let surrounded = |at: usize| {
        let left = at == 0 || (at >= sep.len() && &env[at - sep.len()..at] == sep);
        let end = at + suffix.len();
        let right = end == env.len() || env[end..].starts_with(sep);
        left && right
    };
    let mut out = match find(env, suffix) {
        Some(at) if surrounded(at) => {
            let end = at + suffix.len();
            if end == env.len() {
                return None;
            }
            let mut out = env[..at].to_vec();
            out.extend_from_slice(env.get(end + sep.len()..).unwrap_or_default());
            out
        }
        _ => env.to_vec(),
    };
    out.extend_from_slice(sep);
    out.extend_from_slice(suffix);
    Some(OsString::from_vec(out))
}

/// The launch file of the executable at `exe`: `share/blue/launch` beside
/// its `bin`.
pub(crate) fn file_of(exe: &Path) -> Option<PathBuf> {
    Some(exe.parent()?.parent()?.join("share/blue/launch"))
}

/// Apply this executable's launch file to the environment, before anything
/// reads it. Answers how many lines it applied.
pub(crate) fn apply() -> usize {
    if std::env::var_os(ENV).is_some_and(|v| v == "off") {
        return 0;
    }
    let Some(file) = std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .ok()
        .as_deref()
        .and_then(file_of)
    else {
        return 0;
    };
    let Ok(text) = std::fs::read_to_string(file) else {
        return 0;
    };
    let lines = parse(&text);
    for line in &lines {
        let existing = std::env::var_os(&line.name);
        if let Some(value) = suffixed(existing.as_deref(), &line.sep, &line.value) {
            std::env::set_var(&line.name, value);
        }
    }
    lines.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(existing: Option<&str>, value: &str) -> Option<String> {
        suffixed(existing.map(OsStr::new), ":", value).map(|v| v.into_string().unwrap())
    }

    #[test]
    fn a_suffix_appends_as_make_binary_wrapper_does() {
        assert_eq!(s(None, "/d"), Some("/d".into()));
        assert_eq!(s(Some(""), "/d"), Some(":/d".into()));
        assert_eq!(s(Some("/a"), "/d"), Some("/a:/d".into()));
        assert_eq!(s(Some("/a:/d"), "/d"), None);
        assert_eq!(s(Some("/d"), "/d"), None);
        assert_eq!(s(Some("/d:/a"), "/d"), Some("/a:/d".into()));
        assert_eq!(s(Some("/a:/d:/b"), "/d"), Some("/a:/b:/d".into()));
        assert_eq!(s(Some("/dd:/a"), "/d"), Some("/dd:/a:/d".into()));
        assert_eq!(s(Some("/a/d"), "/d"), Some("/a/d:/d".into()));
    }

    #[test]
    fn a_launch_file_reads_suffix_lines_and_skips_any_other() {
        let lines = parse("suffix\tBLUE_DIST\t:\t/s/a:/s/b\nprefix\tPATH\t:\t/x\nsuffix\tX\t:\n\n");
        assert_eq!(
            lines,
            vec![Suffix {
                name: "BLUE_DIST".into(),
                sep: ":".into(),
                value: "/s/a:/s/b".into()
            }]
        );
    }

    #[test]
    fn the_launch_file_sits_in_share_beside_bin() {
        assert_eq!(
            file_of(Path::new("/nix/store/x-blue/bin/blue")),
            Some(PathBuf::from("/nix/store/x-blue/share/blue/launch"))
        );
    }
}
