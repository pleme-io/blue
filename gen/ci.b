@moduledoc """
ci: blue's CI workflow, rendered from blue (docs/TESTING.md T5). The workflow
holds no logic of its own: it builds blue once, then hands each question to the
blue binary or to nix. The `check` job is substrate's `cargo-ci.yml`, because
it carries the git credentials a private pleme-io git dependency needs; that
job runs `nix flake check` (every check of the ship tier: `checks`, without the
post-merge rows and, while it is off, the assurance tier of
`nix/check-tiers.nix`) and `cargo test`, which the suite proof (`gen/proof.b`)
narrows to the crates it does not cover. A land
also runs the first gates (`gen/prepush.b --first-gates`), the consumer sweep
(`gen/consumers.b`), the stop-on-red watcher and the budget gate (`gen/land.b`).

    blue run gen/ci.b
"""

use("deeta", %i[parse yaml])

use("retsu", %i[first last reject])

use("shisutemu", %i[status_of stdout_of])

use("tesuto", [:needs_blue])

@doc """
blue_out: The expression a step reads the built blue's store path from.

    blue_out #=> "${{ steps.blue.outputs.out-path }}"
"""
def blue_out()
  "${{ steps.blue.outputs.out-path }}"
end

@doc """
held: The condition every job after the first holds to: the land run holds
the land turn, or the run is no land.

    held #=> "needs.blue.outputs.held != 'false'"
"""
def held()
  "needs.blue.outputs.held != 'false'"
end

@doc """
quick: The ship tier and suite placement of the quick world, as
`nix/ship-tier.json` declares them: every trusted job on plo's pool, the heavy
suite on a version tag.

    quick["ship"]["runner"] #=> "pleme-public-build"
    quick["suite"]["on"] #=> "tag"
    quick["rust"]["tests"] #=> "nix"
"""
def quick()
  {
    "ship" => {"runner" => "pleme-public-build"},
    "suite" => {"on" => "tag"},
    "rust" => {"tests" => "nix"}
  }
end

@doc """
cargo_test_input: Whether the check job runs `cargo test`: never while the
tiers build Rust's tests as nix checks (`rust.tests` is "nix", one
`rust-test-<crate>` check per member, cached in the store), and as the proof
decides while they say "cargo".

    cargo_test_input(quick) #=> "${{ false }}"
    cargo_test_input({"rust" => {"tests" => "cargo"}}) #=> "${{ needs.blue.outputs.proven != 'true' || needs.blue.outputs.test-args != '' }}"
"""
def cargo_test_input(tiers)
  if (tiers["rust"] or {})["tests"] == "cargo"
    "${{ needs.blue.outputs.proven != 'true' || needs.blue.outputs.test-args != '' }}"
  else
    "${{ false }}"
  end
end

@doc """
runs_on: The runner a job asks for: a pull request, which a fork can open, on
GitHub's runner; every trusted run on the ship pool the tiers name, which never
overflows to GitHub's.

    runs_on(quick) #=> "${{ github.event_name == 'pull_request' && 'ubuntu-latest' || 'pleme-public-build' }}"
"""
def runs_on(tiers)
  "${{ github.event_name == 'pull_request' && 'ubuntu-latest' || '#{tiers["ship"]["runner"]}' }}"
end

@doc """
suite_push: The pushes that run the heavy suite, by the tiers' `suite.on`: a
version tag; `main` or `land` also every push to main, as before the quick world.

    suite_push(quick) #=> {"tags" => ["v*"]}
    suite_push({"suite" => {"on" => "land"}}) #=> {"branches" => ["main"], "tags" => ["v*"]}
"""
def suite_push(tiers)
  if tiers["suite"]["on"] == "tag"
    {"tags" => ["v*"]}
  else
    {"branches" => ["main"], "tags" => ["v*"]}
  end
end

@doc """
tiers: The ship tier and suite placement `nix/ship-tier.json` declares, beside
`nix/check-tiers.nix`, which carries them too.
"""
def tiers()
  json_read(read_file(path_join(getenv("GEN_ROOT", "."), "nix/ship-tier.json")))
end

@doc """
whole_suite: The `cargo test` arguments of the whole suite, as `gen/proof.b
--test-args` answers for an unproven commit: what CI runs whenever the proof
step cannot say which crates are left.

    whole_suite #=> "--workspace --no-fail-fast"
"""
def whole_suite()
  "--workspace --no-fail-fast"
end

@doc """
on_land: A job condition that also asks the run to be a push to a land ref,
unless the repository variable `name` is off.

    on_land("BLUE_LAND_STOP_ON_RED") #=> "${{ needs.blue.outputs.held != 'false' && github.event_name == 'push' && startsWith(github.ref_name, 'land/') && vars.BLUE_LAND_STOP_ON_RED != 'off' }}"
"""
def on_land(name)
  "${{ #{held} && github.event_name == 'push' && startsWith(github.ref_name, 'land/') && vars.#{name} != 'off' }}"
end

@doc """
build_blue: The step that builds blue from this checkout, as `steps.blue`.

    build_blue["uses"] #=> "pleme-io/actions/nix-build@main"
"""
def build_blue()
  {
    "id" => "blue",
    "uses" => "pleme-io/actions/nix-build@main",
    "with" => {
      "flake-ref" => ".#default",
      "github-token" => "${{ secrets.GITHUB_TOKEN }}"
    }
  }
end

@doc """
from_closure: The steps a later job takes to build blue: nix, then the closure
the first job exported, then the build, which the closure answers.

    count(from_closure) #=> 5
"""
def from_closure()
  [
    {"uses" => "actions/checkout@v4"},
    {
      "uses" => "pleme-io/actions/nix-setup@main",
      "with" => {"github-token" => "${{ secrets.GITHUB_TOKEN }}"}
    },
    {
      "uses" => "actions/download-artifact@v4",
      "continue-on-error" => true,
      "with" => {
        "name" => "blue-closure",
        "path" => "${{ runner.temp }}/blue-closure"
      }
    },
    {
      "continue-on-error" => true,
      "run" => "nix copy --from \"file://$RUNNER_TEMP/blue-closure\" --no-check-sigs \"$(cat \"$RUNNER_TEMP/blue-closure/out-path\")\""
    },
    build_blue
  ]
end

@doc """
blue_job: The first job: build blue, take the land turn on a land, read the
suite proof, and export the closure for the jobs that build it again.

    blue_job(quick)["outputs"]["held"] #=> "${{ steps.turn.outputs.held }}"
"""
def blue_job(tiers)
  {
    "runs-on" => runs_on(tiers),
    "permissions" => {"contents" => "read", "actions" => "read"},
    "outputs" => {
      "proven" => "${{ steps.proof.outputs.proven }}",
      "test-args" => "${{ steps.proof.outputs.test-args }}",
      "held" => "${{ steps.turn.outputs.held }}"
    },
    "steps" => [
      {"uses" => "actions/checkout@v4"},
      build_blue,
      {
        "name" => "take the land turn before the suite runs",
        "id" => "turn",
        "if" => "${{ github.event_name == 'push' && startsWith(github.ref_name, 'land/') && !startsWith(github.ref_name, 'land/dry-') && vars.BLUE_LAND_TURN != 'off' }}",
        "env" => {
          "GH_TOKEN" => "${{ github.token }}",
          "BLUE_LAND_BATCH" => "${{ vars.BLUE_LAND_BATCH }}"
        },
        "run" => join_lines(
          [
            "held=\"$(#{blue_out}/bin/blue run --quiet gen/land.b -- --turn \"$GITHUB_RUN_ID\" \"$GITHUB_REF_NAME\" \"$GITHUB_SHA\")\"",
            "echo \"held=$held\" >> \"$GITHUB_OUTPUT\""
          ]
        )
      },
      {
        "name" => "read the suite proof noted on this commit, and the crates it does not cover",
        "id" => "proof",
        "continue-on-error" => true,
        "env" => {"BLUE_LAND_SKIP_HELD" => "${{ vars.BLUE_LAND_SKIP_HELD }}"},
        "run" => join_lines(
          [
            "proven=\"$(#{blue_out}/bin/blue run --quiet gen/proof.b -- --verify HEAD)\"",
            "echo \"proven=$proven\" >> \"$GITHUB_OUTPUT\"",
            "args=\"$(#{blue_out}/bin/blue run --quiet gen/proof.b -- --test-args \"$proven\" \"$GITHUB_REF_NAME\")\" || args=\"#{whole_suite}\"",
            "echo \"test-args=$args\" >> \"$GITHUB_OUTPUT\""
          ]
        )
      },
      {
        "name" => "export blue's closure for the jobs that build it again",
        "continue-on-error" => true,
        "env" => {"OUT" => blue_out},
        "run" => join_lines(
          [
            "nix copy --to \"file://$RUNNER_TEMP/blue-closure?compression=zstd\" \"$OUT\"",
            "echo \"$OUT\" > \"$RUNNER_TEMP/blue-closure/out-path\""
          ]
        )
      },
      {
        "uses" => "actions/upload-artifact@v4",
        "continue-on-error" => true,
        "with" => {
          "name" => "blue-closure",
          "path" => "${{ runner.temp }}/blue-closure",
          "retention-days" => 1
        }
      }
    ]
  }
end

@doc """
check_job: substrate's cargo-ci flow: `nix flake check` in shards, and `cargo
test` over what the suite proof does not cover: the whole suite on an unproven
commit, and on a proven one the crates the proof leaves out
(`gen/proof.b --test-args`). A proof step that answers nothing, or whose
crate list fails, runs the whole suite (whole_suite). On a land the suite
skips the tests a flake check of the same run holds (`gen/proof.b`
held_elsewhere). The shards are dealt by weight (`flake-check-plan:
weighted`, pleme-io/actions/flake-check-plan), so each workspace `cargo test`
check gets a shard of its own; `BLUE_FLAKE_CHECK_PLAN=round-robin` deals them by
name as before. It grants
`actions: read`, because substrate's `runner-resolve.yml`, which cargo-ci
calls, asks for it, and GitHub refuses to start a run whose caller grants
less.

    check_job(quick)["uses"] #=> "pleme-io/substrate/.github/workflows/cargo-ci.yml@main"
    check_job(quick)["with"]["flake-check-plan"] #=> "${{ vars.BLUE_FLAKE_CHECK_PLAN || 'weighted' }}"
    check_job(quick)["permissions"]["actions"] #=> "read"
"""
def check_job(tiers)
  {
    "needs" => "blue",
    "if" => "${{ #{held} }}",
    "uses" => "pleme-io/substrate/.github/workflows/cargo-ci.yml@main",
    "permissions" => {"contents" => "read", "actions" => "read"},
    "with" => {
      "test-args" => "${{ needs.blue.outputs.test-args || '#{whole_suite}' }}",
      "runner" => runs_on(tiers),
      "test-runner" => runs_on(tiers),
      "cargo-test" => cargo_test_input(tiers),
      "closure-artifact" => "blue-closure",
      "flake-check-shards" => "${{ fromJSON(vars.BLUE_FLAKE_CHECK_SHARDS || '10') }}",
      "flake-check-plan" => "${{ vars.BLUE_FLAKE_CHECK_PLAN || 'weighted' }}"
    },
    "secrets" => "inherit"
  }
end

@doc """
first_gates_job: On a land, the gates `gen/prepush.b --first-gates` names, so
a red one stops the run minutes in.

    first_gates_job(quick)["if"] #=> on_land("BLUE_LAND_FIRST_GATES")
"""
def first_gates_job(tiers)
  {
    "needs" => "blue",
    "if" => on_land("BLUE_LAND_FIRST_GATES"),
    "runs-on" => runs_on(tiers),
    "steps" => append(
      from_closure,
      [
        {
          "id" => "gates",
          "env" => {"BLUE" => "#{blue_out}/bin/blue"},
          "run" => join_lines(
            [
              "echo \"checks=$(\"$BLUE\" run --quiet gen/prepush.b -- --first-gates x86_64-linux)\" >> \"$GITHUB_OUTPUT\"",
              "dirname \"$BLUE\" >> \"$GITHUB_PATH\""
            ]
          )
        },
        {
          "uses" => "pleme-io/actions/nix-flake-check@main",
          "with" => {
            "only" => "${{ steps.gates.outputs.checks }}",
            "github-token" => "${{ secrets.GITHUB_TOKEN }}"
          }
        }
      ]
    )
  }
end

@doc """
consumers_job: Every consumer of blue checked at this blue (`gen/consumers.b
sweep`).

    contains?(last(consumers_job(quick)["steps"])["run"], "gen/consumers.b sweep --clone") #=> true
"""
def consumers_job(tiers)
  {
    "needs" => "blue",
    "if" => "${{ #{held} }}",
    "runs-on" => runs_on(tiers),
    "steps" => append(
      from_closure,
      [
        {
          "run" => "#{blue_out}/bin/blue gen/consumers.b sweep --clone \"$RUNNER_TEMP/consumers\""
        }
      ]
    )
  }
end

@doc """
stop_on_red_job: On a land, a watcher that cancels the run at the first red
job (`gen/land.b --stop-on-red`).

    stop_on_red_job(quick)["permissions"]["actions"] #=> "write"
"""
def stop_on_red_job(tiers)
  {
    "needs" => "blue",
    "if" => on_land("BLUE_LAND_STOP_ON_RED"),
    "continue-on-error" => true,
    "runs-on" => runs_on(tiers),
    "permissions" => {"contents" => "read", "actions" => "write"},
    "steps" => append(
      from_closure,
      [
        {
          "env" => {"GH_TOKEN" => "${{ github.token }}"},
          "run" => "#{blue_out}/bin/blue run --quiet gen/land.b -- --stop-on-red \"$GITHUB_RUN_ID\""
        }
      ]
    )
  }
end

@doc """
budget_job: On a land, the budget gate: once every ship job before it is green,
`gen/land.b --budget` measures the ship tier's wall time against the budget
`gen/ci-budget.baseline` records, and refuses a land past it only while
`nix/check-tiers.nix` declares `budget.enforce = true`. A ship job skipped by its own
switch does not skip the gate. Off: BLUE_LAND_BUDGET=off.

    budget_job(["blue", "check"], quick)["needs"] #=> ["blue", "check"]
"""
def budget_job(ship, tiers)
  {
    "needs" => ship,
    "if" => "${{ !cancelled() && !failure() && #{held} && github.event_name == 'push' && startsWith(github.ref_name, 'land/') && vars.BLUE_LAND_BUDGET != 'off' }}",
    "runs-on" => runs_on(tiers),
    "permissions" => {"contents" => "read", "actions" => "read"},
    "steps" => append(
      from_closure,
      [
        {
          "env" => {"GH_TOKEN" => "${{ github.token }}"},
          "run" => "#{blue_out}/bin/blue run --quiet gen/land.b -- --budget \"$GITHUB_RUN_ID\""
        }
      ]
    )
  }
end

@doc """
jobs_of: The jobs, from the lock's manifest: the consumer sweep runs only when
the Bluefile declares the `consumers` check that holds its program.

    map(first, map_entries(jobs_of({"checks" => {"consumers" => {}}}, quick))) #=> ["blue", "budget", "check", "consumers", "first-gates", "stop-on-red"]
    map(first, map_entries(jobs_of({"checks" => {}}, quick))) #=> ["blue", "budget", "check", "first-gates", "stop-on-red"]
"""
def jobs_of(manifest, tiers)
  base = {
    "blue" => blue_job(tiers),
    "check" => check_job(tiers),
    "first-gates" => first_gates_job(tiers),
    "stop-on-red" => stop_on_red_job(tiers)
  }
  suite = if (manifest["checks"] or {})["consumers"].nil?
    base
  else
    assoc(base, "consumers", consumers_job(tiers))
  end
  assoc(
    suite,
    "budget",
    budget_job(
      reject((n) -> n == "stop-on-red", map(first, map_entries(suite))),
      tiers
    )
  )
end

@doc """
workflow: The whole workflow: on the pushes the tiers send the heavy suite to
(suite_push), a pull request, by hand, and as the reusable flow land.yml calls,
whose `held` output says whether the land holds its turn.

    workflow({}, quick)["name"] #=> "ci"
    workflow({}, quick)["on"]["push"] #=> {"tags" => ["v*"]}
    workflow({}, quick)["on"]["workflow_call"]["outputs"]["held"]["value"] #=> "${{ jobs.blue.outputs.held }}"
"""
def workflow(manifest, tiers)
  {
    "name" => "ci",
    "on" => {
      "push" => suite_push(tiers),
      "pull_request" => {"branches" => ["main"]},
      "workflow_dispatch" => {},
      "workflow_call" => {
        "outputs" => {
          "held" => {
            "description" => "false when a land run does not hold the land turn (gen/land.b --turn); empty otherwise",
            "value" => "${{ jobs.blue.outputs.held }}"
          }
        }
      }
    },
    "permissions" => {"contents" => "read"},
    "jobs" => jobs_of(manifest, tiers)
  }
end

@doc """
hand_workflows: The workflows still written by hand: debt that only shrinks. A
workflow leaves this list when a `generate` row renders it; a new workflow is
rendered from its first commit.

    count(hand_workflows) #=> 6
"""
def hand_workflows()
  %w[
    .github/workflows/gen-spec.yml
    .github/workflows/land.yml
    .github/workflows/post-merge.yml
    .github/workflows/registry-flakehub.yml
    .github/workflows/registry-sui.yml
    .github/workflows/runner-overflow.yml
  ]
end

@doc """
unrendered: The workflow files no `generate` row renders and the hand list
does not hold: each is refused.

    unrendered([".github/workflows/a.yml", ".github/workflows/b.yml"], [".github/workflows/a.yml"], []) #=> [".github/workflows/b.yml"]
    unrendered([".github/workflows/b.yml"], [], [".github/workflows/b.yml"]) #=> []
"""
def unrendered(files, outputs, hand)
  reject((f) -> member?(f, outputs) or member?(f, hand), files)
end

@doc """
stale_hand: The hand list's entries that a `generate` row now renders or that
no longer exist: each must leave the list, so the debt shrinks as it is paid.

    stale_hand([".github/workflows/a.yml"], [".github/workflows/a.yml"], [".github/workflows/a.yml", ".github/workflows/gone.yml"]) #=> [".github/workflows/a.yml", ".github/workflows/gone.yml"]
"""
def stale_hand(files, outputs, hand)
  filter((h) -> member?(h, outputs) or not member?(h, files), hand)
end

@doc """
workflow_files: The workflow files under a project root, as project paths.

    workflow_files("/nonexistent") #=> []
"""
def workflow_files(root)
  dir = path_join(root, ".github/workflows")
  if is_dir?(dir)
    sort_keyed(
      (f) -> f,
      map(
        (f) -> ".github/workflows/#{path_basename(f)}",
        filter((f) -> ends_with?(f, ".yml") or ends_with?(f, ".yaml"), ls(dir))
      )
    )
  else
    []
  end
end

@doc """
manifest: What the lock says of this project.
"""
def manifest()
  lock = path_join(getenv("GEN_ROOT", "."), "Bluefile.lock")
  json_read(read_file(lock))["manifest"]
end

@doc """
main: Writes the checks workflow.
"""
def main()
  write_file(
    getenv("GEN_OUT", ".github/workflows/ci.yml"),
    yaml(workflow(manifest, tiers))
  )
end

test "the rendered workflow reads back as the workflow it renders", {
  kind: :rendering
}
  w = workflow({"checks" => {"consumers" => {}}}, quick)
  assert parse(yaml(w), :yaml) == w
end

test "every job after the first waits on blue and on the land turn"
  jobs = jobs_of({"checks" => {"consumers" => {}}}, quick)
  later = filter((e) -> first(e) != "blue", map_entries(jobs))
  assert count(later) == 5
  assert every?(
    (e) -> last(e)["needs"] == "blue" or member?("blue", last(e)["needs"]),
    later
  )
  assert every?((e) -> contains?(last(e)["if"], held), later)
end

test "the budget gate waits on every ship job and on no watcher, and judges the run it sits in"
  jobs = jobs_of({"checks" => {"consumers" => {}}}, quick)
  gate = jobs["budget"]
  assert gate["needs"] == %w[blue check consumers first-gates]
  assert contains?(gate["if"], "vars.BLUE_LAND_BUDGET != 'off'")
  assert contains?(gate["if"], "!failure()")
  assert contains?(
    last(gate["steps"])["run"],
    "gen/land.b -- --budget \"$GITHUB_RUN_ID\""
  )
  assert jobs_of({}, quick)["budget"]["needs"] == %w[blue check first-gates]
end

test "a project with no consumers check renders no sweep"
  assert jobs_of({}, quick)["consumers"].nil?
end

test "a proven commit still runs cargo test over the crates its proof leaves out, and a silent proof step runs the whole suite"
  args = blue_job(quick)["outputs"]["test-args"]
  assert args == "${{ steps.proof.outputs.test-args }}"
  step = retsu::find_first((s) -> s["id"] == "proof", blue_job(quick)["steps"])
  assert contains?(
    step["run"],
    "gen/proof.b -- --test-args \"$proven\" \"$GITHUB_REF_NAME\""
  )
  assert step["env"]["BLUE_LAND_SKIP_HELD"] == "${{ vars.BLUE_LAND_SKIP_HELD }}"
  cargo = check_job(assoc(quick, "rust", {"tests" => "cargo"}))["with"]
  assert cargo["test-args"] ==
    "${{ needs.blue.outputs.test-args || '--workspace --no-fail-fast' }}"
  assert cargo["cargo-test"] ==
    "${{ needs.blue.outputs.proven != 'true' || needs.blue.outputs.test-args != '' }}"
  assert check_job(quick)["with"]["cargo-test"] == "${{ false }}"
end

test "a proof step whose crate list fails on a proven commit still runs the whole suite, never none"
  dir = temp_dir("proof-step")
  mkdir_p(path_join(dir, "bin"))
  fake = path_join(dir, "bin/blue")
  write_file(
    fake,
    unlines(
      ["#!/bin/sh", "case \"$*\" in *--verify*) echo true ;; *) exit 1 ;; esac"]
    )
  )
  exec_capture("chmod", "+x", fake)
  step = retsu::find_first((s) -> s["id"] == "proof", blue_job(quick)["steps"])
  out = path_join(dir, "outputs")
  ran = exec_capture(
    "env",
    "GITHUB_OUTPUT=#{out}",
    "bash",
    "--noprofile",
    "--norc",
    "-eo",
    "pipefail",
    "-c",
    replace(step["run"], blue_out, dir)
  )
  assert ran.status == 0
  assert read_file(out) == unlines(["proven=true", "test-args=#{whole_suite}"])
  rm_rf(dir)
end

test "the proof step falls back to the whole suite gen/proof.b answers for an unproven commit"
  needs_blue(self_exe)
  answered = exec_capture(
    self_exe,
    "run",
    "--quiet",
    path_join(getenv("GEN_ROOT", "."), "gen/proof.b"),
    "--",
    "--test-args",
    "false"
  )
  assert status_of(answered) == 0
  assert stdout_of(answered) == whole_suite
end

test "a land's proof step skips the tests its flake checks hold, and main's runs every test"
  needs_blue(self_exe)
  answer = fn(ref)
    stdout_of(
      exec_capture(
        "env",
        "BLUE_LAND_SKIP_HELD=",
        self_exe,
        "run",
        "--quiet",
        path_join(getenv("GEN_ROOT", "."), "gen/proof.b"),
        "--",
        "--test-args",
        "false",
        ref
      )
    )
  end
  assert starts_with?(
    answer("land/topic"),
    "#{whole_suite} -- --skip every_bidama_passes_its_own_tests"
  )
  assert answer("main") == whole_suite
end

test "every workflow is rendered by a generate row or held as hand debt, and paid debt leaves the list"
  root = getenv("GEN_ROOT", ".")
  files = workflow_files(root)
  outputs = map((e) -> last(e)["output"], map_entries(manifest["generated"]))
  assert member?(".github/workflows/ci.yml", outputs)
  assert unrendered(files, outputs, hand_workflows) == []
  assert stale_hand(files, outputs, hand_workflows) == []
end

test "a workflow written by hand outside the list is refused, and a rendered one may not stay on it"
  files = %w[.github/workflows/ci.yml .github/workflows/new.yml]
  outputs = [".github/workflows/ci.yml"]
  assert unrendered(files, outputs, []) == [".github/workflows/new.yml"]
  assert stale_hand(files, outputs, [".github/workflows/ci.yml"]) ==
    [".github/workflows/ci.yml"]
end

test "every job of the suite runs on the ship pool, and only a pull request on GitHub's"
  jobs = jobs_of({"checks" => {"consumers" => {}}}, quick)
  pool = runs_on(quick)
  placed = map(
    fn(e)
      j = last(e)
      if j["runs-on"].nil?
        [j["with"]["runner"], j["with"]["test-runner"]]
      else
        [j["runs-on"]]
      end
    end,
    map_entries(jobs)
  )
  assert every?((rs) -> every?((r) -> r == pool, rs), placed)
  assert contains?(pool, "'pleme-public-build'")
  assert not contains?(pool, "vars.")
  assert suite_push({"suite" => {"on" => "tag"}})["branches"].nil?
end
