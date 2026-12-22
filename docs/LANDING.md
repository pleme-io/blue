---
kind: explanation
summary: "how a change reaches main fast without losing a test: batched lands, releases beside main, settled locks, tests skipped only by identity, suites run on runners (design, 2026-11-10)"
---

# LANDING: faster to main, with every test still meaning what it meant

Status: DESIGN, 2026-11-10. Owner of the design: this file. `gen/land.b`
and `.github/workflows/land.yml` are the code it changes; `docs/TESTING.md`
owns what the suite contains. The tier ledger at the end is the only place
a status is claimed.

Operator, 2026-11-10: *"from everything we have experienced is there any
way we can speed up this pipeline while maintaining quality"*, then, to the
five changes below: *"I agree with all these, let's cash in on all their
benefits."*

## 1. Receipts (measured 2026-11-10)

| Receipt | Cost |
|---|---|
| one land reaches main at a time, at 30 to 60 minutes of CI each, with about six sessions landing | a branch waited hours in the queue |
| every `release: workspace v0.0.N` commit on main rewrites `Cargo.toml`, `Cargo.lock` and about 340 lines of `Cargo.gen.lock` | every branch that touches a lock conflicts on rebase; a land waited 24 minutes on one release run |
| `git land` refused five rebases in one day with "Cargo.gen.lock conflict beyond what regenerating can settle"; each was settled by hand with the same three commands | a human or an agent in the loop for a mechanical step |
| every land reruns the whole workspace (2,383 tests) and every `gen/*.b` test, even for a change to one crate | CI time spent re-proving what did not change |
| four agents ran full suites on cid (10 cores) at once: load 24, the build budget at 0, every agent queued for an hour, two agents stopped mid-work | local suites competed with each other and with CI's own run of the same suite |

## 2. Destination

A change reaches main in the time its own tests take, not the time the
queue takes. Every test that runs means what it meant before; a test is
skipped only when its exact identity already passed. Nothing about the
release history, the locks or the queue needs a human.

## 3. The five changes

| # | Change | Where | Quality |
|---|---|---|---|
| L1 | **Batched lands.** When several lands are queued, the turn tests them together: main plus each queued branch in queue order, as one tree. Green: main fast-forwards through all of them. Red: the batch splits in halves and each half is tested, until the breaking branch is alone and returned to its owner. | `gen/land.b`, `land.yml` | the same or stronger: branches are tested as they will run together |
| L2 | **Releases beside main.** The release takes its version from tags and writes the bumped `Cargo.toml`, `Cargo.lock` and `Cargo.gen.lock` in a detached commit beside main, reachable only by its tag `vX.Y.Z`, and publishes from that tag. Main never receives a release commit, so `release_hold` in `gen/land.b` is off for a repository whose auto-release runs in tag mode. | substrate `rust-auto-release.yml` (a new input, off by default for the fleet, on for blue), blue `auto-release.yml` | the same: the published crates and the tag are built from the same tree |
| L3 | **Locks settle themselves.** When a land's rebase stops only on `Cargo.gen.lock` (and `Cargo.lock`), land takes main's `Cargo.gen.lock`, runs `gen build .`, checks `cargo metadata --locked`, and continues. Any other conflict still stops. | `gen/land.b` | the same: it is the exact command a person ran, checked by the same sha tie |
| L4 | **Tests skipped only by identity.** CI keeps blue's test store (H3 rung 3: a test is keyed by the b3 identity of the test and everything it reaches) across runs; a test whose identity already passed is reported cached, never re-run. Cargo tests run for the crates the change touches and the crates that depend on them, sharded across runners; the full suite runs post-merge and nightly. | `ci.yml`, `land.yml`, `post-merge.yml` | the same: a skip needs an identical identity, and the full suite still runs on main |
| L5 | **Suites run on runners, not laptops.** An agent or a person verifies with `git land --dry` (CI runs the suite on runners and reports) and runs locally only the tests of what they changed. | agent briefs, `CLAUDE.md`, the `fan-out` skill | the same suite, run once in the place built for it |

Two fixes ride along: the land queue never waits on a stale ticket (a land
that ends removes its ticket, landed 2026-11-10), and `gen/heni-gate.b`
returns to green by recording the packages it has no row for, so a red gate
means something again.

## 4. Order

L3 and L5 first (small, and they remove the manual stops today); L2 next
(it removes the cause of most lock conflicts); L1 (the largest gain); L4
(needs the shared test store wired into CI).

## 5. Hardening after four parallel lands (2026-11-12)

| Receipt (measured 2026-11-11/12) | Change |
|---|---|
| R1: four lands (h7, h8, h9, h10) cancelled each other's runs for about two hours and main never moved: a `--watch` run again composed and pushed `land/batch-h7/speed` again (runs 43139583615 to 43150756893, four cancelled), and one land built batches under another branch's name | One land per branch: a `--watch` land takes a lock, `held/` beside its log, that only one `mkdir` makes, naming its pid. A second `--watch` of the branch attaches: it prints the first land's log as it grows and ends with its code and reason, and it pushes nothing. A land without `--watch` refuses while one holds the branch. A lock whose pid no longer runs is taken over. A land stops when its worktree's branch is no longer the one it holds (`moved_home`). `land.yml` no longer cancels a running run when its ref is pushed again: `cancel-in-progress` is on only when the repository variable `BLUE_LAND_CANCEL_IN_PROGRESS=on`. A land that joins while a batch runs waits in `wait_turn` and pushes nothing until the run ends. |
| R2: three lands wrote one shared `land.log` and overwrote each other; one land exited 1 with no word and left its ticket | Each land keeps its log and its exit record under the repository's common git directory, at `.git/land/<slug>/` (the slug its ticket carries); the land prints the path first. Every end goes through `quit(code, why)`: the reason reaches the terminal, the log and `exit`. A red run now ends "run N is red at JOB" (`end_reason`), where it ended with a bare 1 before. A ticket with no heartbeat for 30 minutes and no live run that stands for it (`stale_tickets`) is reaped by the next land that waits, which says so. A land following its own run beats, so its ticket stays alive. A verdict whose ticket is gone (`stale_verdicts`) has no reader, since a land reads its verdict only beside its ticket; the next land that waits reaps it too (six stayed behind on 2026-11-11/12). |
| R3: reds came about 25 minutes into a run: reuse-ratchet at 26.4 min (run 43143400946), the `land` check at 23.3 min (run 43147715519), each late in a flake-check shard | A `first-gates` job in `ci.yml` runs beside the suite as soon as blue is built: the prose gates and the census ratchets (`gen/prepush.b --first-gates`). A red one stops the run through stop-on-red. It does not gate the suite, so a green land takes no longer. Off: `BLUE_LAND_FIRST_GATES=off`. `cargo fmt` stays the first step of the cargo-test job. |

`BLUE_LAND_POLL_SECONDS` sets how often a land polls (default 60); the fixture tests run at 1.

A land's regen keeps every pin `Bluefile.lock` holds (`blue lock --keep .`), so it rewrites only what its own change touches. Receipt, 2026-12-21: the docs-only `iphone-plan` land ran `blue lock .`, re-pinned every bidama to its upstream head (396 lines of `Bluefile.lock`), and went red on checks its change never reached. `BLUE_LAND_PINS=float` restores the old regen (`pins_of`, `regen_steps` in `gen/land.b`); any other value is refused. To move pins on purpose, run `blue lock .` in a commit of its own and land that.

A land's regen renders each generator `nix/ship-tier.json` checks on the head core (`checks.head`) by its nix build for the land's system (`BLUE_LAND_SYSTEM`), so it commits the bytes that generator's fresh check renders ([OBLIGATION-GRAPH.md](OBLIGATION-GRAPH.md) §5, OG.1). `BLUE_LAND_HEAD_REGEN=off` runs them on the land's own blue, as before; any other value than on or off is refused (`head_regen_of`, `head_regen_env` in `gen/land.b`).

A pre-merge land builds only the checks that changed (`BLUE_LAND_SCOPE=changed`, the default). It evaluates every check's `.drvPath` once at origin/main and once at the candidate, one `nix eval --json` per revision, and builds only the checks whose path differs. An equal path is the derivation main already judged, so the land skips it and lists it as `➖ unchanged`. A new check counts as changed; a removed one is named and has nothing to build. If origin/main does not evaluate, every check counts as changed. `BLUE_LAND_SCOPE=all` builds every check, as before; any other value is refused with exit 2 (`scope_of`, `scoped_names` in `gen/land.b`).

## 6. L4: a test runs only when what it reads changed (plan, 2026-11-30)

Operator, 2026-11-30: *"marry tests to what was actually changed ... automate
that in bluelang [and pleme-io/actions] so that we are always smart about
this."*

### 6.1 Receipts (measured 2026-11-30)

| Receipt | Cost |
|---|---|
| eight green lands, runs 43748407883 to 46421242057: the slowest flake-check shard took 97 to 144 minutes and `cargo test` 76 to 99; the shard is the long pole of every land over 40 minutes | a land took 107 to 154 minutes |
| run 46399590502, `cargo test`: `distribution.rs` took 3672 s, all of it `every_bidama_passes_its_own_tests`, which runs every bidama's own tests in one thread; the `bidama-test-*` checks of the same run ran the same tests, one derivation per package and level | 61 minutes of one job re-proved what a check of the same run proved |
| the same run: `reader_in_blue.rs` took 586 s, and the `reader-differential` check ran the same target with the same arguments | 10 minutes, twice |
| eight checks are a substrate workspace `cargo test` (`conformance`, `no-leak`, `ir-conformance`, `conformance-three-way`, `network`, `kiwari`, `reader-differential`, `blue-alsa`); each compiles the workspace in its own derivation. cargo-ci dealt the checks into shards by name: one shard held three of them and took 92 minutes, another held none and took 5 | the land waited on its unluckiest shard |
| a land runs on hosted runners, which have no `SUI_CACHE_URL`: no check output reaches the next run, so every land builds every check from cache.nixos.org and source | nothing is ever skipped by identity |
| the eight workspace checks take `src = ./.`, the whole tree, so any commit, a docs edit included, gives them a new identity (measured: one line appended to this file moved `checks.aarch64-darwin.no-leak` from `08gxyp3y…` to `5n5i1p9n…`) | a cache alone would skip none of them |
| `blue-lang-pkg` compiles the distribution in, so a one-bidama edit changes the `blue` every `bidama-test-*` check runs | a cache alone reruns every bidama's tests on a one-bidama change |

### 6.2 Destination

A check is a function of its inputs, keyed by content identity. A land builds
the checks whose identity changed and substitutes every other one from a cache
the next land can read. A test runs once per land, in its content-addressed
form. A program in blue reads the change and names the affected checks and
crates; it fails closed, so a path it cannot place selects everything. The
full uncached suite stays on main and nightly as the safety net, so a skip never
rests on a guess.

### 6.3 Phases

| # | Phase | Where | What it cuts |
|---|---|---|---|
| L4.1 | **One run per test per land.** `cargo test` on a land ref skips each test a flake check of the same run holds (`held_elsewhere` in `gen/proof.b`). Main and the nightly run every test. Off: `BLUE_LAND_SKIP_HELD=off` | `gen/proof.b`, `gen/ci.b` | about 71 minutes of the `cargo test` job |
| L4.2 | **Shards dealt by weight.** Heaviest first, each check to the lightest shard; a workspace `cargo test` check weighs 40, any other 1. The dealer is blue, a pleme-io/actions action any flake can use; cargo-ci takes it with `flake-check-plan: weighted`. Off: `BLUE_FLAKE_CHECK_PLAN=round-robin` | `pleme-io/actions/flake-check-plan`, substrate `cargo-ci.yml`, `gen/ci.b` | the slowest shard falls to about one workspace check alone |
| L4.3 | **Check outputs outlive the run.** After a shard builds, it pushes each check's output (a check's `$out` is small and holds no closure). Every shard pulls before it builds. On fleet runners the store is sui (`sui-cache-push`); on hosted runners it is a `file://` cache in the Actions cache. GitHub lets a branch read only its own caches and main's, so the post-merge run on main takes the land's artifact and saves it under main's scope | pleme-io/actions, `post-merge.yml` | every check whose identity holds becomes a download |
| L4.4 | **Identities that hold.** Each workspace check takes `lib.fileset` of what its crates and tests read, not `./.`; a missing input fails loudly in the sandbox. The `bidama-test-*` checks run a `blue` without the compiled-in distribution and read only `reachOf` their package, so a one-bidama change reruns only the packages that reach it | `flake.nix`, `nix/project.nix` | a docs or one-bidama change rebuilds only what reads it |
| L4.5 | **The affected set, in blue.** `blue-affected` (pleme-io/actions, `run.b`) reads `BASE...HEAD`, maps each path to the Bluefile rows whose declared inputs hold it and to the workspace crates whose directory holds it plus their reverse dependencies, and answers the flake checks and the `cargo test -p` list. A path it cannot place selects everything. `gen/prepush.b`'s `selection` and the land's CI read the same answer | pleme-io/actions, `gen/prepush.b`, `gen/ci.b` | a one-crate change tests that crate and what depends on it |
| L4.6 | **Cargo targets as check rows, compiled once.** The conformance family (four checks, one test binary, four environments) runs from one compile: substrate's workspace runner takes an environment per run | substrate `workspace-tests.nix`, `flake.nix` | three workspace compiles per land |
| L4.7 | **Receipts.** Land time before and after, on a docs-only, a one-bidama and a one-crate change | this file | |

Order: L4.1 and L4.2 first (no cache needed, the largest cut today), then L4.3
with L4.4 (a cache is worth only the identities that hold), then L4.5 and L4.6.

## 6b. L6: CI is a fast path, never a dependency (2026-12-08)

Operator, 2026-12-08: *"cut the vestiges, stick to what's actually going on."*

### Receipts (measured 2026-12-08)

| Receipt | Cost |
|---|---|
| a six-bidama land (ded5f370) committed, believed queued, then sat 27h: no `land-*` ref existed on origin (the watcher died before `enqueue`, leaving no ticket, no lock, no log), and nothing anywhere reported the silence | a day of delivery lost to an invisible non-queue |
| `follow`'s branch-push arm ended `quit(1, "no run appeared in a minute")` when CI never took the pushed branch — with Actions dark by default (PLEME_CI) and the runner plane degraded, a land that HAD enqueued and pushed would still die 60 s later | the queue could only ever drain through CI |
| `enqueue` printed `no queue ticket` and continued, so a land whose ticket push failed watched a turn it did not hold | a second invisible-parking shape |

### The cut

| Change | Where | Quality |
|---|---|---|
| **L6.1 Local drain.** A pushed branch that no CI run takes within `BLUE_LAND_CI_GRACE` minutes (10 by default) drains locally: the land runs the same pre-merge checks a direct land builds, and a green tree fast-forwards main itself, leaving ticket and beats as any landed run does. A red check ends the land through `check_before_push`; its ticket is reaped by the next lander (R2). | `gen/land.b` (`ci_dark_grace`, `grace_of`, `await_run`, `local_drain`) | the same battery a direct land runs, judged by the same nix checks; CI remains the fast path when the plane is up |
| **L6.2 Ticket-or-quit.** `enqueue` ends the land (exit 2) when its ticket push fails, instead of continuing without a place in the queue. | `gen/land.b` | a land is either visible in the queue or it stops loudly |
| **L6.3 Queue-darkness visibility.** The drain says why it drained, in the log and on the terminal; the atalaia row this implies (a `land-*` ticket older than a bound with no beat and no run) belongs to the monitoring plane, not to this repo, and is specced there. | `gen/land.b`, monitoring plane (out of repo) | silence about the queue becomes a line a person reads |

What is NOT cut: the one-writer law (R1 locks, `wait_turn`, batch proving),
lock self-settling (L3), the reaping of stale tickets (R2), and the CI fast
path itself when Actions is on and runners are healthy — batching and
first-gates are worth their cost exactly then.

## 7. Tier ledger

| Item | Tier |
|---|---|
| L2 | live (2c3ea8b0, `release-ref-mode: tag`): v0.0.193 is tagged at cafef4c8, a commit beside main that main does not contain; main's `[workspace.package].version` stays 0.0.192 and gained no release commit; crates.io serves 0.0.193. `gen/land.b` reads the workflow (`releases_beside_main?`) and turns `release_hold` off, so no land waits on a release run |
| L6.1 | built 2026-12-08, not yet run on a dark plane: `ci_dark_grace`/`grace_of`/`await_run`/`local_drain` in `gen/land.b`, with the boundary test red on a mutant that drains before the grace; the enqueue refusal is unit-shaped (`ticket-or-quit`). The first land on a dark plane that reaches its grace is the live proof |
| L6.2 | built 2026-12-08: `enqueue` quits (2) on a failed ticket push; a fixture with an unreachable remote is the next red run when the fixture harness grows one |
| L4.1 | built 2026-11-30, not yet run on a land: `held_elsewhere` and `land_args` in `gen/proof.b`; the proof step of `ci.yml` passes the ref and `BLUE_LAND_SKIP_HELD`. Locks: a land skips exactly the held tests and main skips none (red when the skip reaches main or the off switch is ignored); each held test is still defined where its row says and its holder is still declared (red when the holder text changes). `cargo test -p blue-lang-pkg --test distribution -- --skip every_bidama_passes_its_own_tests` on cid: 14 passed, 1 filtered out, 46.8 s, where CI spent 3672 s on the 15. The first land measures the cut on a runner |
| L4.2 | built 2026-11-30, not yet run on a land: `pleme-io/actions/flake-check-plan` (`run.b`, 13 tests: each heavy check gets a shard of its own, every check is dealt once and no shard is empty, the deal does not depend on order; three mutants each turn a test red), substrate `cargo-ci.yml` `flake-check-plan: weighted`, `gen/ci.b` renders it with 10 shards. Lands in that order: actions, substrate, blue |
| L4.3 to L4.7 | DESIGN (6.3) |
| L5 | DESIGN |
| ship tier and budget gate | built 2026-11-30 (docs/TESTING.md, the tier table): seven checks moved to the assurance tier of `nix/check-tiers.nix`, off, out of the shard plan; `checks.check-tiers` and `checks.project-fixture` lock it, each red on a broken tier at evaluation. The `budget` job measures each land against `gen/ci-budget.baseline` (600 s) and reports; it refuses one only with `budget.enforce = true` in `nix/check-tiers.nix` (false by default); no land has run it yet. pending-shard-weights: L4.2 deals the shards by a fixed weight per workspace `cargo test` check, not by measured time; measured weights wait until each shard records its derivations' durations (nix prints no end time today) |
| L1 | built 2026-11-10, no real batch run yet: `land_batch` in `gen/land.b`. A ticket now names its land's HEAD. The land at the front of the queue rebases main plus up to 7 lands queued after it into one tree, pushes it to `land/batch-<slug>`, and halves a red batch (`bisect`) until the breaking land is alone. A queued land reads its verdict from `land-verdict/<at>/<slug>`, and its `--watch` ends with it. Off: `--no-batch`, or the repository variable `BLUE_LAND_BATCH=off`: the turn refuses a batch, land.yml fails it at a step of its own, and the leader lands alone. Tested locally: pure tests of batch formation, halving and blame (8 mutants of `bisect`, `halves`, `batch_of`, `undecided` and `verdict_of` each turn a test red), and fixture tests with a fake `gh`: a green batch lands two lands in one run, a red batch lands its leader and blames the other with no run of its own, a blamed land's watch ends with the reason, `--no-batch` takes no one, the turn refuses a batch while off (8 driver mutants red, the land without batching among them). Only CI proves a batch run on real runners fast-forwarding main through several lands, the turn and absorb-release on a batch ref, and two real clients passing a verdict |
| L3 | built 2026-11-10: `catch_up` in `gen/land.b` settles each commit whose rebase stops only on the locks, and `--no-regen` keeps the old stop. Four fixture tests run a fake `gen` and `cargo` on `PATH`: two commits settled one by one, a conflicted `Cargo.lock`, a lock that fails `--locked`, and a lock beside a source conflict. The first three went red on the old refusal, then green; the fourth guards the stop that stays. Dropping the `--locked` check or the `--no-regen` guard turns them red. No test runs the real `gen build .` on blue's workspace; the first land that settles on a real release is the proof |
| a batch holds every land it names | built 2026-11-11: run 43028336649 on `land/batch-service/component-bidamas` was green and held none of that land's commits. Its leader had been blamed alone, and the back half of the batch ran under the leader's name. The worktree reflog also shows a later compose for the same land that held none of its commits, because another git had moved that worktree's HEAD. Now, before any suite runs, `try_batch` proves that the tree holds each land: each own commit reaches the tree by patch-id (`git cherry`) or by its rebased identity (author, author time, subject). A land that the tree does not hold leaves the batch. It gets a `land-alone/<at>/<slug>` notice beside its ticket, keeps its ticket and its place, and lands alone next. A batch ref takes the name of the first land it holds. Every exit that reports "landed" first proves that main holds the branch's commits; if not, it exits 1 and names the missing commits. A stale `index.lock` in the land's own worktree (older than the land, no process holding it) stops the land before it rebases and names the path. Five fixture tests: red on the old driver, green on the new one |
| stale queue ticket fix | live (80fbc8e3) |
| heni-gate rows | DESIGN |
| R2: a log and an exit record per land, a reason on every end, stale tickets reaped | built 2026-11-12 (§5). Fixture tests, red on the old driver, then green: two lands of two branches keep two logs; a red run ends "run 100 is red at ci / check / cargo-test" on the terminal, in the log and in `exit`; a ticket two hours old with no heartbeat is reaped with a message. The first real land after this commit is the live proof |
| R3: first gates beside the suite | built 2026-11-12 (§5): `first_gates` in `gen/prepush.b` (a test red when the ratchets leave the list), the `first-gates` job in `ci.yml`. Time to first red for a docs-only failure (a hand edit to the generated README, two dry lands pushed 20 s apart): 26.6 min on main's ci.yml (run 43186773560, flake-check 1/6) and 21.0 min with first-gates (run 43186819534, `generated-readme-fresh`); from the end of the blue job, 20.0 min and 12.0 min. The first-gates job itself took 11.7 min, so it is the next thing to make smaller |
| R1: one land per branch, attach, no cancel on a second push | built 2026-11-12 (§5). Fixture tests: a second `--watch` of a held branch attaches, pushes nothing and ends with the holder's code, and a plain land refuses (red on the old driver: it pushed `land/topic`); a dead holder's lock is taken over; `land.yml`'s `cancel-in-progress` reads `BLUE_LAND_CANCEL_IN_PROGRESS` (red on the old `true`); two lands that join during a running batch push nothing until it ends, cancel nothing, and form the next batch (green on the old driver too: `settle` already waited, so this test locks it). No real run has attached yet |
