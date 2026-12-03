//! A `github:` source, read into its parts so `blue lock` resolves its revision
//! over git and asks nix only for a tree at a known commit.
//!
//! `nix flake prefetch github:o/r` resolves the ref through
//! `api.github.com/repos/o/r/commits/<ref>`: one REST call of the shared hourly
//! quota per source per lock, and when that call is refused nix answers from
//! its cache with a warning and exit 0, so a lock kept an old revision and
//! said nothing (2026-12-03). `git ls-remote` asks the git protocol instead,
//! which no REST quota counts, and `github:o/r/<rev>` downloads
//! `github.com/o/r/archive/<rev>.tar.gz`, which no REST quota counts either
//! (measured with `nix flake prefetch --debug` on nix 2.31.5, 2026-12-03).

/// The parts of a `github:owner/repo[/ref-or-rev][?query]` URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubSource {
    pub owner: String,
    pub repo: String,
    /// The branch or tag named, `None` for the default branch.
    pub git_ref: Option<String>,
    /// A commit the URL already names.
    pub rev: Option<String>,
    /// Query parameters other than `ref` and `rev`, as written.
    pub rest: Vec<String>,
}

fn is_commit(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

impl GithubSource {
    /// Read a `github:` URL. `None` for any other scheme, for a `host=` that
    /// is not github.com, or for a URL with no owner or repo.
    #[must_use]
    pub fn parse(url: &str) -> Option<Self> {
        let body = url.strip_prefix("github:")?;
        let (path, query) = match body.split_once('?') {
            Some((p, q)) => (p, Some(q)),
            None => (body, None),
        };
        let mut parts = path.splitn(3, '/');
        let owner = parts.next().filter(|s| !s.is_empty())?.to_string();
        let repo = parts.next().filter(|s| !s.is_empty())?.to_string();
        let tail = parts.next().filter(|s| !s.is_empty()).map(str::to_string);
        let (mut git_ref, mut rev) = match tail {
            Some(t) if is_commit(&t) => (None, Some(t)),
            other => (other, None),
        };
        let mut rest = Vec::new();
        for pair in query.into_iter().flat_map(|q| q.split('&')) {
            match pair.split_once('=') {
                Some(("ref", v)) => git_ref = Some(v.to_string()),
                Some(("rev", v)) => rev = Some(v.to_string()),
                Some(("host", v)) if v != "github.com" => return None,
                _ if pair.is_empty() => {}
                _ => rest.push(pair.to_string()),
            }
        }
        Some(Self {
            owner,
            repo,
            git_ref,
            rev,
            rest,
        })
    }

    /// The remote `git ls-remote` asks.
    #[must_use]
    pub fn remote(&self) -> String {
        format!("https://github.com/{}/{}.git", self.owner, self.repo)
    }

    /// The ref `git ls-remote` resolves: the one named, else `HEAD`.
    #[must_use]
    pub fn wanted(&self) -> &str {
        self.git_ref.as_deref().unwrap_or("HEAD")
    }

    /// The same source at `rev`: what nix fetches without asking the API.
    #[must_use]
    pub fn at(&self, rev: &str) -> String {
        let mut url = format!("github:{}/{}/{rev}", self.owner, self.repo);
        if !self.rest.is_empty() {
            url.push('?');
            url.push_str(&self.rest.join("&"));
        }
        url
    }
}

/// The commit `wanted` names in `git ls-remote` output, or `None`.
///
/// `HEAD` is read as `HEAD`. A short name is read as git and the commits API
/// read it: a full ref written out, then a branch, then a tag at the commit
/// it points to (`^{}`, so an annotated tag gives its commit, never the tag
/// object), then a lightweight tag.
#[must_use]
pub fn head_of(ls_remote: &str, wanted: &str) -> Option<String> {
    let rows: Vec<(&str, &str)> = ls_remote
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(sha, name)| (sha.trim(), name.trim()))
        .filter(|(sha, _)| is_commit(sha))
        .collect();
    let find = |name: &str| {
        rows.iter()
            .find(|(_, n)| *n == name)
            .map(|(sha, _)| (*sha).to_string())
    };
    if wanted == "HEAD" {
        return find("HEAD");
    }
    find(wanted)
        .or_else(|| find(&format!("refs/heads/{wanted}")))
        .or_else(|| find(&format!("refs/tags/{wanted}^{{}}")))
        .or_else(|| find(&format!("refs/tags/{wanted}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "03ae6ac5c7b38a8bb82cea5cc92c8ab237750d27";
    const B: &str = "fe90a7dff3e50b5c50322a1cddedaccb736aaf7c";
    const C: &str = "3348e5b68b7a53c1ef9d20605c3cad169f65899a";

    #[test]
    fn a_bare_github_url_names_owner_repo_and_the_default_branch() {
        let s = GithubSource::parse("github:pleme-io/blue").expect("github");
        assert_eq!(s.owner, "pleme-io");
        assert_eq!(s.repo, "blue");
        assert_eq!(s.wanted(), "HEAD");
        assert_eq!(s.rev, None);
        assert_eq!(s.remote(), "https://github.com/pleme-io/blue.git");
        assert_eq!(s.at(A), format!("github:pleme-io/blue/{A}"));
    }

    #[test]
    fn a_ref_in_the_path_or_the_query_is_the_ref_resolved() {
        let s = GithubSource::parse("github:o/r/release/1.x").expect("github");
        assert_eq!(s.wanted(), "release/1.x");
        let q = GithubSource::parse("github:o/r?ref=v1&dir=sub").expect("github");
        assert_eq!(q.wanted(), "v1");
        assert_eq!(q.at(A), format!("github:o/r/{A}?dir=sub"));
    }

    #[test]
    fn a_url_that_names_a_commit_needs_no_resolution() {
        assert_eq!(
            GithubSource::parse(&format!("github:o/r/{A}")).unwrap().rev,
            Some(A.to_string())
        );
        assert_eq!(
            GithubSource::parse(&format!("github:o/r?rev={A}"))
                .unwrap()
                .rev,
            Some(A.to_string())
        );
    }

    #[test]
    fn another_scheme_or_host_is_not_a_github_source() {
        assert_eq!(GithubSource::parse("git+https://github.com/o/r"), None);
        assert_eq!(GithubSource::parse("flakehub:o/r/*"), None);
        assert_eq!(GithubSource::parse("github:o/r?host=git.example.com"), None);
        assert_eq!(GithubSource::parse("github:o"), None);
        assert_eq!(GithubSource::parse("github:"), None);
    }

    #[test]
    fn head_reads_the_head_line() {
        let out = format!("{A}\tHEAD\n{B}\trefs/heads/HEAD\n");
        assert_eq!(head_of(&out, "HEAD"), Some(A.to_string()));
    }

    #[test]
    fn a_branch_is_read_before_a_tag_of_the_same_name() {
        let out = format!("{A}\trefs/tags/main\n{B}\trefs/heads/main\n{C}\trefs/heads/x/main\n");
        assert_eq!(head_of(&out, "main"), Some(B.to_string()));
    }

    #[test]
    fn an_annotated_tag_gives_its_commit_not_the_tag_object() {
        let out = format!("{A}\trefs/tags/v1\n{B}\trefs/tags/v1^{{}}\n");
        assert_eq!(head_of(&out, "v1"), Some(B.to_string()));
        let light = format!("{C}\trefs/tags/v2\n");
        assert_eq!(head_of(&light, "v2"), Some(C.to_string()));
    }

    #[test]
    fn a_full_ref_is_read_as_written() {
        let out = format!("{A}\trefs/heads/main\n{B}\trefs/tags/main\n");
        assert_eq!(head_of(&out, "refs/tags/main"), Some(B.to_string()));
    }

    #[test]
    fn no_match_and_empty_or_garbled_output_answer_none() {
        assert_eq!(head_of("", "HEAD"), None);
        assert_eq!(head_of(&format!("{A}\trefs/heads/x/main\n"), "main"), None);
        assert_eq!(head_of("not-a-sha\tHEAD\nwarning: x\n", "HEAD"), None);
    }
}
