use("gitto", [:changed_generated])
use("jisho", %i[from_entries keys merge])
use("kakehashi/hyouka", %i[build_system current_system store_words])
use("kyohi", [:value])
use("moji", %i[drop_chars glob_match? take_chars])

use("retsu", %i[all_but_last enumerate first flat_map last reject rest])

use(
  "shisutemu",
  %i[blue_exe duration_text show_step status_of stderr_of stdout_of]
)

use("shuugou", [:difference])

use("tesuto", %i[fresh_dir needs_blue])

@doc """
gate_table: Every gate the pre-push hook knows, as data. A gate has an id, a
label, a weight and the paths it reads, as globs. A light gate runs on every
push whose paths it reads; a land gate also needs the push to name main or a
land ref; a heavy gate runs with BLUE_PREPUSH_FULL=1, and otherwise CI runs it
when the push lands. The none weight names paths that no gate reads.

    map((g) -> get(g, :id), filter((g) -> get(g, :weight) == :light, gate_table)) #=> ["cargo-fmt", "blue-fmt", "locks", "retired", "gen-confirm", "swept-codes", "heni-finds", "ledgers"]
    map((g) -> get(g, :id), filter((g) -> get(g, :weight) == :land, gate_table)) #=> ["census", "reuse", "distribution", "bench", "regen"]
"""
def gate_table()
  [
    {
      id: "cargo-fmt",
      label: "cargo fmt",
      weight: :light,
      inputs: %w[**/*.rs **/rustfmt.toml **/Cargo.toml]
    },
    {id: "blue-fmt", label: "blue fmt", weight: :light, inputs: ["**/*.b"]},
    {
      id: "locks",
      label: "Bluefile.lock fresh",
      weight: :light,
      inputs: %w[**/Bluefile **/Bluefile.lock **/*.b]
    },
    {
      id: "retired",
      label: "a retired word ships its fixer",
      weight: :light,
      inputs: %w[bidamas/**/*.b gen/retired.b]
    },
    {
      id: "gen-confirm",
      label: "Cargo.gen.lock fresh (gen confirm)",
      weight: :light,
      inputs: %w[Cargo.lock Cargo.gen.lock **/Cargo.toml]
    },
    {
      id: "swept-codes",
      label: "every rule code is swept across the consumers",
      weight: :light,
      inputs: %w[crates/** gen/consumers.b gen/consumers.json]
    },
    {
      id: "heni-finds",
      label: "every mutation of a changed package still finds its text",
      weight: :light,
      inputs: %w[bidamas/** gen/heni-gate.b]
    },
    {
      id: "ledgers",
      label: "the moved-names ledger and the 80-column width corpus",
      weight: :light,
      inputs: %w[
        **/*.b
        bidamas/**
        spec/**
        crates/blue-lang-fmt/**
        crates/blue-lang-pkg/**
        crates/blue-lang-syntax/**
      ]
    },
    {
      id: "census",
      label: "the census holds its ratchets",
      weight: :land,
      inputs: %w[**/*.b crates/blue-lang-check/**]
    },
    {
      id: "reuse",
      label: "no definition is copied between scopes",
      weight: :land,
      inputs: %w[**/*.b reuse.baseline]
    },
    {
      id: "distribution",
      label: "the distribution's ratchets: shapes, names, tiers and ledgers",
      weight: :land,
      inputs: %w[
        bidamas/**
        crates/blue-lang-check/**
        crates/blue-lang-mondou/**
        crates/blue-lang-pkg/**
      ]
    },
    {
      id: "bench",
      label: "the quick bench workloads hold their cost baseline",
      weight: :land,
      inputs: %w[crates/** bench/**]
    },
    {
      id: "regen",
      label: "regen",
      weight: :land,
      inputs: %w[
        **/*.b
        **/Bluefile
        **/Bluefile.lock
        crates/**
        docs/**
        examples/**
        spec/**
      ]
    },
    {
      id: "gen-pin",
      label: "gen is substrate's pin",
      weight: :heavy,
      inputs: ["flake.lock"]
    },
    {
      id: "consumers",
      label: "every consumer in gen/consumers.json stays green at this blue",
      weight: :heavy,
      inputs: %w[
        crates/**
        bidamas/**
        spec/**
        gen/consumers.b
        gen/consumers.json
      ]
    },
    {
      id: "gen-tie",
      label: "Cargo.gen.lock tied",
      weight: :heavy,
      inputs: %w[Cargo.lock Cargo.gen.lock **/Cargo.toml]
    },
    {
      id: "test-targets",
      label: "every member's test targets compile alone",
      weight: :heavy,
      inputs: %w[crates/** **/Cargo.toml]
    },
    {
      id: "tests",
      label: "registry_graph, check_corpus, distribution, verb_graph, twins",
      weight: :heavy,
      inputs: %w[
        crates/**
        bidamas/**
        spec/**
        gen/**
        docs/verbs/**
        examples/**
        **/Cargo.toml
      ]
    },
    {
      id: "conformance",
      label: "conformance, with the runs and env checks.conformance declares",
      weight: :heavy,
      inputs: %w[spec/** crates/** bidamas/**]
    },
    {
      id: "prose",
      label: "prose",
      weight: :none,
      inputs: %w[**/*.md LICENSE **/.gitignore llms.txt llms-full.txt]
    }
  ]
end

@doc """
declared_gates: The pre-push gates the Bluefile declares: each `check` row
whose `stage:` is push, as a light gate that reads its program and its inputs
and runs `blue test` on the program, held to its declared inputs as nix runs
it. A row of another stage, or with none (B0092), is no pre-push gate.

    map((g) -> g[:id], declared_gates({"land" => {"file" => "gen/land.b", "stage" => "push"}, "docs" => {"file" => "gen/docs.b", "stage" => "ci"}})) #=> ["check-land"]
    declared_gates({"land" => {"file" => "gen/land.b", "stage" => "push", "inputs" => ["gen"]}})[0][:inputs] #=> ["gen/land.b", "gen", "gen/**"]
    declared_gates({"land" => {"file" => "gen/land.b", "stage" => "push"}})[0][:check_name] #=> "land"
    declared_gates(nil) #=> []
"""
def declared_gates(checks)
  map(
    fn(e)
      row = last(e)
      {
        id: "check-#{first(e)}",
        check_name: first(e),
        label: "check #{first(e)}",
        weight: :light,
        program: row["file"],
        inputs: append(
          [row["file"]],
          flat_map(row["inputs"] or [], (i) -> [i, "#{i}/**"])
        )
      }
    end,
    filter((e) -> last(e)["stage"] == "push", map_entries(checks or {}))
  )
end

@doc """
locked_checks: The `check` rows of the lock beside this program's project
root (GEN_ROOT, else the working directory), by name; none when there is no
lock.

    map?(locked_checks) #=> true
"""
def locked_checks()
  lock = path_join(getenv("GEN_ROOT", "."), "Bluefile.lock")
  if path_exists(lock)
    json_read(read_file(lock))["manifest"]["checks"] or {}
  else
    {}
  end
end

@doc """
coverage_gates: The coverage gate the Bluefile declares: a project with
`packages` gets `checks.test-beside` unless a `skip("test-beside", why)` turns
it off, and the pre-push gate of the same name is a land gate that builds that
check's own derivations, so a land judges coverage as CI measures it, in the
sandbox. It reads the packages and the `coverage(file)` program.

    map((g) -> g[:id], coverage_gates({"packages" => ["bidamas"], "coverage" => "gen/test-beside.b"})) #=> ["test-beside"]
    coverage_gates({"packages" => ["bidamas"], "coverage" => "gen/test-beside.b"})[0][:inputs] #=> ["bidamas/**", "gen/test-beside.b"]
    coverage_gates({"packages" => ["bidamas"], "skips" => {"test-beside" => "why"}}) #=> []
    coverage_gates({"packages" => []}) #=> []
    coverage_gates(nil) #=> []
"""
def coverage_gates(manifest)
  m = manifest or {}
  roots = m["packages"] or []
  if roots == [] or not (m["skips"] or {})["test-beside"].nil?
    []
  else
    [
      {
        id: "test-beside",
        label: "tests beside every bidama definition, measured as checks.test-beside measures them",
        weight: :land,
        check: "test-beside",
        inputs: append(
          map((r) -> "#{r}/**", roots),
          reject((c) -> c.nil?, [m["coverage"]])
        )
      }
    ]
  end
end

@doc """
locked_manifest: The manifest of the lock beside this program's project root
(GEN_ROOT, else the working directory); none when there is no lock.

    map?(locked_manifest) #=> true
"""
def locked_manifest()
  lock = path_join(getenv("GEN_ROOT", "."), "Bluefile.lock")
  if path_exists(lock)
    json_read(read_file(lock))["manifest"] or {}
  else
    {}
  end
end

@doc """
pipeline_table: The gates a push runs from: the host gates of gate_table, which
are no Bluefile row yet, then the Bluefile's push rows and its coverage gate.

    count(pipeline_table) >= count(gate_table) #=> true
"""
def pipeline_table()
  append(
    append(gate_table, declared_gates(locked_checks)),
    coverage_gates(locked_manifest)
  )
end

@doc """
beside_scope: The packages a push's coverage gate measures: `:whole` when a
changed path is the coverage program, a nix file of a packages root, or sits in
a directory of a root that is no package, else each package a changed path
sits in. Another file of the root itself (its catalogue, its ledgers) is read
by no package's tests.

    beside_scope(["bidamas/hon/hon.b", "bidamas/hon/x.json", "gen/a.b"], ["bidamas"], "gen/test-beside.b", %w[hon retsu]) #=> ["hon"]
    beside_scope(["bidamas/hon/hon.b", "bidamas/CATALOG.md", "bidamas/NAMES.md"], ["bidamas"], "gen/test-beside.b", ["hon"]) #=> ["hon"]
    beside_scope(["bidamas/mk-bidama.nix"], ["bidamas"], "gen/test-beside.b", ["hon"]) #=> :whole
    beside_scope(["bidamas/gone/gone.b"], ["bidamas"], "gen/test-beside.b", ["hon"]) #=> :whole
    beside_scope(["gen/test-beside.b"], ["bidamas"], "gen/test-beside.b", ["hon"]) #=> :whole
    beside_scope(["README.md"], ["bidamas"], nil, ["hon"]) #=> []
"""
def beside_scope(paths, roots, coverage, packages)
  inside = flat_map(
    paths,
    fn(p)
      flat_map(
        filter((r) -> starts_with?(p, "#{r}/"), roots),
        fn(r)
          parts = split(p, "/")
          depth = count(split(r, "/"))
          if count(parts) > depth + 1
            [parts[depth]]
          elsif ends_with?(p, ".nix")
            [:stray]
          else
            []
          end
        end
      )
    end
  )
  stray = any?((p) -> p == coverage, paths) or
    any?((n) -> not member?(n, packages), inside)
  if stray
    :whole
  else
    distinct(inside)
  end
end

@doc """
beside_attrs: The flake checks that measure the scoped packages: each
package's `bidama-test-<pkg>` and one per level, `bidama-test-<pkg>-<level>`.
A package name holds no `-`, so the prefix names one package.

    beside_attrs(%w[bidama-test-hon bidama-test-kakehashi bidama-test-kakehashi-souji bidama-form-hon test-beside], ["kakehashi"]) #=> ["bidama-test-kakehashi", "bidama-test-kakehashi-souji"]
    beside_attrs(["bidama-test-hon"], []) #=> []
"""
def beside_attrs(names, packages)
  filter(
    fn(n)
      any?(
        (p) -> n == "bidama-test-#{p}" or starts_with?(n, "bidama-test-#{p}-"),
        packages
      )
    end,
    names
  )
end

@doc """
check_package: The package a `bidama-test-*` check measures, among the scoped
packages.

    check_package("bidama-test-kakehashi-souji", %w[hon kakehashi]) #=> "kakehashi"
    check_package("bidama-test-hon", %w[hon kakehashi]) #=> "hon"
"""
def check_package(name, packages)
  first(beside_owner(name, packages))
end

@doc """
beside_owner: The package that a check belongs to.
"""
def beside_owner(name, packages)
  filter((p) -> beside_attrs([name], [p]) != [], packages)
end

@doc """
store_name: The name a store path carries after its hash.

    store_name("/nix/store/7lp5pj0hplwq8k6l07sh62nvlmydkjh8-bidama-test-retsu") #=> "bidama-test-retsu"
"""
def store_name(path)
  drop_chars(last(split(path, "/")), 33)
end

@doc """
prose_paths: The paths a prose landing may change: the root's and the docs'
markdown, and the generated files that only render them. Every other .md has a
reader in the code (bidamas/NAMES.md, spec/README.md), so it is not on this list.

    member?("docs/**/*.md", prose_paths) #=> true
"""
def prose_paths()
  %w[*.md docs/*.md docs/**/*.md LICENSE llms.txt llms-full.txt]
end

@doc """
prose_readers: The prose paths a Rust test reads, so a change to one runs the
whole suite. crates/blue-lang-cli/tests/check_json.rs and ast_resolved.rs read
docs/DIAGNOSTICS.md, and every commit on main still runs the whole suite as the
backstop that finds a reader added after this list.

    member?("docs/DIAGNOSTICS.md", prose_readers) #=> true
"""
def prose_readers()
  ["docs/DIAGNOSTICS.md"]
end

@doc """
land_scope: "prose" when a landing's changed paths can only move the gates that
read prose, else "whole": every path is on prose_paths, none is on
prose_readers, and the gate table selects at most regen. An empty change, a path
no gate names and a path that selects every gate are all "whole", so an unknown
fails closed.

    land_scope(["docs/TESTING.md", "llms-full.txt"], gate_table) #=> "prose"
    land_scope(["README.md"], gate_table) #=> "prose"
    land_scope(["docs/DIAGNOSTICS.md"], gate_table) #=> "whole"
    land_scope(["docs/verbs/DESIGN.md"], gate_table) #=> "whole"
    land_scope(["gen/land.b"], gate_table) #=> "whole"
    land_scope([], gate_table) #=> "whole"
"""
def land_scope(changed, table)
  chosen = selection(changed, table)
  prose = changed != [] and
    chosen[:reason] == "" and
    every?((id) -> id == "regen", chosen[:ids]) and
    every?(
      fn(p)
        any?((g) -> glob_match?(g, p), prose_paths) and
          not member?(p, prose_readers)
      end,
      changed
    )
  if prose
    "prose"
  else
    "whole"
  end
end

@doc """
prose_gates: The flake checks that judge a prose landing, from the lock's
manifest: every generated file's freshness, the catalogue and the root lock, each
check that declares docs as an input, and each receipt. Declaring a new check
with docs as an input adds it here; a `post_merge` row runs after the merge, so
it judges no landing.

    prose_gates({"generated" => {"book" => {}}, "checks" => {"docs" => {"inputs" => ["docs"]}, "x" => {"inputs" => ["y"]}}, "receipts" => {"docs" => {}}}) #=> ["generated-book-fresh", "bidama-catalog-fresh", "repository-lock-fresh", "docs", "docs-receipt"]
    prose_gates({"generated" => {}, "checks" => {"evals" => {"inputs" => ["docs"], "stage" => "post_merge"}}, "receipts" => {}}) #=> ["bidama-catalog-fresh", "repository-lock-fresh"]
"""
def prose_gates(manifest)
  flat_map(
    [
      map(
        (e) -> "generated-#{first(e)}-fresh",
        map_entries(manifest["generated"])
      ),
      %w[bidama-catalog-fresh repository-lock-fresh],
      map(
        first,
        filter(
          fn(e)
            inputs = last(e)["inputs"]
            not inputs.nil? and
              member?("docs", inputs) and
              last(e)["stage"] != "post_merge"
          end,
          map_entries(manifest["checks"])
        )
      ),
      map((e) -> "#{first(e)}-receipt", map_entries(manifest["receipts"]))
    ],
    (part) -> part
  )
end

@doc """
first_gates: The flake checks CI runs first on a land, beside the suite, so a red
one stops the run (stop-on-red) minutes in rather than when its shard reaches it:
the prose gates and the two census ratchets, each built from blue alone. On
2026-11-12 reuse-ratchet went red 26 minutes into run 43143400946 because it sat
late in a flake-check shard.

    first_gates({"generated" => {}, "checks" => {}, "receipts" => {}}) #=> ["bidama-catalog-fresh", "repository-lock-fresh", "reuse-ratchet", "namespace-census"]
"""
def first_gates(manifest)
  append(prose_gates(manifest), %w[reuse-ratchet namespace-census])
end

@doc """
off_tier_of: The checks the assurance tier holds out of `checks` while it is
off, from `nix/check-tiers.nix`'s `assurance` entry; none while it is on or
when the project declares no tier.

    off_tier_of({"enable" => false, "checks" => ["no-leak"]}) #=> ["no-leak"]
    off_tier_of({"enable" => true, "checks" => ["no-leak"]}) #=> []
    off_tier_of(nil) #=> []
"""
def off_tier_of(assurance)
  if assurance.nil? or assurance["enable"] == true
    []
  else
    assurance["checks"] or []
  end
end

@doc """
off_tier: The checks of the project at root that a tier which is off holds out
of `checks`, read from its `nix/check-tiers.nix`. A file nix cannot read is
blind, and raises rather than reading as no tier.
"""
def off_tier(root)
  file = path_join(root, "nix/check-tiers.nix")
  if not path_exists(file)
    []
  else
    read = exec_capture("nix", "eval", "--json", "--file", file, "assurance")
    if status_of(read) != 0
      raise(:blind, "#{file} could not be read: #{stderr_of(read)}")
    end
    off_tier_of(json_read(stdout_of(read)))
  end
end

@doc """
tier_output: The flake output that holds a check: `assurance` while its tier is
off, else `checks`.

    tier_output("test-beside", ["test-beside"]) #=> "assurance"
    tier_output("docs", ["test-beside"]) #=> "checks"
"""
def tier_output(name, off)
  if member?(name, off)
    "assurance"
  else
    "checks"
  end
end

@doc """
scope_verb: The verbs `git land` and CI ask this file instead of a push:
`--scope BASE HEAD` prints the landing's scope, `--prose-gates SYSTEM` prints the
flake attributes that judge a prose landing, `--first-gates SYSTEM` those CI runs
first on every land. Any other first word is a push.

    scope_verb(["--scope", "a", "b"]) #=> :scope
    scope_verb(["--prose-gates", "x86_64-linux"]) #=> :gates
    scope_verb(["--first-gates", "x86_64-linux"]) #=> :first
    scope_verb(["origin", "git@github.com:pleme-io/blue.git"]) #=> nil
    scope_verb([]) #=> nil
"""
def scope_verb(words)
  if words == []
    nil
  elsif first(words) == "--scope"
    :scope
  elsif first(words) == "--prose-gates"
    :gates
  elsif first(words) == "--first-gates"
    :first
  end
end

@doc """
answer_scope: Says what a change must be checked for.
"""
def answer_scope(words)
  if scope_verb(words) == :scope
    changed = lines_of(
      git(["diff", "--name-only", "#{words[1]}...#{words[2]}"])
    )
    write_stdout(unlines([land_scope(changed, gate_table)]))
  else
    manifest = json_read(read_file("Bluefile.lock"))["manifest"]
    chosen = if scope_verb(words) == :first
      first_gates(manifest)
    else
      prose_gates(manifest)
    end
    write_stdout(
      join(
        map(
          (g) -> ".#checks.#{words[1]}.#{g}",
          difference(chosen, off_tier("."))
        ),
        " "
      )
    )
  end
end

@doc """
every_gate_paths: The paths that select every gate when a push changes one:
the locks every build reads, the toolchain, and the gate itself.

    member?("Cargo.lock", every_gate_paths) #=> true
"""
def every_gate_paths()
  %w[
    Cargo.lock
    flake.lock
    flake.nix
    rust-toolchain*
    nix/**
    .githooks/**
    gen/prepush.b
  ]
end

@doc """
reads?: Whether a gate's globs match a path.

    reads?({inputs: ["**/*.b"]}, "gen/regen.b") #=> true
    reads?({inputs: ["**/*.b"]}, "Cargo.toml") #=> false
"""
def reads?(gate, path)
  any?((p) -> glob_match?(p, path), gate[:inputs])
end

@doc """
selection: Which gates a set of changed paths selects, and why. A path that
selects every gate, or a path no gate names, selects every gate: an unknown
path fails closed. The answer holds the gate ids in table order, and a reason
that is empty when the paths chose the gates one by one.

    get(selection(["bidamas/retsu/retsu.b"], gate_table), :ids) #=> ["blue-fmt", "locks", "retired", "heni-finds", "ledgers", "census", "reuse", "distribution", "regen", "consumers", "tests", "conformance"]
    get(selection(["README.md"], gate_table), :ids) #=> []
"""
def selection(changed, table)
  ids = map((g) -> g[:id], filter((g) -> g[:weight] != :none, table))
  every = filter(
    (p) -> any?((g) -> glob_match?(g, p), every_gate_paths),
    changed
  )
  unknown = reject((p) -> any?((g) -> reads?(g, p), table), changed)
  if every != []
    {ids:, reason: "#{first(every)} selects every gate"}
  elsif unknown != []
    {ids:, reason: "no gate names #{first(unknown)}, so every gate runs"}
  else
    {
      ids: filter(
        fn(id)
          g = first(filter((t) -> t[:id] == id, table))
          any?((p) -> reads?(g, p), changed)
        end,
        ids
      ),
      reason: ""
    }
  end
end

@doc """
weight_of: A gate id's weight in the table.

    weight_of("cargo-fmt", gate_table) #=> :light
"""
def weight_of(id, table)
  first(filter((g) -> g[:id] == id, table))[:weight]
end

@doc """
planned: The gate ids this run judges: every gate with BLUE_PREPUSH_FULL=1,
else the light gates the selection holds, and its land gates when the push
lands.

    planned(["blue-fmt", "census", "regen"], {full: false, landing: false}, gate_table) #=> ["blue-fmt"]
    planned(["blue-fmt", "census", "regen"], {full: false, landing: true}, gate_table) #=> ["blue-fmt", "census", "regen"]
    count(planned([], {full: true, landing: false}, gate_table)) #=> 19
"""
def planned(ids, push, table)
  weights = if push[:landing]
    %i[light land]
  else
    [:light]
  end
  if push[:full]
    map((g) -> g[:id], filter((g) -> g[:weight] != :none, table))
  else
    filter((id) -> member?(weight_of(id, table), weights), ids)
  end
end

@doc """
plain_push: A plain branch push: no BLUE_PREPUSH_FULL, no land ref.

    plain_push[:landing] #=> false
"""
def plain_push()
  {full: false, landing: false}
end

@doc """
landing?: Whether a push names main or a land ref, the refs CI judges whole.

    landing?([{local: "1", remote: "0", ref: "refs/heads/land/a/b"}]) #=> true
    landing?([{local: "1", remote: "0", ref: "refs/heads/main"}]) #=> true
    landing?([{local: "1", remote: "0", ref: "refs/heads/a/b"}]) #=> false
    landing?([{local: "1", remote: ""}]) #=> false
"""
def landing?(updates)
  any?(
    fn(u)
      r = u[:ref] or ""
      r == "refs/heads/main" or starts_with?(r, "refs/heads/land/")
    end,
    updates
  )
end

@doc """
records_for: The green records that can cover this push. A light record ran no
land gate, so it never covers a landing.

    records_for(["light k t 1", "land k t 2"], true) #=> ["land k t 2"]
    records_for(["light k t 1", "land k t 2"], false) #=> ["light k t 1", "land k t 2"]
"""
def records_for(lines, landing)
  if landing
    reject((l) -> starts_with?(l, "light "), lines)
  else
    lines
  end
end

@doc """
skipped: The gate ids BLUE_PREPUSH_SKIP turns off, as a comma-separated list
of gate ids; each gate's own off switch. Unset or empty skips none. An id the
table does not hold is refused with the ids it does, so a misspelt id never
silently runs the gate it meant to skip.

    skipped(nil, gate_table) #=> []
    skipped("gen-confirm, swept-codes", gate_table) #=> ["gen-confirm", "swept-codes"]
    skipped("gen-confrim", gate_table) #=> {refused: "gen-confrim"}
"""
def skipped(v, table)
  ids = map((g) -> g[:id], filter((g) -> g[:weight] != :none, table))
  named = reject((w) -> w == "", map(trim, split(v or "", ",")))
  unknown = reject((w) -> member?(w, ids), named)
  if unknown != []
    {refused: join(unknown, ", ")}
  else
    distinct(named)
  end
end

@doc """
zero_sha?: Whether a ref update names no commit, as git writes a new or a
deleted ref.

    zero_sha?("0000000000000000000000000000000000000000") #=> true
    zero_sha?("8bd5119") #=> false
"""
def zero_sha?(sha)
  sha != "" and replace(sha, "0", "") == ""
end

@doc """
updates_of: The ref updates git writes to a pre-push hook's stdin, one per
line as local ref, local sha, remote ref and remote sha; a deleted ref is no
update to check.

    updates_of("refs/heads/a 1111 refs/heads/a 0000") #=> [{local: "1111", remote: "0000", ref: "refs/heads/a"}]
    updates_of("(delete) 0000 refs/heads/a 1111") #=> []
"""
def updates_of(text)
  rows = filter((w) -> count(w) == 4, map((l) -> split(l, " "), lines_of(text)))
  map(
    (w) -> {local: w[1], remote: w[3], ref: w[2]},
    reject((w) -> zero_sha?(w[1]), rows)
  )
end

@doc """
green_key: The base a green record names: a star when the run judged the
whole tree, else the base trees the changed paths were read against.

    green_key(true, ["b", "a"]) #=> "*"
    green_key(false, ["b", "a", "b"]) #=> "a,b"
"""
def green_key(whole, bases)
  if whole
    "*"
  else
    join(sort_keyed((b) -> b, distinct(bases)), ",")
  end
end

@doc """
green_hit: The record that lets this push skip, or nil. A record is a line
`mode key time seconds`; a full record covers every push of its tree, and a
light record covers a light push with the same key. A dirty tree never
skips, because the gates read the working tree and not the pushed commit.

    green_hit(["light a,b 2026-10-24T12:00:00Z 4.1"], false, "a,b", false) #=> ["light", "a,b", "2026-10-24T12:00:00Z", "4.1"]
    green_hit(["light a,b 2026-10-24T12:00:00Z 4.1"], false, "a,b", true) #=> nil
    green_hit(["light a,b 2026-10-24T12:00:00Z 4.1"], true, "*", false) #=> nil
"""
def green_hit(records, full, key, dirty)
  if dirty
    nil
  else
    hits = filter(
      fn(r)
        if count(r) != 4
          false
        elsif first(r) == "full"
          true
        else
          not full and (r[1] == key or r[1] == "*")
        end
      end,
      map((l) -> split(l, " "), records)
    )
    if hits == []
      nil
    else
      last(hits)
    end
  end
end

@doc """
lock_dir_of: The directory of the nearest Bluefile.lock above a path.

    lock_dir_of(["." , "bidamas/retsu"], "bidamas/retsu/retsu.b") #=> "bidamas/retsu"
    lock_dir_of([".", "bidamas/retsu"], "gen/regen.b") #=> "."
"""
def lock_dir_of(dirs, path)
  owners = filter((d) -> d != "." and starts_with?(path, "#{d}/"), dirs)
  reduce(
    fn(best, d)
      if count(split(d, "/")) > count(split(best, "/"))
        d
      else
        best
      end
    end,
    ".",
    owners
  )
end

@doc """
expected: The seconds the last runs took for these labels, from timing lines
`ms label`; nil when a label has no timing yet.

    expected(["1000 cargo fmt", "500 blue fmt", "1200 cargo fmt"], ["cargo fmt", "blue fmt"]) #=> 1.7
    expected([], ["cargo fmt"]) #=> nil
"""
def expected(lines, labels)
  rows = map(
    fn(l)
      w = split(l, " ")
      [join(rest(w), " "), first(w)]
    end,
    lines
  )
  ms = map(
    fn(label)
      seen = filter((r) -> first(r) == label, rows)
      if seen == []
        nil
      else
        to_int(last(last(seen)))
      end
    end,
    labels
  )
  if member?(nil, ms)
    nil
  else
    round(reduce((a, b) -> a + b, 0, ms) / 100) / 10
  end
end

@doc """
off?: Whether these checks are turned off.
"""
def off?()
  v = getenv("BLUE_PREPUSH_OFF")
  if v.nil?
    false
  elsif v == "1"
    true
  else
    write_stderr(
      unlines(
        ["prepush: BLUE_PREPUSH_OFF is \"#{v}\"; the one value it takes is 1"]
      )
    )
    exit_with(2)
  end
end

@doc """
full?: Whether BLUE_PREPUSH_FULL asks for every gate; it takes 1 or nothing.

    full?(nil) #=> false
    full?("1") #=> true
"""
def full?(v)
  if v.nil? or v == ""
    false
  elsif v == "1"
    true
  else
    write_stderr(
      unlines(
        ["prepush: BLUE_PREPUSH_FULL is \"#{v}\"; the one value it takes is 1"]
      )
    )
    exit_with(2)
  end
end

@doc """
lock_projects: The lock directories that are projects: a lock whose manifest
names packages or sources. A package's needs resolve against the roots of the
project it sits in, so its lock is judged with that project's load path.

    lock_projects([[".", {"packages" => ["bidamas"], "sources" => {}}], ["bidamas/retsu", {"packages" => [], "sources" => {}}], ["fx", {"packages" => [], "sources" => {"up" => {"url" => "u", "dir" => "d"}}}]]) #=> [".", "fx"]
"""
def lock_projects(manifests)
  map(
    first,
    filter(
      fn(e)
        m = last(e)
        (m["packages"] or []) != [] or (m["sources"] or {}) != {}
      end,
      manifests
    )
  )
end

@doc """
home_source: The flake of this repository.
"""
def home_source()
  "github:pleme-io/blue"
end

@doc """
lock_roots: The load path a project's locks are judged with: its package roots,
then each source's root. A source that names this repository is read from this
tree, as checks.source-fixture hands the engine this tree for that fetch; any
other source is read from the store path its lock pins, when that path is here.

    lock_roots("/r", "nix/fx", {"packages" => ["bidamas"], "sources" => {"up" => {"url" => "github:pleme-io/blue", "dir" => "nix/up"}}}, {}) #=> ["/r/nix/fx/bidamas", "/r/nix/up"]
    lock_roots("/r", "fx", {"packages" => ["bidamas"], "sources" => {"far" => {"url" => "github:o/far", "dir" => "b"}}}, {"far" => {"storePath" => "/nonexistent/far"}}) #=> ["/r/fx/bidamas"]
"""
def lock_roots(root, project, m, pins)
  own = map((p) -> path_join(root, project, p), m["packages"] or [])
  sourced = flat_map(
    jisho::entries(m["sources"] or {}),
    fn(e)
      s = last(e)
      pinned = (get(pins, first(e)) or {})["storePath"]
      if s["url"] == home_source
        [path_join(root, s["dir"])]
      elsif not pinned.nil? and is_dir?(path_join(pinned, s["dir"]))
        [path_join(pinned, s["dir"])]
      else
        []
      end
    end
  )
  append(own, sourced)
end

@doc """
confirm_locks: The locks gate. Each lock directory is judged with the load path
of the project it sits in, the roots it needs, ahead of the BLUE_PATH the push
runs with; green only when every lock is fresh.
"""
def confirm_locks(bin, root, dirs, ldirs)
  locks = map(
    (d) -> [d, json_read(read_file(path_join(root, d, "Bluefile.lock")))],
    dirs
  )
  projects = lock_projects(map((l) -> [first(l), last(l)["manifest"]], locks))
  owner = (d) -> lock_dir_of(projects, "#{d}/Bluefile")
  inherited = reject((p) -> p == "", split(getenv("BLUE_PATH", ""), ":"))
  verdicts = map(
    fn(p)
      lock = last(first(filter((l) -> first(l) == p, locks)))
      path = append(
        lock_roots(root, p, lock["manifest"], lock["sources"] or {}),
        inherited
      )
      verdict(
        exec_with_env(
          [["BLUE_PATH", join(path, ":")]],
          "#{bin}/blue",
          "bluefile",
          "--confirm",
          *map(
            (d) -> path_join(root, d, "Bluefile"),
            filter((d) -> owner(d) == p, ldirs)
          )
        )
      )
    end,
    distinct(map(owner, ldirs))
  )
  red = filter((v) -> first(v) == :red, verdicts)
  if red == []
    [:green, ""]
  else
    [:red, join(map(last, red), "")]
  end
end

@doc """
lines_of: The lines of a text that are not empty.
"""
def lines_of(text)
  reject((l) -> l == "", split(text, line_break))
end

@doc """
git: What git printed.
"""
def git(args)
  stdout_of(exec_capture("git", *args))
end

@doc """
dir_of: The directory of a path.
"""
def dir_of(path)
  parts = split(path, "/")
  if count(parts) == 1
    "."
  else
    join(all_but_last(parts), "/")
  end
end

@doc """
verdict: Green, or red with what was printed.
"""
def verdict(cap)
  if status_of(cap) == 0
    [:green, ""]
  else
    [:red, "#{stdout_of(cap)}#{stderr_of(cap)}"]
  end
end

@doc """
manifest: What the lock in a directory says.
"""
def manifest(dir)
  json_read(read_file("#{dir}/Bluefile.lock"))["manifest"]
end

@doc """
regenerates?: Whether a project writes files from programs.
"""
def regenerates?(dir)
  m = manifest(dir)
  any?(
    (k) -> get(m, k) != nil,
    %w[catalog generated workloads registries services]
  )
end

@doc """
absent_tools: The tools a project needs and does not find.
"""
def absent_tools(dir)
  reject((t) -> exec_ok?("which", t), manifest(dir)["tools"] or [])
end

@doc """
changed: Everything that is not committed.
"""
def changed()
  "#{git(%w[status --porcelain --untracked-files=all])}#{git(["diff"])}"
end

@doc """
toolchain_ref: The flake output holding the tools the project in `dir` declares, built
by nix for `system`.

    toolchain_ref("/r", "aarch64-darwin", "native") #=> "/r#toolchains.aarch64-darwin.\"native\""
"""
def toolchain_ref(root, system, dir)
  "#{root}#toolchains.#{system}.\"#{dir}\""
end

@doc """
toolchain_step: What the regen of a project does about the tools it declares and PATH
lacks: nothing when none is missing, else the bin of the toolchain `build`
answers, or red naming the tools when nix cannot build it. Never blind: a
declared tool comes from the project's own toolchain.

    toolchain_step([], () -> nil) #=> [:path, ""]
"""
def toolchain_step(missing, build)
  if missing == []
    [:path, ""]
  else
    cap = build()
    if status_of(cap) == 0
      [:path, "#{path_join(trim(stdout_of(cap)), "bin")}:"]
    else
      [
        :red,
        unlines(
          [
            "needs #{join(missing, ", ")}, which is not on PATH, and nix did not build the project's toolchain:",
            stderr_of(cap)
          ]
        )
      ]
    end
  end
end

@doc """
build_words: The nix build of `refs` a pre-push gate runs: on this machine's
own cores (`--option builders ""`), in the store `store` names
(kakehashi::hyouka::store_words) when one is named, so that machine builds and
this one only evaluates; with none, today's local build exactly.

    build_words(nil, ["/r#a"]) #=> ["nix", "build", "--option", "builders", "", "--no-link", "--print-out-paths", "/r#a"]
    build_words("ssh-ng://rio", ["/r#a"]) #=> ["nix", "build", "--option", "builders", "", "--no-link", "--print-out-paths", "--store", "ssh-ng://rio", "--eval-store", "auto", "/r#a"]
"""
def build_words(store, refs)
  append(
    append(
      [
        "nix",
        "build",
        "--option",
        "builders",
        "",
        "--no-link",
        "--print-out-paths"
      ],
      store_words(store)
    ),
    refs
  )
end

@doc """
nix_build: Builds these.
"""
def nix_build(refs)
  exec_capture(*build_words(nil, refs))
end

@doc """
gate_nix_build: Build `refs` for a gate that reads only the verdict, in the
store BLUE_LAND_STORE names (a land's knob, read the same way), so a machine
that cannot build (max-jobs 0, no builder for its system) judges on one that
can. A build whose outputs this machine reads (the toolchain, the head blue,
a scoped coverage run) stays nix_build.
"""
def gate_nix_build(refs)
  exec_capture(*build_words(getenv("BLUE_LAND_STORE"), refs))
end

@doc """
gate_system: The system the gates build for: BLUE_LAND_SYSTEM when it names
one, else this machine's (kakehashi::hyouka::build_system).
"""
def gate_system()
  build_system(getenv("BLUE_LAND_SYSTEM"))
end

@doc """
build_toolchain: Builds the tools a project needs.
"""
def build_toolchain(root, dir)
  nix_build([toolchain_ref(root, value(current_system), dir)])
end

@doc """
gate_ref: The flake output that is the pre-push gate `id`: its package
`prepush-<id>`, declared in nix/prepush-gates.nix as exactly the test targets,
filters and skips the gate runs, each crate's run cached in the store.

    gate_ref("/r", "aarch64-darwin", "ledgers") #=> "/r#packages.aarch64-darwin.prepush-ledgers"
"""
def gate_ref(root, system, id)
  "#{root}#packages.#{system}.prepush-#{id}"
end

@doc """
gate_build: Builds one check.
"""
def gate_build(root, id)
  verdict(gate_nix_build([gate_ref(root, gate_system, id)]))
end

@doc """
host_bound?: Whether a declared check runs host binaries the core blue does not carry. `nix/check-env.json` names them for the nix check, so pre-push builds that check through nix rather than running a `blue test` that cannot see them.
"""
def host_bound?(root, id)
  hosts = json_read(
    shisutemu::read_or(path_join(root, "nix/check-env.json"), "{}")
  )
  not get(hosts, id).nil?
end

@doc """
mirrored: A `workspaceTests` flake check, built as CI builds it: the check itself, through nix, so its tests run once per input and every later run, CI's included, reads the result from the store. No host `target/` is involved.
"""
def mirrored(root, attr)
  verdict(gate_nix_build(["#{root}#checks.#{gate_system}.#{attr}"]))
end

@doc """
beside_runs: Puts the checks' programs where they can run.
"""
def beside_runs(dir, outs, packages)
  map(
    fn(o)
      name = store_name(o)
      home = path_join(dir, check_package(name, packages))
      mkdir_p(home)
      write_file(path_join(home, name), read_file(o))
      name
    end,
    outs
  )
end

@doc """
beside: The coverage gate, measured as CI measures it. A whole run builds
`checks.<system>.test-beside` itself; a scoped run builds the `bidama-test-*`
checks of the packages the push changed, in the sandbox, and judges their
coverage with the program `checks.test-beside` runs, under the project's
policy narrowed to those packages (`--measured`).
"""
def beside(bin, root, paths, whole)
  m = manifest(root)
  system = value(current_system)
  scope = if whole
    :whole
  else
    beside_scope(
      paths,
      m["packages"] or [],
      m["coverage"],
      flat_map(
        m["packages"] or [],
        fn(r)
          map(
            path_basename,
            filter(
              (d) -> path_exists(path_join(d, "Bluefile")),
              ls(path_join(root, r))
            )
          )
        end
      )
    )
  end
  if scope == :whole
    verdict(
      gate_nix_build(
        [
          "#{root}##{tier_output("test-beside", off_tier(root))}.#{gate_system}.test-beside"
        ]
      )
    )
  elsif scope == []
    [:green, ""]
  else
    listed = exec_capture(
      "nix",
      "eval",
      "--json",
      "#{root}#checks.#{system}",
      "--apply",
      "builtins.attrNames"
    )
    if status_of(listed) != 0
      [:blind, stderr_of(listed)]
    else
      attrs = beside_attrs(json_read(stdout_of(listed)), scope)
      built = nix_build(map((a) -> "#{root}#checks.#{system}.#{a}", attrs))
      if status_of(built) != 0
        verdict(built)
      else
        runs = path_join(temp_dir("prepush-beside"), "runs")
        policy = if m["coverage"].nil?
          ""
        else
          path_join(root, m["coverage"])
        end
        rm_rf(runs)
        beside_runs(runs, lines_of(stdout_of(built)), scope)
        judged = verdict(
          exec_capture(
            "#{bin}/blue",
            "run",
            "--quiet",
            "#{root}/nix/test-beside.b",
            "--",
            runs,
            policy,
            "--measured"
          )
        )
        rm_rf(runs)
        judged
      end
    end
  end
end

@doc """
regen: Writes the generated files, and is red when one changed.
"""
def regen(bin, root, dir)
  step = toolchain_step(absent_tools(dir), () -> build_toolchain(root, dir))
  if first(step) == :red
    step
  else
    regen_with(bin, root, dir, last(step))
  end
end

@doc """
head_blue: this tree's own blue, for the generators `nix/ship-tier.json` runs on the head core (`gen/regen.b` `generator_blue`); built only for the root, where the ship tier lives, and empty when it cannot be built.
"""
def head_blue(root, dir)
  if dir != "." or not path_exists(path_join(root, "nix/ship-tier.json"))
    ""
  else
    built = nix_build(["#{root}#default"])
    if status_of(built) == 0
      path_join(trim(first(lines_of(stdout_of(built)))), "bin/blue")
    else
      ""
    end
  end
end

@doc """
regen_with: The same, with these tools.
"""
def regen_with(bin, root, dir, tools)
  was = lines_of(git(%w[status --porcelain --untracked-files=all]))
  before = changed
  run = exec_with_env(
    [
      ["PATH", "#{tools}#{bin}:#{getenv("PATH")}"],
      ["BLUE_HEAD", head_blue(root, dir)]
    ],
    "env",
    "-C",
    dir,
    blue_exe,
    "run",
    "#{root}/gen/regen.b"
  )
  now = lines_of(git(%w[status --porcelain --untracked-files=all]))
  if status_of(run) != 0
    [:red, stderr_of(run)]
  elsif before == changed
    stale = changed_generated
    if stale == []
      [:green, ""]
    else
      [
        :red,
        unlines(
          [
            "generated files in the working tree differ from the commit being pushed (a regen wrote them and they were not committed); commit them:",
            join(stale, line_break)
          ]
        )
      ]
    end
  else
    [
      :red,
      unlines(
        [
          "regen rewrote stale generated files; commit them:",
          join(reject((l) -> member?(l, was), now), line_break)
        ]
      )
    ]
  end
end

@doc """
gen_pin: The version of `gen` that we use.
"""
def gen_pin()
  pin = exec_capture(
    "nix",
    "eval",
    "--raw",
    "github:pleme-io/substrate#genPin.version"
  )
  if not exec_ok?("which", "gen")
    [:blind, unlines(["gen is not on PATH"])]
  elsif status_of(pin) != 0
    [
      :blind,
      join_lines(["could not read substrate's gen pin:", stderr_of(pin)])
    ]
  else
    installed = trim(stdout_of(exec_capture("gen", "--version")))
    if installed == "gen #{stdout_of(pin)}"
      [:green, ""]
    else
      [
        :red,
        unlines(
          [
            "#{installed} is installed; substrate pins gen #{stdout_of(pin)}. Run:",
            "  nix flake update substrate --flake ~/code/github/pleme-io/nix",
            "  nix run ~/code/github/pleme-io/nix#rebuild"
          ]
        )
      ]
    end
  end
end

@doc """
gen_confirm: Whether the two Cargo locks agree.
"""
def gen_confirm()
  if not exec_ok?("which", "gen")
    [:blind, unlines(["gen is not on PATH"])]
  else
    confirmed = exec_capture("gen", "confirm")
    if status_of(confirmed) == 0
      [:green, ""]
    else
      [
        :red,
        unlines(
          [
            trim("#{stdout_of(confirmed)}#{stderr_of(confirmed)}"),
            "Cargo.gen.lock is not tied to Cargo.lock and the manifests. Run gen build . and commit Cargo.gen.lock"
          ]
        )
      ]
    end
  end
end

@doc """
gen_tie: The same, and repairs them when they do not.
"""
def gen_tie()
  confirmed = gen_confirm
  if first(confirmed) != :red
    confirmed
  else
    was = lines_of(git(%w[status --porcelain --untracked-files=all]))
    built = exec_capture("gen", "build", ".")
    now = lines_of(git(%w[status --porcelain --untracked-files=all]))
    if status_of(built) != 0
      [:red, stderr_of(built)]
    else
      [
        :red,
        unlines(
          [
            "Cargo.gen.lock was not tied to Cargo.lock and the manifests; gen build rewrote it. Commit:",
            join(reject((l) -> member?(l, was), now), line_break)
          ]
        )
      ]
    end
  end
end

@doc """
main: Checks what is being pushed, or answers a question about it.
"""
def main()
  if not scope_verb(argv).nil?
    answer_scope(argv)
    exit_with(0)
  end
  hook = getenv("BLUE_PREPUSH_GLOBAL_HOOK", "")
  fed = if getenv("BLUE_PREPUSH_HOOK") == "1"
    read_file("/dev/stdin")
  elsif getenv("BLUE_PREPUSH_FED", "") != ""
    read_file(getenv("BLUE_PREPUSH_FED"))
  else
    ""
  end
  if hook != "" and path_exists(hook)
    g = exec_with_stdin(fed, hook, *argv)
    write_stderr("#{stdout_of(g)}#{stderr_of(g)}")
    if status_of(g) != 0
      exit_with(status_of(g))
    end
  end
  if off?
    write_stderr(
      unlines(["prepush: off (BLUE_PREPUSH_OFF=1); nothing checked"])
    )
    exit_with(0)
  end
  full = full?(getenv("BLUE_PREPUSH_FULL"))
  skip = skipped(getenv("BLUE_PREPUSH_SKIP"), pipeline_table)
  if map?(skip)
    write_stderr(
      unlines(
        [
          "prepush: BLUE_PREPUSH_SKIP names #{skip[:refused]}, which is no gate; it takes gate ids from: #{join(map((g) -> g[:id], reject((g) -> g[:weight] == :none, pipeline_table)), ", ")}"
        ]
      )
    )
    exit_with(2)
  end
  started = now_ms
  common = trim(git(%w[rev-parse --path-format=absolute --git-common-dir]))
  store = "#{common}/prepush"
  remote = if count(argv) > 0
    first(argv)
  else
    "origin"
  end
  trunk = "refs/remotes/#{remote}/main"
  base_of = fn(sha, other)
    known = not zero_sha?(other) and
      exec_ok?("git", "cat-file", "-e", "#{other}^{commit}")
    against = if known
      other
    else
      trunk
    end
    m = exec_capture("git", "merge-base", sha, against)
    if status_of(m) == 0
      trim(stdout_of(m))
    end
  end
  updates = if fed == ""
    [{local: trim(git(%w[rev-parse HEAD])), remote: ""}]
  else
    updates_of(fed)
  end
  if updates == []
    write_stderr(
      unlines(["prepush: the push only deletes refs; nothing to check"])
    )
    exit_with(0)
  end
  pairs = map((u) -> [u[:local], base_of(u[:local], u[:remote])], updates)
  blind = any?((p) -> last(p).nil?, pairs)
  paths = distinct(
    flat_map(
      reject((p) -> last(p).nil?, pairs),
      (p) -> lines_of(git(["diff", "--name-only", last(p), first(p)]))
    )
  )
  table = pipeline_table
  chosen = if blind
    {
      ids: map((g) -> g[:id], filter((g) -> g[:weight] != :none, table)),
      reason: "no base on #{trunk} for a pushed commit, so every gate runs"
    }
  else
    selection(paths, table)
  end
  whole = full or chosen[:reason] != ""
  dirty = lines_of(git(%w[status --porcelain --untracked-files=no]))
  head_tree = trim(git(%w[rev-parse HEAD^{tree}]))
  trees = distinct(
    map((p) -> trim(git(["rev-parse", "#{first(p)}^{tree}"])), pairs)
  )
  one_tree = trees == [head_tree]
  key = green_key(
    whole,
    map((p) -> trim(git(["rev-parse", "#{last(p)}^{tree}"])), pairs)
  )
  landing = landing?(updates)
  mode = if full
    "full"
  elsif landing
    "land"
  else
    "light"
  end
  record = "#{store}/green/#{head_tree}"
  kept = if path_exists(record)
    lines_of(read_file(record))
  else
    []
  end
  hit = green_hit(
    records_for(kept, landing),
    full,
    key,
    dirty != [] or not one_tree
  )
  if not hit.nil?
    write_stderr(
      unlines(
        [
          "🟢 prepush: tree #{take_chars(head_tree, 10)} passed the #{first(hit)} gate at #{hit[2]} (#{last(hit)}s); nothing to run"
        ]
      )
    )
    exit_with(0)
  end
  if dirty != []
    write_stderr(
      unlines(
        [
          "⚠️ prepush reads the working tree, and #{to_s(count(dirty))} tracked files differ from HEAD; a green run is not recorded"
        ]
      )
    )
  elsif not one_tree
    write_stderr(
      unlines(
        ["⚠️ prepush reads the working tree, and the push names a commit other than HEAD; a green run is not recorded"]
      )
    )
  end
  root = trim(git(%w[rev-parse --show-toplevel]))
  bin = dir_of(self_exe)
  dirs = map(dir_of, lines_of(git(%w[ls-files *Bluefile.lock])))
  scoped_b = filter((p) -> ends_with?(p, ".b") and path_exists(p), paths)
  scoped_dirs = distinct(
    map(
      (p) -> lock_dir_of(dirs, p),
      filter(
        (p) -> reads?(first(filter((g) -> g[:id] == "locks", table)), p),
        paths
      )
    )
  )
  bfiles = if whole
    lines_of(git(%w[ls-files *.b]))
  else
    scoped_b
  end
  ldirs = if whole
    dirs
  else
    scoped_dirs
  end
  declared = from_entries(
    map(
      fn(g)
        [
          g[:id],
          [
            [
              g[:label],
              if host_bound?(root, g[:check_name])
                () -> mirrored(root, g[:check_name])
              else
                fn()
                  verdict(
                    exec_capture(
                      "#{bin}/blue",
                      "test",
                      "#{root}/#{g[:program]}"
                    )
                  )
                end
              end
            ]
          ]
        ]
      end,
      reject((g) -> g[:program].nil?, table)
    )
  )
  hand = {
    "cargo-fmt" => [
      [
        "cargo fmt",
        () -> verdict(exec_capture("cargo", "fmt", "--all", "--", "--check"))
      ]
    ],
    "blue-fmt" => [
      [
        "blue fmt",
        fn()
          if bfiles == []
            [:green, ""]
          else
            verdict(exec_capture("#{bin}/blue", "fmt", "--check", *bfiles))
          end
        end
      ]
    ],
    "locks" => [
      [
        "Bluefile.lock fresh",
        fn()
          if ldirs == []
            [:green, ""]
          else
            confirm_locks(bin, root, dirs, ldirs)
          end
        end
      ]
    ],
    "retired" => [
      [
        "a retired word ships its fixer",
        fn()
          tested = exec_capture("#{bin}/blue", "test", "#{root}/gen/retired.b")
          if status_of(tested) != 0
            verdict(tested)
          else
            verdict(
              exec_capture(
                "#{bin}/blue",
                "#{root}/gen/retired.b",
                trim(git(["merge-base", trunk, "HEAD"])),
                "HEAD"
              )
            )
          end
        end
      ]
    ],
    "regen" => map(
      (d) -> ["regen #{d}", () -> regen(bin, root, d)],
      filter(regenerates?, dirs)
    ),
    "gen-confirm" => [
      ["Cargo.gen.lock fresh (gen confirm)", () -> gen_confirm]
    ],
    "swept-codes" => [
      [
        "every rule code is swept across the consumers",
        fn()
          verdict(
            exec_capture("#{bin}/blue", "#{root}/gen/consumers.b", "swept")
          )
        end
      ]
    ],
    "heni-finds" => [
      [
        "every mutation of a changed package still finds its text",
        fn()
          scope = if whole
            []
          else
            paths
          end
          verdict(
            exec_capture(
              "#{bin}/blue",
              "#{root}/gen/heni-gate.b",
              "finds",
              *scope
            )
          )
        end
      ]
    ],
    "ledgers" => [
      [
        "the moved-names ledger and the 80-column width corpus",
        () -> gate_build(root, "ledgers")
      ]
    ],
    "census" => [
      [
        "the census holds its ratchets",
        () -> mirrored(root, "namespace-census")
      ]
    ],
    "reuse" => [
      [
        "no definition is copied between scopes",
        () -> verdict(exec_capture("#{bin}/blue", "census", "--reuse", root))
      ]
    ],
    "bench" => [
      [
        "the quick bench workloads hold their cost baseline",
        fn()
          verdict(
            exec_capture(
              "#{bin}/blue",
              "#{root}/bench/bench.b",
              "cost",
              "#{bin}/blue",
              "#{store}/bench",
              "--quick"
            )
          )
        end
      ]
    ],
    "gen-pin" => [["gen is substrate's pin", () -> gen_pin]],
    "consumers" => [
      [
        "every consumer in gen/consumers.json stays green at this blue",
        fn()
          verdict(
            exec_capture("#{bin}/blue", "#{root}/gen/consumers.b", "sweep")
          )
        end
      ]
    ],
    "gen-tie" => [["Cargo.gen.lock tied", () -> gen_tie]],
    "distribution" => [
      [
        "the distribution's ratchets: shapes, names, tiers and ledgers",
        () -> gate_build(root, "distribution")
      ]
    ],
    "test-targets" => [
      [
        "every member's test targets compile alone",
        () -> gate_build(root, "test-targets")
      ]
    ],
    "tests" => [
      [
        "registry_graph, check_corpus, distribution, verb_graph, twins",
        () -> gate_build(root, "tests")
      ]
    ],
    "conformance" => [
      [
        "conformance, with the runs and env checks.conformance declares",
        () -> mirrored(root, "conformance")
      ]
    ]
  }
  covered = from_entries(
    map(
      (g) -> [g[:id], [[g[:label], () -> beside(bin, root, paths, whole)]]],
      reject((g) -> g[:check].nil?, table)
    )
  )
  runners = merge(merge(hand, declared), covered)
  ids = reject(
    (id) -> member?(id, skip),
    planned(chosen[:ids], {full:, landing:}, table)
  )
  gates = flat_map(ids, (id) -> get(runners, id))
  ci = reject((id) -> member?(id, ids) or member?(id, skip), chosen[:ids])
  timings_file = "#{store}/timings"
  timings = if path_exists(timings_file)
    lines_of(read_file(timings_file))
  else
    []
  end
  guess = expected(timings, map(first, gates))
  why = if full
    "BLUE_PREPUSH_FULL=1 runs every gate"
  elsif chosen[:reason] != ""
    chosen[:reason]
  elsif paths == []
    "the push changes no path"
  else
    "#{to_s(count(paths))} changed paths since #{take_chars(last(first(pairs)), 10)}"
  end
  scope = if whole
    ""
  else
    " (#{to_s(count(bfiles))} .b, #{to_s(count(ldirs))} lock dirs)"
  end
  ran = if gates == []
    "no gate"
  else
    "#{join(map(first, gates), ", ")}#{scope}"
  end
  later = if ci == []
    ""
  else
    "; CI runs #{join(ci, ", ")} when it lands (git land)"
  end
  off = if skip == []
    ""
  else
    "; ➖ BLUE_PREPUSH_SKIP turns off #{join(skip, ", ")}"
  end
  took = if guess.nil?
    "no timing yet"
  else
    "about #{to_s(guess)}s by the last runs"
  end
  write_stderr(
    unlines(
      [
        "prepush (#{mode}): #{why}: #{ran}#{later}#{off}; #{took}. BLUE_PREPUSH_FULL=1 runs every gate, BLUE_PREPUSH_OFF=1 none, BLUE_PREPUSH_SKIP=ID,… the gates named"
      ]
    )
  )
  mkdir_p(store)
  total = count(gates)
  results = map(
    fn(p)
      i = first(p)
      g = last(p)
      show_step({state: :running, at: i + 1, of: total, name: first(g)}, {})
      t = now_ms
      f = last(g)
      r = f()
      spent = now_ms - t
      append_file(timings_file, unlines(["#{to_s(spent)} #{first(g)}"]))
      show_step(
        {
          state: get({green: :done, red: :failed, blind: :skipped}, first(r)),
          at: i + 1,
          of: total,
          name: first(g),
          ms: spent
        },
        {}
      )
      if first(r) != :green
        write_stderr(last(r))
      end
      [first(g), first(r)]
    end,
    enumerate(gates)
  )
  red = map(first, filter((r) -> last(r) == :red, results))
  if red == []
    if dirty == [] and one_tree and skip == []
      mkdir_p("#{store}/green")
      append_file(
        record,
        unlines(
          [
            "#{mode} #{key} #{now_rfc3339} #{to_s(round((now_ms - started) / 100) / 10)}"
          ]
        )
      )
    end
    write_stderr(
      unlines(["🟢 prepush: no gate red (#{duration_text(now_ms - started)})"])
    )
  else
    write_stderr(
      unlines(
        [
          "🔴 prepush: #{to_s(count(red))} red: #{join(red, "; ")}. Fix it, or skip once with BLUE_PREPUSH_SKIP=ID git push (one gate) or BLUE_PREPUSH_OFF=1 git push (every gate)"
        ]
      )
    )
    exit_with(1)
  end
end

test "a project's declared tool missing from PATH comes from its toolchain, and a toolchain nix cannot build is red, never blind"
  built = toolchain_step(
    ["tatara-rust-emit"],
    fn()
      [
        ["status", 0],
        ["stdout", unlines(["/nix/store/x-native-toolchain"])],
        ["stderr", ""]
      ]
    end
  )
  assert built == [:path, "/nix/store/x-native-toolchain/bin:"]
  failed = toolchain_step(
    ["tatara-rust-emit"],
    () -> [["status", 1], ["stdout", ""], ["stderr", "no such attribute"]]
  )
  assert first(failed) == :red
  assert contains?(last(failed), "tatara-rust-emit")
  assert contains?(last(failed), "no such attribute")
  assert toolchain_step([], () -> raise(:unused, "never built")) == [:path, ""]
end

test "a .b-only change selects the .b gates and the ledgers, no test target"
  s = selection(%w[bidamas/shuugou/shuugou.b gen/regen.b], gate_table)
  assert s[:reason] == ""
  assert planned(s[:ids], plain_push, gate_table) ==
    %w[blue-fmt locks retired heni-finds ledgers]
  assert not member?("test-targets", s[:ids])
end

test "a landing that touches the runtime or the bench judges the cost ratchet"
  s = selection(["crates/blue-lang-runtime/src/stdlib.rs"], gate_table)
  assert not member?("bench", planned(s[:ids], plain_push, gate_table))
  assert member?(
    "bench",
    planned(s[:ids], {full: false, landing: true}, gate_table)
  )
  b = selection(["bench/cost.baseline"], gate_table)
  assert b[:reason] == ""
  assert member?("bench", b[:ids])
end

test "a landing judges the census and the reuse ratchet before CI does"
  s = selection(["kernel/programs/arith.b"], gate_table)
  assert not member?("census", planned(s[:ids], plain_push, gate_table))
  on_land = planned(s[:ids], {full: false, landing: true}, gate_table)
  assert member?("census", on_land)
  assert member?("reuse", on_land)
  assert not member?("bench", on_land)
  assert skipped("census,reuse", gate_table) == %w[census reuse]
end

test "a landing that changes a doc page regenerates before the push, not in CI"
  s = selection(["docs/COMMANDS.md"], gate_table)
  assert member?("regen", s[:ids])
  assert not member?("regen", planned(s[:ids], plain_push, gate_table))
  assert member?(
    "regen",
    planned(s[:ids], {full: false, landing: true}, gate_table)
  )
end

test "a light green record never covers a landing"
  light = ["light t1 2026-10-24T12:00:00Z 3.2"]
  assert green_hit(records_for(light, false), false, "t1", false) != nil
  assert green_hit(records_for(light, true), false, "t1", false).nil?
  land = ["land t1 2026-10-24T12:00:00Z 95.0"]
  assert green_hit(records_for(land, true), false, "t1", false) != nil
  assert green_hit(records_for(land, false), false, "t1", false) != nil
end

test "only main and a land ref land"
  assert landing?(updates_of("refs/heads/x 1111 refs/heads/land/x 0000"))
  assert landing?(updates_of("refs/heads/x 1111 refs/heads/land/dry-x 0000"))
  assert landing?(updates_of("refs/heads/main 1111 refs/heads/main 0000"))
  assert not landing?(updates_of("refs/heads/x 1111 refs/heads/x 0000"))
  assert not landing?(updates_of("refs/heads/x 1111 refs/heads/landing/x 0000"))
  assert not landing?([])
end

test "a Cargo.lock change selects every gate"
  s = selection(["Cargo.lock"], gate_table)
  assert s[:reason] == "Cargo.lock selects every gate"
  assert planned(s[:ids], plain_push, gate_table) ==
    %w[
      cargo-fmt
      blue-fmt
      locks
      retired
      gen-confirm
      swept-codes
      heni-finds
      ledgers
    ]
  assert count(s[:ids]) == 19
end

test "only prose a code path never reads scopes a landing as prose, and an unknown path fails closed"
  assert land_scope(["docs/COMPOUNDING.md"], gate_table) == "prose"
  assert land_scope(
    %w[docs/COMPOUNDING.md llms-full.txt docs/BOOK.md],
    gate_table
  ) == "prose"
  assert land_scope(["docs/DIAGNOSTICS.md"], gate_table) == "whole"
  assert land_scope(["bidamas/NAMES.md"], gate_table) == "whole"
  assert land_scope(["spec/README.md"], gate_table) == "whole"
  assert land_scope(%w[docs/a.md gen/land.b], gate_table) == "whole"
  assert land_scope(%w[docs/a.md tools/new.toml], gate_table) == "whole"
  assert land_scope(%w[docs/a.md flake.nix], gate_table) == "whole"
  assert land_scope([".github/workflows/land.yml"], gate_table) == "whole"
  assert land_scope([], gate_table) == "whole"
end

test "a check that runs host binaries is built through nix, every other check runs here"
  root = getenv("GEN_ROOT", ".")
  assert host_bound?(root, "abi-conformance")
  assert not host_bound?(root, "land")
  assert not host_bound?("/nonexistent", "abi-conformance")
end

test "the prose gates come from the lock, and the real lock names the gates that read prose"
  gates = prose_gates(
    get(
      json_read(read_file(path_join(getenv("GEN_ROOT", "."), "Bluefile.lock"))),
      "manifest"
    )
  )
  assert every?(
    (g) -> member?(g, gates),
    %w[
      docs
      markdown-laws
      docs-receipt
      generated-book-fresh
      generated-llms-full-fresh
      generated-readme-fresh
      bidama-catalog-fresh
    ]
  )
  assert not member?("conformance", gates)
end

test "the gates CI runs first on a land are the prose gates and the census ratchets, and no cargo leg"
  root = getenv("GEN_ROOT", ".")
  gates = first_gates(
    json_read(read_file(path_join(root, "Bluefile.lock")))["manifest"]
  )
  assert every?(
    (g) -> member?(g, gates),
    %w[docs reuse-ratchet namespace-census]
  )
  assert not member?("cargo-test", gates)
end

test "a hook's remote is no scope verb, so a push stays a push"
  assert scope_verb(%w[origin git@github.com:pleme-io/blue.git]).nil?
  assert scope_verb([]).nil?
  assert scope_verb(%w[--scope a b]) == :scope
end

test "an unknown path selects every gate"
  s = selection(%w[bidamas/retsu/retsu.b tools/new.toml], gate_table)
  assert s[:reason] == "no gate names tools/new.toml, so every gate runs"
  assert count(s[:ids]) == 19
end

test "a Rust change selects cargo fmt, the swept codes and the heavy gates"
  s = selection(["crates/blue-lang-fmt/src/lib.rs"], gate_table)
  assert planned(s[:ids], plain_push, gate_table) ==
    %w[cargo-fmt swept-codes ledgers]
  assert member?("tests", s[:ids])
end

test "a ledger or a .b change runs the ledgers gate before the push"
  n = selection(["bidamas/NAMES.md"], gate_table)
  assert n[:reason] == ""
  assert member?("ledgers", planned(n[:ids], plain_push, gate_table))
  b = selection(["gen/land.b"], gate_table)
  assert member?("ledgers", planned(b[:ids], plain_push, gate_table))
  f = selection(["crates/blue-lang-fmt/src/lib.rs"], gate_table)
  assert member?("ledgers", planned(f[:ids], plain_push, gate_table))
  assert not member?("ledgers", selection(["README.md"], gate_table)[:ids])
  assert skipped("ledgers", gate_table) == ["ledgers"]
end

test "a manifest change runs gen confirm before the push, not only in CI"
  s = selection(["crates/blue-lang-lsp/Cargo.toml"], gate_table)
  assert s[:reason] == ""
  assert planned(s[:ids], plain_push, gate_table) ==
    %w[cargo-fmt gen-confirm swept-codes]
  assert member?("gen-tie", s[:ids])
end

test "a new rule code is judged before the push, by the swept record alone"
  s = selection(["crates/blue-lang-check/src/lib.rs"], gate_table)
  assert member?("swept-codes", planned(s[:ids], plain_push, gate_table))
  c = selection(["gen/consumers.json"], gate_table)
  assert planned(c[:ids], plain_push, gate_table) == ["swept-codes"]
end

test "a rewrite of a bidama checks its mutations still find their text before the push"
  s = selection(["bidamas/toride/toride.b"], gate_table)
  assert member?("heni-finds", planned(s[:ids], plain_push, gate_table))
  m = selection(["bidamas/heni/mutations/ukai.json"], gate_table)
  assert member?("heni-finds", planned(m[:ids], plain_push, gate_table))
  assert not member?(
    "heni-finds",
    selection(["crates/blue-lang-fmt/src/lib.rs"], gate_table)[:ids]
  )
  assert skipped("heni-finds", gate_table) == ["heni-finds"]
end

test "BLUE_PREPUSH_SKIP turns off the gates it names and refuses an id that is no gate"
  assert skipped(nil, gate_table) == []
  assert skipped("", gate_table) == []
  assert skipped("gen-confirm", gate_table) == ["gen-confirm"]
  assert skipped(" swept-codes ,gen-confirm,swept-codes", gate_table) ==
    %w[swept-codes gen-confirm]
  assert skipped("gen-confirm,nope", gate_table) == {refused: "nope"}
  assert skipped("prose", gate_table) == {refused: "prose"}
end

test "a recorded green tree skips a push with the same base"
  rs = ["light t1 2026-10-24T12:00:00Z 3.2"]
  assert green_hit(rs, false, "t1", false) ==
    %w[light t1 2026-10-24T12:00:00Z 3.2]
  assert green_hit(rs, false, "t2", false).nil?
  assert green_hit(["full * 2026-10-24T12:00:00Z 400.0"], false, "t2", false) !=
    nil
end

test "a dirty tree never skips"
  assert green_hit(["full * 2026-10-24T12:00:00Z 400.0"], true, "*", true).nil?
  assert green_hit(
    ["light t1 2026-10-24T12:00:00Z 3.2"],
    false,
    "t1",
    true
  ).nil?
end

test "a land builds no gate whose check sits in the assurance tier while it is off, and builds it again once the tier is on"
  gates = first_gates(locked_manifest)
  assert member?("docs-receipt", gates)
  off = off_tier_of({"enable" => false, "checks" => ["docs-receipt"]})
  assert not member?("docs-receipt", difference(gates, off))
  assert count(difference(gates, off)) == count(gates) - 1
  on = off_tier_of({"enable" => true, "checks" => ["docs-receipt"]})
  assert difference(gates, on) == gates
  assert tier_output("test-beside", ["test-beside"]) == "assurance"
  assert tier_output("test-beside", on) == "checks"
end

test "the Bluefile's push rows are pre-push gates, and no row of another stage is"
  ids = map((g) -> g[:id], declared_gates(locked_checks))
  assert member?("check-prepush", ids)
  assert member?("check-merge-driver", ids)
  assert not member?("check-docs", ids)
  assert member?(
    "check-merge-driver",
    selection(["gen/merge.b"], pipeline_table)[:ids]
  )
end

test "a landing that changes a bidama judges the distribution's ratchets before CI does"
  s = selection(["bidamas/ukai/ukai.b"], gate_table)
  assert not member?("distribution", planned(s[:ids], plain_push, gate_table))
  assert member?(
    "distribution",
    planned(s[:ids], {full: false, landing: true}, gate_table)
  )
  assert member?(
    "distribution",
    selection(["crates/blue-lang-check/src/shape.rs"], gate_table)[:ids]
  )
  assert not member?(
    "distribution",
    selection(["gen/land.b"], gate_table)[:ids]
  )
end

test "the Bluefile's coverage declaration is the land's coverage gate, and gate_table holds no copy of it"
  declared = coverage_gates(locked_manifest)
  assert map((g) -> g[:id], declared) == ["test-beside"]
  assert first(declared)[:check] == "test-beside"
  assert not member?("test-beside", map((g) -> g[:id], gate_table))
  s = selection(["bidamas/hon/hon.b"], pipeline_table)
  assert member?(
    "test-beside",
    planned(s[:ids], {full: false, landing: true}, pipeline_table)
  )
  assert not member?(
    "test-beside",
    planned(s[:ids], plain_push, pipeline_table)
  )
end

test "a scoped coverage run lays out the outputs of the sandbox checks as checks.test-beside does"
  dir = fresh_dir("beside-runs")
  outs = map(
    fn(n)
      o = path_join(dir, "#{n}")
      write_file(o, "{\"covered\": 1}")
      o
    end,
    %w[
      7lp5pj0hplwq8k6l07sh62nvlmydkjh8-bidama-test-kakehashi
      0000000000000000000000000000000a-bidama-test-kakehashi-souji
    ]
  )
  runs = path_join(dir, "runs")
  assert beside_runs(runs, outs, ["kakehashi"]) ==
    %w[bidama-test-kakehashi bidama-test-kakehashi-souji]
  assert map(path_basename, ls(path_join(runs, "kakehashi"))) ==
    %w[bidama-test-kakehashi bidama-test-kakehashi-souji]
end

test "the host gates hold at 19 and only fall: a gate leaves gate_table when a Bluefile check row with stage push runs it"
  assert count(reject((g) -> g[:weight] == :none, gate_table)) == 19
end

@doc """
source_fixture_tree: A copy of the repository's locks, for the tests.
"""
def source_fixture_tree()
  from = getenv("GEN_ROOT", ".")
  tree = path_join(temp_dir("locks"), "tree")
  map(
    fn(d)
      mkdir_p(path_join(tree, path_dirname(d)))
      exec_capture("cp", "-RL", path_join(from, d), path_join(tree, d))
    end,
    %w[nix/source-fixture nix/project-fixture/bidamas nix/bidama-root-fixture]
  )
  exec_capture("chmod", "-R", "u+w", tree)
  absent_pins(path_join(tree, "nix/source-fixture/Bluefile.lock"))
  tree
end

@doc """
absent_pins: Makes a lock point at sources that are not there.
"""
def absent_pins(lock_path)
  lock = json_read(read_file(lock_path))
  srcs = lock["sources"]
  gone = from_entries([%w[storePath /nix/store/absent-source-fixture]])
  moved = from_entries(map((k) -> [k, merge(get(srcs, k), gone)], keys(srcs)))
  write_file(
    lock_path,
    json_write(merge(lock, from_entries([["sources", moved]])))
  )
end

test "the locks gate judges a source fixture's package with the roots its project sources, green when fresh and red when its lock is stale"
  needs_blue(self_exe)
  tree = source_fixture_tree
  bin = dir_of(self_exe)
  dirs = %w[nix/source-fixture nix/source-fixture/bidamas/kakeru]
  kakeru = path_join(tree, "nix/source-fixture/bidamas/kakeru")
  unrooted = exec_with_env(
    [["BLUE_PATH", ""], %w[BLUE_RESTORE off]],
    "#{bin}/blue",
    "bluefile",
    "--confirm",
    path_join(kakeru, "Bluefile")
  )
  assert first(verdict(unrooted)) == :red
  assert confirm_locks(bin, tree, dirs, dirs) == [:green, ""]
  write_program(
    path_join(kakeru, "kakeru.b"),
    unlines(
      [
        "use(\"fixture\", [:double])",
        "",
        "def quadruple(n)",
        "  double(double(n))",
        "end"
      ]
    )
  )
  stale = confirm_locks(bin, tree, dirs, dirs)
  assert first(stale) == :red
  assert contains?(last(stale), "kakeru")
  assert contains?(last(stale), "stale")
  assert contains?(last(stale), "needs")
end
