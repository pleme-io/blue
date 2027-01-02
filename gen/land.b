use("gitto", %i[as_tester ask changed_generated changed_generated_in])
use("hadome")
use("hizuke", [:rfc3339_of_ms])
use("kakehashi/hyouka", %i[build_system store_words])
use("kazu", [:min])
use("moji", %i[after_first before_first includes take_chars])
use("retsu", %i[find_first first reject second])
use("shisutemu", %i[status_of stderr_of stdout_of])
use("shuugou", [:difference])
use("tesuto", [:needs_blue])

@doc """
land_ref: The branch a landing pushes to. CI runs the suite the scope selects on
it and fast-forwards main to it when green; a dry landing runs the suite and only
rehearses the fast-forward.

    land_ref("blue/toolchain-friction", false) #=> "land/blue/toolchain-friction"
    land_ref("blue/toolchain-friction", true) #=> "land/dry-blue/toolchain-friction"
"""
def land_ref(slug, dry)
  if dry
    "land/dry-#{slug}"
  else
    "land/#{slug}"
  end
end

@doc """
scoped_slug: The slug with the prefix land.yml reads: a prose landing runs the
gates that read prose, and land.yml refuses a prefix its own `--scope` disputes.

    scoped_slug("docs-row", "prose") #=> "prose-docs-row"
    scoped_slug("docs-row", "whole") #=> "docs-row"
"""
def scoped_slug(slug, scope)
  if scope == "prose"
    "prose-#{slug}"
  else
    slug
  end
end

@doc """
slug_for: The slug a landing takes: the one given, else the branch, else the
short commit when HEAD is main or no branch.

    slug_for(nil, "blue/toolchain-friction", "8bd5119") #=> "blue/toolchain-friction"
    slug_for(nil, "main", "8bd5119") #=> "8bd5119"
    slug_for("hard-blocks", "main", "8bd5119") #=> "hard-blocks"
"""
def slug_for(given, branch, short)
  if not given.nil?
    given
  elsif branch == "" or branch == "main" or branch == "HEAD"
    short
  else
    branch
  end
end

@doc """
land_args: The words after the program: an optional slug and the flags, in any
order. --dry rehearses, --watch follows the run and takes its turn, --proven
runs the suite and pushes its proof (gen/proof.b) so CI skips cargo test.
--no-queue, --no-regen and --no-prose each turn one default off.

    land_args(["--watch", "x"]) #=> {slug: "x", dry: false, watch: true, queue: true, regen: true, prose: true, proven: false}
    land_args(["--no-queue", "--no-regen", "--no-prose", "--proven"]) #=> {slug: nil, dry: false, watch: false, queue: false, regen: false, prose: false, proven: true}
"""
def land_args(words)
  plain = reject((w) -> starts_with?(w, "--"), words)
  {
    slug: if plain == []
      nil
    else
      first(plain)
    end,
    dry: member?("--dry", words),
    watch: member?("--watch", words),
    queue: not member?("--no-queue", words),
    regen: not member?("--no-regen", words),
    prose: not member?("--no-prose", words),
    proven: member?("--proven", words)
  }
end

@doc """
unknown_flag: The first flag land does not know, so a misspelt off switch stops
the landing rather than leaving the default on; nil when all are known.

    unknown_flag(["x", "--watch", "--requeue=1", "--queue-minutes=5"]) #=> nil
    unknown_flag(["--no-qeueu"]) #=> "--no-qeueu"
"""
def unknown_flag(words)
  find_first(
    fn(w)
      starts_with?(w, "--") and
        not member?(
          w,
          %w[
            --dry
            --watch
            --proven
            --no-queue
            --no-regen
            --no-prose
            --no-batch
            --direct
            --compose-in-place
          ]
        ) and
        not starts_with?(w, "--requeue=") and
        not starts_with?(w, "--queue-minutes=")
    end,
    words
  )
end

@doc """
direct_next: What a direct land does after a push to main failed, from the push's
output and whether it left tracked files changed: retry when main moved first
(another pusher won the race), commit the regenerated files the pre-push gate
wrote and retry, or stop when a gate is red for any other reason, since a retry
cannot fix it.

    direct_next(" ! [remote rejected] HEAD -> main (cannot lock ref)", false) #=> :retry
    direct_next(" ! [rejected] HEAD -> main (fetch first)", false) #=> :retry
    direct_next("prepush: 1 red: regen .", true) #=> :commit_regen
    direct_next("prepush: 1 red: cargo fmt", false) #=> :stop
"""
def direct_next(text, dirty)
  if contains?(text, "rejected")
    :retry
  elsif dirty
    :commit_regen
  else
    :stop
  end
end

@doc """
direct_check_of: What a direct land builds before it pushes to main, from
BLUE_LAND_DIRECT. By default (`pre-merge`) it is `:pre_merge`, every check CI
builds for a land: each attribute of the flake's `checks.<system>`, which leaves
out only the post-merge tier. `project` is `:project`, the Bluefile rows'
aggregate `checks.<system>.project` alone, which leaves the flake's own checks
to CI after main moves. `prepush-only` is `:off`, the pre-push gates alone. Any
other value is refused, and land stops on it.

    direct_check_of(nil) #=> :pre_merge
    direct_check_of("project") #=> :project
    direct_check_of("prepush-only") #=> :off
    direct_check_of("sometimes") #=> {refused: "sometimes"}
"""
def direct_check_of(v)
  if v.nil? or v == "" or v == "pre-merge"
    :pre_merge
  elsif v == "project"
    :project
  elsif v == "prepush-only"
    :off
  else
    {refused: v}
  end
end

@doc """
direct_steps: What a direct land runs after each rebase and before its push, from
what it builds (direct_check_of) and whether it regenerates (`--no-regen` turns
that off). First comes `:regen`: the lock and every generated file the rebase
left stale, committed as a queued land commits them. Then comes the build of the
checks, so they judge the tree the push carries. With the checks off
(`prepush-only`) it runs neither, the old path: the pre-push gate regenerates
and the land commits what it wrote.

    direct_steps(:pre_merge, true) #=> [:regen, :pre_merge]
    direct_steps(:project, false) #=> [:project]
    direct_steps(:off, true) #=> []
"""
def direct_steps(check, regen)
  if check == :off
    []
  elsif regen
    [:regen, check]
  else
    [check]
  end
end

@doc """
check_names_words: The evaluation that lists the flake's checks on `system`.
CI lists them the same way to deal them into its flake-check shards.

    check_names_words("x86_64-linux") #=> ["nix", "eval", "--json", ".#checks.x86_64-linux", "--apply", "builtins.attrNames"]
"""
def check_names_words(system)
  [
    "nix",
    "eval",
    "--json",
    ".#checks.#{system}",
    "--apply",
    "builtins.attrNames"
  ]
end

@doc """
check_targets: The flake attributes a direct land builds for `check` on
`system`. For `:project` it is the one aggregate `checks.<system>.project`. For
`:pre_merge` it is each of `names`, the flake's checks as check_names_words
lists them. A check whose inputs did not change is a store or cache hit. A check
that runs blue builds again whenever blue does, and every Bluefile row runs
blue.

    check_targets(:project, "x86_64-linux", []) #=> [".#checks.x86_64-linux.project"]
    check_targets(:pre_merge, "x86_64-linux", ["blue-fmt", "project"]) #=> [".#checks.x86_64-linux.blue-fmt", ".#checks.x86_64-linux.project"]
"""
def check_targets(check, system, names)
  chosen = if check == :project
    ["project"]
  else
    names
  end
  map((n) -> ".#checks.#{system}.#{n}", chosen)
end

@doc """
check_saying: What a direct land says before it builds `targets`: the one
aggregate for `:project`, and for `:pre_merge` how many of the flake's checks.

    check_saying(:project, "x86_64-linux", [".#checks.x86_64-linux.project"]) #=> "building .#checks.x86_64-linux.project before main moves"
    check_saying(:pre_merge, "x86_64-linux", [".#checks.x86_64-linux.a", ".#checks.x86_64-linux.b"]) #=> "building the 2 checks of .#checks.x86_64-linux before main moves"
"""
def check_saying(check, system, targets)
  if check == :project
    "building #{first(targets)} before main moves"
  else
    "building the #{count(targets)} checks of .#checks.#{system} before main moves"
  end
end

@doc """
scope_of: Which of the flake's checks a pre-merge land builds, from
BLUE_LAND_SCOPE: `:changed` (unset, empty or `changed`) builds only the checks
whose derivation differs from origin/main's, since an equal derivation is the
one main already judged; `:all` (`all`) builds every check. Any other value is
refused, and land stops on it.

    scope_of(nil) #=> :changed
    scope_of("changed") #=> :changed
    scope_of("all") #=> :all
    scope_of("some") #=> {refused: "some"}
"""
def scope_of(v)
  if v.nil? or v == "" or v == "changed"
    :changed
  elsif v == "all"
    :all
  else
    {refused: v}
  end
end

@doc """
drv_paths_words: The one evaluation that maps every check of `flake` on
`system` to its derivation path, so a revision costs one evaluation, not one
per check.

    drv_paths_words(".", "x86_64-linux") #=> ["nix", "eval", "--json", ".#checks.x86_64-linux", "--apply", "builtins.mapAttrs (n: c: c.drvPath)"]
"""
def drv_paths_words(flake, system)
  [
    "nix",
    "eval",
    "--json",
    "#{flake}#checks.#{system}",
    "--apply",
    "builtins.mapAttrs (n: c: c.drvPath)"
  ]
end

@doc """
changed_checks: The checks of `now` whose derivation path differs from the one
`was` holds, in `now`'s order. Both are `[name, drvPath]` pairs, as json_parse
reads drv_paths_words' answer. A check `was` lacks is new, so it counts as
changed.

    changed_checks([["a", "1"], ["b", "2"]], [["a", "1"], ["b", "3"], ["c", "4"]]) #=> ["b", "c"]
"""
def changed_checks(was, now)
  map((p) -> first(p), reject((p) -> drv_in(was, first(p)) == second(p), now))
end

@doc """
gone_checks: The checks `was` holds and `now` lacks: removed, so a change, with
nothing left to build.

    gone_checks([["a", "1"], ["b", "2"]], [["a", "1"]]) #=> ["b"]
"""
def gone_checks(was, now)
  map((p) -> first(p), filter((p) -> drv_in(now, first(p)).nil?, was))
end

@doc """
drv_in: The derivation path `pairs` holds for check `name`, or nil.

    drv_in([["a", "1"]], "a") #=> "1"
    drv_in([["a", "1"]], "b") #=> nil
"""
def drv_in(pairs, name)
  hit = find_first((p) -> first(p) == name, pairs)
  if hit.nil?
    nil
  else
    second(hit)
  end
end

@doc """
main_drv_paths: origin/main's checks on `system` as `[name, drvPath]` pairs,
evaluated from the commit itself. An evaluation that fails answers nil, and
then every check counts as changed.
"""
def main_drv_paths(system)
  ref = "git+file://#{cwd}?rev=#{ask(%w[rev-parse origin/main])}"
  got = exec_capture(*drv_paths_words(ref, system))
  if status_of(got) == 0
    json_parse(stdout_of(got)) rescue nil
  end
end

@doc """
scoped_names: The checks a pre-merge land builds on `system` under `scope`:
every check for `:all`, and for `:changed` those whose derivation differs from
origin/main's. It says how many it builds, and names the unchanged ones as
`➖ unchanged`.
"""
def scoped_names(scope, system, held)
  if scope == :all
    check_names(system, held)
  else
    now = listed_or_stop(drv_paths_words(".", system), system, held)
    was = main_drv_paths(system)
    if was.nil?
      say(
        "origin/main's checks on #{system} did not evaluate, so every check counts as changed"
      )
      map((p) -> first(p), now)
    else
      changed = changed_checks(was, now)
      kept = reject((n) -> member?(n, changed), map((p) -> first(p), now))
      gone = gone_checks(was, now)
      say(
        "#{to_s(count(changed))} of #{to_s(count(now))} checks changed since origin/main; #{to_s(count(kept))} unchanged, #{to_s(count(gone))} removed"
      )
      if not retsu::is_empty(kept)
        say("➖ unchanged: #{join(kept, " ")}")
      end
      if not retsu::is_empty(gone)
        say("removed: #{join(gone, " ")}")
      end
      changed
    end
  end
end

@doc """
check_names: The names of the flake's checks on `system`, read as CI reads them.
A land that cannot list them, or lists none, stops with exit 1 and names
BLUE_LAND_SYSTEM, since a build of no check judges nothing.
"""
def check_names(system, held)
  listed_or_stop(check_names_words(system), system, held)
end

@doc """
ended_badly: How a command that did not succeed ended, from its exit `status`:
a signal leaves -1 (exec_capture) or 128 and its number (a shell between).

    ended_badly(1) #=> "failed with exit 1"
    ended_badly(-1) #=> "was killed by a signal; out of memory is the usual cause"
    ended_badly(137) #=> "was killed by signal 9; out of memory is the usual cause"
    ended_badly(143) #=> "was killed by signal 15"
"""
def ended_badly(status)
  if status == -1
    "was killed by a signal; out of memory is the usual cause"
  elsif status == 137
    "was killed by signal 9; out of memory is the usual cause"
  elsif status > 128 and status < 160
    "was killed by signal #{to_s(status - 128)}"
  else
    "failed with exit #{to_s(status)}"
  end
end

@doc """
unlisted: Why a land has no checks to build on `system`, from the listing's
exit `status` and the `names` it answered (nil when it is not JSON).

    unlisted(1, nil, "s") #=> "the evaluation that lists the flake's checks on s failed with exit 1"
    unlisted(0, nil, "s") #=> "the evaluation that lists the flake's checks on s answered no list"
    unlisted(0, [], "s") #=> "the flake lists no checks on s"
"""
def unlisted(status, names, system)
  if status != 0
    "the evaluation that lists the flake's checks on #{system} #{ended_badly(status)}"
  elsif names.nil?
    "the evaluation that lists the flake's checks on #{system} answered no list"
  else
    "the flake lists no checks on #{system}"
  end
end

@doc """
listed_or_stop: What the evaluation `words` lists of the flake's checks on
`system`. A land that cannot list them, or lists none, stops with exit 1, says
which of the two it is (unlisted) and names BLUE_LAND_SYSTEM.
"""
def listed_or_stop(words, system, held)
  listed = exec_capture(*words)
  names = if status_of(listed) == 0
    json_parse(stdout_of(listed)) rescue nil
  end
  if names.nil? or names == []
    tell(
      join_lines(
        [
          "#{unlisted(status_of(listed), names, system)}, so a direct land cannot judge this tree; set BLUE_LAND_SYSTEM to a system the flake checks, or land past the checks with BLUE_LAND_DIRECT=prepush-only",
          stderr_of(listed)
        ]
      )
    )
    direct_exit(held, 1)
  end
  names
end

@doc """
check_before_push: Build `check` (direct_check_of) on the rebased tree, so a
red check stops a direct land before main moves, as it stops a queued land's
CI.
"""
def check_before_push(check, held)
  system = build_system(getenv("BLUE_LAND_SYSTEM"))
  names = if check == :pre_merge
    scoped_names(scope_of(getenv("BLUE_LAND_SCOPE")), system, held)
  else
    []
  end
  if check == :pre_merge and retsu::is_empty(names)
    say("no check changed since origin/main, so none is built")
  else
    build_targets(check_targets(check, system, names), check, system, held)
  end
end

@doc """
build_targets: Build `targets` and stop the land with exit 1 when one is red.
"""
def build_targets(targets, check, system, held)
  say(check_saying(check, system, targets))
  words = append(
    %w[build --no-link --keep-going],
    store_words(getenv("BLUE_LAND_STORE"))
  )
  if exec_check("nix", *append(words, targets)) != 0
    tell(
      "the pre-merge checks are red on #{system}, so main stays where it is; fix the red check, or land past the checks with BLUE_LAND_DIRECT=prepush-only; BLUE_LAND_SYSTEM names the system they build for"
    )
    direct_exit(held, 1)
  end
end

@doc """
direct_step: Run one step of direct_steps, and end the land with exit 1 when it
fails: `:regen` refreshes the lock and every generated file and commits them
(regen_failure), and `:pre_merge` or `:project` builds those checks
(check_before_push).
"""
def direct_step(step, held)
  if step == :regen
    failed = regen_failure(".")
    if not failed.nil?
      tell(failed)
      direct_exit(held, 1)
    end
  else
    check_before_push(step, held)
  end
end

@doc """
push_words: How a direct land pushes HEAD to main after `steps`. When the
pre-merge checks ran, they judged the tree in nix, so the push runs no host
pre-push gate (BLUE_PREPUSH_OFF=1): those gates run the same programs outside
the sandbox, where a host fault (no cargo on the machine, a bidama the host
cannot reach) reds a tree the checks passed. Otherwise the pre-push gates
judge it.

    push_words([:regen, :pre_merge]) #=> ["env", "BLUE_PREPUSH_OFF=1", "git", "push", "origin", "HEAD:main"]
    push_words([:project]) #=> ["git", "push", "origin", "HEAD:main"]
    push_words([]) #=> ["git", "push", "origin", "HEAD:main"]
"""
def push_words(steps)
  if member?(:pre_merge, steps)
    %w[env BLUE_PREPUSH_OFF=1 git push origin HEAD:main]
  else
    %w[git push origin HEAD:main]
  end
end

@doc """
direct_land: Land HEAD on main directly, for while another agent pushes main
directly and the queue's turns keep being reset: rebase onto main, run `steps`
(direct_steps: commit the regeneration the rebase needs, then build the checks
direct_check_of names), push (push_words), and on a failure do what
direct_next says, up to `tries` times. `held` is the machine's land lock
(take_machine), let go at every end. Land reads no stdin; start it with stdin
closed (`git land --direct < /dev/null`) when it runs in the background, as a
land started with `&` and stdin open died on 2026-11-20.
"""
def direct_land(tries, held, steps)
  if tries == 0
    tell("main kept moving under the push; land again")
    direct_exit(held, 1)
  end
  fetch_main
  rebased = git_at(".", %w[rebase origin/main])
  if status_of(rebased) != 0
    git_at(".", %w[rebase --abort])
    tell("the rebase onto main conflicts; resolve it, then land again")
    direct_exit(held, 1)
  end
  map((s) -> direct_step(s, held), steps)
  pushed = exec_capture(*push_words(steps))
  if status_of(pushed) == 0
    say("on main: #{trim(ask(%w[rev-parse --short HEAD]))}")
    direct_exit(held, 0)
  end
  said = "#{stdout_of(pushed)}#{stderr_of(pushed)}"
  regenerated = changed_generated
  next = direct_next(said, regenerated != [])
  if next == :stop
    tell(said)
    direct_exit(held, 1)
  elsif next == :commit_regen
    git_at(".", append(%w[add --], regenerated))
    git_at(".", %w[commit -qm regen])
    say("committed the pre-push gate's regenerated files; pushing again")
  else
    say("main moved first; rebasing and pushing again")
  end
  direct_land(tries - 1, held, steps)
end

@doc """
direct_exit: End a direct land with a code, letting go of the machine's land
lock it holds first, so the next land of the machine takes it without waiting
for this pid to be gone.

    let_go_machine(nil, "1") #=> nil
"""
def direct_exit(held, code)
  let_go_machine(held, own_pid)
  exit_with(code)
end

@doc """
count_flag: The count a `--name=N` flag gives, else the default; nil for a value
that is no count, which land refuses.

    count_flag(["--requeue=0"], "--requeue=", 2) #=> 0
    count_flag([], "--requeue=", 2) #=> 2
    count_flag(["--requeue=many"], "--requeue=", 2) #=> nil
"""
def count_flag(words, name, otherwise)
  given = find_first((w) -> starts_with?(w, name), words)
  if given.nil?
    otherwise
  else
    n = to_int(after_first(given, "="))
    if n.nil? or n < 0
      nil
    else
      n
    end
  end
end

@doc """
requeue_of: How many times a land rebases onto a main that moved first and lands
again: the count `--requeue=N` gives, else 2. `--requeue=0` turns it off, and
then a land behind main refuses instead of rebasing; a value that is no count is
nil, and land refuses it.

    requeue_of(["--watch"]) #=> 2
    requeue_of(["--watch", "--requeue=0"]) #=> 0
    requeue_of(["--requeue=many"]) #=> nil
"""
def requeue_of(words)
  count_flag(words, "--requeue=", 2)
end

@doc """
own_job?: Whether a job, as `gh run view --json jobs` names it, is one of the
land's own rather than its suite: the fast-forward and stop-on-red, at the top
of land.yml or inside a reusable it calls.

    own_job?("fast-forward") #=> true
    own_job?("ci / stop-on-red") #=> true
    own_job?("ci / check / cargo-test") #=> false
"""
def own_job?(name)
  member?(retsu::last(split(name, " / ")), %w[fast-forward stop-on-red])
end

@doc """
moved_main?: Whether a land run's jobs, as `gh run view --json jobs` lists
them, failed only at the fast-forward with every CI job green: the failure a
main that moved first causes, and the one a rebase can fix.

    moved_main?([]) #=> false
"""
def moved_main?(jobs)
  forward = filter((j) -> json_get(j, :name) == "fast-forward", jobs)
  ci = reject((j) -> own_job?(json_get(j, :name)), jobs)
  forward != [] and
    every?((j) -> json_get(j, :conclusion) == "failure", forward) and
    every?((j) -> member?(json_get(j, :conclusion), %w[success skipped]), ci)
end

@doc """
lands_ahead: The land runs that are still running on another ref, oldest first,
as `gh run list --json databaseId,headBranch,status` lists them. A dry land moves
no main, so it holds nobody up.

    lands_ahead([], "land/x") #=> []
"""
def lands_ahead(runs, ref)
  sort_keyed(
    (r) -> json_get(r, :databaseId),
    filter(
      fn(r)
        branch = json_get(r, :headBranch)
        live?(r) and
          branch != ref and
          starts_with?(branch, "land/") and
          not starts_with?(branch, "land/dry-")
      end,
      runs
    )
  )
end

@doc """
live?: Whether a run, as `gh run list --json status` lists it, has not finished.

    live?(json_parse("{\"status\":\"waiting\"}")) #=> true
    live?(json_parse("{\"status\":\"completed\"}")) #=> false
"""
def live?(r)
  member?(
    json_get(r, :status),
    %w[queued in_progress requested waiting pending]
  )
end

@doc """
stamp: A UTC time, as RFC 3339 text or `gh`'s createdAt, as the number
YYYYMMDDHHMMSS, which orders as the time does.

    stamp("2026-11-10T19:30:05Z") #=> 20_261_110_193_005
    stamp("2026-11-10T19:30:05.120Z") #=> 20_261_110_193_005
"""
def stamp(text)
  to_int(
    replace(replace(replace(take_chars(text, 19), "-", ""), ":", ""), "T", "")
  )
end

@doc """
ticket_name: The branch that holds a land's place in the queue from the time it
first queued, so a land that pushes again keeps its place. No workflow runs on a
`land-queue/` branch.

    ticket_name(20_261_110_193_005, "land/queue/land-turn") #=> "land-queue/20261110193005/queue/land-turn"
"""
def ticket_name(at, ref)
  "land-queue/#{to_s(at)}/#{after_first(ref, "/")}"
end

@doc """
tickets_of: The queue tickets in `git ls-remote` output, each as `{name:, at:,
ref:}`, leaving out those queued before the cutoff: a land that died holds no
place for ever.

    tickets_of("1\trefs/heads/land-queue/20261110193005/a/b", 0) #=> [{name: "land-queue/20261110193005/a/b", at: 20_261_110_193_005, ref: "land/a/b"}]
    tickets_of("1\trefs/heads/land-queue/20261110193005/a", 20_261_111_000_000) #=> []
"""
def tickets_of(text, cutoff)
  marks_of(text, "land-queue", cutoff)
end

@doc """
beat_name: The branch a waiting land renames each minute to say it is alive; a
ticket whose land stopped beating gives up its place.

    beat_name(20_261_110_233_000, "land/fetch/lock-retry") #=> "land-beat/20261110233000/fetch/lock-retry"
"""
def beat_name(at, ref)
  "land-beat/#{to_s(at)}/#{after_first(ref, "/")}"
end

@doc """
beats_of: The heartbeats in `git ls-remote` output, each as `{name:, at:, ref:}`.

    beats_of("1\trefs/heads/land-beat/20261110233000/a") #=> [{name: "land-beat/20261110233000/a", at: 20_261_110_233_000, ref: "land/a"}]
"""
def beats_of(text)
  marks_of(text, "land-beat", 0)
end

@doc """
alive?: Whether a ticket's land still waits: it queued after `since`, or it beat
after `since`. A land whose client died stops beating, and ten minutes later the
lands behind it pass it.

    alive?({at: 5, ref: "land/a"}, [], 4) #=> true
    alive?({at: 1, ref: "land/a"}, [{at: 5, ref: "land/a"}], 4) #=> true
    alive?({at: 1, ref: "land/a"}, [{at: 5, ref: "land/b"}], 4) #=> false
"""
def alive?(ticket, beats, since)
  ticket[:at] >= since or
    find_first((b) -> b[:ref] == ticket[:ref] and b[:at] >= since, beats) != nil
end

@doc """
run_slug: The land a run's branch stands for: its slug without the prose scope,
and a batch's run stands for the land it is named after.

    run_slug("land/batch-h7/speed") #=> "h7/speed"
    run_slug("land/prose-batch-docs-row") #=> "docs-row"
    run_slug("land/h8/reach") #=> "h8/reach"
"""
def run_slug(branch)
  slug = member_slug(branch)
  if starts_with?(slug, "batch-")
    after_first(slug, "-")
  else
    slug
  end
end

@doc """
stale_tickets: The tickets of other lands that died in the queue: queued before
`since`, no heartbeat since, and no live run that stands for them (run_slug). A
land that ended without leaving the queue, as one did on 2026-11-12 with exit 1
and no word, leaves such a ticket; the next land reaps it.

    stale_tickets([{name: "q", at: 1, ref: "land/a"}], [], [], "land/b", 5) #=> [{name: "q", at: 1, ref: "land/a"}]
    stale_tickets([{name: "q", at: 1, ref: "land/a"}], [{at: 6, ref: "land/a"}], [], "land/b", 5) #=> []
    stale_tickets([{name: "q", at: 1, ref: "land/a"}], [], ["land/batch-a"], "land/b", 5) #=> []
    stale_tickets([{name: "q", at: 1, ref: "land/b"}], [], [], "land/b", 5) #=> []
"""
def stale_tickets(tickets, beats, live, ref, since)
  serving = map(run_slug, live)
  filter(
    fn(t)
      t[:ref] != ref and
        not alive?(t, beats, since) and
        not member?(member_slug(t[:ref]), serving)
    end,
    tickets
  )
end

@doc """
stale_verdicts: The verdicts no land will read: a land reads its verdict only
beside its ticket (verdict_on), so a verdict whose ticket is gone, queued before
`since`, was left by a land that ended without removing it, as six were left on
2026-11-11 and 2026-11-12; the next land reaps it.

    stale_verdicts("2\trefs/heads/land-verdict/1/a", "land/b", 5) #=> [{name: "land-verdict/1/a", at: 1, ref: "land/a"}]
    stale_verdicts(unlines(["1\trefs/heads/land-queue/1/a", "2\trefs/heads/land-verdict/1/a"]), "land/b", 5) #=> []
    stale_verdicts("2\trefs/heads/land-verdict/9/a", "land/b", 5) #=> []
    stale_verdicts("2\trefs/heads/land-verdict/1/b", "land/b", 5) #=> []
"""
def stale_verdicts(text, ref, since)
  filter(
    fn(v)
      v[:ref] != ref and
        v[:at] < since and
        head_of(text, ticket_name(v[:at], v[:ref])).nil?
    end,
    verdicts_of(text)
  )
end

@doc """
reap_minutes: After how long a ticket with no sign of life is removed.
"""
def reap_minutes()
  30
end

@doc """
reap: Removes the tickets whose lands are gone.
"""
def reap(ref, runs)
  text = queue_refs
  if not text.nil?
    live = map((r) -> json_get(r, :headBranch), filter(live?, runs))
    beaten = beats_of(text)
    map(
      fn(t)
        gone = net(
          :push,
          "env",
          "BLUE_PREPUSH_OFF=1",
          "git",
          "push",
          "-q",
          "origin",
          ":refs/heads/#{t[:name]}",
          *map(
            (b) -> ":refs/heads/#{b[:name]}",
            filter((b) -> b[:ref] == t[:ref], beaten)
          )
        )
        if status_of(gone) == 0
          say(
            "reaped the stale ticket #{t[:name]}: #{t[:ref]} has no heartbeat in #{to_s(reap_minutes)} minutes and no live run, so its land ended without leaving the queue"
          )
        end
      end,
      stale_tickets(
        tickets_of(text, 0),
        beaten,
        live,
        ref,
        stamp(rfc3339_of_ms(now_ms - reap_minutes * 60000))
      )
    )
    map(
      fn(v)
        gone = net(
          :push,
          "env",
          "BLUE_PREPUSH_OFF=1",
          "git",
          "push",
          "-q",
          "origin",
          ":refs/heads/#{v[:name]}"
        )
        if status_of(gone) == 0
          say(
            "reaped the stale verdict #{v[:name]}: #{v[:ref]} has no ticket beside it, so no land will read it"
          )
        end
      end,
      stale_verdicts(
        text,
        ref,
        stamp(rfc3339_of_ms(now_ms - reap_minutes * 60000))
      )
    )
  end
end

@doc """
marks_of: The marks of a kind in the queue.
"""
def marks_of(text, kind, cutoff)
  filter(
    (t) -> not t[:at].nil? and t[:at] >= cutoff,
    map(
      fn(l)
        name = after_first(l, "refs/heads/")
        rest = after_first(name, "/")
        {
          name:,
          at: to_int(before_first(rest, "/")),
          ref: "land/#{after_first(rest, "/")}"
        }
      end,
      filter((l) -> contains?(l, "refs/heads/#{kind}/"), moji::lines(text))
    )
  )
end

@doc """
queued_at: When the land on a ref first queued: its oldest ticket, else nil.

    queued_at([{name: "q", at: 5, ref: "land/a"}, {name: "p", at: 3, ref: "land/a"}], "land/a") #=> 3
    queued_at([], "land/a") #=> nil
"""
def queued_at(tickets, ref)
  ats = map((t) -> t[:at], filter((t) -> t[:ref] == ref, tickets))
  if ats != []
    reduce(
      fn(m, x)
        if x < m
          x
        else
          m
        end
      end,
      first(ats),
      ats
    )
  end
end

@doc """
place_of: A land run's place in the queue, `[time, run id]`: the time its land
first queued when it holds a ticket, else the time the run was created, as a land
from a client without tickets queues.

    place_of(json_parse("{\"databaseId\":7,\"headBranch\":\"land/a\",\"createdAt\":\"2026-11-10T19:30:05Z\"}"), []) #=> [20_261_110_193_005, 7]
"""
def place_of(run, tickets)
  at = queued_at(tickets, json_get(run, :headBranch))
  [
    if at.nil?
      created = json_get(run, :createdAt)
      if created.nil?
        0
      else
        stamp(created)
      end
    else
      at
    end,
    json_get(run, :databaseId)
  ]
end

@doc """
before?: Whether one place in the queue comes before another: the earlier time,
and on the same second the lower run id.

    before?([1, 9], [2, 3]) #=> true
    before?([2, 3], [2, 9]) #=> true
    before?([2, 9], [2, 3]) #=> false
"""
def before?(p, q)
  first(p) < first(q) or
    first(p) == first(q) and retsu::last(p) < retsu::last(q)
end

@doc """
yields_to: The running land this one stands behind, or nil: two lands that took
the same free turn would each run the suite for one fast-forward, so the one
queued later stops and queues again. The queue goes by the time a land first
queued (place_of), so a land that pushes again never passes one queued before it.

    yields_to([], "land/x", [5, 5], []) #=> nil
"""
def yields_to(runs, ref, mine, tickets)
  find_first((r) -> before?(place_of(r, tickets), mine), lands_ahead(runs, ref))
end

@doc """
waits_behind: The ticket of a land queued before this one and still waiting, or
nil; a land waiting without a run holds its place too, while it is alive?.

    waits_behind([{name: "a", at: 1, ref: "land/a"}, {name: "b", at: 2, ref: "land/b"}], "land/b", 2, [], 0) #=> {name: "a", at: 1, ref: "land/a"}
    waits_behind([{name: "a", at: 1, ref: "land/a"}, {name: "b", at: 2, ref: "land/b"}], "land/a", 1, [], 0) #=> nil
    waits_behind([{name: "a", at: 1, ref: "land/a"}], "land/b", 2, [], 2) #=> nil
"""
def waits_behind(tickets, ref, mine, beats, since)
  find_first(
    (t) -> t[:ref] != ref and t[:at] < mine and alive?(t, beats, since),
    tickets
  )
end

@doc """
first_red: The first CI job that has failed, as `gh run view --json jobs` lists
them, so the rest of its suite can stop; nil while none has. The fast-forward's
refusal is the land's last word, not a suite to stop.

    first_red([]) #=> nil
"""
def first_red(jobs)
  name_of = (j) -> json_get(j, :name)
  red = find_first(
    (j) -> json_get(j, :conclusion) == "failure" and not own_job?(name_of(j)),
    jobs
  )
  if not red.nil?
    name_of(red)
  end
end

@doc """
suite_done?: Whether every CI job has finished, so nothing is left to stop.

    suite_done?([]) #=> false
"""
def suite_done?(jobs)
  ci = reject((j) -> own_job?(json_get(j, :name)), jobs)
  ci != [] and every?((j) -> json_get(j, :status) == "completed", ci)
end

@doc """
release_files: The files a release commit writes: the workspace version and the
two locks that carry it.

    release_files #=> ["Cargo.toml", "Cargo.lock", "Cargo.gen.lock"]
"""
def release_files()
  %w[Cargo.toml Cargo.lock Cargo.gen.lock]
end

@doc """
release_commit?: Whether a commit, as `{subject:, files:}`, is a release commit:
its subject names a workspace release and it writes release files only.

    release_commit?({subject: "release: workspace v0.0.165", files: ["Cargo.toml"]}) #=> true
    release_commit?({subject: "release: workspace v0.0.165", files: ["src/a.rs"]}) #=> false
"""
def release_commit?(c)
  starts_with?(c[:subject], "release: workspace v") and
    c[:files] != [] and
    every?((f) -> member?(f, release_files), c[:files])
end

@doc """
absorbable?: Whether a land whose fast-forward was refused can still reach main
without a new suite: every commit main gained since the land's base is a release
commit, and the land writes no release file, so the tree that reaches main is the
tested tree with main's release files.

    absorbable?([], ["gen/land.b"]) #=> false
"""
def absorbable?(ahead, touched)
  ahead != [] and
    every?(release_commit?, ahead) and
    not writes_release?(touched)
end

@doc """
writes_release?: Whether a land changes a release file, so a release commit
that reaches main under it cannot be absorbed and would refuse its fast-forward.

    writes_release?(["gen/land.b", "Cargo.lock"]) #=> true
    writes_release?(["gen/land.b"]) #=> false
"""
def writes_release?(touched)
  filter((f) -> member?(f, release_files), touched) != []
end

@doc """
releases_live: The auto-release runs, as `gh run list --json
databaseId,event,status,displayTitle` lists them, that can still commit a
release to main: a scheduled tick never bumps, and the push of a release commit
bumps nothing.

    releases_live([]) #=> []
"""
def releases_live(runs)
  filter(
    fn(r)
      live?(r) and
        json_get(r, :event) != "schedule" and
        not starts_with?(json_get(r, :displayTitle), "release: workspace v")
    end,
    runs
  )
end

@doc """
release_hold: Why a land waits before its suite runs, or nil: a release is in
flight and the land changes a release file, so the release commit would move
main under the suite. A land that changes none absorbs the release instead.

    release_hold([], ["Cargo.lock"]) #=> nil
"""
def release_hold(releases, touched)
  if releases != [] and writes_release?(touched)
    "auto-release run #{to_s(json_get(first(releases), :databaseId))} is in flight and this land changes #{join(filter((f) -> member?(f, release_files), touched), ", ")}; it waits for the release commit"
  end
end

@doc """
releases_beside_main?: Whether an auto-release workflow, as its text reads,
releases in tag mode: the release commit sits beside main, reachable only by
its tag, so it never moves main and a land has nothing to wait for. The value
reads the same written plain or quoted, as a rendered workflow writes it.

    releases_beside_main?("      release-ref-mode: tag") #=> true
    releases_beside_main?("      release-ref-mode: \"tag\"") #=> true
    releases_beside_main?("      release-ref-mode: branch") #=> false
    releases_beside_main?("") #=> false
"""
def releases_beside_main?(workflow)
  find_first(
    (l) -> replace(trim(l), "\"", "") == "release-ref-mode: tag",
    moji::lines(workflow)
  ) != nil
end

@doc """
held_by_release: The release hold for a land, or nil when the repository's
auto-release workflow releases beside main: release_hold is then off, since a
release run never writes main.

    held_by_release("release-ref-mode: tag", [], ["Cargo.lock"]) #=> nil
"""
def held_by_release(workflow, releases, touched)
  if not releases_beside_main?(workflow)
    release_hold(releases_live(releases), touched)
  end
end

@doc """
auto_release_workflow: The text of the release workflow.
"""
def auto_release_workflow()
  path = ".github/workflows/auto-release.yml"
  if path_exists(path)
    read_file(path)
  else
    ""
  end
end

@doc """
turn_refusal: Why a land run may not run its suite, or nil when it holds the
turn: an older land still runs, and only one tests at a time against the main it
fast-forwards; or main gained a commit the land was not built on and cannot
absorb, so its fast-forward would be refused after the whole suite.

    turn_refusal(nil, [], ["gen/land.b"]) #=> nil
"""
def turn_refusal(older, ahead, touched)
  if not older.nil?
    "#{json_get(older, :headBranch)} (run #{to_s(json_get(older, :databaseId))}) is older and still running; one land runs its suite at a time"
  elsif ahead != [] and not absorbable?(ahead, touched)
    "main gained #{to_s(count(ahead))} commit(s) this land was not built on"
  end
end

@doc """
refused_turn?: Whether a land run's jobs, as `gh run view --json jobs` lists
them with a `refused` flag per job, show the fast-forward refusing a run that did
not hold the turn: the run never ran its suite, so it lands again whether or not
main moved.

    refused_turn?([]) #=> false
"""
def refused_turn?(jobs)
  find_first((j) -> json_get(j, :refused) == true, jobs) != nil
end

@doc """
turn_step: The name of land.yml's fast-forward step that refuses a run which did
not hold the turn; `git land --watch` reads it from the run's jobs.

    turn_step #=> "refuse a land that does not hold the turn"
"""
def turn_step()
  "refuse a land that does not hold the turn"
end

@doc """
indent_of: How many spaces a line of YAML starts with.

    indent_of("    - main") #=> 4
    indent_of("on:") #=> 0
"""
def indent_of(line)
  length(line) - length(trim(concat(line, "x"))) + 1
end

@doc """
block_under: The lines nested under the first line `key` names, a YAML mapping
key at any depth, up to the next line no deeper than it; [] when no line names it.

    block_under(["on:", "  push:", "    branches: [main]", "  schedule:"], "push:") #=> ["    branches: [main]"]
"""
def block_under(ls, key)
  rest = retsu::drop_while((l) -> trim(l) != key, ls)
  if rest == []
    []
  else
    depth = indent_of(first(rest))
    retsu::take_while(
      (l) -> trim(l) == "" or indent_of(l) > depth,
      drop(1, rest)
    )
  end
end

@doc """
unquoted: A YAML scalar without its quotes.

    unquoted("\"main\"") #=> "main"
    unquoted("main") #=> "main"
"""
def unquoted(text)
  trim(replace(replace(trim(text), "\"", ""), "'", ""))
end

@doc """
main_push_of: How a workflow's push to main starts it: :all when any push to
main does, :paths when only a push that touches its paths does, nil when a push
to main starts it never. A land's fast-forward is a push made with a token that
starts no workflow, so land.yml must start each :all workflow itself.

    main_push_of(unlines(["on:", "  push:", "    branches: [main]"])) #=> :all
    main_push_of(unlines(["\"on\":", "  push:", "    branches:", "      - \"main\"", "    paths:", "      - \"kernel/**\""])) #=> :paths
    main_push_of(unlines(["on:", "  push:", "    branches:", "      - \"land/**\""])) #=> nil
    main_push_of(unlines(["on:", "  workflow_dispatch: {}"])) #=> nil
"""
def main_push_of(yml)
  ls = moji::lines(yml)
  on = if block_under(ls, "on:") == []
    block_under(ls, "\"on\":")
  else
    block_under(ls, "on:")
  end
  push = block_under(on, "push:")
  inline = find_first((l) -> starts_with?(trim(l), "branches: ["), push)
  branches = if inline.nil?
    map(
      (l) -> unquoted(after_first(trim(l), "- ")),
      filter((l) -> starts_with?(trim(l), "- "), block_under(push, "branches:"))
    )
  else
    map(unquoted, split(before_first(after_first(inline, "["), "]"), ","))
  end
  if member?("main", branches)
    if find_first(
      fn(l)
        starts_with?(trim(l), "paths:") or
          starts_with?(trim(l), "paths-ignore:")
      end,
      push
    ).nil?
      :all
    else
      :paths
    end
  end
end

@doc """
dispatched_of: The workflows land.yml's fast-forward job starts on main after it
pushes, as its `for w in ...; do gh workflow run` step names them.

    dispatched_of("        run: for w in a.yml b.yml; do gh workflow run \"$w\" --ref main; done") #=> ["a.yml", "b.yml"]
"""
def dispatched_of(land_yml)
  line = find_first(
    (l) -> contains?(l, "for w in ") and contains?(l, "gh workflow run"),
    moji::lines(land_yml)
  )
  if line.nil?
    []
  else
    split(trim(before_first(after_first(line, "for w in "), ";")), " ")
  end
end

@doc """
undispatched: The workflows a push to main starts that land.yml does not start
after a fast-forward, each with why: ci.yml's suite already ran on the same
commit inside the land run (land.yml calls it), and a :paths workflow would run
on every land if dispatched, since a dispatch ignores the paths.

    get(undispatched, "ci.yml") #=> "the land run already ran ci.yml on this commit"
"""
def undispatched()
  {"ci.yml" => "the land run already ran ci.yml on this commit"}
end

@doc """
batch_off_step: The name of land.yml's fast-forward step that refuses a batch
while the repository variable BLUE_LAND_BATCH is off; the land that pushed it
reads the step and lands alone.

    batch_off_step #=> "refuse a batch while BLUE_LAND_BATCH is off"
"""
def batch_off_step()
  "refuse a batch while BLUE_LAND_BATCH is off"
end

@doc """
batches?: Whether a land tests the lands queued behind it with it when it reaches
the front of the queue (land_batch): on for a land that follows its run and
queues; --no-batch turns it off, and a dry land or one that carries its own proof
(--proven, a proof of its tree alone) lands alone.

    batches?({batch: true, watch: true, queue: true, dry: false, proven: false}) #=> true
    batches?({batch: false, watch: true, queue: true, dry: false, proven: false}) #=> false
    batches?({batch: true, watch: true, queue: true, dry: false, proven: true}) #=> false
"""
def batches?(a)
  a[:batch] and a[:watch] and a[:queue] and not a[:dry] and not a[:proven]
end

@doc """
batch_ref?: Whether a land ref carries a batch, main plus the lands queued behind
the one that pushed it; BLUE_LAND_BATCH=off refuses such a ref at the turn. A
slug that starts with batch- reads as one, as a slug that starts with dry- or
prose- reads as a dry or a prose land.

    batch_ref?("land/batch-a/b") #=> true
    batch_ref?("land/prose-batch-a") #=> true
    batch_ref?("land/land/batch-and-settle") #=> false
"""
def batch_ref?(ref)
  starts_with?(ref, "land/batch-") or starts_with?(ref, "land/prose-batch-")
end

@doc """
batch_off: Why a batch stops while the repository variable BLUE_LAND_BATCH is
off: the turn refuses it and the land that leads it lands alone.

    starts_with?(batch_off, "batching is off") #=> true
"""
def batch_off()
  "batching is off (the repository variable BLUE_LAND_BATCH=off); the land that leads this batch lands alone"
end

@doc """
batch_refusal: Why the turn refuses a land ref, or nil: a batch, while the
repository variable BLUE_LAND_BATCH is off, runs no suite, and the land that
pushed it reads land.yml's batch_off_step and lands alone.

    batch_refusal("land/batch-a", "off") == batch_off #=> true
    batch_refusal("land/a", "off") #=> nil
    batch_refusal("land/batch-a", "") #=> nil
"""
def batch_refusal(ref, setting)
  if setting == "off" and batch_ref?(ref)
    batch_off
  end
end

@doc """
batch_cap: The most lands one batch holds, the one that leads it included; a red
batch of 8 finds its breaking land in at most 3 more runs.

    batch_cap #=> 8
"""
def batch_cap()
  8
end

@doc """
verdict_name: The branch the land that leads a batch writes a queued land's
verdict on, beside the land's ticket. No workflow runs on it.

    verdict_name("land-queue/20261110193005/a/b") #=> "land-verdict/20261110193005/a/b"
"""
def verdict_name(ticket)
  "land-verdict/#{after_first(ticket, "/")}"
end

@doc """
head_of: The commit a branch names in `git ls-remote` output, or nil.

    head_of(unlines(["abc\trefs/heads/land-queue/1/a", "def\trefs/heads/land-queue/1/a/b"]), "land-queue/1/a") #=> "abc"
    head_of("", "land-queue/1/a") #=> nil
"""
def head_of(text, name)
  line = find_first(
    (l) -> ends_with?(l, "\trefs/heads/#{name}"),
    moji::lines(text)
  )
  if not line.nil?
    first(split(line, "\t"))
  end
end

@doc """
undecided: The tickets no batch has decided: a ticket with a verdict beside it
waits only for its own land to read the verdict and remove both, so it holds no
place, even when that land died.

    undecided(tickets_of("1\trefs/heads/land-queue/5/a", 0), unlines(["1\trefs/heads/land-queue/5/a", "2\trefs/heads/land-verdict/5/a"])) #=> []
    count(undecided(tickets_of("1\trefs/heads/land-queue/5/a", 0), "1\trefs/heads/land-queue/5/a")) #=> 1
"""
def undecided(tickets, text)
  filter((t) -> head_of(text, verdict_name(t[:name])).nil?, tickets)
end

@doc """
verdicts_of: The verdict branches in `git ls-remote` output, each as `{name:, at:,
ref:}`, so a land that ends removes its own.

    verdicts_of("2\trefs/heads/land-verdict/5/a/b") #=> [{name: "land-verdict/5/a/b", at: 5, ref: "land/a/b"}]
"""
def verdicts_of(text)
  marks_of(text, "land-verdict", 0)
end

@doc """
batch_of: The queued lands the land at the front of the queue tests with it, in
queue order: those queued after it, never its own ticket, up to batch_cap with it.

    map((t) -> t[:ref], batch_of(tickets_of(unlines(["1\trefs/heads/land-queue/3/c", "1\trefs/heads/land-queue/1/a", "1\trefs/heads/land-queue/2/b"]), 0), "land/a", 1)) #=> ["land/b", "land/c"]
"""
def batch_of(tickets, ref, mine)
  take(
    batch_cap - 1,
    sort_keyed(
      (t) -> t[:name],
      filter((t) -> t[:ref] != ref and t[:at] > mine, tickets)
    )
  )
end

@doc """
halves: A red batch split for its next tries: the front half, the larger when the
count is odd, then the rest.

    halves(%w[a b c d]) #=> [["a", "b"], ["c", "d"]]
    halves(%w[a b c]) #=> [["a", "b"], ["c"]]
"""
def halves(xs)
  n = count(xs) - floor(count(xs) / 2)
  [take(n, xs), drop(n, xs)]
end

@doc """
bisect: Land a batch as far as its suite allows. `attempt` tests a list of lands
as one tree on main and answers `{verdict:, why:}`, the verdict :green, :red,
:halt or :short. A green try lands all of it. A red try splits in halves and tries
the front first; when the whole front lands, the back on the new main is the tree
that was red, so it runs no suite again and a lone land in it is blamed with that
red. A land is blamed only alone. :halt stops the batch and leaves its lands
undecided. :short, before any suite runs, names in `out:` the lands the tree does
not hold, each with why: they leave the batch to land alone, and the rest is
tried again. The answer: what landed, what was blamed with why, what must land
alone with why, what is left, why it halted, and every try in order.

    bisect(["a"], nil, (_b) -> {verdict: :green, why: ""})[:landed] #=> ["a"]
    bisect(["a"], nil, (_b) -> {verdict: :red, why: "red"})[:blamed] #=> [["a", "red"]]
    bisect(["a"], nil, (_b) -> {verdict: :short, why: "", out: [["a", "lost"]]})[:alone] #=> [["a", "lost"]]
"""
def bisect(batch, known, attempt)
  none = {landed: [], blamed: [], alone: [], left: [], halted: nil, tried: []}
  if batch == []
    none
  elsif count(batch) == 1 and not known.nil?
    {**none, blamed: [[first(batch), known]]}
  elsif known.nil?
    r = attempt(batch)
    if r[:verdict] == :green
      {**none, landed: batch, tried: [batch]}
    elsif r[:verdict] == :halt
      {**none, left: batch, halted: r[:why], tried: [batch]}
    elsif r[:verdict] == :short
      gone = map((p) -> first(p), r[:out])
      rest = bisect(reject((m) -> member?(m, gone), batch), nil, attempt)
      {**rest, alone: append(r[:out], rest[:alone])}
    else
      rest = bisect(batch, r[:why], attempt)
      {**rest, tried: append([batch], rest[:tried])}
    end
  else
    [front, back] = halves(batch)
    one = bisect(front, nil, attempt)
    two = if one[:left] != []
      {**none, left: back}
    elsif one[:blamed] == [] and one[:alone] == []
      bisect(back, known, attempt)
    else
      bisect(back, nil, attempt)
    end
    {
      landed: append(one[:landed], two[:landed]),
      blamed: append(one[:blamed], two[:blamed]),
      alone: append(one[:alone], two[:alone]),
      left: append(one[:left], two[:left]),
      halted: if one[:halted].nil?
        two[:halted]
      else
        one[:halted]
      end,
      tried: append(one[:tried], two[:tried])
    }
  end
end

@doc """
verdict_text: The message of the commit the land that leads a batch writes on a
queued land's verdict branch: the verdict, then why.

    verdict_of(verdict_text(false, "run 7 is red at ci / check / cargo-test")) #=> {landed: false, why: "run 7 is red at ci / check / cargo-test"}
"""
def verdict_text(landed, why)
  unlines(
    [
      if landed
        "land verdict: landed"
      else
        "land verdict: red"
      end,
      "",
      why
    ]
  )
end

@doc """
verdict_of: A verdict read back from its commit message, or nil for a message
that is none.

    verdict_of(verdict_text(true, "main is 1234567"))[:landed] #=> true
    verdict_of("land: a commit") #=> nil
"""
def verdict_of(message)
  ls = moji::lines(message)
  head = if ls == []
    ""
  else
    first(ls)
  end
  if member?(head, ["land verdict: landed", "land verdict: red"])
    {
      landed: head == "land verdict: landed",
      why: trim(join(drop(2, ls), line_break))
    }
  end
end

@doc """
alone_name: The branch the land that leads a batch writes beside a queued land's
ticket when the batch cannot hold that land: the land keeps its ticket and its
place, reads why, and lands alone next. Unlike a verdict it decides nothing, so
the ticket stays undecided.

    alone_name("land-queue/20261110193005/a/b") #=> "land-alone/20261110193005/a/b"
"""
def alone_name(ticket)
  "land-alone/#{after_first(ticket, "/")}"
end

@doc """
member_slug: The slug a land ref carries, without the prose scope, so a batch is
named after the first land it holds, scoped again by the batch's own tree.

    member_slug("land/a/b") #=> "a/b"
    member_slug("land/prose-docs-row") #=> "docs-row"
"""
def member_slug(ref)
  slug = after_first(ref, "/")
  if starts_with?(slug, "prose-")
    after_first(slug, "-")
  else
    slug
  end
end

@doc """
own_of: A land's own commits, as `git log --no-merges --format=%H%x09%ae%x09%at%x09%s`
prints them, each as `{sha:, id:, subject:}`. The id is the author, the author time
and the subject, which a rebase keeps when it rewrites a commit's sha and patch.

    own_of("abc\tt@t\t1700000000\tfix") #=> [{sha: "abc", id: "t@t 1700000000 fix", subject: "fix"}]
    own_of("") #=> []
"""
def own_of(text)
  map(
    fn(l)
      parts = split(l, "\t")
      subject = join(drop(3, parts), "\t")
      {
        sha: first(parts),
        id: join(append(take(2, drop(1, parts)), [subject]), " "),
        subject:
      }
    end,
    filter((l) -> l != "", moji::lines(text))
  )
end

@doc """
cherry_new: The commits `git cherry <tip> <head> <base>` marks `+`: no commit with
the same patch-id reaches the tip.

    cherry_new(unlines(["+ abc", "- def"])) #=> ["abc"]
"""
def cherry_new(text)
  map(
    (l) -> after_first(l, " "),
    filter((l) -> starts_with?(l, "+ "), moji::lines(text))
  )
end

@doc """
missing: A land's own commits that a tree does not hold: those whose patch-id
reaches it nowhere (cherry_new) and whose rebased identity (own_of) is not among the
tree's commits. A settled lock changes a commit's patch-id, never its identity.

    missing(["a"], [{sha: "a", id: "t 1 x", subject: "x"}], []) #=> [{sha: "a", id: "t 1 x", subject: "x"}]
    missing(["a"], [{sha: "a", id: "t 1 x", subject: "x"}], ["t 1 x"]) #=> []
    missing([], [{sha: "a", id: "t 1 x", subject: "x"}], []) #=> []
"""
def missing(fresh, own, held)
  filter((c) -> member?(c[:sha], fresh) and not member?(c[:id], held), own)
end

@doc """
missing_text: Why a tree does not hold a land, naming the commits it lacks.

    missing_text([{sha: "abcdef0123", id: "", subject: "fix"}], "1234567") #=> "1234567 lacks 1 of its commits: abcdef0 fix"
"""
def missing_text(lacked, tip)
  "#{tip} lacks #{to_s(count(lacked))} of its commits: #{join(map((c) -> "#{take_chars(c[:sha], 7)} #{c[:subject]}", lacked), ", ")}"
end

@doc """
stale_lock: The refusal for an index lock in this land's own worktree that is
older than the land and that no live process holds: a git that died left it, and
the next rebase would die on it. nil for a lock a running git holds or one made
after the land started. `holders` is what `lsof -t` printed, or nil when lsof could
not run.

    stale_lock("/r/.git/index.lock", 1_000, 2_000, "") #=> "/r/.git/index.lock is older than this land and no process holds it, so a git that died left it; rebasing here would die on it. Remove it (rm /r/.git/index.lock) and land again"
    stale_lock("/r/.git/index.lock", 1_000, 2_000, "4242") #=> nil
    stale_lock("/r/.git/index.lock", 3_000, 2_000, "") #=> nil
"""
def stale_lock(path, made, started, holders)
  if made < started and (holders.nil? or trim(holders) == "")
    who = if holders.nil?
      "lsof could not run to say whether a process holds it"
    else
      "no process holds it"
    end
    "#{path} is older than this land and #{who}, so a git that died left it; rebasing here would die on it. Remove it (rm #{path}) and land again"
  end
end

@doc """
git_lines: What git printed, line by line.
"""
def git_lines(args)
  filter((l) -> l != "", moji::lines(ask(args)))
end

@doc """
own_commits: The commits that belong to this land.
"""
def own_commits(head, base)
  own_of(
    ask(
      [
        "log",
        "--no-merges",
        "--format=%H%x09%ae%x09%at%x09%s",
        "#{base}..#{head}"
      ]
    )
  )
end

@doc """
lacks: Why a tree does not hold a land whose commits end at `head`, or nil when
it does: each of the land's own commits (those past its merge-base with main)
reaches the tree by patch-id or by its rebased identity. A head main already
holds lacks nothing.
"""
def lacks(head, tip)
  base = ask(["merge-base", head, "origin/main"])
  lacked = missing(
    cherry_new(ask(["cherry", tip, head, base])),
    own_commits(head, base),
    map((c) -> c[:id], own_commits(tip, base))
  )
  if lacked != []
    missing_text(lacked, ask(["rev-parse", "--short", tip]))
  end
end

@doc """
held_out: Why a land cannot join a batch, or nil.
"""
def held_out(m, tip)
  if not has_own_commits?(m[:head])
    "#{take_chars(m[:head] or "", 10)} has no commits beyond main"
  else
    lacks(m[:head], tip)
  end
end

@doc """
index_lock: The file with which git locks its index.
"""
def index_lock()
  ask(%w[rev-parse --path-format=absolute --git-path index.lock])
end

@doc """
guard_lock: Refuse, with the exact path, a land whose own worktree holds an
index lock older than the land that no process holds (stale_lock). Another
worktree's lock is never read or removed; git names each worktree's own.
"""
def guard_lock(a)
  path = index_lock
  if path != "" and path_exists(path)
    holders = stdout_of(exec_capture("lsof", "-t", "--", path)) rescue nil
    refusal = stale_lock(path, file_mtime_ms(path), a[:started], holders)
    if not refusal.nil?
      quit(1, refusal)
    end
  end
end

@doc """
state_dir: Where one land keeps its log, its lock and its exit: under the
repository's common git directory, at the branch slug its ticket carries, so two
lands of two branches never write one file, and two worktrees of one repository
find the same land of a branch.

    state_dir("/r/.git", "h7/speed") #=> "/r/.git/land/h7/speed"
"""
def state_dir(common, slug)
  path_join(path_join(common, "land"), slug)
end

@doc """
internal_verb?: Whether the words name one of the verbs CI runs on a land's run
(the turn, stop-on-red, absorbing a release), which keep no state of a land.

    internal_verb?(["--turn", "1", "land/a", "abc"]) #=> true
    internal_verb?(["--watch"]) #=> false
    internal_verb?([]) #=> false
"""
def internal_verb?(words)
  words != [] and
    member?(first(words), %w[--turn --stop-on-red --budget --absorb-release])
end

@doc """
state_of: Where this land keeps its state, or nil.
"""
def state_of(words)
  if not internal_verb?(words) and
      ask(%w[rev-parse --is-inside-work-tree]) == "true"
    state_dir(
      ask(%w[rev-parse --path-format=absolute --git-common-dir]),
      slug_for(
        land_args(words)[:slug],
        ask(%w[rev-parse --abbrev-ref HEAD]),
        ask(%w[rev-parse --short HEAD])
      )
    )
  end
end

@doc """
kept: Where this land keeps its state.
"""
kept = state_of(argv)

@doc """
log_of: The log of a land.
"""
def log_of(dir)
  path_join(dir, "land.log")
end

@doc """
tell: Prints one line.
"""
def tell(line)
  write_stderr(unlines(["land: #{line}"]))
end

@doc """
say: Prints one line, and keeps it in the log.
"""
def say(line)
  tell(line)
  if not kept.nil? and path_exists(kept)
    append_file(
      log_of(kept),
      unlines(["#{rfc3339_of_ms(now_ms)} land: #{line}"])
    )
  end
end

@doc """
exit_text: The record a land leaves when it ends, its code and its reason, so a
land that attached to it ends with the same code and says the same reason.

    exit_of(exit_text(1, "run 7 is red at cargo-test")) #=> {code: 1, why: "run 7 is red at cargo-test"}
    exit_of("") #=> nil
"""
def exit_text(code, why)
  unlines([to_s(code), why])
end

@doc """
exit_of: How a land ended, from its file, or nil.
"""
def exit_of(text)
  code = to_int(trim(before_first(text, line_break)))
  if not code.nil?
    {code:, why: trim(after_first(text, line_break))}
  end
end

@doc """
own_pid: The number of this process.
"""
def own_pid()
  trim(stdout_of(exec_capture("sh", "-c", "echo $PPID")))
end

@doc """
running?: Whether a process runs.
"""
def running?(pid)
  pid != "" and exec_ok?("kill", "-0", pid)
end

@doc """
held_dir: The directory that shows a land is running.
"""
def held_dir(dir)
  path_join(dir, "held")
end

@doc """
holder_of: The land that holds a branch, as its lock file reads: `{pid:, since:}`,
or nil for a file that names none.

    holder_of(unlines(["812", "1762900000000"])) #=> {pid: "812", since: 1_762_900_000_000}
    holder_of("") #=> nil
"""
def holder_of(text)
  ls = moji::lines(text)
  if ls != [] and trim(first(ls)) != ""
    {
      pid: trim(first(ls)),
      since: if count(ls) > 1
        to_int(trim(ls[1]))
      end
    }
  end
end

@doc """
holder: The land that runs there, or nil.
"""
def holder(dir)
  file = path_join(held_dir(dir), "pid")
  if path_exists(file)
    h = holder_of(read_file(file))
    if not h.nil? and running?(h[:pid])
      h
    end
  end
end

@doc """
quit: End a land with a code and the reason, always both: the reason goes to the
terminal and the land's log, the code and the reason to its exit record, and a
lock this land holds is let go. No land ends with a bare code.
"""
def quit(code, why)
  say(why)
  if not kept.nil? and path_exists(kept)
    write_file(path_join(kept, "exit"), exit_text(code, why))
    h = holder(kept)
    if not h.nil? and h[:pid] == own_pid
      rm_rf(held_dir(kept))
    end
  end
  exit_with(code)
end

@doc """
run_of: The run that a push started, or nothing.
"""
def run_of(ref, sha)
  reduce(
    fn(id, _)
      if id != ""
        id
      else
        sleep(3)
        trim(
          stdout_of(
            net(
              :gh,
              "gh",
              "run",
              "list",
              "--branch",
              ref,
              "--workflow",
              "land.yml",
              "--commit",
              sha,
              "--json",
              "databaseId,status",
              "--jq",
              "[.[] | select(.status != \"completed\")][0].databaseId // \"\""
            )
          )
        )
      end
    end,
    "",
    range(20)
  )
end

@doc """
runs_of: The last runs of a workflow.
"""
def runs_of(workflow, fields)
  cap = net(
    :gh,
    "gh",
    "run",
    "list",
    "--workflow",
    workflow,
    "--limit",
    "40",
    "--json",
    fields
  )
  if status_of(cap) == 0
    json_parse(stdout_of(cap)) rescue nil
  end
end

@doc """
land_runs: The last lands.
"""
def land_runs()
  runs_of("land.yml", "databaseId,headBranch,status,createdAt")
end

@doc """
queue_refs: The queue as it stands on GitHub, or nil.
"""
def queue_refs()
  cap = net(
    :fetch,
    "git",
    "ls-remote",
    "origin",
    "refs/heads/land-queue/*",
    "refs/heads/land-beat/*",
    "refs/heads/land-verdict/*",
    "refs/heads/land-alone/*"
  )
  if status_of(cap) == 0
    stdout_of(cap)
  end
end

@doc """
tickets: The lands that wait, or nil.
"""
def tickets()
  text = queue_refs
  if not text.nil?
    undecided(tickets_of(text, stamp(rfc3339_of_ms(now_ms - 21_600_000))), text)
  end
end

@doc """
tickets_since: The tickets since a time, or nil.
"""
def tickets_since(cutoff)
  text = queue_refs
  if not text.nil?
    tickets_of(text, cutoff)
  end
end

@doc """
beats: The signs of life in the queue.
"""
def beats()
  beats_of(queue_refs or "")
end

@doc """
beat: Gives a sign of life.
"""
def beat(ref)
  old = map(
    (b) -> ":refs/heads/#{b[:name]}",
    filter((b) -> b[:ref] == ref, beats)
  )
  net(
    :push,
    "env",
    "BLUE_PREPUSH_OFF=1",
    "git",
    "push",
    "-q",
    "--atomic",
    "origin",
    "#{ask(%w[rev-parse origin/main])}:refs/heads/#{beat_name(stamp(rfc3339_of_ms(now_ms)), ref)}",
    *old
  )
end

@doc """
enqueue: Hold this land's place in the queue: its ticket, created at the time it
first queued and kept after, names the commit a batch tests for it (HEAD), or
main's commit for a land that does not batch, which no batch takes.
"""
def enqueue(ref, head)
  held = tickets or []
  at = queued_at(held, ref)
  if at.nil?
    at = stamp(rfc3339_of_ms(now_ms))
  end
  pushed = net(
    :push,
    "env",
    "BLUE_PREPUSH_OFF=1",
    "git",
    "push",
    "-q",
    "--force",
    "origin",
    "#{head}:refs/heads/#{ticket_name(at, ref)}"
  )
  if status_of(pushed) != 0
    quit(
      2,
      "no queue ticket: #{trim(stderr_of(pushed))}; a land without a ticket is invisible to the queue, so it stops here rather than watch a place it does not hold"
    )
  end
  at
end

@doc """
dequeue: Takes a land out of the queue.
"""
def dequeue(ref)
  map(
    fn(t)
      net(
        :push,
        "env",
        "BLUE_PREPUSH_OFF=1",
        "git",
        "push",
        "-q",
        "origin",
        ":refs/heads/#{t[:name]}"
      )
    end,
    filter(
      (t) -> t[:ref] == ref,
      append(
        append(tickets_since(0) or [], beats),
        append(
          verdicts_of(queue_refs or ""),
          marks_of(queue_refs or "", "land-alone", 0)
        )
      )
    )
  )
end

@doc """
leave: Takes a land out of the queue, and ends.
"""
def leave(ref, code, why)
  dequeue(ref)
  quit(code, why)
end

@doc """
release_runs: The last releases.
"""
def release_runs()
  runs_of("auto-release.yml", "databaseId,event,status,displayTitle")
end

@doc """
touched_since_main: The files this land changes.
"""
def touched_since_main()
  git_lines(%w[diff --name-only origin/main...HEAD])
end

@doc """
verdict_on: What was decided on a ticket, or nil.
"""
def verdict_on(ticket)
  said = beside(ticket, verdict_name)
  if not said.nil?
    verdict_of(said)
  end
end

@doc """
beside: What is written beside a ticket, or nil.
"""
def beside(ticket, named)
  text = queue_refs
  if not text.nil? and not ticket.nil?
    name = named(ticket)
    at = head_of(text, name)
    if at.nil?
      nil
    elsif net_check(
        :fetch,
        "git",
        "fetch",
        "-q",
        "origin",
        "refs/heads/#{name}"
      ) != 0
      nil
    elsif ask(["rev-parse", "#{at}^"]) == head_of(text, ticket)
      ask(["log", "-1", "--format=%B", at])
    end
  end
end

@doc """
take_alone: Lets a land go alone when its batch asked for that.
"""
def take_alone(ref, ticket)
  why = beside(ticket, alone_name)
  if not why.nil?
    say("#{trim(why)}; this land keeps its place and lands alone next")
    enqueue(ref, ask(%w[rev-parse origin/main]))
    net(
      :push,
      "env",
      "BLUE_PREPUSH_OFF=1",
      "git",
      "push",
      "-q",
      "origin",
      ":refs/heads/#{alone_name(ticket)}"
    )
    true
  else
    false
  end
end

@doc """
confirm_landed: A land that is about to report landed proves it: the commits of
its branch (`home`), else of HEAD, are on the main it fetches now. A land whose
commits are not there, as when its branch moved while it ran or a batch named for
it did not hold it, says which commits and exits 1 rather than 0.
"""
def confirm_landed(ref, home)
  fetch_main
  head = if home.nil? or home == ""
    ask(%w[rev-parse HEAD])
  else
    ask(["rev-parse", "refs/heads/#{home}"])
  end
  why = lacks(head, "origin/main")
  if not why.nil?
    leave(ref, 1, "#{ref} was reported landed, but main #{why}; land again")
  end
end

@doc """
blind_hold: What a land does while the land and release runs cannot be read (GitHub
answers 403, a rate limit). `since` is when the reads went blind, `now` the time,
both in ms, and `limit` the minutes it may stay blind. Under the limit it waits,
sleeping about as long as it has been blind (from `poll` seconds up to ten
minutes), so the polling that tripped the limit eases off. Past the limit it gives
up its place loudly rather than hold the turn or land without one.

    blind_hold(0, 0, 20, 60) #=> {sleep: 60, give_up: false}
    blind_hold(0, 300_000, 20, 60) #=> {sleep: 300, give_up: false}
    blind_hold(0, 1_000_000, 20, 60) #=> {sleep: 600, give_up: false}
    blind_hold(0, 1_200_001, 20, 60) #=> {sleep: 600, give_up: true}
    to_s(blind_hold(0, 300_500, 20, 60)[:sleep]) #=> "300"
"""
def blind_hold(since, now, limit, poll)
  blind = now - since
  {
    sleep: min(600, kazu::max(poll, floor(blind / 1000))),
    give_up: blind > limit * 60000
  }
end

@doc """
blind_minutes: How long to go on when GitHub cannot be read.
"""
def blind_minutes()
  n = to_int(getenv("BLUE_LAND_BLIND_MINUTES", "20"))
  if n.nil? or n < 1
    20
  else
    n
  end
end

@doc """
wait_turn: Wait while a land runs ahead, a land queued first waits, or a release
would move main under the suite. A land whose ticket a batch decided (land_batch)
stops waiting: it says the verdict and ends, 0 when it landed in the batch, 1
with the reason when it was blamed. The verdict is read after the queue, and a
batch writes its verdicts before its leader leaves the queue, so a land never
reads the queue empty and its verdict not yet written.
"""
def wait_turn(ref, deadline, waited, ticket?, home?, blind_since?)
  runs = land_runs
  releases = release_runs
  blind = runs.nil? or releases.nil?
  held = if blind
    "the land or release runs cannot be read (a rate limit answers 403), so this land holds its turn"
  else
    reap(ref, runs)
    ahead = lands_ahead(runs, ref)
    queue = tickets or []
    mine = queued_at(queue, ref)
    waiting = if mine.nil?
      nil
    else
      beat(ref)
      waits_behind(
        queue,
        ref,
        mine,
        beats,
        stamp(rfc3339_of_ms(now_ms - 600_000))
      )
    end
    if ahead != []
      "#{to_s(count(ahead))} land(s) ahead, first #{json_get(first(ahead), :headBranch)}; waiting for a turn, since only one reaches main; --no-queue lands beside them"
    elsif not waiting.nil?
      "#{waiting[:ref]} queued first and waits for its turn; this land keeps its place behind it"
    else
      held_by_release(auto_release_workflow, releases, touched_since_main)
    end
  end
  verdict = verdict_on(ticket)
  if not verdict.nil?
    if verdict[:landed]
      confirm_landed(ref, home)
      leave(ref, 0, verdict[:why])
    end
    leave(ref, 1, verdict[:why])
  end
  told = take_alone(ref, ticket)
  if held.nil?
    told
  elsif blind
    since = if blind_since.nil?
      now_ms
    else
      blind_since
    end
    hold = blind_hold(since, now_ms, blind_minutes, poll_seconds)
    if hold[:give_up]
      leave(
        ref,
        1,
        "the land and release runs could not be read for #{to_s(blind_minutes)} minutes (GitHub answers 403, a rate limit); this land gives up its place rather than hold the turn or land without one: land again"
      )
    end
    if blind_since.nil?
      say(held)
    end
    sleep(hold[:sleep])
    later = wait_turn(ref, deadline, true, ticket, home, since)
    told or later
  elsif now_ms > deadline
    say("waited the --queue-minutes limit; landing without a turn: #{held}")
    told
  else
    if not waited
      say(held)
    end
    sleep(poll_seconds)
    later = wait_turn(ref, deadline, true, ticket, home)
    told or later
  end
end

@doc """
run_ended: The conclusion in `gh run view --json status,conclusion` output, or nil
while the run runs or the answer cannot be read, so a rate limit reads as not yet.

    run_ended("{\"status\":\"completed\",\"conclusion\":\"failure\"}") #=> "failure"
    run_ended("{\"status\":\"in_progress\",\"conclusion\":\"\"}") #=> nil
    run_ended("HTTP 403") #=> nil
"""
def run_ended(text)
  view = json_parse(text) rescue nil
  if not view.nil? and json_get(view, :status) == "completed"
    json_get(view, :conclusion)
  end
end

@doc """
wait_run: Poll a run once a minute until it ends and return 0 when it succeeded.
`gh run watch` polls every 3 seconds, 1,200 calls an hour of a 5,000-an-hour limit,
and on 2026-11-04 `gh` answered 403 beside other agents' polling; a 403 from watch
reads as a failed land while its run goes on. The land that leads a batch passes
`tick`, its heartbeat, so the lands it holds see it alive while its run goes on.
"""
def wait_run(id, tick?)
  if not tick.nil?
    tick()
  end
  ended = run_ended(
    stdout_of(net(:gh, "gh", "run", "view", id, "--json", "status,conclusion"))
  )
  if ended.nil?
    sleep(poll_seconds)
    wait_run(id, tick)
  elsif ended == "success"
    0
  else
    1
  end
end

@doc """
stop_on_red: ci.yml's stop-on-red job on a land: read this run's jobs once a minute and
cancel the run at its first red job, because a red land cannot reach main and the
next land waits on it. An unreadable answer reads as not yet. Off: the repository
variable BLUE_LAND_STOP_ON_RED=off skips the job.
"""
def stop_on_red(id)
  jobs = json_parse(
    stdout_of(
      net(
        :gh,
        "gh",
        "run",
        "view",
        id,
        "--json",
        "jobs",
        "--jq",
        "[.jobs[] | {name, status, conclusion}]"
      )
    )
  ) rescue
    []
  red = first_red(jobs)
  if not red.nil?
    say(
      "#{red} is red, so this land cannot reach main; cancelling the rest of run #{id} so the next land starts"
    )
    net_check(:gh, "gh", "run", "cancel", id)
  elsif not suite_done?(jobs)
    sleep(poll_seconds)
    stop_on_red(id)
  end
end

@doc """
budget_file: The ledger that holds a land's budget, as hadome rows: `ci-wall:
land N`, the seconds the ship tier may take from the run's creation to the end
of its last ship job (docs/TESTING.md, the tier table). A rise needs a typed
receipt; a fall is banked.

    budget_file #=> "gen/ci-budget.baseline"
"""
def budget_file()
  "gen/ci-budget.baseline"
end

@doc """
ship_wall: The seconds a land's ship tier took: from the run's creation, queue
wait included, to the end of the last job that ended, leaving out the land's own
jobs and this gate. Nil when no ship job has ended, since nothing was measured.

    ship_wall(100, [{"name" => "ci / blue", "done" => 400}, {"name" => "ci / check / cargo-test", "done" => 700}]) #=> 600
    ship_wall(100, [{"name" => "ci / budget", "done" => 900}, {"name" => "ci / stop-on-red", "done" => 950}, {"name" => "ci / blue", "done" => 400}]) #=> 300
    ship_wall(100, [{"name" => "ci / blue", "done" => -62135596800}]) #=> nil
    ship_wall(100, []) #=> nil
"""
def ship_wall(created, jobs)
  ends = map(
    (j) -> j["done"],
    filter(
      fn(j)
        name = j["name"]
        not own_job?(name) and
          retsu::last(split(name, " / ")) != "budget" and
          j["done"] > created
      end,
      jobs
    )
  )
  if ends == []
    nil
  else
    reduce(kazu::max, created, ends) - created
  end
end

@doc """
budget_verdict: The gate's answer for a measured wall against the ledger's
rows: nil when the land fits its budget, else why it is red. A wall that could
not be measured is blind, and blind is red.

    budget_verdict(540, hadome::parse("ci-wall: land 600")) #=> nil
    budget_verdict(nil, hadome::parse("ci-wall: land 600")) #=> "the ship tier's wall time could not be measured, and blind is red"
"""
def budget_verdict(wall, rows)
  if wall.nil?
    "the ship tier's wall time could not be measured, and blind is red"
  else
    j = hadome::judge(rows, "ci-wall", "land", wall)
    if j[:verdict] == :unrecorded
      "#{budget_file} records no `ci-wall: land` budget"
    elsif j[:verdict] == :grew
      "the ship tier took #{to_s(wall)} s, past its budget of #{to_s(j[:recorded])} s by #{to_s(j[:grew])} s; move a check to the assurance tier (nix/check-tiers.nix) or make it faster, never raise the budget without a receipt"
    end
  end
end

@doc """
budget_enforce_of: Whether the budget refuses a land, from `nix/check-tiers.nix`'s
`budget` entry: only `enforce = true` does. Absent or unread, the gate reports.

    budget_enforce_of({"enforce" => true}) #=> true
    budget_enforce_of({"enforce" => false}) #=> false
    budget_enforce_of(nil) #=> false
"""
def budget_enforce_of(budget)
  not budget.nil? and budget["enforce"] == true
end

@doc """
budget_enforce: `budget_enforce_of` read from the project at root, and why when
the declaration could not be read (the gate then reports and says so).
"""
def budget_enforce(root)
  file = path_join(root, "nix/check-tiers.nix")
  read = exec_capture("nix", "eval", "--json", "--file", file, "budget") rescue
    nil
  if read.nil? or status_of(read) != 0
    {
      enforce: false,
      blind: "#{file} could not be read, so the budget only reports"
    }
  else
    {enforce: budget_enforce_of(json_read(stdout_of(read))), blind: nil}
  end
end

@doc """
budget_exit: The budget job's exit code: a land within its budget passes, and
one past it fails only while the declaration enforces the budget; otherwise the
gate reports and the land goes on.

    budget_exit(nil, true) #=> 0
    budget_exit("past its budget", false) #=> 0
    budget_exit("past its budget", true) #=> 1
"""
def budget_exit(why, enforce)
  if not why.nil? and enforce
    1
  else
    0
  end
end

@doc """
budget_line: The record the budget job writes for telemetry: one line,
`ci-wall land <seconds> budget <seconds> enforce <bool> verdict <within|over|blind>`,
on stdout and appended to the step summary.

    budget_line(700, 600, false) #=> "ci-wall land 700 budget 600 enforce false verdict over"
    budget_line(nil, 600, true) #=> "ci-wall land blind budget 600 enforce true verdict blind"
"""
def budget_line(wall, limit, enforce)
  verdict = if wall.nil?
    "blind"
  elsif wall > limit
    "over"
  else
    "within"
  end
  shown = if wall.nil?
    "blind"
  else
    to_s(wall)
  end
  "ci-wall land #{shown} budget #{to_s(limit)} enforce #{to_s(enforce)} verdict #{verdict}"
end

@doc """
budget: ci.yml's budget job on a land: measure the ship tier's wall time from
the run's jobs against the budget `budget_file` records, print it and append it
to the step summary. A land past it fails only while `nix/check-tiers.nix`
declares `budget.enforce = true`; with false (the default) the gate reports.
Off: the repository variable BLUE_LAND_BUDGET=off skips the job.
"""
def budget(id)
  read = net(
    :gh,
    "gh",
    "run",
    "view",
    id,
    "--json",
    "createdAt,jobs",
    "--jq",
    "{created: (.createdAt | fromdateiso8601), jobs: [.jobs[] | {name, done: ((.completedAt // \"0001-01-01T00:00:00Z\") | fromdateiso8601)}]}"
  )
  run = json_read(stdout_of(read)) rescue nil
  wall = if status_of(read) != 0 or run.nil?
    nil
  else
    ship_wall(run["created"], run["jobs"])
  end
  rows = hadome::parse(read_file(budget_file))
  why = budget_verdict(wall, rows)
  declared = budget_enforce(".")
  line = budget_line(
    wall,
    hadome::recorded(rows, "ci-wall", "land") or 0,
    declared[:enforce]
  )
  write_stdout(unlines([line]))
  summary = getenv("GITHUB_STEP_SUMMARY", "")
  if summary != ""
    append_file(summary, unlines([line]))
  end
  if not declared[:blind].nil?
    say(declared[:blind])
  end
  if why.nil?
    say("the ship tier took #{to_s(wall)} s, within its budget")
  elsif declared[:enforce]
    say(why)
  else
    say("report only (nix/check-tiers.nix budget.enforce = false): #{why}")
  end
  budget_exit(why, declared[:enforce])
end

@doc """
absorb_release: land.yml's fast-forward, after main refused the tested commit:
when main moved only by release commits and the land writes no release file,
rebase the tested commit onto main, prove the result differs from it only in
main's release files, and fast-forward main to it. Anything else exits 1, and
`--watch` requeues the land as before. Off: the repository variable
BLUE_LAND_ABSORB_RELEASE=off.
"""
def absorb_release(sha, ref, left)
  fetch_main
  base = ask(["merge-base", sha, "origin/main"])
  ahead = ahead_of(sha)
  touched = git_lines(["diff", "--name-only", base, sha])
  if not absorbable?(ahead, touched)
    quit(
      1,
      "main gained #{to_s(count(ahead))} commit(s) that are not all release commits, or this land writes a release file; it needs a new suite"
    )
  end
  exec_check("git", "checkout", "-q", "--detach", sha)
  r = exec_capture(
    "git",
    "-c",
    "user.name=github-actions[bot]",
    "-c",
    "user.email=41898282+github-actions[bot]@users.noreply.github.com",
    "rebase",
    "-q",
    "origin/main"
  )
  if status_of(r) != 0
    exec_check("git", "rebase", "--abort")
    quit(
      1,
      "the tested commit does not rebase onto the release commit: #{trim(stderr_of(r))}"
    )
  end
  extra = filter(
    (f) -> not member?(f, release_files),
    git_lines(["diff", "--name-only", sha, "HEAD"])
  )
  drift = ask(
    retsu::concat_lists(%w[diff --name-only origin/main HEAD --], release_files)
  )
  if extra != [] or drift != ""
    quit(
      1,
      "the rebased tree is not the tested tree with main's release files: #{join(extra, ", ")} #{drift}"
    )
  end
  pushed = net_check(
    :push,
    "git",
    "push",
    "--atomic",
    "origin",
    "HEAD:refs/heads/main",
    ":#{ref}"
  )
  if pushed != 0 and left > 0
    absorb_release(sha, ref, left - 1)
  elsif pushed != 0
    quit(
      1,
      "main refused the fast-forward to the tested tree rebased onto its release commits on every try"
    )
  else
    say(
      "main moved only by #{to_s(count(ahead))} release commit(s); fast-forwarded it to the tested tree rebased onto them, #{take_chars(ask(%w[rev-parse HEAD]), 10)}"
    )
  end
end

@doc """
read_until: Reads again until there is an answer.
"""
def read_until(reader, left)
  got = reader()
  if got.nil? and left > 0
    sleep(30)
    read_until(reader, left - 1)
  else
    got
  end
end

@doc """
ahead_of: The commits that main has and this land does not.
"""
def ahead_of(sha)
  map(
    fn(c)
      {
        subject: ask(["log", "-1", "--format=%s", c]),
        files: git_lines(
          ["diff-tree", "--no-commit-id", "--name-only", "-r", c]
        )
      }
    end,
    git_lines(["rev-list", "#{sha}..origin/main"])
  )
end

@doc """
wait_release: Waits while a release needs main to stand still.
"""
def wait_release(touched, deadline)
  releases = read_until(() -> release_runs, 10)
  if releases.nil?
    "the release runs cannot be read"
  else
    hold = held_by_release(auto_release_workflow, releases, touched)
    if hold.nil?
      nil
    elsif now_ms > deadline
      "#{hold}, and an hour passed"
    else
      say(hold)
      sleep(poll_seconds)
      wait_release(touched, deadline)
    end
  end
end

@doc """
hold_turn: The turn ci.yml's blue job and land.yml's prose job take on a land
before its suite runs: print true when this run holds it, false with the reason
on stderr when it does not, and land.yml's fast-forward then refuses the run.
The turn is the server's half of the queue, so a land pushed without --watch,
with --no-queue or past a rate limit still tests alone against the main it
fast-forwards. Off: the repository variable BLUE_LAND_TURN=off.
"""
def hold_turn(id, ref, sha)
  if ask(%w[rev-parse --is-shallow-repository]) == "true"
    net_check(:fetch, "git", "fetch", "-q", "--unshallow", "origin")
  end
  touched_at = fn()
    fetch_main
    git_lines(
      ["diff", "--name-only", ask(["merge-base", sha, "origin/main"]), sha]
    )
  end
  runs = read_until(() -> land_runs, 10)
  off = batch_refusal(ref, getenv("BLUE_LAND_BATCH", ""))
  refusal = if not off.nil?
    off
  elsif runs.nil?
    "the land runs cannot be read"
  else
    queue = tickets or []
    own = find_first((r) -> json_get(r, :databaseId) == to_int(id), runs)
    mine = if own.nil?
      [stamp(rfc3339_of_ms(now_ms)), to_int(id)]
    else
      place_of(own, queue)
    end
    turn_refusal(yields_to(runs, ref, mine, queue), [], [])
  end
  refusal = if refusal.nil?
    wait_release(touched_at(), now_ms + 3_600_000)
  else
    refusal
  end
  refusal = if refusal.nil?
    turn_refusal(nil, ahead_of(sha), touched_at())
  else
    refusal
  end
  if refusal.nil?
    say("run #{id} holds the land turn")
    write_stdout("true")
  else
    say(
      "run #{id} does not hold the land turn: #{refusal}; the fast-forward refuses it, and git land --watch lands it again"
    )
    write_stdout("false")
  end
end

@doc """
contains_main?: Whether this land stands on main.
"""
def contains_main?()
  exec_ok?("git", "merge-base", "--is-ancestor", "origin/main", "HEAD")
end

@doc """
lock_messages: The words git prints when another git in the same repository
holds a ref lock, as worktrees that share one `.git` and fetch at once do. A
fetch that fails with one of them can succeed a moment later.

    lock_messages #=> ["incorrect old value provided", "cannot lock ref", ".lock': File exists", "unable to update local ref", "failed: reference already exists"]
"""
def lock_messages()
  [
    "incorrect old value provided",
    "cannot lock ref",
    ".lock': File exists",
    "unable to update local ref",
    "failed: reference already exists"
  ]
end

@doc """
lock_race?: Whether a failed git command's stderr names a ref lock another git
holds, rather than a fault waiting cannot fix.

    lock_race?("error: cannot lock ref 'refs/remotes/origin/main': is at 1 but expected 2") #=> true
    lock_race?("fatal: 'origin' does not appear to be a git repository") #=> false
"""
def lock_race?(text)
  find_first((m) -> contains?(text, m), lock_messages) != nil
end

@doc """
net_setting: The setting that holds the deadline, in seconds, of each kind of
network step land takes: a push, a fetch or ls-remote, and a gh call.

    net_setting(:push) #=> "BLUE_LAND_PUSH_SECONDS"
    net_setting(:fetch) #=> "BLUE_LAND_FETCH_SECONDS"
    net_setting(:gh) #=> "BLUE_LAND_GH_SECONDS"
"""
def net_setting(kind)
  get(
    {
      push: "BLUE_LAND_PUSH_SECONDS",
      fetch: "BLUE_LAND_FETCH_SECONDS",
      gh: "BLUE_LAND_GH_SECONDS"
    },
    kind
  )
end

@doc """
net_seconds: The deadline of a network step: the count its setting gives, else
the kind's default; nil for a value that is no count of seconds, which land
refuses rather than wait without one.

    net_seconds(:push, nil) #=> 300
    net_seconds(:fetch, "") #=> 300
    net_seconds(:gh, nil) #=> 120
    net_seconds(:gh, "45") #=> 45
    net_seconds(:push, "0") #=> nil
    net_seconds(:push, "soon") #=> nil
"""
def net_seconds(kind, given)
  if given.nil? or given == ""
    get({push: 300, fetch: 300, gh: 120}, kind)
  else
    n = to_int(given)
    if n.nil? or n < 1
      nil
    else
      n
    end
  end
end

@doc """
step_of: The step a network command is, as land names it: the command with the
`env` settings it runs under left out.

    step_of(["env", "BLUE_PREPUSH_OFF=1", "git", "push", "-q", "origin", ":refs/heads/land/x"]) #=> "git push -q origin :refs/heads/land/x"
    step_of(["gh", "run", "view", "7"]) #=> "gh run view 7"
"""
def step_of(words)
  if words != [] and (first(words) == "env" or contains?(first(words), "="))
    step_of(retsu::rest(words))
  else
    join(words, " ")
  end
end

@doc """
deadline_text: What land says when a network step passes its deadline: the
typed error `deadline:`, the step, the seconds and the setting that moves them.

    deadline_text("git push --force origin a:refs/heads/land/x", :push, 300) #=> "deadline: git push --force origin a:refs/heads/land/x did not finish in 300 s (BLUE_LAND_PUSH_SECONDS); the remote did not answer, so land stops rather than wait"
"""
def deadline_text(step, kind, seconds)
  "deadline: #{step} did not finish in #{to_s(seconds)} s (#{net_setting(kind)}); the remote did not answer, so land stops rather than wait"
end

@doc """
deadline_code: How the program exits when its time is up.
"""
def deadline_code()
  75
end

@doc """
net: Run one network step under its deadline and return its capture. A step
still running at the deadline is ended with its process group, and land exits
75 with deadline_text, so a dropped network never holds a land, or the queue
behind it, silent.
"""
def net(kind, *words)
  given = getenv(net_setting(kind))
  seconds = net_seconds(kind, given)
  if seconds.nil?
    quit(
      2,
      "#{net_setting(kind)} is \"#{given}\"; it takes a count of seconds, as 300"
    )
  end
  r = exec_within(seconds * 1000, *words)
  if json_get(r, :timed_out) == true
    write_stderr(stderr_of(r))
    quit(deadline_code, deadline_text(step_of(words), kind, seconds))
  end
  r
end

@doc """
net_check: Runs a command over the network, and answers with its exit code.
"""
def net_check(kind, *words)
  r = net(kind, *words)
  write_stdout(stdout_of(r))
  write_stderr(stderr_of(r))
  status_of(r)
end

@doc """
gated_settings: The settings a land push runs under once its pre-push gates
have run apart from it, so the push's deadline measures the network alone.

    gated_settings([]) #=> ["BLUE_PREPUSH_OFF=1"]
    gated_settings(["BLUE_PREPUSH_OFF=1"]) #=> ["BLUE_PREPUSH_OFF=1"]
"""
def gated_settings(settings)
  if member?("BLUE_PREPUSH_OFF=1", settings)
    settings
  else
    append(settings, ["BLUE_PREPUSH_OFF=1"])
  end
end

@doc """
pushed_line: The line git writes to a pre-push hook for a push of `sha` to
`ref`, judged against main as a new ref is.

    pushed_line("land/x", "ab12") #=> "refs/heads/land/x ab12 refs/heads/land/x 0000000000000000000000000000000000000000"
"""
def pushed_line(ref, sha)
  "refs/heads/#{ref} #{sha} refs/heads/#{ref} 0000000000000000000000000000000000000000"
end

@doc """
gate_push: Runs the checks that stand before a push.
"""
def gate_push(ref, sha, settings)
  if not member?("BLUE_PREPUSH_OFF=1", settings) and
      path_exists("gen/prepush.b") and
      ask(%w[config core.hooksPath]) == ".githooks"
    fed = path_join(temp_dir("land-gate"), "fed")
    mkdir_p(path_dirname(fed))
    write_file(fed, unlines([pushed_line(ref, sha)]))
    gated = exec_check(
      "env",
      "BLUE_PREPUSH_FED=#{fed}",
      self_exe,
      "run",
      "--quiet",
      "gen/prepush.b",
      "--",
      "origin",
      ask(%w[remote get-url origin])
    )
    if gated != 0
      quit(
        1,
        "the pre-push gates are red for #{take_chars(sha, 10)}; their words are above"
      )
    end
  end
  gated_settings(settings)
end

@doc """
fetch_main: Fetch origin's main. A ref lock another worktree holds is waited
out, up to four tries one, two and four seconds apart; any other failure, or a
lock that outlasts the tries, ends the land with git's words.
"""
def fetch_main()
  fetch_tries(4, 1)
end

@doc """
fetch_tries: Fetches main, and tries again when another git is in the way.
"""
def fetch_tries(left, wait)
  r = net(:fetch, "git", "fetch", "-q", "origin", "main")
  if status_of(r) != 0
    words = trim(stderr_of(r))
    if lock_race?(words) and left > 1
      say(
        "another git holds a ref lock (#{words}); retrying the fetch in #{to_s(wait)} s"
      )
      sleep(wait)
      fetch_tries(left - 1, wait * 2)
    else
      quit(1, "git fetch origin main failed: #{words}")
    end
  end
end

@doc """
driver_args: How git merges generated files here.
"""
def driver_args(dir)
  if path_exists(path_join(dir, ".githooks/merge-generated"))
    [
      "-c",
      "merge.blue-generated.driver=.githooks/merge-generated %O %A %B %P %Y"
    ]
  else
    []
  end
end

@doc """
blue_here: The blue that a checkout pins.
"""
def blue_here(dir)
  if path_exists(path_join(dir, ".githooks/blue"))
    ".githooks/blue"
  else
    self_exe
  end
end

@doc """
git_at: What git did in a directory.
"""
def git_at(dir, args)
  exec_capture("git", "-C", dir, *args)
end

@doc """
ask_at: What git printed in a directory, or nothing.
"""
def ask_at(dir, args)
  gitto::out_or(dir, args, "")
end

@doc """
pins_of: Whether a land's regen keeps the pins Bluefile.lock holds, from
BLUE_LAND_PINS: unset, empty or keep is :keep, so a land rewrites only what its
own change touches; float is :float, every source re-pinned to its upstream
head, as `blue lock .` does by hand. Any other value is refused with that
value, so a misspelt setting never floats every pin silently.

    pins_of(nil) #=> :keep
    pins_of("keep") #=> :keep
    pins_of("float") #=> :float
    pins_of("flaot") #=> {refused: "flaot"}
"""
def pins_of(v)
  if v.nil? or v == "" or v == "keep"
    :keep
  elsif v == "float"
    :float
  else
    {refused: v}
  end
end

@doc """
regen_steps: The blue commands a land's regen runs, from pins_of: the lock
first, kept or floated, then every generated file.

    regen_steps(:keep) #=> [["lock", "--keep", "."], ["run", "--quiet", "gen/regen.b"]]
    regen_steps(:float) #=> [["lock", "."], ["run", "--quiet", "gen/regen.b"]]
"""
def regen_steps(pins)
  lock = if pins == :float
    %w[lock .]
  else
    %w[lock --keep .]
  end
  [lock, %w[run --quiet gen/regen.b]]
end

@doc """
head_regen_of: Whether a land's regen renders the generators
`nix/ship-tier.json` checks on the head core (`checks.head`) through their nix
build, from BLUE_LAND_HEAD_REGEN: unset, empty or on is :on, so the regen
commits the bytes `checks.generated-<name>-fresh` renders and the next land's
fresh check is green; off is :off, every generator on the land's own blue, as
before. Any other value is refused with that value.

    head_regen_of(nil) #=> :on
    head_regen_of("on") #=> :on
    head_regen_of("off") #=> :off
    head_regen_of("of") #=> {refused: "of"}
"""
def head_regen_of(v)
  if v.nil? or v == "" or v == "on"
    :on
  elsif v == "off"
    :off
  else
    {refused: v}
  end
end

@doc """
head_regen_env: The environment a land's regen hands gen/regen.b, from
head_regen_of: BLUE_REGEN_HEAD_SYSTEM naming the system `system_of` gives (the
land's system, build_system) and BLUE_REGEN_HEAD_STORE naming the store the
land builds in (BLUE_LAND_STORE, empty for the local store) when it is :on and
`dir` holds nix/ship-tier.json; none otherwise, and `system_of` is never asked.

    head_regen_env("/nonexistent", :on, () -> "x86_64-linux") #=> []
    head_regen_env(".", :off, () -> "x86_64-linux") #=> []
"""
def head_regen_env(dir, head, system_of)
  if head == :on and path_exists(path_join(dir, "nix/ship-tier.json"))
    [
      ["BLUE_REGEN_HEAD_SYSTEM", system_of()],
      ["BLUE_REGEN_HEAD_STORE", getenv("BLUE_LAND_STORE", "")]
    ]
  else
    []
  end
end

@doc """
dirty_paths: The tracked paths of the checkout at `dir` that differ from HEAD,
staged or not.

    dirty_paths("/nonexistent/land") #=> []
"""
def dirty_paths(dir)
  filter(
    (l) -> l != "",
    split(ask_at(dir, %w[diff --name-only HEAD]), line_break)
  )
end

@doc """
foreign_paths: The paths of `dirty` that are not among `generated`, the files
.gitattributes marks `merge=blue-generated` (rendered from the Bluefile's
generator rows): what a regen commit must never take. A regen of 2026-12-21
swept a staged spec/rows/host.b into its commit with `git add -u`.

    foreign_paths(["docs/A.md", "spec/rows/host.b"], ["docs/A.md"]) #=> ["spec/rows/host.b"]
    foreign_paths(["docs/A.md"], ["docs/A.md"]) #=> []
"""
def foreign_paths(dirty, generated)
  difference(dirty, generated)
end

@doc """
regen_failure: Refresh the lock and every generated file in `dir` after a
rebase, and commit what that changed as regen; the reason it could not, or nil.
regen_as does the work.
"""
def regen_failure(dir)
  regen_as(
    dir,
    "regen after rebasing onto #{ask_at(dir, %w[rev-parse --short origin/main])}",
    "the rebase left generated files stale; regenerated and committed them"
  )
end

@doc """
regen_as: Run the lock (pins_of, regen_steps) and gen/regen.b in `dir`, the
generators checks.head names rendered by their nix build (head_regen_of,
head_regen_env), and commit what changed as `message` (regen_with). A setting
neither knob takes is refused by name and nothing runs.
"""
def regen_as(dir, message, told)
  pins = pins_of(getenv("BLUE_LAND_PINS"))
  head = head_regen_of(getenv("BLUE_LAND_HEAD_REGEN"))
  if map?(pins)
    "BLUE_LAND_PINS is \"#{pins[:refused]}\"; it takes keep or float"
  elsif map?(head)
    "BLUE_LAND_HEAD_REGEN is \"#{head[:refused]}\"; it takes on or off"
  else
    regen_with(
      dir,
      {message:, told:},
      regen_steps(pins),
      head_regen_env(dir, head, () -> build_system(getenv("BLUE_LAND_SYSTEM")))
    )
  end
end

@doc """
regen_with: Run `steps` with `env` in `dir` and commit, as the commit's
message, only the paths that then differ from HEAD (`git commit -- <paths>`),
never the rest of the index. A path that differs from HEAD before regen and is
no generated file (foreign_paths) is a hand change regen must not take: it
refuses, naming each, and runs nothing. The reason it stops, or nil.
"""
def regen_with(dir, commit, steps, env)
  foreign = foreign_paths(dirty_paths(dir), changed_generated_in(dir))
  if foreign != []
    "regen commits only the files it generates, and #{join(foreign, ", ")} differ from HEAD beside them; commit or restore them, then land again"
  else
    assigned = map((e) -> "#{first(e)}=#{retsu::last(e)}", env)
    failed = reduce(
      fn(why, args)
        if not why.nil?
          why
        else
          r = exec_capture(
            "env",
            "-C",
            dir,
            *append(append(assigned, [blue_here(dir)]), args)
          )
          if status_of(r) != 0
            "rebased onto origin/main, but `blue #{join(args, " ")}` failed; fix it and land again: #{stderr_of(r)}"
          end
        end
      end,
      nil,
      steps
    )
    written = dirty_paths(dir)
    if failed.nil? and written != []
      git_at(
        dir,
        append(["commit", "-q", "-m", commit[:message], "--"], written)
      )
      say(commit[:told])
    end
    failed
  end
end

@doc """
adopt_regen_of: Whether a land adopts a checkout whose only changes are
generated files left stale, by regenerating and committing them as regen, from
BLUE_LAND_ADOPT_REGEN: unset, empty or on is :on, off is :off (the land refuses
any change, as before 2026-12-21), any other value is refused with that value.

    adopt_regen_of(nil) #=> :on
    adopt_regen_of("off") #=> :off
    adopt_regen_of("of") #=> {refused: "of"}
"""
def adopt_regen_of(v)
  if v.nil? or v == "" or v == "on"
    :on
  elsif v == "off"
    :off
  else
    {refused: v}
  end
end

@doc """
dirty_step: What a land does about the tracked paths `dirty` that differ from
HEAD when it starts, given the generated ones among them and whether it adopts
(`adopt` is :on and --no-regen was not given): :clean, :adopt when every one is
generated, else {refused: paths}, naming every path when adoption is off and
the hand changes when it is on.

    dirty_step([], [], true) #=> :clean
    dirty_step(["docs/A.md"], ["docs/A.md"], true) #=> :adopt
    dirty_step(["docs/A.md", "x.b"], ["docs/A.md"], true) #=> {refused: ["x.b"]}
    dirty_step(["docs/A.md"], ["docs/A.md"], false) #=> {refused: ["docs/A.md"]}
"""
def dirty_step(dirty, generated, adopt)
  if dirty == []
    :clean
  elsif not adopt
    {refused: dirty}
  else
    foreign = foreign_paths(dirty, generated)
    if foreign == []
      :adopt
    else
      {refused: foreign}
    end
  end
end

@doc """
regenerate: Writes the generated files, and ends when that fails.
"""
def regenerate()
  failed = regen_failure(".")
  if not failed.nil?
    quit(1, failed)
  end
end

@doc """
lock_conflict?: Whether every path a rebase stopped on is one of the two Cargo
locks, the conflict land settles itself; a conflict on any other path, or on
none, still needs a person.

    lock_conflict?(["Cargo.gen.lock"]) #=> true
    lock_conflict?(["Cargo.gen.lock", "Cargo.lock"]) #=> true
    lock_conflict?(["Cargo.gen.lock", "source.txt"]) #=> false
    lock_conflict?([]) #=> false
"""
def lock_conflict?(paths)
  paths != [] and
    every?((p) -> member?(p, %w[Cargo.gen.lock Cargo.lock]), paths)
end

@doc """
settle_steps: The commands that settle a lock conflict once main's side of each
conflicted lock is taken, the three a person ran by hand: cargo adds the branch's
crates back to main's Cargo.lock when that lock conflicted, `gen build .` ties
Cargo.gen.lock to it, and `cargo metadata --locked` checks the result.

    settle_steps(["Cargo.gen.lock"]) #=> [["gen", "build", "."], ["cargo", "metadata", "--format-version", "1", "--locked"]]
    count(settle_steps(["Cargo.gen.lock", "Cargo.lock"])) #=> 3
"""
def settle_steps(paths)
  checked = [%w[gen build .], %w[cargo metadata --format-version 1 --locked]]
  if member?("Cargo.lock", paths)
    append([%w[cargo metadata --format-version 1]], checked)
  else
    checked
  end
end

@doc """
rebase_stop: What land says when a rebase onto main stops for good: git's words
when nothing conflicts, why settling the locks failed when it tried, else the
paths that need a person.

    rebase_stop([], "no identity", nil) #=> "git rebase failed with no conflict: no identity"
    rebase_stop(["source.txt"], "", nil) #=> "HEAD does not rebase onto origin/main: source.txt conflict beyond what regenerating can settle; rebase it yourself and land again"
    rebase_stop(["Cargo.gen.lock"], "", "`gen build .` failed") #=> "HEAD does not rebase onto origin/main: settling Cargo.gen.lock failed, `gen build .` failed; rebase it yourself and land again"
"""
def rebase_stop(paths, why, settling)
  if paths == []
    "git rebase failed with no conflict: #{why}"
  elsif not settling.nil?
    "HEAD does not rebase onto origin/main: settling #{join(paths, ", ")} failed, #{settling}; rebase it yourself and land again"
  else
    "HEAD does not rebase onto origin/main: #{join(paths, ", ")} conflict beyond what regenerating can settle; rebase it yourself and land again"
  end
end

@doc """
settle_locks: Settles the lock files after a conflict.
"""
def settle_locks(dir, paths)
  map(
    (p) -> git_at(dir, ["checkout", "--ours", "--", p]),
    filter((p) -> member?(p, %w[Cargo.gen.lock Cargo.lock]), paths)
  )
  failure = reduce(
    fn(why, step)
      if not why.nil?
        why
      else
        r = exec_capture("env", "-C", dir, *step)
        if status_of(r) != 0
          "`#{join(step, " ")}` failed: #{trim(stderr_of(r))}"
        end
      end
    end,
    nil,
    settle_steps(paths)
  )
  if failure.nil?
    git_at(
      dir,
      append(
        %w[add --],
        filter(
          (p) -> path_exists(path_join(dir, p)),
          %w[Cargo.gen.lock Cargo.lock]
        )
      )
    )
  end
  failure
end

@doc """
continue_rebase: Goes on with a rebase.
"""
def continue_rebase(dir)
  if status_of(git_at(dir, %w[diff --cached --quiet])) == 0
    git_at(dir, append(driver_args(dir), %w[rebase --skip]))
  else
    exec_capture(
      "env",
      "GIT_EDITOR=true",
      "git",
      "-C",
      dir,
      *append(driver_args(dir), %w[rebase --continue])
    )
  end
end

@doc """
through: Takes a rebase through conflicts that can be settled by machine.
"""
def through(a, dir, r)
  if status_of(r) != 0
    paths = filter(
      (l) -> l != "",
      moji::lines(ask_at(dir, %w[diff --name-only --diff-filter=U]))
    )
    if a[:regen] and lock_conflict?(paths)
      failure = settle_locks(dir, paths)
      if failure.nil?
        say(
          "settled #{join(paths, ", ")} at #{ask_at(dir, %w[log -1 --format=%h REBASE_HEAD])}: main's side, #{join(map((s) -> join(s, " "), settle_steps(paths)), ", ")}"
        )
        through(a, dir, continue_rebase(dir))
      else
        {paths:, why: "", settling: failure}
      end
    else
      {paths:, why: trim(stderr_of(r)), settling: nil}
    end
  end
end

@doc """
catch_up: Rebase HEAD onto origin/main, where the merge driver regenerates a
generated file that conflicts, then regenerate what merged clean but went stale
and commit it. A commit that stops only on the Cargo locks is settled and the
rebase goes on (settle_steps); --no-regen leaves that stop to a person. Any other
conflict aborts the rebase, leaves HEAD as it was, names the paths and stops:
that one needs a person.
"""
def catch_up(a)
  guard_lock(a)
  stopped = through(
    a,
    ".",
    git_at(".", append(driver_args("."), %w[rebase -q origin/main]))
  )
  if not stopped.nil?
    exec_check("git", "rebase", "--abort")
    quit(1, rebase_stop(stopped[:paths], stopped[:why], stopped[:settling]))
  end
  if a[:regen]
    regenerate
  end
end

@doc """
settle: Brings this land onto main, when its turn has come.
"""
def settle(a, left, minutes)
  ref = ref_for(a)
  told = if a[:watch] and a[:queue] and not a[:dry]
    wait_turn(ref, now_ms + minutes * 60000, false, a[:ticket], a[:home])
  end
  b = if told == true
    assoc(a, :batch, false)
  else
    a
  end
  fetch_main
  if not contains_main?
    if left == 0
      quit(
        1,
        "HEAD does not contain origin/main, so main cannot fast-forward to it, and --requeue=0 keeps this land from rebasing. Run: git rebase origin/main"
      )
    end
    catch_up(b)
    settle(b, left, minutes)
  else
    b
  end
end

@doc """
prove: Refuses to go on without a proof of this tree.
"""
def prove(a)
  if a[:proven] and
      exec_check(self_exe, "run", "--quiet", "gen/proof.b", "--", "--prove") !=
        0
    quit(
      1,
      "no proof of HEAD's tree; land without --proven and CI runs the suite"
    )
  end
end

@doc """
ref_for: The branch this land is pushed to.
"""
def ref_for(a)
  ref_at(
    a,
    "HEAD",
    slug_for(
      a[:slug],
      ask(%w[rev-parse --abbrev-ref HEAD]),
      ask(%w[rev-parse --short HEAD])
    )
  )
end

@doc """
ref_at: The same, for a revision.
"""
def ref_at(a, rev, slug)
  scoped = exec_capture(
    self_exe,
    "run",
    "--quiet",
    "gen/prepush.b",
    "--",
    "--scope",
    "origin/main",
    rev
  )
  scope = if a[:prose] and status_of(scoped) == 0
    trim(stdout_of(scoped))
  else
    "whole"
  end
  land_ref(scoped_slug(slug, scope), a[:dry])
end

@doc """
repush?: Whether a land must clear its ref before it pushes: the ref already
names HEAD, as `git ls-remote` prints it, so a push would be up to date, start no
run, and --watch would follow the run it cancelled or the turn refused.

    repush?("4f5a9a07\trefs/heads/land/x", "4f5a9a07") #=> true
    repush?("", "4f5a9a07") #=> false
    repush?("61dee1bd\trefs/heads/land/x", "4f5a9a07") #=> false
"""
def repush?(listed, sha)
  first(split(trim(listed), "\t")) == sha
end

@doc """
push_land: Pushes this land.
"""
def push_land(ref)
  push_at(ref, ask(%w[rev-parse HEAD]), [])
end

@doc """
push_at: Pushes a revision, once its checks are green.
"""
def push_at(ref, sha, settings)
  gated = gate_push(ref, sha, settings)
  if repush?(
    trim(
      stdout_of(net(:fetch, "git", "ls-remote", "origin", "refs/heads/#{ref}"))
    ),
    sha
  )
    say(
      "#{ref} already names #{take_chars(sha, 10)}; deleting it first, so the push starts a new run"
    )
    if net_check(
        :push,
        "env",
        *append(gated, ["git", "push", "-q", "origin", ":refs/heads/#{ref}"])
      ) != 0
      quit(
        1,
        "git could not delete #{ref} before pushing it again; git's words are above"
      )
    end
  end
  if net_check(
      :push,
      "env",
      *append(
        gated,
        ["git", "push", "--force", "origin", "#{sha}:refs/heads/#{ref}"]
      )
    ) != 0
    quit(
      1,
      "git could not push #{take_chars(sha, 10)} to #{ref}; git's words are above"
    )
  end
  say(
    "#{take_chars(sha, 10)} is on #{ref}. CI runs its suite and, when green, fast-forwards main to it; when main moved first, it fails, and --watch rebases and lands again"
  )
  sha
end

@doc """
older_than: The lands before this one that still run.
"""
def older_than(a, ref, found)
  if a[:queue] and not a[:dry]
    queue = tickets or []
    at = queued_at(queue, ref)
    runs = land_runs or []
    mine = if at.nil?
      own = find_first((r) -> json_get(r, :databaseId) == to_int(found), runs)
      if own.nil?
        [stamp(rfc3339_of_ms(now_ms)), to_int(found)]
      else
        place_of(own, queue)
      end
    else
      [at, to_int(found)]
    end
    yields_to(runs, ref, mine, queue)
  end
end

@doc """
jobs_of: The jobs of a run.
"""
def jobs_of(found)
  json_parse(
    stdout_of(
      net(
        :gh,
        "gh",
        "run",
        "view",
        found,
        "--json",
        "jobs",
        "--jq",
        "[.jobs[] | {name, conclusion, refused: ([.steps[]? | select(.name == \"#{turn_step}\" and .conclusion == \"failure\")] != []), off: ([.steps[]? | select(.name == \"#{batch_off_step}\" and .conclusion == \"failure\")] != [])}]"
      )
    )
  ) rescue
    []
end

@doc """
batch_off?: Whether a batch's run, as jobs_of reads it, was refused at land.yml's
batch_off_step: BLUE_LAND_BATCH is off, and the land that leads lands alone.

    batch_off?(json_parse("[{\"name\":\"fast-forward\",\"conclusion\":\"failure\",\"refused\":false,\"off\":true}]")) #=> true
    batch_off?([]) #=> false
"""
def batch_off?(jobs)
  find_first((j) -> json_get(j, :off) == true, jobs) != nil
end

@doc """
has_own_commits?: Whether a revision has something main does not.
"""
def has_own_commits?(sha)
  if sha.nil?
    false
  else
    (to_int(ask(["rev-list", "--count", "origin/main..#{sha}"])) or 0) > 0
  end
end

@doc """
batch_members: The lands that can go together with this one.
"""
def batch_members(ref, ticket)
  text = queue_refs
  queue = if text.nil?
    []
  else
    filter(
      (t) -> head_of(text, alone_name(t[:name])).nil?,
      undecided(
        tickets_of(text, stamp(rfc3339_of_ms(now_ms - 21_600_000))),
        text
      )
    )
  end
  mine = queued_at(queue, ref)
  since = stamp(rfc3339_of_ms(now_ms - 600_000))
  behind = if mine.nil? or ticket.nil?
    []
  else
    batch_of(filter((t) -> alive?(t, beats_of(text), since), queue), ref, mine)
  end
  if behind != []
    net(
      :fetch,
      "git",
      "fetch",
      "-q",
      "origin",
      *map((t) -> "refs/heads/#{t[:name]}", behind)
    )
  end
  filter(
    (m) -> has_own_commits?(m[:head]),
    map((t) -> {**t, head: head_of(text, t[:name])}, behind)
  )
end

@doc """
compose: A batch's tree: each land's own commits, in queue order, rebased onto
main and the lands before it as catch_up rebases one (the merge driver, the
settled locks), then regenerated once. By default it works in a fresh worktree
of main's commit, removed after, so nothing the leading land's worktree holds
beside its commits (an untracked file, an edit not committed) reaches the batch
or its regeneration, and that worktree is never touched. --compose-in-place
composes on a detached HEAD in the leading land's own worktree instead and
returns to the branch, as land did before. Answers `{tip:, stop:}`, stop naming
the land that does not rebase or the regeneration that failed.
"""
def compose(a, b)
  if a[:compose] == :in_place
    guard_lock(a)
    home = ask(%w[symbolic-ref -q --short HEAD])
    back = if home == ""
      ask(%w[rev-parse HEAD])
    else
      home
    end
    exec_check("git", "checkout", "-q", "--detach", "origin/main")
    c = compose_at(a, b, ".")
    exec_check("git", "checkout", "-q", back)
    c
  else
    tree = path_join(temp_dir("land-compose"), "tree")
    made = git_at(
      ".",
      [
        "worktree",
        "add",
        "-q",
        "--detach",
        tree,
        ask(%w[rev-parse origin/main])
      ]
    )
    if status_of(made) != 0
      {
        tip: ask(%w[rev-parse origin/main]),
        stop: "a fresh worktree for the batch could not be made: #{trim(stderr_of(made))}"
      }
    else
      c = compose_at(a, b, tree)
      git_at(".", ["worktree", "remove", "--force", tree])
      git_at(".", %w[worktree prune])
      c
    end
  end
end

@doc """
compose_at: Many lands as one, in a directory.
"""
def compose_at(a, b, dir)
  got = reduce(
    fn(acc, m)
      if not acc[:stop].nil?
        acc
      else
        stopped = through(
          a,
          dir,
          git_at(
            dir,
            append(
              driver_args(dir),
              [
                "rebase",
                "-q",
                "--onto",
                acc[:tip],
                ask(["merge-base", m[:head], "origin/main"]),
                m[:head]
              ]
            )
          )
        )
        if stopped.nil?
          {tip: ask_at(dir, %w[rev-parse HEAD]), stop: nil}
        else
          git_at(dir, %w[rebase --abort])
          {
            tip: acc[:tip],
            stop: "#{m[:ref]} does not rebase onto main and the lands before it: #{rebase_stop(stopped[:paths], stopped[:why], stopped[:settling])}"
          }
        end
      end
    end,
    {tip: ask(%w[rev-parse origin/main]), stop: nil},
    b
  )
  stop = if got[:stop].nil? and a[:regen]
    regen_failure(dir)
  else
    got[:stop]
  end
  {tip: ask_at(dir, %w[rev-parse HEAD]), stop:}
end

@doc """
try_batch: Lands many at once, and finds who is to blame when that fails.
"""
def try_batch(a, b, left, minutes)
  names = join(map((m) -> m[:ref], b), ", ")
  home = ref_for(a)
  wait_turn(home, now_ms + minutes * 60000, false)
  fetch_main
  c = compose(a, b)
  out = if c[:stop].nil?
    retsu::flat_map(
      b,
      fn(m)
        why = held_out(m, c[:tip])
        if not why.nil?
          [[m, why]]
        end
      end
    )
  else
    []
  end
  if not c[:stop].nil?
    say(c[:stop])
    {verdict: :red, why: c[:stop]}
  elsif out != []
    map(
      fn(p)
        say("the batch tree does not hold #{first(p)[:ref]}: #{retsu::last(p)}")
      end,
      out
    )
    {verdict: :short, why: "", out:}
  else
    ref = ref_at(a, c[:tip], "batch-#{member_slug(first(b)[:ref])}")
    push_at(ref, c[:tip], ["BLUE_PREPUSH_OFF=1"])
    found = run_of(ref, c[:tip])
    older = if found == ""
      nil
    else
      older_than(a, ref, found)
    end
    if found == ""
      {verdict: :halt, why: "no run appeared for #{ref} in a minute"}
    elsif not older.nil?
      say(
        "#{json_get(older, :headBranch)} took the same turn first; stopping run #{found} and trying the batch again behind it"
      )
      net_check(:gh, "gh", "run", "cancel", found)
      try_batch(a, b, left, minutes)
    else
      say("following run #{found} of #{names}")
      if wait_run(found, () -> beat(home)) == 0
        fetch_main
        {
          verdict: :green,
          why: "#{names} landed together in run #{found}; main is #{ask(%w[rev-parse --short origin/main])}"
        }
      else
        jobs = jobs_of(found)
        fetch_main
        moved = not exec_ok?(
          "git",
          "merge-base",
          "--is-ancestor",
          "origin/main",
          c[:tip]
        )
        again = moved_main?(jobs) and (refused_turn?(jobs) or moved)
        if batch_off?(jobs)
          {verdict: :halt, why: batch_off}
        elsif again and left > 0
          say(
            "run #{found} of #{names} was refused at the fast-forward or the turn; composing on main again, #{to_s(left - 1)} more after this"
          )
          try_batch(a, b, left - 1, minutes)
        elsif again
          {
            verdict: :halt,
            why: "main moved or the turn was refused on every try of #{names}; --requeue=N allows more"
          }
        else
          {
            verdict: :red,
            why: "run #{found} of #{names} is red at #{first_red(jobs) or "the fast-forward"}"
          }
        end
      end
    end
  end
end

@doc """
give_alone: Tells a land to go alone, and why.
"""
def give_alone(m, why)
  pushed = mark_beside(m, alone_name(m[:name]), why)
  say(
    "#{m[:ref]} is not in the batch: #{why}; it keeps its place and lands alone next#{if pushed != 0
  "; the notice could not be written, so it waits on"
else
  ""
end}"
  )
end

@doc """
mark_beside: Writes something beside a ticket.
"""
def mark_beside(m, name, message)
  sha = ask(
    ["commit-tree", "#{m[:head]}^{tree}", "-p", m[:head], "-m", message]
  )
  if sha == ""
    1
  else
    status_of(
      net(
        :push,
        "env",
        "BLUE_PREPUSH_OFF=1",
        "git",
        "push",
        "-q",
        "--force",
        "origin",
        "#{sha}:refs/heads/#{name}"
      )
    )
  end
end

@doc """
give_verdict: Writes what was decided on a land.
"""
def give_verdict(m, landed, why)
  pushed = mark_beside(m, verdict_name(m[:name]), verdict_text(landed, why))
  say(
    "#{m[:ref]} #{if landed
  "landed"
else
  "is blamed"
end}: #{why}#{if pushed != 0
  "; its verdict could not be written, so its land waits on"
else
  ""
end}"
  )
end

@doc """
land_batch: LANDING L1, batched lands. The land at the front of the queue tests
main plus the lands queued behind it (batch_of), in queue order, as one tree
(compose); green fast-forwards main through all of them. Red halves the batch
until the land that breaks it is alone (bisect). Each queued land gets its
verdict on a branch beside its ticket, and its --watch ends with it (wait_turn).
Off: --no-batch, or the repository variable BLUE_LAND_BATCH=off, which refuses a
batch at the turn; this land then lands alone.
"""
def land_batch(a, ref, members, left, minutes)
  me = {name: a[:ticket], ref:, head: ask(%w[rev-parse HEAD])}
  batch = append([me], members)
  say(
    "#{to_s(count(members))} land(s) queued behind this one: #{join(map((m) -> m[:ref], members), ", ")}; testing them with it as one tree on main, in queue order; --no-batch lands alone"
  )
  done = bisect(batch, nil, (b) -> try_batch(a, b, left, minutes))
  others = (ms) -> reject((m) -> m[:ref] == ref, ms)
  map(
    (p) -> give_alone(first(p), retsu::last(p)),
    reject((p) -> first(p)[:ref] == ref, done[:alone])
  )
  apart = find_first((p) -> first(p)[:ref] == ref, done[:alone])
  map(
    (m) -> give_verdict(m, true, "landed in the batch #{ref} led"),
    others(done[:landed])
  )
  map(
    (p) -> give_verdict(first(p), false, retsu::last(p)),
    reject((p) -> first(p)[:ref] == ref, done[:blamed])
  )
  mine = find_first((p) -> first(p)[:ref] == ref, done[:blamed])
  if done[:halted] == batch_off
    say(done[:halted])
    follow(assoc(a, :batch, false), left, minutes)
  elsif member?(ref, map((m) -> m[:ref], done[:landed]))
    confirm_landed(ref, a[:home])
    leave(
      ref,
      0,
      "landed in a batch with #{to_s(count(others(done[:landed])))} other land(s)"
    )
  elsif not apart.nil?
    say("this land is not in the batch: #{retsu::last(apart)}; it lands alone")
    follow(assoc(a, :batch, false), left, minutes)
  elsif not mine.nil?
    leave(ref, 1, "blamed: #{retsu::last(mine)}")
  else
    leave(
      ref,
      1,
      "the batch stopped: #{done[:halted]}; #{to_s(count(done[:left]))} land(s) stay queued"
    )
  end
end

@doc """
end_reason: Why a land that followed its run ends there instead of landing again,
from the run's jobs as jobs_of reads them: a red job, a run that ended with no
verdict of its own, a fast-forward refused though main did not move, or the
requeues spent. Nil when it lands again.

    end_reason("7", json_parse("[{\"name\":\"ci / check / cargo-test\",\"conclusion\":\"failure\"}]"), 2, false, false) #=> "run 7 is red at ci / check / cargo-test; fix it and land again"
    end_reason("7", [], 2, false, false) #=> "run 7 ended with no red job and no green fast-forward (cancelled, or a step outside the suite failed); see gh run view 7, then land again"
    end_reason("7", json_parse("[{\"name\":\"fast-forward\",\"conclusion\":\"failure\"}]"), 0, true, false) #=> "main moved while run 7 ran and the requeues are spent (--requeue=N allows more); land again"
    end_reason("7", json_parse("[{\"name\":\"fast-forward\",\"conclusion\":\"failure\"}]"), 2, true, false) #=> nil
"""
def end_reason(id, jobs, left, moved, turned)
  red = first_red(jobs)
  if not red.nil?
    "run #{id} is red at #{red}; fix it and land again"
  elsif not moved_main?(jobs)
    "run #{id} ended with no red job and no green fast-forward (cancelled, or a step outside the suite failed); see gh run view #{id}, then land again"
  elsif not (moved or turned)
    "the fast-forward of run #{id} failed though main did not move and the turn was held; see gh run view #{id}, then land again"
  elsif left == 0
    "main moved while run #{id} ran and the requeues are spent (--requeue=N allows more); land again"
  end
end

@doc """
moved_home: Why a land stops because its worktree's branch is no longer the one
it holds, or nil: another git that shares the worktree checked out another
branch, and a land that went on would build and name a batch from commits that
are not its own.

    moved_home("h7/speed", "h7/speed") #=> nil
    moved_home("", "main") #=> nil
    moved_home("h7/speed", "h10/ecosystem") #=> "this land holds h7/speed, but its worktree is now on h10/ecosystem: another git shares the worktree; land from a worktree of its own"
"""
def moved_home(home, now)
  if home != "" and home != now
    "this land holds #{home}, but its worktree is now on #{if now == ""
  "a detached HEAD"
else
  now
end}: another git shares the worktree; land from a worktree of its own"
  end
end

@doc """
await_run: The CI run a pushed branch starts, polled while the grace holds
(grace_ms), or "" when none did: CI is a fast path, never a dependency
(LANDING 8), so a dark plane hands the land to the local drain instead of
ending it a minute after the push. The decision is ci_dark_grace's, this is
its clock.
"""
def await_run(ref, sha)
  await_run_step(ref, sha, now_ms)
end

@doc """
await_run_step: Waits for the run that a push should start.
"""
def await_run_step(ref, sha, since)
  found = run_of(ref, sha)
  if found != ""
    found
  elsif ci_dark_grace(now_ms - since, grace_ms) == :drain
    ""
  else
    sleep(poll_seconds)
    await_run_step(ref, sha, since)
  end
end

@doc """
local_drain: What a land does when CI never took its pushed branch (LANDING
8): the plane is dark, so the suite runs where this land stands — the same
pre-merge checks a direct land builds — and a green tree fast-forwards main
here, with the ticket left as any landed run leaves it. A red check ends the
land through check_before_push, and its ticket is reaped by the next lander
(R2).
"""
def local_drain(a, ref)
  say(
    "no CI run took #{ref} inside the grace; draining locally, the plane is dark"
  )
  check_before_push(:pre_merge, nil)
  fetch_main
  pushed = exec_capture(*push_words([:pre_merge]))
  if status_of(pushed) == 0
    confirm_landed(ref, a[:home])
    leave(
      ref,
      0,
      "landed: CI is dark, the local drain's pre-merge checks are green and main holds #{ref}"
    )
  end
  said = "#{stdout_of(pushed)}#{stderr_of(pushed)}"
  quit(
    1,
    "the local drain's push did not reach main (#{trim(said)}); the tree's checks are green, so land again"
  )
end

@doc """
follow: Follows a land until it is done.
"""
def follow(given, left, minutes)
  if not given[:home].nil?
    moved = moved_home(given[:home], ask(%w[symbolic-ref -q --short HEAD]))
    if not moved.nil?
      quit(1, moved)
    end
  end
  a = settle(given, left, minutes)
  prove(a)
  ref = ref_for(a)
  if batches?(a)
    members = batch_members(ref, a[:ticket])
    if members != []
      land_batch(a, ref, members, left, minutes)
    end
  end
  sha = push_land(ref)
  found = await_run(ref, sha)
  if found == ""
    local_drain(a, ref)
  end
  older = older_than(a, ref, found)
  if not older.nil?
    say(
      "#{json_get(older, :headBranch)} took the same turn first; stopping this run and queueing behind it"
    )
    net_check(:gh, "gh", "run", "cancel", found)
    follow(a, left, minutes)
  else
    say("following run #{found}")
    status = wait_run(
      found,
      if a[:ticket].nil?
        nil
      else
        () -> beat(ref)
      end
    )
    if status == 0
      confirm_landed(ref, a[:home])
      leave(ref, 0, "landed: run #{found} is green and main holds #{ref}")
    end
    jobs = jobs_of(found)
    fetch_main
    turned = refused_turn?(jobs)
    why = end_reason(found, jobs, left, not contains_main?, turned)
    if not why.nil?
      leave(ref, status, why)
    end
    say(
      if turned
        "the run did not hold the land turn and ran no suite; queueing and landing again, #{to_s(left - 1)} more after this; --requeue=0 turns this off"
      else
        "main moved while CI ran (every CI job green, the fast-forward refused); rebasing onto origin/main and landing again, #{to_s(left - 1)} more after this; --requeue=0 turns this off"
      end
    )
    follow(a, left - 1, minutes)
  end
end

@doc """
main: Lands this branch, or runs the command the caller names.
"""
def main()
  if count(argv) == 2 and first(argv) == "--stop-on-red"
    stop_on_red(argv_get(1))
    exit_with(0)
  end
  if count(argv) == 2 and first(argv) == "--budget"
    exit_with(budget(argv_get(1)))
  end
  if count(argv) == 4 and first(argv) == "--turn"
    hold_turn(argv_get(1), argv_get(2), argv_get(3))
    exit_with(0)
  end
  if count(argv) == 3 and first(argv) == "--absorb-release"
    absorb_release(argv_get(1), argv_get(2), 2)
    exit_with(0)
  end
  a = assoc(
    assoc(
      assoc(
        assoc(land_args(argv), :batch, not member?("--no-batch", argv)),
        :compose,
        if member?("--compose-in-place", argv)
          :in_place
        else
          :fresh
        end
      ),
      :started,
      now_ms
    ),
    :home,
    ask(%w[symbolic-ref -q --short HEAD])
  )
  unknown = unknown_flag(argv)
  if not unknown.nil?
    tell(
      "#{unknown} is no flag; land takes --dry, --watch, --proven, --direct, --no-queue, --no-regen, --no-prose, --no-batch, --compose-in-place, --requeue=N and --queue-minutes=N"
    )
    exit_with(2)
  end
  adopt = adopt_regen_of(getenv("BLUE_LAND_ADOPT_REGEN"))
  if map?(adopt)
    tell("BLUE_LAND_ADOPT_REGEN is \"#{adopt[:refused]}\"; it takes on or off")
    exit_with(2)
  end
  dirty = dirty_step(
    dirty_paths("."),
    changed_generated,
    adopt == :on and a[:regen]
  )
  if map?(dirty)
    tell(
      "tracked files differ from HEAD: #{join(dirty[:refused], ", ")}; commit them, since CI checks the commit"
    )
    exit_with(1)
  elsif dirty == :adopt
    failed = regen_as(
      ".",
      "regen: the generated files the land found stale",
      "the checkout held only stale generated files; regenerated and committed them (BLUE_LAND_ADOPT_REGEN=off refuses them)"
    )
    if not failed.nil?
      tell(failed)
      exit_with(1)
    end
  end
  if member?("--direct", argv)
    check = direct_check_of(getenv("BLUE_LAND_DIRECT"))
    if map?(check)
      tell(
        "BLUE_LAND_DIRECT is \"#{check[:refused]}\"; it takes pre-merge, project or prepush-only"
      )
      exit_with(2)
    end
    scope = scope_of(getenv("BLUE_LAND_SCOPE"))
    if map?(scope)
      tell("BLUE_LAND_SCOPE is \"#{scope[:refused]}\"; it takes changed or all")
      exit_with(2)
    end
    direct_land(8, take_machine, direct_steps(check, a[:regen]))
  end
  left = requeue_of(argv)
  minutes = count_flag(argv, "--queue-minutes=", 240)
  if left.nil? or minutes.nil?
    tell("--requeue and --queue-minutes take a count, as --requeue=2; --requeue=0 turns the requeue off")
    exit_with(2)
  end
  if not kept.nil?
    hold_branch(kept, a[:watch])
    say("this land's log: #{log_of(kept)}")
  end
  fetch_main
  if a[:watch]
    ticket = if a[:queue] and not a[:dry]
      ref = ref_for(a)
      head = if batches?(a)
        ask(%w[rev-parse HEAD])
      else
        ask(%w[rev-parse origin/main])
      end
      ticket_name(enqueue(ref, head), ref)
    end
    follow(assoc(a, :ticket, ticket), left, minutes)
  else
    settle(a, left, minutes)
    prove(a)
    ref = ref_for(a)
    push_land(ref)
    quit(0, "pushed; follow it with gh run list --branch #{ref}")
  end
end

@doc """
poll_seconds: How long to wait between two looks.
"""
def poll_seconds()
  n = to_int(getenv("BLUE_LAND_POLL_SECONDS", "60"))
  if n.nil? or n < 1
    60
  else
    n
  end
end

@doc """
ci_dark_grace: What a land that pushed its branch does after `waited_ms`
without a CI run for it: wait while inside the grace, drain locally once it
is past. CI is a fast path, never a dependency (LANDING 8): a dark plane
runs the suite where this land stands, instead of quitting a minute after
the push.

    ci_dark_grace(60000, 600000) #=> :wait
    ci_dark_grace(600000, 600000) #=> :drain
    ci_dark_grace(600001, 600000) #=> :drain
"""
def ci_dark_grace(waited_ms, grace_ms)
  if waited_ms < grace_ms
    :wait
  else
    :drain
  end
end

@doc """
grace_of: The grace in ms a pushed branch waits for a CI run, from the
BLUE_LAND_CI_GRACE minutes as given (10 by default, 0 drains at once); a
value that is no count falls to the default too.

    grace_of(nil) #=> 600000
    grace_of("10") #=> 600000
    grace_of("0") #=> 0
    grace_of("-3") #=> 600000
    grace_of("soon") #=> 600000
"""
def grace_of(given)
  n = to_int(given or "10")
  if n.nil? or n < 0
    600_000
  else
    n * 60000
  end
end

@doc """
grace_ms: How long the checks may stay silent.
"""
def grace_ms()
  grace_of(getenv("BLUE_LAND_CI_GRACE"))
end

test "a dark plane drains locally at the grace boundary, not before"
  assert ci_dark_grace(60000, 600_000) == :wait
  assert ci_dark_grace(599_999, 600_000) == :wait
  assert ci_dark_grace(600_000, 600_000) == :drain
  assert ci_dark_grace(0, 0) == :drain
end

@doc """
hold_branch: LANDING R1, one land per branch. A land with --watch takes the
branch's lock, a directory `held` beside its log that only one mkdir can make,
naming its pid. While a live land holds it, a second --watch of the branch
attaches to the first (attach) and pushes nothing, and a land without --watch
refuses, so no second land composes or pushes the batch the first one runs. A
lock whose pid no longer runs is taken over, saying so.
"""
def hold_branch(dir, watching)
  mkdir_p(dir)
  h = holder(dir)
  mine = own_pid
  if not h.nil? and h[:pid] != mine
    if watching
      attach(dir, h)
    end
    tell(
      "a --watch land of this branch runs as pid #{h[:pid]} and lands it; follow its log #{log_of(dir)}, or stop it before landing again"
    )
    exit_with(2)
  end
  if watching
    lock = held_dir(dir)
    if not exec_ok?("mkdir", lock)
      stale = holder_of(
        if path_exists(path_join(lock, "pid"))
          read_file(path_join(lock, "pid"))
        else
          ""
        end
      )
      if not holder(dir).nil?
        attach(dir, holder(dir))
      end
      rm_rf(lock)
      if not exec_ok?("mkdir", lock)
        tell("another land took #{lock} at the same moment; attaching to it")
        attach(dir, holder(dir) or {pid: "", since: nil})
      end
      tell(
        "took over the lock of a land that no longer runs#{if stale.nil?
  ""
else
  " (pid #{stale[:pid]})"
end}"
      )
    end
    if path_exists(log_of(dir))
      rename_file(log_of(dir), "#{log_of(dir)}.1")
    end
    rm_rf(path_join(dir, "exit"))
    write_file(path_join(lock, "pid"), unlines([mine, to_s(now_ms)]))
  end
end

@doc """
attach: Follow the land that holds this branch instead of landing again: print
its log as it grows, and when its pid ends, end with the code and the reason it
recorded. Its run, its batch and its ticket are left as they are.
"""
def attach(dir, h)
  tell(
    "a land of this branch already runs as pid #{h[:pid]}; attaching to its log #{log_of(dir)} instead of landing again, so its run is left as it is"
  )
  watch_log(dir, h[:pid], 0)
end

@doc """
watch_log: Shows the log of a land while it runs.
"""
def watch_log(dir, pid, seen)
  ls = if path_exists(log_of(dir))
    moji::lines(read_file(log_of(dir)))
  else
    []
  end
  map((l) -> write_stderr(unlines([l])), drop(seen, ls))
  if running?(pid)
    sleep(min(poll_seconds, 10))
    watch_log(dir, pid, count(ls))
  else
    file = path_join(dir, "exit")
    ended = if path_exists(file)
      exit_of(read_file(file))
    end
    if ended.nil?
      tell(
        "pid #{pid} ended and recorded no exit; its log is #{log_of(dir)}; land again"
      )
      exit_with(1)
    end
    tell(
      "the land it attached to ended with #{to_s(ended[:code])}: #{ended[:why]}"
    )
    exit_with(ended[:code])
  end
end

@doc """
single_flight_of: Whether a direct land waits for the other direct land of its
clone on this machine, from BLUE_LAND_SINGLE_FLIGHT: unset, empty or on is :on,
off is :off, and any other value is refused with that value, so a misspelt off
never lets two lands run at once silently.

    single_flight_of(nil) #=> :on
    single_flight_of("on") #=> :on
    single_flight_of("off") #=> :off
    single_flight_of("of") #=> {refused: "of"}
"""
def single_flight_of(v)
  if v.nil? or v == "" or v == "on"
    :on
  elsif v == "off"
    :off
  else
    {refused: v}
  end
end

@doc """
machine_minutes_of: How long a direct land waits for the other direct land of
its clone on this machine before it refuses, from BLUE_LAND_MACHINE_MINUTES: 240
when unset, else the count it gives; nil for a value that is no count, which
land refuses. 240, as two lands of 2026-12-21 waited the old 60 behind a
`--watch` land that still ran 56 min in and quit with 75 for nothing.

    machine_minutes_of(nil) #=> 240
    machine_minutes_of("5") #=> 5
    machine_minutes_of("soon") #=> nil
"""
def machine_minutes_of(v)
  if v.nil? or v == ""
    240
  else
    n = to_int(v)
    if n.nil? or n < 0
      nil
    else
      n
    end
  end
end

@doc """
state_home: The user's state directory: XDG_STATE_HOME, else ~/.local/state. It
is one directory for every session of the user, where a temporary directory can
be one per session.

    state_home != "" #=> true
"""
def state_home()
  xdg = getenv("XDG_STATE_HOME", "")
  if xdg == ""
    path_join(getenv("HOME", "/tmp"), ".local/state")
  else
    xdg
  end
end

@doc """
machine_dir: Where the one direct land of a clone on this machine keeps its
lock: under the state directory, at a key of the clone's common git directory,
so every worktree of one clone meets one lock and two clones never share one.

    machine_dir("/s", "/r/.git") == machine_dir("/s", "/r/.git") #=> true
    machine_dir("/s", "/r/.git") == machine_dir("/s", "/q/.git") #=> false
    starts_with?(machine_dir("/s", "/r/.git"), "/s/blue/land/") #=> true
"""
def machine_dir(state, common)
  path_join(state, "blue/land/#{take_chars(blake3_hex(common), 16)}")
end

@doc """
machine_holder_of: The direct land that holds the machine's lock, as its file
reads: holder_of's pid and time, and the worktree it lands from; nil for a file
that names none.

    machine_holder_of(unlines(["812", "1762900000000", "/w/a"])) #=> {pid: "812", since: 1_762_900_000_000, where: "/w/a"}
    machine_holder_of(unlines(["812"])) #=> {pid: "812", since: nil, where: ""}
    machine_holder_of("") #=> nil
"""
def machine_holder_of(text)
  h = holder_of(text)
  if not h.nil?
    ls = moji::lines(text)
    assoc(
      h,
      :where,
      if count(ls) > 2
        trim(ls[2])
      else
        ""
      end
    )
  end
end

@doc """
machine_step: What a direct land does about the machine's lock, from the land
that holds it (nil while its record is not written yet), whether that land still
runs, this land's pid, the time and the deadline: :take a lock it holds itself,
:take_over one whose land no longer runs, :refuse past the deadline, else :wait.

    machine_step({pid: "7"}, true, "7", 5, 10) #=> :take
    machine_step({pid: "8"}, false, "7", 5, 10) #=> :take_over
    machine_step(nil, false, "7", 5, 10) #=> :take_over
    machine_step({pid: "8"}, true, "7", 11, 10) #=> :refuse
    machine_step({pid: "8"}, true, "7", 5, 10) #=> :wait
    machine_step(nil, true, "7", 11, 10) #=> :wait
"""
def machine_step(h, alive, mine, now, deadline)
  if not h.nil? and h[:pid] == mine
    :take
  elsif not alive
    :take_over
  elsif h.nil?
    :wait
  elsif now > deadline
    :refuse
  else
    :wait
  end
end

@doc """
machine_wait_text: What a direct land says while another direct land of its
clone holds the machine's lock: that land's pid and worktree, how long it has
held the lock at `now` (ms), from the start time its lock file records, the
wait's limit and the switch that lands beside it. A lock file with no start
time says no age.

    machine_wait_text({pid: "812", where: "/w/a", since: 0}, 240, 3_390_000) #=> "another direct land of this clone runs on this machine as pid 812 (/w/a), for 56 min so far; waiting for it, up to 240 min (BLUE_LAND_MACHINE_MINUTES); BLUE_LAND_SINGLE_FLIGHT=off lands beside it"
    machine_wait_text({pid: "812", where: "/w/a", since: nil}, 240, 5) #=> "another direct land of this clone runs on this machine as pid 812 (/w/a); waiting for it, up to 240 min (BLUE_LAND_MACHINE_MINUTES); BLUE_LAND_SINGLE_FLIGHT=off lands beside it"
"""
def machine_wait_text(h, minutes, now)
  held = if h[:since].nil?
    ""
  else
    ", for #{to_s(floor((now - h[:since]) / 60000))} min so far"
  end
  "another direct land of this clone runs on this machine as pid #{h[:pid]} (#{h[:where]})#{held}; waiting for it, up to #{to_s(minutes)} min (BLUE_LAND_MACHINE_MINUTES); BLUE_LAND_SINGLE_FLIGHT=off lands beside it"
end

@doc """
machine_refusal_text: Why a direct land stops at its deadline: the land that
still holds the machine's lock, and how long this one waited.

    machine_refusal_text({pid: "812", where: "/w/a"}, 60) #=> "deadline: another direct land of this clone still runs on this machine as pid 812 (/w/a) after 60 min (BLUE_LAND_MACHINE_MINUTES); stop it, or land again when it ends"
"""
def machine_refusal_text(h, minutes)
  "deadline: another direct land of this clone still runs on this machine as pid #{h[:pid]} (#{h[:where]}) after #{to_s(minutes)} min (BLUE_LAND_MACHINE_MINUTES); stop it, or land again when it ends"
end

@doc """
hold_machine: MACHINE R2, one direct land per clone per machine, as two direct
lands of 2026-11-20 in two worktrees of one clone held each other for hours with
no word. Take the lock in `dir`, a directory `held` that only one mkdir can
make, naming this land's pid, the time and its worktree. While a live land
holds it, say who once and wait `poll` seconds apart until it ends, or refuse
when `deadline` (ms) passes. A lock whose land no longer runs, or that names no
land 5 s after it was made, is taken over, saying so. :held, or {refused: why}.

    machine_step({pid: "999999"}, false, "7", 0, 0) #=> :take_over
"""
def hold_machine(dir, mine, where, deadline, minutes, poll, told)
  lock = held_dir(dir)
  file = path_join(lock, "pid")
  mkdir_p(dir)
  if exec_ok?("mkdir", lock)
    write_file(file, unlines([mine, to_s(now_ms), where]))
    :held
  else
    h = if path_exists(file)
      machine_holder_of(read_file(file))
    end
    alive = if h.nil?
      path_exists(lock) and now_ms - file_mtime_ms(lock) < 5000
    else
      running?(h[:pid])
    end
    step = machine_step(h, alive, mine, now_ms, deadline)
    if step == :take
      :held
    elsif step == :take_over
      if not h.nil?
        tell(
          "took over the machine's land lock of pid #{h[:pid]}, which no longer runs"
        )
      end
      rm_rf(lock)
      hold_machine(dir, mine, where, deadline, minutes, poll, told)
    elsif step == :refuse
      {refused: machine_refusal_text(h, minutes)}
    else
      shown = if h.nil?
        told
      else
        h[:pid]
      end
      if shown != told
        tell(machine_wait_text(h, minutes, now_ms))
      end
      sleep(poll)
      hold_machine(dir, mine, where, deadline, minutes, poll, shown)
    end
  end
end

@doc """
let_go_machine: Remove the machine's land lock in `dir` when this land holds it;
a lock another land holds is left alone, and a nil `dir` (single flight off) is
nothing to let go.

    let_go_machine(nil, "7") #=> nil
"""
def let_go_machine(dir, mine)
  if not dir.nil?
    file = path_join(held_dir(dir), "pid")
    if path_exists(file)
      h = machine_holder_of(read_file(file))
      if not h.nil? and h[:pid] == mine
        rm_rf(held_dir(dir))
      end
    end
  end
  nil
end

@doc """
take_machine: Take the machine's land lock for a direct land, unless
BLUE_LAND_SINGLE_FLIGHT=off: the lock's directory, or nil when off. A setting
that is neither on nor off, or a BLUE_LAND_MACHINE_MINUTES that is no count,
ends the land with 2; the deadline ends it with deadline_code and who holds the
lock.

    machine_minutes_of("") #=> 240
"""
def take_machine()
  on = single_flight_of(getenv("BLUE_LAND_SINGLE_FLIGHT"))
  minutes = machine_minutes_of(getenv("BLUE_LAND_MACHINE_MINUTES"))
  if map?(on)
    tell("BLUE_LAND_SINGLE_FLIGHT is \"#{on[:refused]}\"; it takes on or off")
    exit_with(2)
  end
  if minutes.nil?
    tell("BLUE_LAND_MACHINE_MINUTES takes a count of minutes, as 240")
    exit_with(2)
  end
  if on == :on
    dir = machine_dir(
      state_home,
      ask(%w[rev-parse --path-format=absolute --git-common-dir])
    )
    got = hold_machine(
      dir,
      own_pid,
      ask(%w[rev-parse --show-toplevel]),
      now_ms + minutes * 60000,
      minutes,
      min(poll_seconds, 10),
      ""
    )
    if got != :held
      tell(got[:refused])
      exit_with(deadline_code)
    end
    dir
  end
end

test "a landing pushes to land/<slug>, and a dry one to land/dry-<slug>"
  assert land_ref(slug_for(nil, "a/b", "1234567"), false) == "land/a/b"
  assert land_ref(slug_for(nil, "main", "1234567"), true) == "land/dry-1234567"
end

test "only a run whose CI is green and whose fast-forward failed is requeued, as the five land runs of 2026-10-30 show"
  job = fn(name, conclusion)
    "{\"name\":\"#{name}\",\"conclusion\":\"#{conclusion}\"}"
  end
  run = (jobs) -> json_parse("[#{join(jobs, ",")}]")
  raced = run(
    [
      job("ci / consumers", "success"),
      job("ci / check / flake-check", "success"),
      job("fast-forward", "failure")
    ]
  )
  red = run(
    [
      job("ci / consumers", "success"),
      job("ci / check / flake-check", "failure"),
      job("fast-forward", "skipped")
    ]
  )
  stopped = run(
    [
      job("ci / check / cargo-test", "failure"),
      job("ci / check / flake-check", "cancelled"),
      job("fast-forward", "cancelled")
    ]
  )
  assert moved_main?(raced)
  assert not moved_main?(red)
  assert not moved_main?(stopped)
  assert not moved_main?(run([job("ci / consumers", "success")]))
  superseded = run(
    [
      job("ci / check / flake-check", "success"),
      job("fast-forward", "cancelled")
    ]
  )
  assert not moved_main?(superseded)
  forced = run(
    [job("ci / check / flake-check", "failure"), job("fast-forward", "failure")]
  )
  assert not moved_main?(forced)
end

test "only a land still running on another ref holds a turn, oldest first"
  run = fn(id, branch, status)
    "{\"databaseId\":#{id},\"headBranch\":\"#{branch}\",\"status\":\"#{status}\"}"
  end
  runs = json_parse(
    "[#{join([run(9, "land/late", "queued"), run(5, "land/early", "in_progress"), run(4, "land/mine", "in_progress"), run(3, "land/dry-rehearsal", "in_progress"), run(2, "land/done", "completed"), run(1, "main", "in_progress")], ",")}]"
  )
  assert map((r) -> json_get(r, :headBranch), lands_ahead(runs, "land/mine")) ==
    %w[land/early land/late]
  assert json_get(yields_to(runs, "land/mine", [0, 7], []), :headBranch) ==
    "land/early"
  assert yields_to(runs, "land/mine", [0, 4], []).nil?
  assert yields_to(runs, "land/mine", [0, 2], []).nil?
end

test "the first red CI job stops a suite, and a refused fast-forward or a green suite stops nothing, as land/fc-objects' 32 minute run of 2026-11-04 shows"
  job = fn(name, status, conclusion)
    "{\"name\":\"#{name}\",\"status\":\"#{status}\",\"conclusion\":\"#{conclusion}\"}"
  end
  run = (jobs) -> json_parse("[#{join(jobs, ",")}]")
  red = run(
    [
      job("stop-on-red", "in_progress", ""),
      job("ci / check / flake-check", "in_progress", ""),
      job("ci / check / cargo-test", "completed", "failure")
    ]
  )
  assert first_red(red) == "ci / check / cargo-test"
  assert not suite_done?(red)
  green = run(
    [
      job("stop-on-red", "in_progress", ""),
      job("ci / check / flake-check", "completed", "success"),
      job("fast-forward", "completed", "failure")
    ]
  )
  assert first_red(green).nil?
  assert suite_done?(green)
  running = run([job("ci / consumers", "in_progress", "")])
  assert first_red(running).nil?
  assert not suite_done?(running)
  assert moved_main?(
    run(
      [
        job("stop-on-red", "completed", "failure"),
        job("ci / consumers", "completed", "success"),
        job("fast-forward", "completed", "failure")
      ]
    )
  )
end

test "a land refused only because main gained a release commit reaches main without a new suite, as koutei/bounded-fail's run 42464912784 of 2026-11-08 shows"
  release = {
    subject: "release: workspace v0.0.165",
    files: %w[Cargo.gen.lock Cargo.lock Cargo.toml]
  }
  other = {subject: "prepush: regen is a land gate", files: ["gen/prepush.b"]}
  forged = {subject: "release: workspace v0.0.166", files: ["gen/land.b"]}
  assert absorbable?([release], %w[bidamas/koutei/koutei.b README.md])
  assert absorbable?([release, release], ["gen/land.b"])
  assert not absorbable?([release, other], ["gen/land.b"])
  assert not absorbable?([forged], ["gen/land.b"])
  assert not absorbable?([release], %w[gen/land.b Cargo.toml])
  assert not absorbable?([release], ["Cargo.lock"])
  assert not absorbable?([], ["gen/land.b"])
end

test "one land holds the turn: an older running land refuses a younger, and main moving under a land refuses it unless it can absorb a release, as land/native-gate-roots' run 42814489810 of 2026-11-10 shows"
  run = fn(id, branch, status)
    "{\"databaseId\":#{id},\"headBranch\":\"#{branch}\",\"status\":\"#{status}\"}"
  end
  runs = json_parse(
    "[#{join([run(42_813_678_972, "land/h5/arika-khipu", "in_progress"), run(42_814_489_810, "land/native-gate-roots", "in_progress")], ",")}]"
  )
  older = yields_to(runs, "land/native-gate-roots", [0, 42_814_489_810], [])
  assert contains?(
    turn_refusal(older, [], ["gen/land.b"]),
    "land/h5/arika-khipu (run 42813678972) is older"
  )
  assert turn_refusal(
    yields_to(runs, "land/h5/arika-khipu", [0, 42_813_678_972], []),
    [],
    []
  ).nil?
  release = {
    subject: "release: workspace v0.0.183",
    files: %w[Cargo.gen.lock Cargo.lock Cargo.toml]
  }
  h5 = {
    subject: "HORIZON H5 wave 3",
    files: ["crates/blue-lang-cli/src/arika.rs"]
  }
  assert turn_refusal(nil, [release], ["gen/land.b"]).nil?
  assert contains?(
    turn_refusal(nil, [h5, release], ["gen/land.b"]),
    "2 commit(s)"
  )
  assert contains?(turn_refusal(nil, [release], ["Cargo.lock"]), "1 commit(s)")
  assert turn_refusal(nil, [], ["Cargo.lock"]).nil?
end

test "a land that changes a release file waits while a release is in flight, as land/speed/compile-plan's run 42788192992 of 2026-11-10 shows, and a scheduled tick or a release commit's own push holds nobody"
  run = fn(id, event, status, title)
    "{\"databaseId\":#{id},\"event\":\"#{event}\",\"status\":\"#{status}\",\"displayTitle\":\"#{title}\"}"
  end
  runs = json_parse(
    "[#{join([run(3, "schedule", "in_progress", "auto-release"), run(2, "push", "in_progress", "release: workspace v0.0.180"), run(1, "workflow_dispatch", "completed", "auto-release")], ",")}]"
  )
  assert releases_live(runs) == []
  dispatched = json_parse(
    "[#{run(42_786_952_460, "workflow_dispatch", "in_progress", "auto-release")}]"
  )
  assert map((r) -> json_get(r, :databaseId), releases_live(dispatched)) ==
    [42_786_952_460]
  assert contains?(
    release_hold(releases_live(dispatched), %w[Cargo.toml Cargo.lock src/a.rs]),
    "changes Cargo.toml, Cargo.lock"
  )
  assert release_hold(releases_live(dispatched), ["gen/land.b"]).nil?
  assert release_hold([], ["Cargo.lock"]).nil?
end

test "a repository whose auto-release runs in tag mode holds no land for a release in flight, since the release commit never reaches main (v0.0.193 tagged at cafef4c8 beside main), and blue's own workflow is one"
  dispatched = json_parse("[{\"databaseId\":42786952460,\"event\":\"workflow_dispatch\",\"status\":\"in_progress\",\"displayTitle\":\"auto-release\"}]")
  touched = %w[Cargo.toml Cargo.lock]
  assert held_by_release(
    unlines(["    with:", "      release-ref-mode: tag"]),
    dispatched,
    touched
  ).nil?
  assert contains?(
    held_by_release(
      unlines(["    with:", "      source-paths: x"]),
      dispatched,
      touched
    ),
    "changes Cargo.toml, Cargo.lock"
  )
  assert held_by_release("", [], touched).nil?
  assert releases_beside_main?(source(".github/workflows/auto-release.yml"))
end

test "a run whose fast-forward refused it at the turn is read from its steps, so --watch lands it again though main did not move"
  jobs = json_parse("[{\"name\":\"ci / blue\",\"conclusion\":\"success\",\"refused\":false},{\"name\":\"ci / check\",\"conclusion\":\"skipped\",\"refused\":false},{\"name\":\"fast-forward\",\"conclusion\":\"failure\",\"refused\":true}]")
  assert refused_turn?(jobs)
  assert moved_main?(jobs)
  assert not refused_turn?(
    json_parse("[{\"name\":\"fast-forward\",\"conclusion\":\"failure\",\"refused\":false}]")
  )
end

test "land.yml refuses at the step --watch reads, and both suites take the turn first"
  land = source(".github/workflows/land.yml")
  ci = source(".github/workflows/ci.yml")
  assert contains?(land, "name: #{turn_step}")
  assert contains?(land, "gen/land.b -- --turn")
  assert contains?(ci, "gen/land.b -- --turn")
  assert contains?(ci, "needs.blue.outputs.held != 'false'")
end

test "the queue goes by the time a land first queued, so a land that pushes again never passes one queued before it, as land/docs/iphone's runs passed land/queue/land-turn for five hours on 2026-11-10"
  run = fn(id, branch, created)
    "{\"databaseId\":#{id},\"headBranch\":\"#{branch}\",\"status\":\"in_progress\",\"createdAt\":\"#{created}\"}"
  end
  queue = tickets_of(
    unlines(
      [
        "1\trefs/heads/land-queue/20261110143900/queue/land-turn",
        "2\trefs/heads/land-queue/20261110184300/docs/iphone"
      ]
    ),
    0
  )
  iphone = json_parse(
    "[#{run(42_886_900_000, "land/docs/iphone", "2026-11-10T19:30:00Z")}]"
  )
  mine = [queued_at(queue, "land/queue/land-turn"), 42_886_928_469]
  assert yields_to(iphone, "land/queue/land-turn", mine, queue).nil?
  turn = json_parse(
    "[#{run(42_886_928_469, "land/queue/land-turn", "2026-11-10T19:31:00Z")}]"
  )
  theirs = place_of(first(iphone), queue)
  assert json_get(
    yields_to(turn, "land/docs/iphone", theirs, queue),
    :headBranch
  ) == "land/queue/land-turn"
  assert get(
    waits_behind(queue, "land/docs/iphone", 20_261_110_184_300, [], 0),
    :ref
  ) == "land/queue/land-turn"
  assert waits_behind(
    queue,
    "land/queue/land-turn",
    20_261_110_143_900,
    [],
    0
  ).nil?
  dead = tickets_of("1\trefs/heads/land-queue/20261110211916/docs/iphone", 0)
  since = 20_261_110_231_300
  assert waits_behind(
    dead,
    "land/fetch/lock-retry",
    20_261_110_222_321,
    [],
    since
  ).nil?
  alive = beats_of("1\trefs/heads/land-beat/20261110232000/docs/iphone")
  assert get(
    waits_behind(
      dead,
      "land/fetch/lock-retry",
      20_261_110_222_321,
      alive,
      since
    ),
    :ref
  ) == "land/docs/iphone"
  old = json_parse(
    "[#{run(42_800_000_000, "land/old-client", "2026-11-10T15:00:00Z")}]"
  )
  assert yields_to(old, "land/queue/land-turn", mine, queue).nil?
  assert json_get(
    yields_to(old, "land/docs/iphone", theirs, queue),
    :headBranch
  ) == "land/old-client"
  assert tickets_of(
    "1\trefs/heads/land-queue/20261110143900/queue/land-turn",
    20_261_110_150_000
  ) == []
end

test "a run's end is read from its view, and an unreadable answer is not an end"
  assert run_ended("{\"status\":\"completed\",\"conclusion\":\"success\"}") ==
    "success"
  assert run_ended("{\"status\":\"queued\",\"conclusion\":\"\"}").nil?
  assert run_ended("").nil?
  assert run_ended("failed to get run: HTTP 403").nil?
end

test "a land past its budget is red, one within it is not, and a wall that could not be measured is red"
  rows = hadome::parse("ci-wall: land 600")
  assert budget_verdict(600, rows).nil?
  assert contains?(budget_verdict(601, rows), "past its budget of 600 s by 1 s")
  assert contains?(budget_verdict(nil, rows), "blind is red")
  assert contains?(budget_verdict(10, []), "records no")
  assert ship_wall(
    0,
    [{"name" => "ci / check / flake-check 3/10", "done" => 601}]
  ) == 601
end

test "a land past its budget passes while the budget only reports, and fails once it is enforced"
  over = budget_verdict(2400, hadome::parse("ci-wall: land 600"))
  assert budget_exit(over, budget_enforce_of({"enforce" => false})) == 0
  assert budget_exit(over, budget_enforce_of(nil)) == 0
  assert budget_exit(over, budget_enforce_of({"enforce" => true})) == 1
  assert budget_exit(nil, budget_enforce_of({"enforce" => true})) == 0
  assert budget_exit(budget_verdict(nil, []), true) == 1
  assert budget_line(2400, 600, false) ==
    "ci-wall land 2400 budget 600 enforce false verdict over"
end

test "the repository's land budget is the ten minutes of the releasing flow"
  ledger = read_file(path_join(getenv("GEN_ROOT", "."), budget_file))
  assert hadome::recorded(hadome::parse(ledger), "ci-wall", "land") == 600
end

test "stop-on-red inside the ci reusable is the land's own job, not its suite"
  job = fn(name, status, conclusion)
    "{\"name\":\"#{name}\",\"status\":\"#{status}\",\"conclusion\":\"#{conclusion}\"}"
  end
  run = (jobs) -> json_parse("[#{join(jobs, ",")}]")
  green = run(
    [
      job("ci / stop-on-red", "in_progress", ""),
      job("ci / blue", "completed", "success"),
      job("ci / check / flake-check", "completed", "success")
    ]
  )
  assert suite_done?(green)
  assert first_red(green).nil?
  assert first_red(run([job("ci / stop-on-red", "completed", "failure")])).nil?
  assert not own_job?("ci / check / cargo-test")
end

test "--proven is a flag of its own, off unless given"
  assert unknown_flag(%w[--proven --watch]).nil?
  assert land_args(["--proven"])[:proven]
  assert not land_args(["--watch"])[:proven]
end

test "a misspelt off switch stops the land, and each off switch is one flag"
  assert unknown_flag(%w[x --watch --no-queue --no-regen --no-prose --dry]).nil?
  assert unknown_flag(["--no-qeueu"]) == "--no-qeueu"
  assert not land_args(["--no-queue"])[:queue]
  assert land_args(["--no-queue"])[:regen]
  assert land_args([])[:prose]
  assert count_flag(["--queue-minutes=5"], "--queue-minutes=", 240) == 5
  assert count_flag(["--queue-minutes=x"], "--queue-minutes=", 240).nil?
end

@doc """
source: A program of this repository.
"""
def source(name)
  read_file(path_join(getenv("GEN_ROOT", cwd), name))
end

@doc """
script: Writes a program that can be run.
"""
def script(path, text)
  write_file(path, text)
  exec_capture("chmod", "+x", path)
end

@doc """
committed: Commits these files.
"""
def committed(dir, paths, message)
  map((p) -> write_file(path_join(dir, first(p)), retsu::last(p)), paths)
  as_tester(dir, %w[add -A])
  as_tester(dir, ["commit", "-q", "-m", message])
end

@doc """
landing_fixture: A repository for the tests, with its origin.
"""
def landing_fixture()
  root = path_join(temp_dir("land"), "land")
  work = path_join(root, "work")
  mkdir_p(path_join(work, "gen"))
  mkdir_p(path_join(work, "notes"))
  mkdir_p(path_join(work, ".githooks"))
  write_program(path_join(work, "gen/regen.b"), source("gen/regen.b"))
  write_program(path_join(work, "gen/merge.b"), source("gen/merge.b"))
  write_program(
    path_join(work, "made.b"),
    unlines(
      [
        "@moduledoc \"\"\"",
        "made: the fixture's generator, one line per note the checkout holds.",
        "",
        "    path_join(\"notes\", \"ant\") #=> \"notes/ant\"",
        "\"\"\"",
        "",
        "root = getenv(\"GEN_ROOT\", \".\")",
        "there = (n) -> path_exists(path_join(path_join(root, \"notes\"), n))",
        "write_file(getenv(\"GEN_OUT\"), unlines(filter(there, %w[base ant bee])))"
      ]
    )
  )
  script(
    path_join(work, ".githooks/blue"),
    unlines(["#!/bin/sh", "exec #{self_exe} \"$@\""])
  )
  script(
    path_join(work, ".githooks/merge-generated"),
    unlines(["#!/bin/sh", "exec #{self_exe} run --quiet gen/merge.b -- \"$@\""])
  )
  write_file(
    path_join(work, "Bluefile"),
    unlines(
      [
        "package(\"fixture\", \"0.1.0\")",
        "generate(\"made\", \"made.txt\", \"made.b\", [\"notes\"])"
      ]
    )
  )
  write_file(path_join(work, "notes/base"), "base")
  write_file(path_join(work, "made.txt"), unlines(["base"]))
  write_file(path_join(work, "source.txt"), unlines(["base"]))
  write_file(
    path_join(work, ".gitattributes"),
    unlines(["made.txt merge=blue-generated"])
  )
  if status_of(exec_capture(self_exe, "lock", work)) != 0
    raise(:fixture, "blue lock failed in #{work}")
  end
  as_tester(work, %w[init -q -b main])
  as_tester(work, %w[config user.name t])
  as_tester(work, %w[config user.email t@t])
  committed(work, [], "base")
  as_tester(root, %w[init -q --bare -b main origin.git])
  as_tester(work, ["remote", "add", "origin", path_join(root, "origin.git")])
  as_tester(work, %w[push -q origin main])
  as_tester(work, %w[checkout -q -b topic])
  root
end

@doc """
main_moves: Puts a commit on main while a land is under way.
"""
def main_moves(root, paths)
  work = path_join(root, "work")
  as_tester(work, %w[checkout -q main])
  committed(work, paths, "main moved")
  as_tester(work, %w[push -q origin main])
  as_tester(work, %w[checkout -q topic])
end

@doc """
land_in: Runs a land in that repository.
"""
def land_in(root, flags)
  land_with([], root, flags)
end

@doc """
flatten_args: The words that start a land.
"""
def flatten_args(flags)
  append(
    [
      self_exe,
      "run",
      "--quiet",
      path_join(getenv("GEN_ROOT", cwd), "gen/land.b"),
      "--"
    ],
    flags
  )
end

@doc """
land_with: Runs a land there with these settings.
"""
def land_with(settings, root, flags)
  exec_capture(
    "env",
    "-u",
    "GEN_ROOT",
    "-C",
    path_join(root, "work"),
    *append(settings, flatten_args(flags))
  )
end

@doc """
landed: A file as it was landed.
"""
def landed(root, name)
  as_tester(
    path_join(root, "work"),
    ["show", "refs/remotes/origin/land/topic:#{name}"]
  )
end

test "a land behind main whose one conflict is a generated file rebases, regenerates and pushes"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(
    work,
    [%w[notes/bee bee], ["made.txt", unlines(%w[base bee])]],
    "topic"
  )
  main_moves(root, [%w[notes/ant ant], ["made.txt", unlines(%w[base ant])]])
  r = land_in(root, [])
  assert status_of(r) == 0
  as_tester(work, %w[fetch -q origin])
  assert landed(root, "made.txt") == join(%w[base ant bee], line_break)
  assert as_tester(
    work,
    %w[log -1 --format=%s refs/remotes/origin/land/topic]
  ) == "topic"
  as_tester(work, %w[merge-base --is-ancestor origin/main origin/land/topic])
  rm_rf(root)
end

test "a rebase that merges clean but leaves a generated file stale commits the regeneration"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  main_moves(root, [%w[notes/ant ant]])
  r = land_in(root, [])
  assert status_of(r) == 0
  assert contains?(stderr_of(r), "regenerated and committed")
  as_tester(work, %w[fetch -q origin])
  assert landed(root, "made.txt") == join(%w[base ant], line_break)
  rm_rf(root)
end

test "--no-regen leaves that stale file as the rebase left it"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  main_moves(root, [%w[notes/ant ant]])
  assert status_of(land_in(root, ["--no-regen"])) == 0
  as_tester(work, %w[fetch -q origin])
  assert landed(root, "made.txt") == "base"
  rm_rf(root)
end

test "a conflict in a source stops the land, names the path and leaves HEAD as it was"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [["source.txt", unlines(["topic"])]], "topic")
  before = as_tester(work, %w[rev-parse HEAD])
  main_moves(root, [["source.txt", unlines(["main"])]])
  r = land_in(root, [])
  assert status_of(r) == 1
  assert contains?(stderr_of(r), "source.txt")
  assert as_tester(work, %w[rev-parse HEAD]) == before
  rm_rf(root)
end

test "a rebase that fails with no conflict says git's words, as a clone with no identity does in the sandbox"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  before = as_tester(work, %w[rev-parse HEAD])
  main_moves(root, [%w[notes/ant ant]])
  as_tester(work, %w[config --unset user.name])
  as_tester(work, %w[config --unset user.email])
  as_tester(work, %w[config user.useConfigOnly true])
  r = land_with(%w[GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1], root, [])
  assert status_of(r) == 1
  assert contains?(stderr_of(r), "git rebase failed with no conflict")
  assert as_tester(work, %w[rev-parse HEAD]) == before
  rm_rf(root)
end

test "--proven pushes the land only after gen/proof.b --prove succeeds"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  refused = land_in(root, ["--proven"])
  assert status_of(refused) == 1
  assert contains?(stderr_of(refused), "no proof of HEAD's tree")
  assert as_tester(work, %w[ls-remote origin refs/heads/land/topic]) == ""
  committed(
    work,
    [["gen/proof.b", "write_file(\"#{root}/proved\", join(argv, \" \"))"]],
    "proof"
  )
  assert status_of(land_in(root, ["--proven"])) == 0
  assert read_file(path_join(root, "proved")) == "--prove"
  assert as_tester(work, %w[ls-remote origin refs/heads/land/topic]) != ""
  rm_rf(root)
end

test "a direct land builds every check CI builds, on CI's system, before main moves: project builds the Bluefile aggregate alone, prepush-only turns the build off, and any other setting is refused"
  assert direct_check_of(nil) == :pre_merge
  assert direct_check_of("pre-merge") == :pre_merge
  assert direct_check_of("project") == :project
  assert direct_check_of("prepush-only") == :off
  assert direct_check_of("prepush") == {refused: "prepush"}
  assert build_system("x86_64-linux") == "x86_64-linux"
  here = build_system(nil)
  assert here.nil? or includes(here, "-")
  assert check_names_words("aarch64-darwin") ==
    [
      "nix",
      "eval",
      "--json",
      ".#checks.aarch64-darwin",
      "--apply",
      "builtins.attrNames"
    ]
  assert check_targets(:pre_merge, "aarch64-darwin", %w[conformance project]) ==
    [".#checks.aarch64-darwin.conformance", ".#checks.aarch64-darwin.project"]
  assert check_targets(:project, "aarch64-darwin", %w[conformance project]) ==
    [".#checks.aarch64-darwin.project"]
  assert direct_steps(direct_check_of(nil), true) == %i[regen pre_merge]
  assert direct_steps(direct_check_of("project"), false) == [:project]
  assert direct_steps(direct_check_of("prepush-only"), true) == []
end

@doc """
fake_nix_listing: A nix for the tests that lists these checks.
"""
def fake_nix_listing(root, listing, judge)
  bin = path_join(root, "bin")
  mkdir_p(bin)
  script(
    path_join(bin, "nix"),
    unlines(
      append(
        [
          "#!/bin/sh",
          "echo \"$*\" >> #{path_join(root, "nix.log")}",
          "if [ \"$1\" = eval ]; then #{listing}; fi"
        ],
        judge
      )
    )
  )
  [
    "PATH=#{bin}:#{getenv("PATH")}",
    "BLUE_LAND_SYSTEM=test-system",
    "BLUE_LAND_SINGLE_FLIGHT=off",
    "BLUE_LAND_SCOPE=all"
  ]
end

@doc """
fake_nix_with: A nix for the tests that judges this way.
"""
def fake_nix_with(root, judge)
  fake_nix_listing(root, "echo '[\"blue-fmt\",\"project\"]'; exit 0", judge)
end

@doc """
fake_nix: A nix for the tests that exits with this code.
"""
def fake_nix(root, code)
  fake_nix_with(root, ["exit #{to_s(code)}"])
end

test "a red pre-merge check stops a direct land and main stays where it is; a green one lands, and prepush-only lands past a red one"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  main_was = as_tester(work, %w[ls-remote origin refs/heads/main])
  red = land_with(fake_nix(root, 1), root, ["--direct"])
  assert status_of(red) == 1
  assert contains?(stderr_of(red), "pre-merge checks are red")
  assert as_tester(work, %w[ls-remote origin refs/heads/main]) == main_was
  off = land_with(
    append(fake_nix(root, 1), ["BLUE_LAND_DIRECT=prepush-only"]),
    root,
    ["--direct"]
  )
  assert status_of(off) == 0
  assert moji::lines(read_file(path_join(root, "nix.log"))) ==
    [
      "eval --json .#checks.test-system --apply builtins.attrNames",
      "build --no-link --keep-going .#checks.test-system.blue-fmt .#checks.test-system.project"
    ]
  head = as_tester(work, %w[rev-parse HEAD])
  assert contains?(as_tester(work, %w[ls-remote origin refs/heads/main]), head)
  committed(work, [%w[second.txt second]], "a second topic file")
  green = land_with(fake_nix(root, 0), root, ["--direct"])
  assert status_of(green) == 0
  assert contains?(
    as_tester(work, %w[ls-remote origin refs/heads/main]),
    as_tester(work, %w[rev-parse HEAD])
  )
  refused = land_with(
    append(fake_nix(root, 0), ["BLUE_LAND_DIRECT=sometimes"]),
    root,
    ["--direct"]
  )
  assert status_of(refused) == 2
  rm_rf(root)
end

test "a direct land builds only the checks whose derivation differs from origin/main's: two of five changed, so it builds those two, and any other BLUE_LAND_SCOPE is refused"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  was = "{\"a\":\"/a1\",\"b\":\"/b1\",\"c\":\"/c1\",\"d\":\"/d1\",\"e\":\"/e1\"}"
  now = "{\"a\":\"/a1\",\"b\":\"/b2\",\"c\":\"/c1\",\"d\":\"/d2\",\"e\":\"/e1\"}"
  env = reject(
    (e) -> e == "BLUE_LAND_SCOPE=all",
    fake_nix_listing(
      root,
      "case \"$*\" in *rev=*) echo '#{was}';; *) echo '#{now}';; esac; exit 0",
      ["exit 0"]
    )
  )
  landed = land_with(env, root, ["--direct"])
  assert status_of(landed) == 0
  built = filter(
    (l) -> starts_with?(l, "build "),
    moji::lines(read_file(path_join(root, "nix.log")))
  )
  assert built ==
    ["build --no-link --keep-going .#checks.test-system.b .#checks.test-system.d"]
  said = "#{stdout_of(landed)}#{stderr_of(landed)}"
  assert contains?(said, "2 of 5 checks changed since origin/main")
  assert contains?(said, "➖ unchanged: a c e")
  refused = land_with(append(env, ["BLUE_LAND_SCOPE=some"]), root, ["--direct"])
  assert status_of(refused) == 2
  rm_rf(root)
end

test "a direct land whose listing is killed, fails or answers no list names that, and never says that the flake lists no checks"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  main_was = as_tester(work, %w[ls-remote origin refs/heads/main])
  said = fn(listing)
    land = land_with(
      fake_nix_listing(root, listing, ["exit 0"]),
      root,
      ["--direct"]
    )
    assert status_of(land) == 1
    stderr_of(land)
  end
  killed = said("kill -9 $$")
  assert contains?(killed, "was killed by a signal")
  assert contains?(killed, "out of memory")
  assert not contains?(killed, "lists no checks")
  assert contains?(said("exit 137"), "was killed by signal 9")
  failed = said("echo 'attribute gone' >&2; exit 1")
  assert contains?(failed, "failed with exit 1")
  assert contains?(failed, "attribute gone")
  assert not contains?(failed, "lists no checks")
  garbled = said("echo '[\"blue-f'; exit 0")
  assert contains?(garbled, "answered no list")
  assert not contains?(garbled, "lists no checks")
  assert as_tester(work, %w[ls-remote origin refs/heads/main]) == main_was
  rm_rf(root)
end

test "a direct land that cannot list the flake's checks, or lists none, stops before main moves, and project builds the Bluefile aggregate alone"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  main_was = as_tester(work, %w[ls-remote origin refs/heads/main])
  blind = land_with(
    fake_nix_listing(
      root,
      "echo 'no attribute checks.test-system' >&2; exit 1",
      ["exit 0"]
    ),
    root,
    ["--direct"]
  )
  assert status_of(blind) == 1
  assert contains?(stderr_of(blind), "no attribute checks.test-system")
  assert contains?(stderr_of(blind), "BLUE_LAND_SYSTEM")
  none = land_with(
    fake_nix_listing(root, "echo '[]'; exit 0", ["exit 0"]),
    root,
    ["--direct"]
  )
  assert status_of(none) == 1
  assert contains?(stderr_of(none), "lists no checks on test-system")
  assert as_tester(work, %w[ls-remote origin refs/heads/main]) == main_was
  aggregate = land_with(
    append(fake_nix(root, 0), ["BLUE_LAND_DIRECT=project"]),
    root,
    ["--direct"]
  )
  assert status_of(aggregate) == 0
  assert moji::lines(read_file(path_join(root, "nix.log"))) ==
    [
      "eval --json .#checks.test-system --apply builtins.attrNames",
      "eval --json .#checks.test-system --apply builtins.attrNames",
      "build --no-link --keep-going .#checks.test-system.project"
    ]
  assert contains?(
    as_tester(work, %w[ls-remote origin refs/heads/main]),
    as_tester(work, %w[rev-parse HEAD])
  )
  rm_rf(root)
end

test "a direct land commits the regeneration its rebase needs before the pre-merge checks build, so they judge the tree it pushes; --no-regen leaves the stale file to the red check"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  main_moves(root, [%w[notes/ant ant]])
  log = path_join(root, "nix.log")
  stale_is_red = fake_nix_with(
    root,
    ["git log -1 --format=%s >> #{log}", "grep -qx ant made.txt"]
  )
  main_was = as_tester(work, %w[ls-remote origin refs/heads/main])
  kept = land_with(stale_is_red, root, %w[--direct --no-regen])
  assert status_of(kept) == 1
  assert contains?(stderr_of(kept), "pre-merge checks are red")
  assert as_tester(work, %w[ls-remote origin refs/heads/main]) == main_was
  fresh = land_with(stale_is_red, root, ["--direct"])
  assert status_of(fresh) == 0
  built = filter(
    (l) -> not starts_with?(l, "eval "),
    moji::lines(read_file(log))
  )
  assert count(built) == 4
  assert built[1] == "topic"
  assert starts_with?(built[3], "regen after rebasing onto ")
  assert contains?(
    as_tester(work, %w[ls-remote origin refs/heads/main]),
    as_tester(work, %w[rev-parse HEAD])
  )
  as_tester(work, %w[fetch -q origin])
  assert as_tester(work, %w[show origin/main:made.txt]) ==
    join(%w[base ant], line_break)
  rm_rf(root)
end

test "regen commits only the files it generates: a staged hand change beside a stale generated file is refused by name and stays out of every commit"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[notes/ant ant]], "topic leaves made.txt stale")
  before = as_tester(work, %w[rev-parse HEAD])
  write_file(path_join(work, "source.txt"), unlines(["by hand"]))
  as_tester(work, %w[add source.txt])
  why = regen_failure(work)
  assert not contains?(
    as_tester(work, ["log", "--format=", "--name-only", "#{before}..HEAD"]),
    "source.txt"
  )
  assert contains?(why, "source.txt")
  assert as_tester(work, %w[rev-parse HEAD]) == before
  assert as_tester(work, %w[diff --cached --name-only]) == "source.txt"
  as_tester(work, %w[reset -q --hard])
  assert regen_failure(work).nil?
  assert as_tester(work, %w[log --format= --name-only HEAD -1]) == "made.txt"
  rm_rf(root)
end

test "a land whose only changes are stale generated files regenerates and commits them as regen and lands; a hand change, or BLUE_LAND_ADOPT_REGEN=off, still refuses by name"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[notes/ant ant]], "topic leaves made.txt stale")
  main_was = as_tester(work, %w[ls-remote origin refs/heads/main])
  write_file(path_join(work, "made.txt"), unlines(%w[base left]))
  off = land_with(
    append(fake_nix(root, 0), ["BLUE_LAND_ADOPT_REGEN=off"]),
    root,
    ["--direct"]
  )
  assert status_of(off) == 1
  assert contains?(stderr_of(off), "differ from HEAD: made.txt")
  write_file(path_join(work, "source.txt"), unlines(["by hand"]))
  hand = land_with(fake_nix(root, 0), root, ["--direct"])
  assert status_of(hand) == 1
  assert contains?(stderr_of(hand), "differ from HEAD: source.txt;")
  assert as_tester(work, %w[ls-remote origin refs/heads/main]) == main_was
  as_tester(work, %w[checkout -q -- source.txt])
  misspelt = land_with(
    append(fake_nix(root, 0), ["BLUE_LAND_ADOPT_REGEN=of"]),
    root,
    ["--direct"]
  )
  assert status_of(misspelt) == 2
  adopted = land_with(fake_nix(root, 0), root, ["--direct"])
  assert status_of(adopted) == 0
  assert as_tester(work, %w[log -1 --format=%s]) ==
    "regen: the generated files the land found stale"
  as_tester(work, %w[fetch -q origin])
  assert as_tester(work, %w[show origin/main:made.txt]) ==
    join(%w[base ant], line_break)
  rm_rf(root)
end

test "--requeue=0 refuses a land behind main, as land did before it rebased"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  before = as_tester(work, %w[rev-parse HEAD])
  main_moves(root, [%w[notes/ant ant]])
  r = land_in(root, ["--requeue=0"])
  assert status_of(r) == 1
  assert contains?(stderr_of(r), "--requeue=0")
  assert as_tester(work, %w[rev-parse HEAD]) == before
  rm_rf(root)
end

@doc """
locking_git: A git for the tests that finds a lock in its way.
"""
def locking_git(root, held)
  real = trim(stdout_of(exec_capture("sh", "-c", "command -v git")))
  bin = path_join(root, "git-bin")
  mkdir_p(bin)
  lock = path_join(root, "work/.git/refs/remotes/origin/main.lock")
  write_file(lock, "")
  write_program(
    path_join(root, "git.b"),
    unlines(
      [
        "use(\"shisutemu\", %i[status_of stderr_of stdout_of])",
        "r = exec_capture(\"#{real}\", *argv)",
        "write_stdout(stdout_of(r))",
        "write_stderr(stderr_of(r))",
        "if argv_get(0) == \"fetch\" and #{to_s(not held)}",
        "  rm_rf(\"#{lock}\")",
        "end",
        "exit_with(status_of(r))"
      ]
    )
  )
  script(
    path_join(bin, "git"),
    unlines(
      ["#!/bin/sh", "exec #{self_exe} run --quiet #{root}/git.b -- \"$@\""]
    )
  )
  bin
end

@doc """
land_locked: A land that meets such a git.
"""
def land_locked(root, held)
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  base = as_tester(work, %w[rev-parse origin/main])
  main_moves(root, [%w[notes/ant ant]])
  as_tester(work, ["update-ref", "refs/remotes/origin/main", base])
  bin = locking_git(root, held)
  land_with(["PATH=#{bin}:#{getenv("PATH")}"], root, [])
end

test "a fetch that meets a ref lock another worktree holds waits it out and lands, as the speed and runtime agents' lands of 2026-11-10 did not"
  needs_blue(self_exe)
  root = landing_fixture
  r = land_locked(root, false)
  assert status_of(r) == 0
  assert contains?(stderr_of(r), "another git holds a ref lock")
  work = path_join(root, "work")
  assert as_tester(work, %w[show HEAD:notes/ant]) == "ant"
  assert contains?(
    as_tester(work, %w[ls-remote origin refs/heads/land/topic]),
    as_tester(work, %w[rev-parse HEAD])
  )
  rm_rf(root)
end

test "a ref lock that outlasts the tries, or any other fetch failure, ends the land with git's words"
  needs_blue(self_exe)
  root = landing_fixture
  held = land_locked(root, true)
  assert status_of(held) == 1
  assert contains?(stderr_of(held), "git fetch origin main failed")
  assert contains?(stderr_of(held), "lock")
  rm_rf(root)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  as_tester(work, ["remote", "set-url", "origin", path_join(root, "gone.git")])
  gone = land_in(root, [])
  assert status_of(gone) == 1
  assert contains?(stderr_of(gone), "git fetch origin main failed")
  assert not contains?(stderr_of(gone), "another git holds a ref lock")
  rm_rf(root)
end

@doc """
fast_forward: The test whether a commit can go onto main.
"""
def fast_forward(sha, root)
  "exec_check(\"git\", \"-C\", \"#{root}/origin.git\", \"merge-base\", \"--is-ancestor\", \"main\", #{sha}) == 0 and exec_check(\"git\", \"-C\", \"#{root}/origin.git\", \"update-ref\", \"refs/heads/main\", #{sha}) == 0"
end

@doc """
fake_gh: A GitHub for the tests.
"""
def fake_gh(root)
  bin = path_join(root, "bin")
  mkdir_p(bin)
  write_program(
    path_join(root, "gh.b"),
    unlines(
      [
        "log = \"#{root}/gh.log\"",
        "prior = if path_exists(log)",
        "  read_file(log)",
        "else",
        "  \"\"",
        "end",
        "args = join(argv, \" \")",
        "write_file(log, join([prior, unlines([args])], \"\"))",
        "lists = count(filter((l) -> contains?(l, \"land.yml --limit\"), split(prior, line_break)))",
        "if contains?(args, \"auto-release.yml\")",
        "  write_stdout(\"[]\")",
        "elsif contains?(args, \"land.yml --limit\")",
        "  older = \"[{\\\"databaseId\\\":50,\\\"headBranch\\\":\\\"land/older\\\",\\\"status\\\":\\\"in_progress\\\"}]\"",
        "  write_stdout(if lists == 1",
        "    older",
        "  else",
        "    \"[]\"",
        "  end)",
        "elsif contains?(args, \"--branch\")",
        "  write_file(\"#{root}/run-sha\", argv_get(7))",
        "  write_stdout(\"100\")",
        "elsif contains?(args, \"status,conclusion\")",
        "  #{fast_forward("read_file(\"#{root}/run-sha\")", root)}",
        "  write_stdout(\"{\\\"status\\\":\\\"completed\\\",\\\"conclusion\\\":\\\"success\\\"}\")",
        "end"
      ]
    )
  )
  script(
    path_join(bin, "gh"),
    unlines(
      ["#!/bin/sh", "exec #{self_exe} run --quiet #{root}/gh.b -- \"$@\""]
    )
  )
  bin
end

test "--watch yields to an older land that took the same turn, then lands and follows its run"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  as_tester(
    work,
    %w[push -q origin HEAD:refs/heads/land-queue/20000101000000/topic]
  )
  bin = fake_gh(root)
  r = exec_capture(
    "env",
    "-u",
    "GEN_ROOT",
    "-C",
    work,
    "PATH=#{bin}:#{getenv("PATH")}",
    self_exe,
    "run",
    "--quiet",
    path_join(getenv("GEN_ROOT", cwd), "gen/land.b"),
    "--",
    "--watch"
  )
  assert status_of(r) == 0
  calls = read_file(path_join(root, "gh.log"))
  assert contains?(calls, "run cancel 100")
  assert contains?(calls, "run view 100 --json status,conclusion")
  assert contains?(stderr_of(r), "land/older took the same turn")
  assert as_tester(
    work,
    %w[ls-remote origin refs/heads/land-queue/* refs/heads/land-beat/*]
  ) == ""
  rm_rf(root)
end

@doc """
fake_runs_gh: A GitHub for the tests with these runs.
"""
def fake_runs_gh(root, lands, releases)
  bin = path_join(root, "turn-bin")
  mkdir_p(bin)
  write_file(path_join(root, "lands.json"), lands)
  write_file(path_join(root, "releases.json"), releases)
  write_program(
    path_join(root, "turn-gh.b"),
    unlines(
      [
        "args = join(argv, \" \")",
        "if contains?(args, \"land.yml\")",
        "  write_stdout(read_file(\"#{root}/lands.json\"))",
        "elsif contains?(args, \"auto-release.yml\")",
        "  write_stdout(read_file(\"#{root}/releases.json\"))",
        "end"
      ]
    )
  )
  script(
    path_join(bin, "gh"),
    unlines(
      ["#!/bin/sh", "exec #{self_exe} run --quiet #{root}/turn-gh.b -- \"$@\""]
    )
  )
  bin
end

@doc """
turn_in: Asks whose turn it is, in the tests.
"""
def turn_in(root, bin)
  work = path_join(root, "work")
  exec_capture(
    "env",
    "-u",
    "GEN_ROOT",
    "-C",
    work,
    "PATH=#{bin}:#{getenv("PATH")}",
    *flatten_args(
      ["--turn", "100", "land/topic", as_tester(work, %w[rev-parse HEAD])]
    )
  )
end

test "--turn holds a land alone on the main it fast-forwards, and refuses one behind an older land or a main it was not built on"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  free = fake_runs_gh(root, "[]", "[]")
  held = turn_in(root, free)
  assert status_of(held) == 0
  assert stdout_of(held) == "true"
  older = fake_runs_gh(
    root,
    "[{\"databaseId\":50,\"headBranch\":\"land/older\",\"status\":\"in_progress\"},{\"databaseId\":150,\"headBranch\":\"land/younger\",\"status\":\"queued\"}]",
    "[]"
  )
  behind = turn_in(root, older)
  assert status_of(behind) == 0
  assert stdout_of(behind) == "false"
  assert contains?(stderr_of(behind), "land/older (run 50) is older")
  main_moves(root, [["Cargo.toml", "[workspace]"]])
  as_tester(work, %w[checkout -q main])
  as_tester(
    work,
    ["commit", "-q", "--amend", "-m", "release: workspace v0.0.2"]
  )
  as_tester(work, %w[push -q --force origin main])
  as_tester(work, %w[checkout -q topic])
  absorbed = turn_in(root, fake_runs_gh(root, "[]", "[]"))
  assert stdout_of(absorbed) == "true"
  main_moves(root, [%w[notes/ant ant]])
  stale = turn_in(root, fake_runs_gh(root, "[]", "[]"))
  assert stdout_of(stale) == "false"
  assert contains?(stderr_of(stale), "main gained 2 commit(s)")
  rm_rf(root)
end

test "a land again of the same HEAD clears its ref and pushes, so a run cancelled for an older land or refused at the turn is followed by a new run, not by itself"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  script(
    path_join(root, "origin.git/hooks/post-receive"),
    unlines(["#!/bin/sh", "cat >> #{root}/received"])
  )
  as_tester(
    path_join(root, "origin.git"),
    ["config", "core.hooksPath", path_join(root, "origin.git/hooks")]
  )
  assert status_of(land_in(root, [])) == 0
  again = land_in(root, [])
  assert status_of(again) == 0
  assert contains?(stderr_of(again), "deleting it first")
  sha = as_tester(work, %w[rev-parse HEAD])
  pushed = filter(
    (l) -> contains?(l, "#{sha} refs/heads/land/topic"),
    moji::lines(read_file(path_join(root, "received")))
  )
  assert count(pushed) == 2
  assert as_tester(work, %w[ls-remote origin refs/heads/land/topic]) != ""
  rm_rf(root)
end

@doc """
manifest: A project file for the tests.
"""
def manifest(top, bottom)
  dep = (n) -> "dep #{n}"
  unlines(
    retsu::concat_lists(
      retsu::concat_lists(["[top]"], map(dep, top)),
      retsu::concat_lists(["[middle]", "[bottom]"], map(dep, bottom))
    )
  )
end

@doc """
cargo_files: The project file with its two locks.
"""
def cargo_files(top, bottom)
  names = retsu::concat_lists(top, bottom)
  [
    ["Cargo.toml", manifest(top, bottom)],
    ["Cargo.lock", unlines(retsu::concat_lists(["lock"], names))],
    [
      "Cargo.gen.lock",
      unlines([join(retsu::concat_lists(%w[gen lock], names), " ")])
    ]
  ]
end

@doc """
locks_on_main: Puts those files on main.
"""
def locks_on_main(root)
  work = path_join(root, "work")
  as_tester(work, %w[checkout -q main])
  committed(work, cargo_files(["base"], []), "locks")
  as_tester(work, %w[push -q origin main])
  as_tester(work, %w[checkout -q topic])
  as_tester(work, %w[reset -q --hard main])
end

@doc """
fake_locks: Tools for the tests that write the locks.
"""
def fake_locks(root)
  bin = path_join(root, "lock-bin")
  mkdir_p(bin)
  logged = fn(name)
    [
      "use(\"moji\", %i[after_first])",
      "log = \"#{root}/#{name}.log\"",
      "prior = if path_exists(log)",
      "  read_file(log)",
      "else",
      "  \"\"",
      "end",
      "write_file(log, join([prior, unlines([join(argv, \" \")])], \"\"))"
    ]
  end
  write_program(
    path_join(root, "cargo.b"),
    unlines(
      retsu::concat_lists(
        logged("cargo"),
        [
          "deps = map((l) -> after_first(l, \"dep \"), filter((l) -> starts_with?(l, \"dep \"), moji::lines(read_file(\"Cargo.toml\"))))",
          "resolved = unlines(append([\"lock\"], deps))",
          "if member?(\"--locked\", argv)",
          "  if path_exists(\"#{root}/cargo-refuses\") or read_file(\"Cargo.lock\") != resolved",
          "    write_stderr(\"error: the lock file Cargo.lock needs to be updated but --locked was passed to prevent this\")",
          "    exit_with(101)",
          "  end",
          "else",
          "  write_file(\"Cargo.lock\", resolved)",
          "end"
        ]
      )
    )
  )
  write_program(
    path_join(root, "gen.b"),
    unlines(
      retsu::concat_lists(
        logged("gen"),
        ["write_file(\"Cargo.gen.lock\", unlines([concat(\"gen \", join(moji::lines(read_file(\"Cargo.lock\")), \" \"))]))"]
      )
    )
  )
  map(
    fn(name)
      script(
        path_join(bin, name),
        unlines(
          [
            "#!/bin/sh",
            "exec #{self_exe} run --quiet #{root}/#{name}.b -- \"$@\""
          ]
        )
      )
    end,
    %w[cargo gen]
  )
  bin
end

@doc """
calls_of: How a tool was called.
"""
def calls_of(root, name)
  log = path_join(root, "#{name}.log")
  if path_exists(log)
    moji::lines(read_file(log))
  else
    []
  end
end

@doc """
on_path: The setting that puts these tools first.
"""
def on_path(bin)
  ["PATH=#{bin}:#{getenv("PATH")}"]
end

test "a land whose rebase stops only on Cargo.gen.lock settles it commit by commit: main's side, gen build ., cargo metadata --locked, as five refusals of 2026-11-10 were settled by hand"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  locks_on_main(root)
  committed(work, cargo_files(["base"], ["bee"]), "bee")
  committed(work, cargo_files(["base"], %w[bee cat]), "cat")
  main_moves(root, cargo_files(%w[ant base], []))
  r = land_with(on_path(fake_locks(root)), root, [])
  assert status_of(r) == 0
  as_tester(work, %w[fetch -q origin])
  assert as_tester(
    work,
    %w[log --format=%s refs/remotes/origin/main..refs/remotes/origin/land/topic]
  ) == join(%w[cat bee], line_break)
  assert landed(root, "Cargo.gen.lock") == "gen lock ant base bee cat"
  assert as_tester(
    work,
    %w[show refs/remotes/origin/land/topic~1:Cargo.gen.lock]
  ) == "gen lock ant base bee"
  assert landed(root, "Cargo.lock") ==
    join(%w[lock ant base bee cat], line_break)
  assert calls_of(root, "gen") == ["build .", "build ."]
  assert calls_of(root, "cargo") ==
    [
      "metadata --format-version 1 --locked",
      "metadata --format-version 1 --locked"
    ]
  assert contains?(stderr_of(r), "settled Cargo.gen.lock")
  rm_rf(root)
end

test "a rebase that stops on both locks takes main's Cargo.lock and lets cargo add the branch's crates back before gen build"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  locks_on_main(root)
  committed(work, cargo_files(["base"], ["bee"]), "bee")
  main_moves(root, cargo_files(%w[base bat], []))
  r = land_with(on_path(fake_locks(root)), root, [])
  assert status_of(r) == 0
  as_tester(work, %w[fetch -q origin])
  assert landed(root, "Cargo.lock") == join(%w[lock base bat bee], line_break)
  assert landed(root, "Cargo.gen.lock") == "gen lock base bat bee"
  assert calls_of(root, "cargo") ==
    ["metadata --format-version 1", "metadata --format-version 1 --locked"]
  rm_rf(root)
end

test "a lock that does not check after settling, and --no-regen, stop the land with the old refusal and leave HEAD as it was"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  locks_on_main(root)
  committed(work, cargo_files(["base"], ["bee"]), "bee")
  before = as_tester(work, %w[rev-parse HEAD])
  main_moves(root, cargo_files(%w[ant base], []))
  path = on_path(fake_locks(root))
  write_file(path_join(root, "cargo-refuses"), "")
  refused = land_with(path, root, [])
  assert status_of(refused) == 1
  assert contains?(
    stderr_of(refused),
    "cargo metadata --format-version 1 --locked"
  )
  assert as_tester(work, %w[rev-parse HEAD]) == before
  assert as_tester(work, %w[status --porcelain --untracked-files=no]) == ""
  assert as_tester(work, %w[ls-remote origin refs/heads/land/topic]) == ""
  rm_rf(path_join(root, "cargo-refuses"))
  kept = land_with(path, root, ["--no-regen"])
  assert status_of(kept) == 1
  assert contains?(
    stderr_of(kept),
    "Cargo.gen.lock conflict beyond what regenerating can settle"
  )
  assert as_tester(work, %w[rev-parse HEAD]) == before
  rm_rf(root)
end

test "a lock conflict beside a source conflict in one commit stops the land, names the source and settles nothing"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  locks_on_main(root)
  committed(
    work,
    retsu::concat_lists(
      cargo_files(["base"], ["bee"]),
      [["source.txt", unlines(["topic"])]]
    ),
    "bee"
  )
  before = as_tester(work, %w[rev-parse HEAD])
  main_moves(
    root,
    retsu::concat_lists(
      cargo_files(%w[ant base], []),
      [["source.txt", unlines(["main"])]]
    )
  )
  r = land_with(on_path(fake_locks(root)), root, [])
  assert status_of(r) == 1
  assert contains?(stderr_of(r), "source.txt")
  assert contains?(stderr_of(r), "beyond what regenerating can settle")
  assert as_tester(work, %w[rev-parse HEAD]) == before
  assert calls_of(root, "cargo") == []
  rm_rf(root)
end

test "a green batch lands whole in one run, and a red one is halved until the land that breaks it is alone and blamed, as LANDING L1 asks"
  breaks = fn(bad)
    fn(b)
      if find_first((x) -> member?(x, bad), b).nil?
        {verdict: :green, why: ""}
      else
        {verdict: :red, why: "#{join(bad, " ")} red with #{join(b, " ")}"}
      end
    end
  end
  green = bisect(%w[a b c d], nil, breaks([]))
  assert green[:landed] == %w[a b c d]
  assert green[:tried] == [%w[a b c d]]
  c = bisect(%w[a b c d], nil, breaks(["c"]))
  assert c[:landed] == %w[a b d]
  assert c[:blamed] == [["c", "c red with c"]]
  assert c[:tried] == [%w[a b c d], %w[a b], ["c"], ["d"]]
  d = bisect(%w[a b c d], nil, breaks(["d"]))
  assert d[:landed] == %w[a b c]
  assert d[:blamed] == [["d", "d red with a b c d"]]
  assert d[:tried] == [%w[a b c d], %w[a b], ["c"]]
  lead = bisect(%w[a b c d], nil, breaks(["a"]))
  assert lead[:landed] == %w[b c d]
  assert map((p) -> first(p), lead[:blamed]) == ["a"]
  assert lead[:tried] == [%w[a b c d], %w[a b], ["a"], ["b"], %w[c d]]
  two = bisect(%w[a b c d e], nil, breaks(%w[b e]))
  assert two[:landed] == %w[a c d]
  assert map((p) -> first(p), two[:blamed]) == %w[b e]
  assert two[:left] == []
end

test "a batch that cannot hold a turn stops and leaves its undecided lands queued, and a lone land is the single land it was"
  stuck = bisect(
    %w[a b c d],
    nil,
    fn(b)
      if count(b) == 4
        {verdict: :red, why: "red"}
      else
        {verdict: :halt, why: "main moved 3 times"}
      end
    end
  )
  assert stuck[:landed] == []
  assert stuck[:blamed] == []
  assert stuck[:left] == %w[a b c d]
  assert stuck[:halted] == "main moved 3 times"
  assert stuck[:tried] == [%w[a b c d], %w[a b]]
  alone = bisect(["a"], nil, (_b) -> {verdict: :red, why: "run 7 is red"})
  assert alone[:blamed] == [["a", "run 7 is red"]]
  assert alone[:tried] == [["a"]]
  assert halves(%w[a b]) == [["a"], ["b"]]
end

test "a batch is the lands queued after its leader, in queue order, without a decided ticket, up to its cap"
  listed = unlines(
    [
      "1\trefs/heads/land-queue/20261110140000/lead",
      "2\trefs/heads/land-queue/20261110130000/older",
      "3\trefs/heads/land-queue/20261110160000/third",
      "4\trefs/heads/land-queue/20261110150000/second",
      "5\trefs/heads/land-queue/20261110155000/decided",
      "6\trefs/heads/land-verdict/20261110155000/decided"
    ]
  )
  queue = undecided(tickets_of(listed, 0), listed)
  assert map((t) -> t[:ref], queue) ==
    %w[land/lead land/older land/third land/second]
  behind = batch_of(queue, "land/lead", 20_261_110_140_000)
  assert map((t) -> t[:ref], behind) == %w[land/second land/third]
  assert head_of(listed, first(behind)[:name]) == "4"
  many = tickets_of(
    unlines(
      map(
        fn(i)
          "#{to_s(i)}\trefs/heads/land-queue/#{to_s(20_261_110_150_010 + i)}/l#{to_s(i)}"
        end,
        range(12)
      )
    ),
    0
  )
  assert count(batch_of(many, "land/lead", 0)) == batch_cap - 1
  assert waits_behind(queue, "land/lead", 20_261_110_140_000, [], 0)[:ref] ==
    "land/older"
  assert map((v) -> v[:ref], verdicts_of(listed)) == ["land/decided"]
end

test "a verdict is read back as it was written, so a blamed land's watch exits with the reason"
  red = verdict_of(
    verdict_text(false, "run 42 is red at ci / check / cargo-test")
  )
  assert not red[:landed]
  assert red[:why] == "run 42 is red at ci / check / cargo-test"
  assert verdict_of(verdict_text(true, "main is 1234567"))[:landed]
  assert verdict_of("").nil?
  assert batch_ref?(land_ref(scoped_slug("batch-x", "prose"), false))
  assert not batch_ref?(land_ref(scoped_slug("x", "whole"), false))
end

@doc """
batch_gh: A GitHub for the tests of lands that go together.
"""
def batch_gh(root, on_list)
  bin = path_join(root, "batch-bin")
  mkdir_p(bin)
  write_program(
    path_join(root, "batch-gh.b"),
    unlines(
      retsu::concat_lists(
        retsu::concat_lists(
          [
            "use(\"shisutemu\", %i[status_of stdout_of])",
            "log = \"#{root}/gh.log\"",
            "prior = if path_exists(log)",
            "  read_file(log)",
            "else",
            "  \"\"",
            "end",
            "args = join(argv, \" \")",
            "write_file(log, join([prior, unlines([args])], \"\"))",
            "if contains?(args, \"auto-release.yml\")",
            "  write_stdout(\"[]\")",
            "elsif contains?(args, \"land.yml --limit\")"
          ],
          on_list
        ),
        [
          "  write_stdout(\"[]\")",
          "elsif contains?(args, \"--branch\")",
          "  id = 100 + count(filter((l) -> contains?(l, \"--branch\"), split(prior, line_break)))",
          "  write_file(concat(\"#{root}/run-\", to_s(id)), argv_get(7))",
          "  write_stdout(to_s(id))",
          "elsif contains?(args, \"status,conclusion\")",
          "  sha = read_file(concat(\"#{root}/run-\", argv_get(2)))",
          "  red = status_of(exec_capture(\"git\", \"-C\", \"#{root}/origin.git\", \"cat-file\", \"-e\", concat(sha, \":breaks.txt\"))) == 0",
          "  if not red",
          "    #{fast_forward("sha", root)}",
          "  end",
          "  write_stdout(if red",
          "    \"{\\\"status\\\":\\\"completed\\\",\\\"conclusion\\\":\\\"failure\\\"}\"",
          "  else",
          "    \"{\\\"status\\\":\\\"completed\\\",\\\"conclusion\\\":\\\"success\\\"}\"",
          "  end)",
          "elsif contains?(args, \"--json jobs\")",
          "  write_stdout(\"[{\\\"name\\\":\\\"ci / check / cargo-test\\\",\\\"conclusion\\\":\\\"failure\\\",\\\"refused\\\":false,\\\"off\\\":false}]\")",
          "end"
        ]
      )
    )
  )
  script(
    path_join(bin, "gh"),
    unlines(
      ["#!/bin/sh", "exec #{self_exe} run --quiet #{root}/batch-gh.b -- \"$@\""]
    )
  )
  bin
end

@doc """
queued: A land that waits in the queue.
"""
def queued(root, branch, files, at)
  work = path_join(root, "work")
  as_tester(work, ["checkout", "-q", "-b", branch, "main"])
  committed(work, files, branch)
  name = ticket_name(at, "land/#{branch}")
  as_tester(work, ["push", "-q", "origin", "HEAD:refs/heads/#{name}"])
  as_tester(work, %w[checkout -q topic])
  name
end

@doc """
recently: A time a few seconds ago.
"""
def recently(seconds)
  stamp(rfc3339_of_ms(now_ms - seconds * 1000))
end

@doc """
watched: Runs a land and follows it.
"""
def watched(root, bin, flags)
  land_with(["PATH=#{bin}:#{getenv("PATH")}"], root, append(["--watch"], flags))
end

@doc """
branch_calls: How GitHub was asked about branches.
"""
def branch_calls(root)
  filter(
    (l) -> contains?(l, "--branch"),
    moji::lines(read_file(path_join(root, "gh.log")))
  )
end

@doc """
remote_message: The message of a commit in the origin.
"""
def remote_message(work, name)
  as_tester(work, ["fetch", "-q", "origin", "refs/heads/#{name}"])
  as_tester(work, %w[log -1 --format=%B FETCH_HEAD])
end

test "the land at the front of the queue tests the land queued behind it with it as one tree, and a green run lands both and tells the other its verdict"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  lead = ticket_name(recently(120), "land/topic")
  as_tester(work, ["push", "-q", "origin", "HEAD:refs/heads/#{lead}"])
  member = queued(root, "member", [%w[member.txt member]], recently(60))
  r = watched(root, batch_gh(root, []), [])
  assert status_of(r) == 0
  assert contains?(
    stderr_of(r),
    "1 land(s) queued behind this one: land/member"
  )
  as_tester(work, %w[fetch -q origin])
  assert as_tester(
    work,
    %w[log --format=%s main..refs/remotes/origin/land/batch-topic]
  ) == join(%w[member topic], line_break)
  assert count(branch_calls(root)) == 1
  assert starts_with?(
    remote_message(work, verdict_name(member)),
    "land verdict: landed"
  )
  assert as_tester(work, ["ls-remote", "origin", "refs/heads/#{lead}"]) == ""
  assert as_tester(work, ["ls-remote", "origin", "refs/heads/#{member}"]) != ""
  rm_rf(root)
end

test "a batch is composed in a fresh worktree of its own commit, so a file the leading land's worktree holds untracked never reaches the batch's regeneration, while --compose-in-place keeps the old path, where it does and the queued land is blamed for it"
  needs_blue(self_exe)
  batch_made = fn(flags)
    root = landing_fixture
    work = path_join(root, "work")
    committed(work, [%w[other.txt other]], "topic")
    lead = ticket_name(recently(120), "land/topic")
    as_tester(work, ["push", "-q", "origin", "HEAD:refs/heads/#{lead}"])
    queued(root, "member", [%w[member.txt member]], recently(60))
    write_file(path_join(work, "notes/ant"), "ant")
    r = watched(root, batch_gh(root, []), flags)
    as_tester(work, %w[fetch -q origin])
    made = trim(
      stdout_of(
        exec_capture(
          "git",
          "-C",
          work,
          "show",
          "refs/remotes/origin/land/batch-topic:made.txt"
        )
      )
    )
    seen = {
      status: status_of(r),
      said: stderr_of(r),
      made:,
      kept: path_exists(path_join(work, "notes/ant")),
      home: as_tester(work, %w[symbolic-ref -q --short HEAD]),
      trees: count(
        filter(
          (l) -> starts_with?(l, "worktree "),
          moji::lines(as_tester(work, %w[worktree list --porcelain]))
        )
      )
    }
    rm_rf(root)
    seen
  end
  fresh = batch_made([])
  assert fresh[:status] == 0
  assert fresh[:made] == "base"
  assert fresh[:kept]
  assert fresh[:home] == "topic"
  assert fresh[:trees] == 1
  assert not contains?(fresh[:said], "blamed")
  here = batch_made(["--compose-in-place"])
  assert contains?(here[:said], "land/member is blamed")
  assert contains?(here[:said], "notes/ant")
  assert here[:made] == ""
  assert here[:kept]
  assert here[:home] == "topic"
end

test "a red batch is halved: the leader lands alone and the land that breaks it is blamed without a run of its own, and --no-batch takes no one"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  lead = ticket_name(recently(120), "land/topic")
  as_tester(work, ["push", "-q", "origin", "HEAD:refs/heads/#{lead}"])
  member = queued(root, "member", [%w[breaks.txt red]], recently(60))
  bin = batch_gh(root, [])
  r = watched(root, bin, [])
  assert status_of(r) == 0
  assert count(branch_calls(root)) == 2
  as_tester(work, %w[fetch -q origin])
  assert as_tester(
    work,
    %w[log --format=%s main..refs/remotes/origin/land/batch-topic]
  ) == "topic"
  said = remote_message(work, verdict_name(member))
  assert starts_with?(said, "land verdict: red")
  assert contains?(said, "is red at ci / check / cargo-test")
  rm_rf(root)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  lead = ticket_name(recently(120), "land/topic")
  as_tester(work, ["push", "-q", "origin", "HEAD:refs/heads/#{lead}"])
  member = queued(root, "member", [%w[member.txt member]], recently(60))
  alone = watched(root, batch_gh(root, []), ["--no-batch"])
  assert status_of(alone) == 0
  assert map((l) -> contains?(l, "--branch land/topic"), branch_calls(root)) ==
    [true]
  assert as_tester(
    work,
    ["ls-remote", "origin", "refs/heads/#{verdict_name(member)}"]
  ) == ""
  rm_rf(root)
end

test "a queued land whose batch blamed it ends its watch with the reason and leaves the queue, and never pushes a land of its own"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  head = as_tester(work, %w[rev-parse HEAD])
  mine = ticket_name(recently(60), "land/topic")
  as_tester(work, ["push", "-q", "origin", "HEAD:refs/heads/#{mine}"])
  writes = [
    "  if not path_exists(\"#{root}/verdict-written\")",
    "    write_file(\"#{root}/verdict-written\", \"\")",
    "    sha = trim(stdout_of(exec_capture(\"git\", \"-C\", \"#{work}\", \"commit-tree\", \"#{head}^{tree}\", \"-p\", \"#{head}\", \"-m\", \"land verdict: red\", \"-m\", \"run 7 is red at ci / check / cargo-test\")))",
    "    exec_capture(\"git\", \"-C\", \"#{work}\", \"push\", \"-q\", \"origin\", concat(sha, \":refs/heads/#{verdict_name(mine)}\"))",
    "  end"
  ]
  r = watched(root, batch_gh(root, writes), [])
  assert status_of(r) == 1
  assert contains?(stderr_of(r), "run 7 is red at ci / check / cargo-test")
  assert as_tester(
    work,
    %w[ls-remote origin refs/heads/land-queue/* refs/heads/land-verdict/*]
  ) == ""
  assert as_tester(work, %w[ls-remote origin refs/heads/land/topic]) == ""
  rm_rf(root)
end

test "land.yml starts every workflow a push to main starts, since its fast-forward pushes with a token that starts none, as post-merge started no run on any land after 110d3b86 (run 43017445507) until 43072181560 was dispatched by hand"
  dir = path_join(getenv("GEN_ROOT", cwd), ".github/workflows")
  started = dispatched_of(read_file(path_join(dir, "land.yml")))
  assert not member?("post-merge.yml", started)
  names = map(
    (p) -> retsu::last(split(p, "/")),
    filter((p) -> ends_with?(p, ".yml"), walk_dir(dir))
  )
  skipped = undispatched
  missed = filter(
    fn(n)
      main_push_of(read_file(path_join(dir, n))) == :all and
        not member?(n, started) and
        get(skipped, n).nil?
    end,
    names
  )
  assert missed == []
  assert member?("post-merge.yml", names)
  assert main_push_of(read_file(path_join(dir, "post-merge.yml"))) != :all
  assert main_push_of(read_file(path_join(dir, "auto-release.yml"))) != :all
end

test "a quick-world run reads by its ship job: a skipped ci is neither red nor a suite that never ran, and a red ship is the run's red"
  green = json_parse("[{\"name\":\"ci\",\"conclusion\":\"skipped\",\"refused\":false},{\"name\":\"ship\",\"conclusion\":\"success\",\"refused\":false},{\"name\":\"prose\",\"conclusion\":\"skipped\",\"refused\":false},{\"name\":\"fast-forward\",\"conclusion\":\"failure\",\"refused\":false}]")
  assert first_red(green).nil?
  assert not refused_turn?(green)
  assert moved_main?(green)
  red = json_parse("[{\"name\":\"ci\",\"conclusion\":\"skipped\",\"refused\":false},{\"name\":\"ship\",\"conclusion\":\"failure\",\"refused\":false},{\"name\":\"fast-forward\",\"conclusion\":\"skipped\",\"refused\":false}]")
  assert first_red(red) == "ship"
  assert end_reason("7", red, 2, false, false) ==
    "run 7 is red at ship; fix it and land again"
  land = source(".github/workflows/land.yml")
  assert contains?(land, "needs.ship.outputs.held == 'false'")
  assert contains?(land, "needs.ship.result == 'success'")
end

test "land.yml refuses a batch at a step of its own while BLUE_LAND_BATCH is off, before the turn, and both turns read the variable"
  land = source(".github/workflows/land.yml")
  ci = source(".github/workflows/ci.yml")
  assert contains?(land, "name: #{batch_off_step}")
  assert length(before_first(land, "name: #{batch_off_step}")) <
    length(before_first(land, "name: #{turn_step}"))
  assert contains?(land, "BLUE_LAND_BATCH: ${{ vars.BLUE_LAND_BATCH }}")
  assert contains?(ci, "BLUE_LAND_BATCH: \"${{ vars.BLUE_LAND_BATCH }}\"")
end

test "the turn refuses a batch while BLUE_LAND_BATCH is off and holds the same land when it is not a batch"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  free = fake_runs_gh(root, "[]", "[]")
  turn = fn(ref)
    exec_capture(
      "env",
      "-u",
      "GEN_ROOT",
      "-C",
      work,
      "PATH=#{free}:#{getenv("PATH")}",
      "BLUE_LAND_BATCH=off",
      *flatten_args(["--turn", "100", ref, as_tester(work, %w[rev-parse HEAD])])
    )
  end
  off = turn("land/batch-topic")
  assert stdout_of(off) == "false"
  assert contains?(stderr_of(off), "batching is off")
  assert stdout_of(turn("land/topic")) == "true"
  rm_rf(root)
end

@doc """
lead_topic: A land at the head of the queue.
"""
def lead_topic(root, files)
  work = path_join(root, "work")
  committed(work, files, "topic")
  lead = ticket_name(recently(120), "land/topic")
  as_tester(work, ["push", "-q", "origin", "HEAD:refs/heads/#{lead}"])
  lead
end

@doc """
between: The commits that were landed.
"""
def between(work, ref)
  as_tester(work, %w[fetch -q origin])
  trim(
    stdout_of(
      exec_capture(
        "git",
        "-C",
        work,
        "log",
        "--format=%s",
        "main..refs/remotes/origin/#{ref}"
      )
    )
  )
end

@doc """
pushed_refs: The branches that were asked about.
"""
def pushed_refs(root)
  map((l) -> before_first(after_first(l, "--branch "), " "), branch_calls(root))
end

@doc """
alone_mark: The mark that tells a land to go alone.
"""
def alone_mark(work, ticket)
  as_tester(
    work,
    ["ls-remote", "origin", "refs/heads/land-alone/#{after_first(ticket, "/")}"]
  )
end

test "a batch is named after the first land it holds, so the back half of a red batch whose leader broke it runs on its own name, never on the leader's, as land/batch-service/component-bidamas' run 43028336649 of 2026-11-11 did"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  lead_topic(root, [%w[breaks.txt red]])
  member = queued(root, "member", [%w[member.txt member]], recently(60))
  r = watched(root, batch_gh(root, []), [])
  assert status_of(r) == 1
  assert contains?(stderr_of(r), "blamed")
  assert pushed_refs(root) ==
    %w[land/batch-topic land/batch-topic land/batch-member]
  assert between(work, "land/batch-topic") == "topic"
  assert between(work, "land/batch-member") == "member"
  assert starts_with?(
    remote_message(work, verdict_name(member)),
    "land verdict: landed"
  )
  rm_rf(root)
end

test "a leader whose HEAD another git moved off its commits is not claimed by the batch: the batch runs on its member's name, and the leader, landed alone, exits 1 naming the commit main lacks"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  lead_topic(root, [%w[other.txt other]])
  member = queued(root, "member", [%w[member.txt member]], recently(60))
  moves = [
    "  if not path_exists(\"#{root}/detached\")",
    "    write_file(\"#{root}/detached\", \"\")",
    "    exec_check(\"git\", \"-C\", \"#{work}\", \"checkout\", \"-q\", \"--detach\", \"origin/main\")",
    "  end"
  ]
  r = watched(root, batch_gh(root, moves), ["topic"])
  assert status_of(r) == 1
  assert contains?(stderr_of(r), "the batch tree does not hold land/topic")
  assert contains?(
    stderr_of(r),
    "this land holds topic, but its worktree is now on a detached HEAD"
  )
  assert as_tester(work, %w[ls-remote origin refs/heads/land/batch-topic]) == ""
  assert between(work, "land/batch-member") == "member"
  assert starts_with?(
    remote_message(work, verdict_name(member)),
    "land verdict: landed"
  )
  rm_rf(root)
end

test "a member the batch tree does not hold is told so beside its ticket, keeps its ticket and gets no verdict, and the batch lands without it"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  lines = (ls) -> unlines(ls)
  main_moves(root, [["lines.txt", lines(%w[a b c d e f g h])]])
  as_tester(work, %w[reset -q --hard main])
  lead_topic(root, [["lines.txt", lines(%w[a B c d e f g H])]])
  member = queued(
    root,
    "member",
    [["lines.txt", lines(%w[a B c d e f g h])]],
    recently(60)
  )
  r = watched(root, batch_gh(root, []), [])
  assert status_of(r) == 0
  assert contains?(stderr_of(r), "land/member is not in the batch")
  assert alone_mark(work, member) != ""
  assert alone_mark(work, member) == "" or
    contains?(
      remote_message(work, "land-alone/#{after_first(member, "/")}"),
      "lacks 1 of its commits"
    )
  assert as_tester(work, ["ls-remote", "origin", "refs/heads/#{member}"]) != ""
  assert as_tester(
    work,
    ["ls-remote", "origin", "refs/heads/#{verdict_name(member)}"]
  ) == ""
  assert between(work, "land/batch-topic") == "topic"
  rm_rf(root)
end

test "a queued land told it is not in a batch keeps its place and lands alone next, taking no land queued behind it"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  head = as_tester(work, %w[rev-parse HEAD])
  mine = ticket_name(recently(60), "land/topic")
  as_tester(work, ["push", "-q", "origin", "HEAD:refs/heads/#{mine}"])
  queued(root, "later", [%w[later.txt later]], recently(30))
  told = "land-alone/#{after_first(mine, "/")}"
  writes = [
    "  if not path_exists(\"#{root}/told\")",
    "    write_file(\"#{root}/told\", \"\")",
    "    sha = trim(stdout_of(exec_capture(\"git\", \"-C\", \"#{work}\", \"commit-tree\", \"#{head}^{tree}\", \"-p\", \"#{head}\", \"-m\", \"batch 9 lacks 1 of its commits\")))",
    "    exec_capture(\"git\", \"-C\", \"#{work}\", \"push\", \"-q\", \"origin\", concat(sha, \":refs/heads/#{told}\"))",
    "  end"
  ]
  r = watched(root, batch_gh(root, writes), [])
  assert status_of(r) == 0
  assert contains?(stderr_of(r), "batch 9 lacks 1 of its commits")
  assert contains?(stderr_of(r), "lands alone next")
  assert pushed_refs(root) == ["land/topic"]
  assert as_tester(work, ["ls-remote", "origin", "refs/heads/#{told}"]) == ""
  rm_rf(root)
end

test "a stale index lock in the land's own worktree stops the land before it rebases, naming the exact path, and another worktree's lock is neither read nor removed"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  before = as_tester(work, %w[rev-parse HEAD])
  main_moves(root, [%w[notes/ant ant]])
  as_tester(
    work,
    ["worktree", "add", "-q", "--detach", path_join(root, "beside"), "main"]
  )
  theirs = as_tester(
    path_join(root, "beside"),
    %w[rev-parse --path-format=absolute --git-path index.lock]
  )
  lock = as_tester(
    work,
    %w[rev-parse --path-format=absolute --git-path index.lock]
  )
  write_file(theirs, "")
  write_file(lock, "")
  exec_capture("touch", "-t", "2001010000", lock)
  exec_capture("touch", "-t", "2001010000", theirs)
  r = land_in(root, [])
  assert status_of(r) == 1
  assert contains?(stderr_of(r), "#{lock} is older than this land")
  assert contains?(stderr_of(r), "rm #{lock}")
  assert path_exists(lock)
  assert as_tester(work, %w[rev-parse HEAD]) == before
  rm_rf(lock)
  assert status_of(land_in(root, [])) == 0
  assert path_exists(theirs)
  rm_rf(root)
end

@doc """
land_state: Where a land of the tests keeps its state.
"""
def land_state(root, slug)
  path_join(path_join(path_join(root, "work"), ".git/land"), slug)
end

@doc """
quick: The same as `watched`, without waiting.
"""
def quick(root, bin, flags)
  land_with(
    ["PATH=#{bin}:#{getenv("PATH")}", "BLUE_LAND_POLL_SECONDS=1"],
    root,
    append(["--watch"], flags)
  )
end

@doc """
lands_of: The branches of lands in the origin.
"""
def lands_of(root)
  work = path_join(root, "work")
  as_tester(work, %w[ls-remote origin refs/heads/land/*])
end

test "two lands of two branches keep two logs, each holding only its own land, as three lands of 2026-11-11 overwrote one shared land.log"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  assert status_of(land_in(root, [])) == 0
  as_tester(work, %w[checkout -q -b second main])
  committed(work, [%w[second.txt second]], "second")
  assert status_of(land_in(root, [])) == 0
  one = path_join(land_state(root, "topic"), "land.log")
  two = path_join(land_state(root, "second"), "land.log")
  assert path_exists(one)
  assert path_exists(two)
  assert contains?(read_file(one), "is on land/topic")
  assert not contains?(read_file(one), "land/second")
  assert contains?(read_file(two), "is on land/second")
  assert not contains?(read_file(two), "land/topic")
  rm_rf(root)
end

test "a land whose run is red ends saying where, on the terminal, in its log and in its exit record, as a land of 2026-11-12 exited 1 with no word"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[breaks.txt red]], "topic")
  r = quick(root, batch_gh(root, []), ["--no-batch"])
  assert status_of(r) == 1
  said = "run 100 is red at ci / check / cargo-test; fix it and land again"
  assert contains?(stderr_of(r), said)
  dir = land_state(root, "topic")
  assert contains?(read_file(log_of(dir)), said)
  assert exit_of(read_file(path_join(dir, "exit"))) == {code: 1, why: said}
  assert not path_exists(held_dir(dir))
  rm_rf(root)
end

test "a ticket whose land stopped beating and has no live run is reaped by the next land, which says so, as a stale land-queue ticket stayed behind on 2026-11-12"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  stale = ticket_name(recently(7200), "land/gone")
  as_tester(work, ["push", "-q", "origin", "HEAD:refs/heads/#{stale}"])
  r = quick(root, batch_gh(root, []), ["--no-batch"])
  assert status_of(r) == 0
  assert contains?(stderr_of(r), "reaped the stale ticket #{stale}")
  assert as_tester(work, ["ls-remote", "origin", "refs/heads/#{stale}"]) == ""
  rm_rf(root)
end

test "a verdict whose ticket is gone is reaped by the next land, which says so, and a verdict beside its ticket stays, as six verdicts stayed behind on 2026-11-11 and 2026-11-12"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  at = recently(7200)
  orphan = verdict_name(ticket_name(at, "land/gone"))
  waiting = ticket_name(at, "land/kept")
  beside = verdict_name(waiting)
  as_tester(
    work,
    [
      "push",
      "-q",
      "origin",
      "HEAD:refs/heads/#{orphan}",
      "HEAD:refs/heads/#{beside}",
      "HEAD:refs/heads/#{waiting}"
    ]
  )
  r = quick(root, batch_gh(root, []), ["--no-batch"])
  assert status_of(r) == 0
  assert contains?(stderr_of(r), "reaped the stale verdict #{orphan}")
  assert as_tester(work, ["ls-remote", "origin", "refs/heads/#{orphan}"]) == ""
  assert as_tester(work, ["ls-remote", "origin", "refs/heads/#{beside}"]) != ""
  rm_rf(root)
end

test "a ticket that beats, or whose land's batch runs, is not reaped"
  assert stale_tickets(
    [{name: "q", at: 1, ref: "land/a"}],
    [{at: 9, ref: "land/a"}],
    [],
    "land/b",
    5
  ) == []
  assert stale_tickets(
    [{name: "q", at: 1, ref: "land/prose-a"}],
    [],
    ["land/prose-batch-a"],
    "land/b",
    5
  ) == []
end

test "a second --watch of a branch whose land runs attaches to it: it pushes nothing, cancels nothing, and ends with the first land's code and reason; a land without --watch refuses, as re-entered lands of 2026-11-12 re-pushed batch-h7/speed for two hours"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  dir = land_state(root, "topic")
  mkdir_p(held_dir(dir))
  pid = trim(
    stdout_of(exec_capture("sh", "-c", "sleep 8 >/dev/null 2>&1 & echo $!"))
  )
  write_file(path_join(held_dir(dir), "pid"), unlines([pid, to_s(now_ms)]))
  write_file(log_of(dir), unlines(["land: following run 77"]))
  write_file(
    path_join(dir, "exit"),
    exit_text(0, "landed: run 77 is green and main holds land/topic")
  )
  bin = batch_gh(root, [])
  plain = land_in(root, [])
  assert status_of(plain) == 2
  assert contains?(stderr_of(plain), "runs as pid #{pid}")
  r = quick(root, bin, [])
  assert status_of(r) == 0
  assert contains?(stderr_of(r), "already runs as pid #{pid}")
  assert contains?(stderr_of(r), "land: following run 77")
  assert contains?(stderr_of(r), "landed: run 77 is green")
  assert not path_exists(path_join(root, "gh.log"))
  assert lands_of(root) == ""
  assert as_tester(work, %w[ls-remote origin refs/heads/land-queue/*]) == ""
  rm_rf(root)
end

test "a lock whose land no longer runs is taken over and the land goes on"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  dir = land_state(root, "topic")
  mkdir_p(held_dir(dir))
  write_file(path_join(held_dir(dir), "pid"), unlines(%w[999999 1]))
  r = quick(root, batch_gh(root, []), ["--no-batch"])
  assert status_of(r) == 0
  assert contains?(stderr_of(r), "took over the lock")
  assert not path_exists(held_dir(dir))
  rm_rf(root)
end

@doc """
machine_fixture: A machine with a land that runs.
"""
def machine_fixture(pid)
  dir = temp_dir("machine")
  mkdir_p(held_dir(dir))
  write_file(
    path_join(held_dir(dir), "pid"),
    unlines([pid, to_s(now_ms), "/w/a"])
  )
  dir
end

@doc """
live_pid: A process that lives for some seconds.
"""
def live_pid(seconds)
  trim(
    stdout_of(
      exec_capture(
        "sh",
        "-c",
        "sleep #{to_s(seconds)} >/dev/null 2>&1 & echo $!"
      )
    )
  )
end

@doc """
machine_pid: The process of the land that runs.
"""
def machine_pid(dir)
  machine_holder_of(read_file(path_join(held_dir(dir), "pid")))[:pid]
end

test "a direct land waits for the other land of the machine, then takes its lock"
  dir = machine_fixture(live_pid(2))
  started = now_ms
  assert hold_machine(dir, "me", "/w/b", now_ms + 30000, 1, 1, "") == :held
  assert now_ms - started >= 1000
  assert machine_pid(dir) == "me"
end

test "a direct land refuses at its deadline, naming the land that holds the lock"
  pid = live_pid(8)
  dir = machine_fixture(pid)
  r = hold_machine(dir, "me", "/w/b", now_ms - 1, 60, 1, "")
  assert map?(r)
  assert contains?(r[:refused], "pid #{pid} (/w/a)")
  assert starts_with?(r[:refused], "deadline: ")
  assert machine_pid(dir) == pid
end

test "a machine lock whose land no longer runs is taken over at once"
  dir = machine_fixture("999999")
  assert hold_machine(dir, "me", "/w/b", now_ms - 1, 60, 1, "") == :held
  assert machine_pid(dir) == "me"
end

test "a machine lock that names no land 5 s after it was made is taken over"
  dir = temp_dir("machine")
  mkdir_p(held_dir(dir))
  exec_capture("touch", "-t", "2001010000", held_dir(dir))
  assert hold_machine(dir, "me", "/w/b", now_ms - 1, 60, 1, "") == :held
  assert machine_pid(dir) == "me"
end

test "a land lets go of its own machine lock and never of another land's"
  dir = machine_fixture("812")
  assert let_go_machine(dir, "me").nil?
  assert machine_pid(dir) == "812"
  let_go_machine(dir, "812")
  assert not path_exists(held_dir(dir))
  assert hold_machine(dir, "me", "/w/b", now_ms, 60, 1, "") == :held
end

test "single flight is on unless set off, and a misspelt setting is refused"
  assert single_flight_of(nil) == :on
  assert single_flight_of("off") == :off
  assert single_flight_of("0") == {refused: "0"}
  assert machine_minutes_of("-1").nil?
end

test "two lands that join while a batch runs leave its run untouched, wait without pushing, and form the next batch together"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  as_tester(work, %w[checkout -q -b member main])
  committed(work, [%w[member.txt member]], "member")
  sha = as_tester(work, %w[rev-parse HEAD])
  as_tester(work, %w[checkout -q topic])
  later = ticket_name(stamp(rfc3339_of_ms(now_ms + 120_000)), "land/member")
  running = [
    "  lists = count(filter((l) -> contains?(l, \"land.yml --limit\"), split(prior, line_break)))",
    "  if lists == 1",
    "    exec_capture(\"git\", \"-C\", \"#{work}\", \"push\", \"-q\", \"origin\", \"#{sha}:refs/heads/#{later}\")",
    "  end",
    "  if lists < 3",
    "    write_stdout(\"[{\\\"databaseId\\\":77,\\\"headBranch\\\":\\\"land/batch-lead\\\",\\\"status\\\":\\\"in_progress\\\",\\\"createdAt\\\":\\\"2026-01-01T00:00:00Z\\\"}]\")",
    "    exit_with(0)",
    "  end"
  ]
  r = quick(root, batch_gh(root, running), [])
  assert status_of(r) == 0
  calls = read_file(path_join(root, "gh.log"))
  assert not contains?(calls, "cancel")
  assert count(branch_calls(root)) == 1
  order = moji::lines(calls)
  first_push = first(
    filter((i) -> contains?(order[i], "--branch"), range(count(order)))
  )
  lists_before = count(
    filter((l) -> contains?(l, "land.yml --limit"), take(first_push, order))
  )
  assert lists_before > 3
  as_tester(work, %w[fetch -q origin])
  assert as_tester(
    work,
    %w[log --format=%s main..refs/remotes/origin/land/batch-topic]
  ) == join(%w[member topic], line_break)
  assert starts_with?(
    remote_message(work, verdict_name(later)),
    "land verdict: landed"
  )
  rm_rf(root)
end

test "land.yml cancels a running land only when BLUE_LAND_CANCEL_IN_PROGRESS is on, so a second push to a batch's ref waits for the run instead of killing it"
  land = read_file(
    path_join(getenv("GEN_ROOT", cwd), ".github/workflows/land.yml")
  )
  assert contains?(
    land,
    "cancel-in-progress: ${{ vars.BLUE_LAND_CANCEL_IN_PROGRESS == 'on' }}"
  )
end

test "a push the remote never answers ends at its deadline with a typed error naming the step, as the push to a land ref that hung for 1 h 27 min on 2026-11-15 did not"
  needs_blue(self_exe)
  root = landing_fixture
  work = path_join(root, "work")
  committed(work, [%w[other.txt other]], "topic")
  as_tester(work, %w[config remote.origin.pushurl ssh://never.invalid/blue.git])
  as_tester(work, ["config", "core.sshCommand", "sleep 90;:"])
  t0 = now_ms
  r = land_with(["BLUE_LAND_PUSH_SECONDS=3"], root, [])
  took = now_ms - t0
  assert took < 60000
  assert status_of(r) == 75
  assert contains?(stderr_of(r), "deadline: git push")
  assert contains?(stderr_of(r), "BLUE_LAND_PUSH_SECONDS")
  rm_rf(root)
end

@doc """
fake_blue_regen: A repository whose blue only writes down how it was called.
"""
def fake_blue_regen()
  dir = path_join(temp_dir("pins"), "pins")
  mkdir_p(path_join(dir, ".githooks"))
  script(
    path_join(dir, ".githooks/blue"),
    unlines(["#!/bin/sh", "echo \"$*\" >> #{dir}/blue.log"])
  )
  as_tester(dir, %w[init -q])
  committed(dir, [%w[note.txt note]], "base")
  failed = regen_failure(dir)
  {dir:, failed:, calls: moji::lines(read_file(path_join(dir, "blue.log")))}
end

test "a land's regen keeps every pin the lock holds, so a docs-only land rewrites no Bluefile.lock line, as the iphone-plan land that refloated every bidama on 2026-12-21 did"
  got = fake_blue_regen
  assert got[:failed].nil?
  assert got[:calls] == ["lock --keep .", "run --quiet gen/regen.b"]
  rm_rf(got[:dir])
end

@doc """
head_regen_seen: How the generated files were asked for at a revision.
"""
def head_regen_seen(head)
  dir = path_join(temp_dir("head-regen"), "head-regen")
  mkdir_p(path_join(dir, ".githooks"))
  mkdir_p(path_join(dir, "nix"))
  script(
    path_join(dir, ".githooks/blue"),
    unlines(
      [
        "#!/bin/sh",
        "echo \"${BLUE_REGEN_HEAD_SYSTEM:-own} $*\" >> #{dir}/blue.log"
      ]
    )
  )
  as_tester(dir, %w[init -q])
  committed(
    dir,
    [
      %w[note.txt note],
      [
        "nix/ship-tier.json",
        "{\"checks\": {\"head\": [\"generated-obligation-debt-fresh\"]}}"
      ]
    ],
    "base"
  )
  failed = regen_with(
    dir,
    {message: "regen", told: "regenerated"},
    regen_steps(:keep),
    head_regen_env(dir, head, () -> "test-system")
  )
  calls = moji::lines(read_file(path_join(dir, "blue.log")))
  rm_rf(dir)
  {failed:, calls:}
end

test "a land's regen hands gen/regen.b its system, so the generators checks.head names are rendered by their nix build and the regen commits the history row generated-obligation-debt-fresh renders (OG.1: lands 11 and 12 of 2026-12-22 left gen/obligation-debt.tsv modified); BLUE_LAND_HEAD_REGEN=off runs them on the land's own blue"
  on = head_regen_seen(:on)
  assert on[:failed].nil?
  assert on[:calls] ==
    ["test-system lock --keep .", "test-system run --quiet gen/regen.b"]
  off = head_regen_seen(:off)
  assert off[:calls] == ["own lock --keep .", "own run --quiet gen/regen.b"]
  assert head_regen_of("of") == {refused: "of"}
end
