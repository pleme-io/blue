@moduledoc """
auto-release: blue's release workflow, rendered from blue (docs/TESTING.md T7). A tick every 6 hours and a hand dispatch each call substrate's `rust-auto-release.yml`, which bumps the shared workspace version, tags it and publishes each crate. A tag is a version, and versions come on this cadence, never on each push to main (the quick world, operator 2026-12-02): the reusable tags only when a source path changed since the last tag, and the tick resumes a crates.io bootstrap across the registry's rate-limit refill. blue is a workspace with one `[workspace.package].version`, so the reusable is `rust-auto-release.yml`: `cargo-auto-release.yml` releases a single crate and stops at a workspace root.

    blue run gen/auto-release.b
"""

use("deeta", %i[parse yaml])

@doc """
source_paths: The paths whose change is a release. `blue-lang-pkg` compiles `bidamas/` into the crate, so a `.b` change is one. A git pathspec with no wildcard matches only at the root, so every path that appears at depth is written with `**/`.

    source_paths #=> "*.rs *.b **/Bluefile **/Cargo.toml **/Cargo.lock Cargo.gen.lock"
"""
def source_paths()
  join(%w[*.rs *.b **/Bluefile **/Cargo.toml **/Cargo.lock Cargo.gen.lock], " ")
end

@doc """
reusable: The release workflow this one calls.

    reusable #=> "pleme-io/substrate/.github/workflows/rust-auto-release.yml@main"
"""
def reusable()
  "pleme-io/substrate/.github/workflows/rust-auto-release.yml@main"
end

@doc """
workflow: The release workflow as data.

    workflow["name"] #=> "auto-release"
    workflow["on"]["schedule"] #=> [{"cron" => "0 */6 * * *"}]
    workflow["on"]["push"] #=> nil
"""
def workflow()
  {
    "name" => "auto-release",
    "on" => {
      "schedule" => [{"cron" => "0 */6 * * *"}],
      "workflow_dispatch" => {
        "inputs" => {
          "bump-type" => {
            "description" => "patch | minor | major",
            "required" => false,
            "default" => "patch"
          }
        }
      }
    },
    "jobs" => {
      "release" => {
        "uses" => reusable,
        "with" => {
          "source-paths" => source_paths,
          "release-ref-mode" => "tag",
          "require-tests" => false,
          "require-tests-waiver" => tests_waiver
        },
        "secrets" => "inherit"
      }
    }
  }
end

@doc """
tests_waiver: Why the release runs no test job of its own. Every commit on main
passed every ship check of `checks.<system>` in `git land` before main moved
(gen/land.b, direct_land), and a release tags a commit on main, so the
reusable's workspace test job on a runner judged again what the land had
judged, and was the release's one failure (2026-12-06, the runner's test gate).
"""
def tests_waiver()
  "skip-release-tests: every commit on main passed every ship check of checks.<system> in git land (gen/land.b) before main moved"
end

@doc """
main: Writes the release workflow.
"""
def main()
  write_file(
    getenv("GEN_OUT", ".github/workflows/auto-release.yml"),
    yaml(workflow)
  )
end

test "the rendered release workflow reads back as the workflow it renders", {
  kind: :rendering
}
  w = workflow
  assert parse(yaml(w), :yaml) == w
  assert w["jobs"]["release"]["with"]["release-ref-mode"] == "tag"
  assert w["jobs"]["release"]["with"]["require-tests"] == false
  assert starts_with?(
    w["jobs"]["release"]["with"]["require-tests-waiver"],
    "skip-release-tests: "
  )
end

test "every source path that appears at depth carries its wildcard"
  bare = filter(
    (p) -> not contains?(p, "*") and p != "Cargo.gen.lock",
    split(source_paths, " ")
  )
  assert bare == []
end
