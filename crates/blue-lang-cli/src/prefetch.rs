//! The real [`Prefetch`]: `nix flake prefetch --json <url>`, and
//! `git ls-remote` for the commit a `github:` source's ref names.
//!
//! The only processes `blue lock` starts, and the reason they live behind
//! `blue_lang_pkg::lock::Prefetch`: every test of the lock supplies canned
//! output instead, so none of them reaches the network. This file therefore
//! has no test of its own that runs nix or git; nix's output is read by
//! `blue_lang_pkg::lock::pin_of`, which is tested against the exact bytes this
//! command printed on nix 2.31.5.
//!
//! Direction, stated because it is the point: **blue calls nix, nix never calls
//! blue** — so pinning a source costs no import-from-derivation.

use std::process::{Command, ExitStatus};

use blue_lang_pkg::lock::Prefetch;

/// Pins through the `nix` on `PATH`.
pub struct NixPrefetch;

/// Why the `nix` process gave no usable answer.
#[derive(Debug, thiserror::Error)]
pub enum NixPrefetchError {
    #[error("could not start `nix`: {0}")]
    Spawn(#[source] std::io::Error),
    #[error("`nix flake prefetch --json` exited with {status}: {stderr}")]
    Exit { status: ExitStatus, stderr: String },
    #[error("`nix flake prefetch --json` printed output that is not UTF-8")]
    NotUtf8(#[source] std::string::FromUtf8Error),
}

impl Prefetch for NixPrefetch {
    fn prefetch(&self, url: &str) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        // The features named explicitly, so a nix without them enabled in its
        // own config still answers rather than refusing the subcommand.
        let out = Command::new("nix")
            .args([
                "--extra-experimental-features",
                "nix-command flakes",
                "flake",
                "prefetch",
                "--json",
                url,
            ])
            .output()
            .map_err(NixPrefetchError::Spawn)?;
        if !out.status.success() {
            return Err(NixPrefetchError::Exit {
                status: out.status,
                stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
            }
            .into());
        }
        Ok(String::from_utf8(out.stdout).map_err(NixPrefetchError::NotUtf8)?)
    }

    fn ls_remote(
        &self,
        remote: &str,
        wanted: &str,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        let out = ls_remote_command(remote, wanted)
            .output()
            .map_err(GitLsRemoteError::Spawn)?;
        if !out.status.success() {
            return Err(GitLsRemoteError::Exit {
                status: out.status,
                stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
            }
            .into());
        }
        Ok(String::from_utf8(out.stdout).map_err(GitLsRemoteError::NotUtf8)?)
    }
}

/// Why `git ls-remote` gave no usable answer.
#[derive(Debug, thiserror::Error)]
pub enum GitLsRemoteError {
    #[error("could not start `git`: {0}")]
    Spawn(#[source] std::io::Error),
    #[error("`git ls-remote` exited with {status}: {stderr}")]
    Exit { status: ExitStatus, stderr: String },
    #[error("`git ls-remote` printed output that is not UTF-8")]
    NotUtf8(#[source] std::string::FromUtf8Error),
}

/// The `git ls-remote` a lock runs: it can never stop to ask for a password
/// (no terminal prompt, no askpass, ssh in batch mode), so an unreadable
/// remote is an error at once rather than a hung lock.
#[must_use]
pub fn ls_remote_command(remote: &str, wanted: &str) -> Command {
    let mut cmd = Command::new("git");
    cmd.args(["ls-remote", "--", remote, wanted])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "true")
        .env("SSH_ASKPASS", "true")
        .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")
        .stdin(std::process::Stdio::null());
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ls_remote_can_never_prompt() {
        let cmd = ls_remote_command("https://github.com/o/r.git", "HEAD");
        let args: Vec<_> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            ["ls-remote", "--", "https://github.com/o/r.git", "HEAD"]
        );
        let env: std::collections::BTreeMap<_, _> = cmd
            .get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.map(|v| v.to_string_lossy().into_owned()),
                )
            })
            .collect();
        assert_eq!(env["GIT_TERMINAL_PROMPT"].as_deref(), Some("0"));
        assert_eq!(env["GIT_ASKPASS"].as_deref(), Some("true"));
        assert_eq!(
            env["GIT_SSH_COMMAND"].as_deref(),
            Some("ssh -o BatchMode=yes")
        );
    }
}
