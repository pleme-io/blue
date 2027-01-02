@moduledoc """
split: blue's bidamas leave this repository, each for one of its own, `pleme-io/bidama-<name>`, and every move takes the same steps.

`blue run gen/split.b` writes the plan, `docs/SPLIT.md` (`generate("split-plan", …)` in the Bluefile): every bidama with its size, what it needs, what needs it, whether blue's own programs reach it, and the batch it moves in. Leaves move first: a bidama moves in the batch after the last of its dependents. The steps are subcommands:

- `consumers NAME ROOT`: every file under ROOT, blue's checkouts aside, that writes `use("NAME"`.
- `declare NAME ARCH FORGE`: the repository's `org.yaml` row and leaf record in the pangea-architectures checkout ARCH, and its `defrepo` in the repo-forge checkout FORGE, from the bidama's NAMES.md row.
- `extract NAME DEST FORGE_BIN [SCRUB]`: this repository cloned to DEST and filtered to the bidama's history by git filter-repo, its sidecars (heni mutations and their baseline rows, test-beside debt, NAMES.md rows) written beside it, and the `bidama-repo` archetype rendered by repo-forge. SCRUB, a git filter-repo `--replace-message` file kept outside every public repository, rewrites what the carried commit messages say before the history goes public (the public-name gate, `mekakushi scan`, runs over the tree and the messages).
- `retire NAME`: this repository's side: the directory and its sidecars (its heni mutation files and baseline rows, its levels' too) go, zenbu keeps it, the root Bluefile pins the new repository as a `source`, so `use("NAME")` resolves through that pin, and zenbu and the root are locked and every generated file regenerated, so the checkout is whole when it returns.

Each verb edits the git checkout the run starts in, never GEN_ROOT, so no `BLUE_INPUTS` is needed.

    repo_of("henkan") #=> "bidama-henkan"
"""

use("bunsho", [:parse])
use("gurafu", [:reach])
use("kazu", [:max])
use("kueri", [:quote_str])
use("moji", %i[after_first before_first strip_prefix take_chars trim])

use(
  "retsu",
  %i[concat_lists find_first first flat_map is_empty last reject rest]
)

use("shisutemu", %i[read_or status_of stderr_of stdout_of])
use("tesuto", [:raises?])

@doc """
FACADE: The package that only gathers the others.
"""
FACADE = "zenbu"

@doc """
CORE_DIRS: The directories of blue itself.
"""
CORE_DIRS = %w[abi bench crates eval examples gen kernel native nix rules spec]

@doc """
repo_of: the repository a bidama moves to.

    repo_of("seimei") #=> "bidama-seimei"
"""
def repo_of(name)
  "bidama-#{name}"
end

@doc """
url_of: the flake reference a consumer's `source` names.

    url_of("seimei") #=> "github:pleme-io/bidama-seimei"
"""
def url_of(name)
  "github:pleme-io/#{repo_of(name)}"
end

@doc """
source_row: the Bluefile row that pins a moved bidama's repository.

    source_row("nezame") #=> "source(\"bidama-nezame\", \"github:pleme-io/bidama-nezame\", \"bidamas\")"
"""
def source_row(name)
  "source(\"#{repo_of(name)}\", \"#{url_of(name)}\", \"bidamas\")"
end

@doc """
needs_of: the names a package's Bluefile.lock says it needs.

    needs_of("{\"manifest\": {\"needs\": {\"moji\": \"^0.1.0\", \"retsu\": \"^0.1.0\"}}}") #=> ["moji", "retsu"]
    needs_of("{\"manifest\": {\"needs\": {}}}") #=> []
"""
def needs_of(lock_text)
  pairs = json_get(json_get(json_parse(lock_text), :manifest), :needs)
  if count(pairs) == 0
    []
  else
    sort_keyed((n) -> n, map((p) -> p[0], pairs))
  end
end

@doc """
tier_of: the tier a Bluefile declares, or nil.

    tier_of(unlines(["package(\"kazu\", \"0.1.0\")", "tier(:foundation)"])) #=> "foundation"
    tier_of("package(\"x\", \"0.1.0\")") #=> nil
"""
def tier_of(bluefile_text)
  row = find_first(
    (l) -> starts_with?(l, "tier(:"),
    split(bluefile_text, line_break)
  )
  if row.nil?
    nil
  else
    before_first(strip_prefix(row, "tier(:"), ")")
  end
end

@doc """
uses_in: every package a source text names in a `use("…")`, written plainly or escaped inside a Rust string.

    uses_in("use(\"moji\", [:trim])\nuse(\"retsu\")") #=> ["moji", "retsu"]
"""
def uses_in(text)
  plain = map((r) -> before_first(r, "\""), rest(split(text, "use(\"")))
  escaped = map((r) -> before_first(r, "\\\""), rest(split(text, "use(\\\"")))
  distinct(
    reject((n) -> n == "" or contains?(n, " "), concat_lists(plain, escaped))
  )
end

@doc """
package_dirs: the package names under a bidamas root: every `<root>/<name>/Bluefile.lock`, sorted.
"""
def package_dirs(root)
  locks = filter(
    fn(p)
      rel = strip_prefix(p, "#{root}/")
      ends_with?(rel, "/Bluefile.lock") and count(split(rel, "/")) == 2
    end,
    walk_dir(root)
  )
  sort_keyed(
    (n) -> n,
    map((p) -> first(split(strip_prefix(p, "#{root}/"), "/")), locks)
  )
end

@doc """
lines_in: How many lines of blue a directory has.
"""
def lines_in(dir)
  files = filter((p) -> ends_with?(p, ".b"), walk_dir(dir))
  reduce((acc, f) -> acc + count(split(read_file(f), line_break)), 0, files)
end

@doc """
graph: one row per bidama under root: its name, needs, tier and lines of blue.
"""
def graph(root)
  map(
    fn(n)
      dir = path_join(root, n)
      {
        name: n,
        needs: needs_of(read_file(path_join(dir, "Bluefile.lock"))),
        tier: tier_of(read_file(path_join(dir, "Bluefile"))),
        lines: lines_in(dir)
      }
    end,
    package_dirs(root)
  )
end

@doc """
dependents: the bidamas that need `name`, the facade aside.

    dependents([{name: "a", needs: ["b"]}, {name: "zenbu", needs: ["b"]}, {name: "b", needs: []}], "b") #=> ["a"]
"""
def dependents(g, name)
  map(
    (r) -> r.name,
    filter((r) -> r.name != FACADE and member?(name, r.needs), g)
  )
end

@doc """
closure: the names reached from `seeds` through `needs`, the seeds included.

    closure([{name: "a", needs: ["b"]}, {name: "b", needs: ["c"]}, {name: "c", needs: []}, {name: "d", needs: []}], ["a"]) #=> ["a", "b", "c"]
"""
def closure(g, seeds)
  needs = (name) -> flat_map(filter((r) -> r.name == name, g), (r) -> r.needs)
  sort_keyed((n) -> n, reach(seeds, needs))
end

@doc """
batches: the batch each bidama moves in, as [name, batch] pairs: batch 1 holds the leaves (nothing needs them), and a bidama moves in the batch after the last of its dependents. The facade moves last, after every other.

    batches([{name: "a", needs: ["b"]}, {name: "b", needs: ["c"]}, {name: "c", needs: []}, {name: "x", needs: ["c"]}]) #=> [["a", 1], ["x", 1], ["b", 2], ["c", 3]]
"""
def batches(g)
  others = filter((r) -> r.name != FACADE, g)
  placed = place(others, [], 1)
  last_batch = reduce((m, p) -> max(m, p[1]), 0, placed)
  if count(others) == count(g)
    placed
  else
    concat_lists(placed, [[FACADE, last_batch + 1]])
  end
end

@doc """
place: The packages in the order they can leave.
"""
def place(g, placed, k)
  done = map((p) -> p[0], placed)
  open = filter((r) -> not member?(r.name, done), g)
  if is_empty(open)
    placed
  else
    ready = filter(
      (r) -> not any?((d) -> not member?(d, done), dependents(g, r.name)),
      open
    )
    if is_empty(ready)
      raise(
        :cycle,
        "the needs among #{join(map((r) -> r.name, open), ", ")} form a cycle"
      )
    end
    place(
      g,
      concat_lists(
        placed,
        map((r) -> [r.name, k], sort_keyed((r) -> r.name, ready))
      ),
      k + 1
    )
  end
end

@doc """
core_uses: The packages that blue itself uses.
"""
def core_uses(repo)
  files = flat_map(
    filter((d) -> is_dir?(path_join(repo, d)), CORE_DIRS),
    fn(d)
      filter(
        fn(p)
          (ends_with?(p, ".b") or ends_with?(p, ".rs")) and
            not contains?(p, "/target/") and
            not contains?(p, "/bidamas/")
        end,
        walk_dir(path_join(repo, d))
      )
    end
  )
  distinct(flat_map(files, (f) -> uses_in(read_file(f))))
end

@doc """
plan_rows: one row per bidama: name, lines, tier, needs, dependents, whether blue's own programs reach it, its batch and its repository.
"""
def plan_rows(g, reached)
  bs = batches(g)
  sort_keyed(
    (r) -> r.batch,
    map(
      fn(r)
        {
          name: r.name,
          lines: r.lines,
          tier: if r.tier.nil?
            "-"
          else
            r.tier
          end,
          needs: r.needs,
          dependents: dependents(g, r.name),
          reached: member?(r.name, reached),
          batch: find_first((p) -> p[0] == r.name, bs)[1]
        }
      end,
      g
    )
  )
end

@doc """
cell: Words in a table, or a dash.
"""
def cell(xs)
  if is_empty(xs)
    "-"
  else
    join(xs, " ")
  end
end

@doc """
render_plan: the plan as markdown: the counts, then one table row per bidama.

    contains?(render_plan([{name: "a", lines: 3, tier: "-", needs: [], dependents: [], reached: false, batch: 1}]), "| `a` | - | - | - | no | 1 | `pleme-io/bidama-a` |") #=> true
"""
def render_plan(rows)
  reached = filter((r) -> r.reached, rows)
  last_batch = reduce((m, r) -> max(m, r.batch), 0, rows)
  per_batch = map(
    fn(k)
      in_k = filter((r) -> r.batch == k, rows)
      "| #{to_s(k)} | #{to_s(count(in_k))} |"
    end,
    range(1, last_batch + 1)
  )
  unlines(
    concat_lists(
      [
        "---",
        "kind: reference",
        "summary: every bidama still in blue, what it needs and what needs it, whether blue's own programs reach it, and the batch it moves to its own repository in (generated)",
        "---",
        "",
        "# The bidama split",
        "",
        "Every bidama leaves this repository for one of its own, `pleme-io/bidama-<name>`, and blue keeps none (`theory/roadmap`, track S). No two bidamas share a repository: none changes with another often enough to earn it (the largest co-change Jaccard over the 647 commits since 2026-08-01 is 0.14; `theory/roadmap/ledger/ledger.b`, unit S.C0). A bidama blue's own programs reach moves like any other, and blue's root Bluefile pins it as a `source`.",
        "",
        "#{to_s(count(rows))} bidamas; #{to_s(count(reached))} reached by blue's own programs, pinned by blue's lock after they move. Leaves move first: batch 1 holds what nothing needs, and each bidama moves in the batch after its last dependent. The steps: `blue run gen/split.b -- consumers|declare|extract|retire NAME …`.",
        "",
        "| batch | bidamas |",
        "|---|---|"
      ],
      concat_lists(
        per_batch,
        concat_lists(
          [
            "",
            "| bidama | tier | needs | needed by | blue reaches it | batch | repository |",
            "|---|---|---|---|---|---|---|"
          ],
          map(
            fn(r)
              reach = if r.reached
                "yes"
              else
                "no"
              end
              "| `#{r.name}` | #{r.tier} | #{cell(r.needs)} | #{cell(r.dependents)} | #{reach} | #{to_s(r.batch)} | `pleme-io/#{repo_of(r.name)}` |"
            end,
            rows
          )
        )
      )
    )
  )
end

@doc """
plan: The plan of the split as a page.
"""
def plan(repo)
  g = graph(path_join(repo, "bidamas"))
  names = map((r) -> r.name, g)
  seeds = filter((n) -> member?(n, names) and n != FACADE, core_uses(repo))
  render_plan(plan_rows(g, closure(g, seeds)))
end

@doc """
names_rows: the rows of a NAMES.md that name `name` in their first cell, each under the heading and header of the last table before it with as many columns (rows appended below a later section still belong to their table).

    names_rows(unlines(["## A", "", "| name | k |", "|---|---|", "| `x` | 1 |", "| `y` | 2 |", "", "## B", "| `x` | 3 |"]), "x") #=> [{heading: "## A", header: ["| name | k |", "|---|---|"], rows: ["| `x` | 1 |", "| `x` | 3 |"]}]
"""
def names_rows(text, name)
  ls = split(text, line_break)
  hits = filter(
    (i) -> starts_with?(ls[i], "| `#{name}` |"),
    range(0, count(ls))
  )
  seps = filter((i) -> starts_with?(ls[i], "|---"), range(1, count(ls)))
  owner = fn(i)
    last(
      concat_lists(
        [nil],
        filter((s) -> s < i and columns(ls[s]) == columns(ls[i]), seps)
      )
    )
  end
  owned = map((i) -> [owner(i), i], hits)
  flat_map(
    distinct(map((p) -> p[0], owned)),
    fn(s)
      rows = map((p) -> ls[p[1]], filter((p) -> p[0] == s, owned))
      if s.nil?
        [{heading: "## Rows", header: [], rows:}]
      else
        heading = last(
          concat_lists(
            ["## Rows"],
            filter((l) -> starts_with?(l, "#"), take(s, ls))
          )
        )
        [{heading:, header: [ls[s - 1], ls[s]], rows:}]
      end
    end
  )
end

@doc """
columns: how many cells a markdown table line holds.

    columns("| a | b |") #=> 2
    columns("|---|---|---|") #=> 3
"""
def columns(line)
  count(split(line, "|")) - 2
end

@doc """
without_lines: the text with every line `drop?` holds for removed.

    without_lines(unlines(["a", "b", "c"]), (l) -> l == "b") #=> unlines(["a", "c"])
"""
def without_lines(text, gone)
  kept = reject(gone, split(text, line_break))
  if ends_with?(text, line_break)
    join(kept, line_break)
  else
    join(kept, line_break)
  end
end

@doc """
heni_rows: a heni baseline's rows for one package.

    heni_rows(unlines(["# n", "heni-caught: a 2", "heni-total: a 2", "heni-caught: ab 1"]), "a") #=> ["heni-caught: a 2", "heni-total: a 2"]
"""
def heni_rows(text, name)
  filter((l) -> heni_row?(l, name), split(text, line_break))
end

@doc """
TOOL_SIGNS: The signs in a text that a tool is needed.
"""
TOOL_SIGNS = [
  ["git", ["\"git\"", "gitto"]],
  ["duckdb", %w[duckdb kueri]],
  ["openssh", ["\"ssh\""]],
  ["curl", ["\"curl\""]],
  ["llvmPackages.llvm", ["llvm-mc"]]
]

@doc """
tools_for: the `tool(...)` rows of blue's root Bluefile a package's tests need, read from its source: a tool it runs by name, or the bidama that runs it for it (gitto runs git, kueri's end-to-end tests run duckdb).

    tools_for("use(\"gitto\")") #=> ["git"]
    tools_for("x = 1") #=> []
"""
def tools_for(source)
  map(
    (t) -> t[0],
    filter((t) -> any?((sign) -> contains?(source, sign), t[1]), TOOL_SIGNS)
  )
end

@doc """
with_tools: a Bluefile with a `tool` row for each tool, after its `packages` row.

    with_tools(unlines(["packages(\"bidamas\")", "x"]), ["git"]) #=> unlines(["packages(\"bidamas\")", "tool(\"git\")", "x"])
"""
def with_tools(text, tools)
  rows = map((t) -> "tool(\"#{t}\")", tools)
  join(
    flat_map(
      split(text, line_break),
      fn(l)
        if l == "packages(\"bidamas\")"
          concat_lists([l], rows)
        else
          [l]
        end
      end
    ),
    line_break
  )
end

@doc """
heni_check?: the Bluefile row that runs heni, which a bidama with no mutations does not carry.

    heni_check?("check(\"heni-mutations\", \"gen/heni-gate.b\", %w[bidamas heni])") #=> true
    heni_check?("packages(\"bidamas\")") #=> false
"""
def heni_check?(line)
  starts_with?(line, "check(\"heni-mutations\"")
end

@doc """
heni_row?: Whether a recorded row is about a package's mutants.
"""
def heni_row?(line, name)
  any?(
    (p) -> starts_with?(line, p),
    [
      "heni-caught: #{name} ",
      "heni-total: #{name} ",
      "heni-caught: #{name}/",
      "heni-total: #{name}/"
    ]
  )
end

@doc """
mutation_paths: The heni mutation specs blue holds for a bidama, as `[path in blue, path in the bidama's repository]` pairs: the package's own file and the directory of its levels' files, each only when it exists.

    mutation_paths("/nonexistent", "kazu") #=> []
"""
def mutation_paths(blue_root, name)
  at = (p) -> path_exists(path_join(blue_root, p))
  filter(
    (pair) -> at(first(pair)),
    [
      ["bidamas/heni/mutations/#{name}.json", "heni/mutations/#{name}.json"],
      ["bidamas/heni/mutations/#{name}/", "heni/mutations/#{name}/"]
    ]
  )
end

@doc """
debt_rows: the test-beside debt blue records for one package, as rows: its untaken arms as they stand, and its untested definitions with every definition blue waives for it counted in, since a waiver names one definition no test reaches.

    debt_rows("      \"unbranched: a 1\",\n      \"unbranched: ab 2\"", "a") #=> ["unbranched: a 1"]
    debt_rows("      \"untested: a 2\",\n    waive(\n      \"a::main\",", "a") #=> ["untested: a 3"]
"""
def debt_rows(text, name)
  ls = map(trim, split(text, line_break))
  rows = map(
    (l) -> before_first(after_first(l, "\""), "\""),
    filter((l) -> debt_row?(l, name), ls)
  )
  untested_row = find_first((r) -> starts_with?(r, "untested: "), rows)
  recorded = if untested_row.nil?
    0
  else
    to_int(last(split(untested_row, " ")))
  end
  waived = count(filter((l) -> starts_with?(l, "\"#{name}::"), ls))
  untested = recorded + waived
  concat_lists(
    filter((r) -> starts_with?(r, "unbranched: "), rows),
    if untested > 0
      ["untested: #{name} #{to_s(untested)}"]
    else
      []
    end
  )
end

@doc """
debt_row?: Whether a recorded row is about a package's debt.
"""
def debt_row?(line, name)
  starts_with?(trim(line), "\"unbranched: #{name} ") or
    starts_with?(trim(line), "\"untested: #{name} ")
end

@doc """
org_row: the repository's `org.yaml` entry, public, in the shape of every bidama repository's.

    contains?(org_row("henkan", "d"), "- name: bidama-henkan\n  description: 'd'\n  visibility: public\n") #=> true
"""
def org_row(name, description)
  unlines(
    [
      "- name: #{repo_of(name)}",
      "  description: #{quote_str(description)}",
      "  visibility: public",
      "  exposure:",
      "    class: oss",
      "  license: MIT",
      "  topics:",
      "  - blue",
      "  - bidama",
      "  - pleme-io",
      "  branch_protection: none",
      "  delete_branch_on_merge: true",
      "  allow_squash_merge: true",
      "  allow_merge_commit: false",
      "  allow_rebase_merge: true",
      "  has_issues: true",
      "  has_discussions: false",
      "  has_wiki: false",
      "  has_projects: false",
      "  has_downloads: false",
      "  archived: false",
      "  is_template: false",
      "  enforce_compliance: false",
      "  standard_labels: true",
      "  actions_secrets: []",
      "  actions_variables: []",
      "  environments: []"
    ]
  )
end

@doc """
with_org_row: org.yaml with the row added after the last bidama repository's entry; refused when the repository is declared already.

    contains?(with_org_row(unlines(["- name: bidama-a", "  x: 1", "- name: other", "  x: 2"]), "b", "d"), "  x: 1\n- name: bidama-b\n") #=> true
"""
def with_org_row(text, name, description)
  ls = split(text, line_break)
  if member?("- name: #{repo_of(name)}", ls)
    raise(:declared, "org.yaml declares #{repo_of(name)} already")
  end
  starts = filter(
    (i) -> starts_with?(ls[i], "- name: bidama-"),
    range(0, count(ls))
  )
  if is_empty(starts)
    raise(
      :no_anchor,
      "org.yaml holds no bidama repository to add #{repo_of(name)} after"
    )
  end
  after = find_first(
    (i) -> starts_with?(ls[i], "- name: "),
    range(last(starts) + 1, count(ls))
  )
  at = if after.nil?
    count(ls)
  else
    after
  end
  row = split(trim(org_row(name, description), {side: :end}), line_break)
  join(concat_lists(concat_lists(take(at, ls), row), drop(at, ls)), line_break)
end

@doc """
json_text: A text as JSON.
"""
def json_text(s)
  json_stringify(s)
end

@doc """
leaf_record: the leaf record of a public bidama repository, as the JSON text of leaves-records.json's `repos` entries.

    contains?(leaf_record("henkan", "d"), "\"slug\": \"bidama_henkan\"") #=> true
"""
def leaf_record(name, description)
  fields = [
    %w[actions_disabled false],
    %w[actions_enabled true],
    %w[archived false],
    %w[bp_enforce_admins false],
    %w[bp_strict false],
    ["ci_shim_content", ""],
    ["ci_shim_path", ""],
    ["ci_shim_slug", ""],
    %w[default_branch main],
    %w[delete_branch_on_merge true],
    ["description", description],
    %w[exists_on_github false],
    %w[has_branch_protection false],
    %w[has_ci_shim false],
    %w[has_issues true],
    ["live_visibility", ""],
    ["name", repo_of(name)],
    ["renamed_from", ""],
    ["slug", replace(repo_of(name), "-", "_")],
    %w[standard_labels true],
    %w[visibility public],
    ["topics", "blue,bidama,pleme-io"]
  ]
  body = join(
    map((f) -> "      #{json_text(f[0])}: #{json_text(f[1])}", fields),
    ",#{line_break}"
  )
  "    {#{line_break}#{body}#{line_break}    }"
end

@doc """
with_leaf: leaves-records.json with the record appended to `repos` and `repo_count` one higher; refused when the repository has a record already.

    contains?(with_leaf("{\n  \"repo_count\": \"1\",\n  \"repos\": [\n    {\n      \"name\": \"a\"\n    }\n  ]\n}\n", "b", "d"), "\"repo_count\": \"2\"") #=> true
"""
def with_leaf(text, name, description)
  if contains?(text, "\"name\": #{json_text(repo_of(name))}")
    raise(:declared, "leaves-records.json holds #{repo_of(name)} already")
  end
  tail = "#{line_break}    }#{line_break}  ]#{line_break}}"
  if not contains?(text, tail)
    raise(
      :no_anchor,
      "leaves-records.json does not end its repos list as expected"
    )
  end
  was = before_first(after_first(text, "\"repo_count\": \""), "\"")
  bumped = replace(
    text,
    "\"repo_count\": \"#{was}\"",
    "\"repo_count\": \"#{to_s(to_int(was) + 1)}\""
  )
  head = before_last_text(bumped, tail)
  rest_text = after_last_text(bumped, tail)
  "#{head}#{line_break}    },#{line_break}#{leaf_record(name, description)}#{line_break}  ]#{line_break}}#{rest_text}"
end

@doc """
before_last_text: A text up to the last mark.
"""
def before_last_text(s, sep)
  parts = split(s, sep)
  join(take(count(parts) - 1, parts), sep)
end

@doc """
after_last_text: A text after the last mark.
"""
def after_last_text(s, sep)
  last(split(s, sep))
end

@doc """
defrepo_row: the repo-forge catalogue entry.

    defrepo_row("henkan", "d") #=> "(defrepo bidama-henkan\n  :description \"d\"\n  :kind :bidama-repo\n  :visibility :public)\n"
"""
def defrepo_row(name, description)
  unlines(
    [
      "(defrepo #{repo_of(name)}",
      "  :description #{json_text(description)}",
      "  :kind :bidama-repo",
      "  :visibility :public)"
    ]
  )
end

@doc """
description_of: the repository's one-line description from the bidama's NAMES.md ledger row: name, kanji and the gloss up to its first colon, at most 300 characters.

    description_of("| `henkan` | 変換 | conversion — passes: each a rewrite | 2026-11-01 | KEEP | n |", "henkan") #=> "henkan (変換): a blue bidama: conversion — passes"
"""
def description_of(row, name)
  cells = map(trim, split(row, " | "))
  text = "#{name} (#{cells[1]}): a blue bidama: #{before_first(cells[2], ": ")}"
  if length(text) > 300
    "#{take_chars(text, 297)}..."
  else
    text
  end
end

@doc """
ledger_row: What the ledger of names says of a package.
"""
def ledger_row(blue_root, name)
  tables = names_rows(read_file(path_join(blue_root, "bidamas/NAMES.md")), name)
  rows = flat_map(
    tables,
    (t) -> filter((r) -> count(split(r, " | ")) >= 6, t.rows)
  )
  found = find_first((_r) -> true, rows)
  if found.nil?
    raise(:unnamed, "bidamas/NAMES.md holds no ledger row for #{name}")
  end
  found
end

@doc """
must: What a command printed. It raises when the command failed.
"""
def must(cap, what)
  if status_of(cap) != 0
    raise(:failed, "#{what}: #{trim(stderr_of(cap))}")
  end
  stdout_of(cap)
end

@doc """
declare: Declares a package's new repository.
"""
def declare(blue_root, name, arch, forge)
  description = description_of(ledger_row(blue_root, name), name)
  ws = path_join(arch, "workspaces/pleme-io-opensource")
  org = path_join(ws, "org.yaml")
  leaves = path_join(ws, "leaves-records.json")
  repos = path_join(forge, "repos.lisp")
  write_file(org, with_org_row(read_file(org), name, description))
  write_file(leaves, with_leaf(read_file(leaves), name, description))
  write_file(
    repos,
    "#{read_file(repos)}#{line_break}#{defrepo_row(name, description)}"
  )
  write_stdout(
    unlines(
      [
        "declared #{repo_of(name)}: #{description}",
        "next: nix run .#render-leaves in #{arch}, commit and push both checkouts, then bump pangea-architectures and pangea-architectures-src in pleme-io/nix"
      ]
    )
  )
end

@doc """
extract: Makes that repository, with the package's history.
"""
def extract(blue_root, name, dest, forge_bin, scrub)
  if is_dir?(dest)
    raise(:exists, "#{dest} exists; extract writes a fresh clone")
  end
  pkg = "bidamas/#{name}/"
  moves = mutation_paths(blue_root, name)
  has_mutations = not is_empty(moves)
  must(
    exec_capture("git", "clone", "--quiet", "--no-local", blue_root, dest),
    "clone"
  )
  filter_args = concat_lists(
    concat_lists(
      [
        "shell",
        "nixpkgs#git-filter-repo",
        "-c",
        "git",
        "-C",
        dest,
        "filter-repo",
        "--force",
        "--quiet",
        "--path",
        pkg
      ],
      flat_map(
        moves,
        (m) -> ["--path", first(m), "--path-rename", "#{first(m)}:#{last(m)}"]
      )
    ),
    if scrub.nil?
      []
    else
      ["--replace-message", scrub]
    end
  )
  must(exec_capture("nix", *filter_args), "git filter-repo")
  heni = heni_rows(
    read_or(path_join(blue_root, "bidamas/heni/ratio.baseline"), ""),
    name
  )
  if not is_empty(heni)
    write_file(path_join(dest, "heni/ratio.baseline"), unlines(heni))
  end
  write_file(
    path_join(dest, "bidamas/NAMES.md"),
    names_file(read_file(path_join(blue_root, "bidamas/NAMES.md")), name)
  )
  row = ledger_row(blue_root, name)
  cells = map(trim, split(row, " | "))
  debt = debt_rows(read_file(path_join(blue_root, "gen/test-beside.b")), name)
  must(
    exec_capture(
      forge_bin,
      "new",
      "--archetype",
      "bidama-repo",
      "--var",
      "name=#{name}",
      "--var",
      "kanji=#{cells[1]}",
      "--var",
      "gloss=#{cells[2]}",
      "--var",
      "description=#{description_of(row, name)}",
      "--var",
      "recorded=#{join(debt, ",")}",
      "--path",
      dest,
      "--into-existing"
    ),
    "repo-forge new"
  )
  must(
    exec_capture(
      "git",
      "-C",
      dest,
      "remote",
      "add",
      "origin",
      "git@github.com:pleme-io/#{repo_of(name)}.git"
    ),
    "remote"
  )
  source_text = join(
    map(
      read_file,
      filter((p) -> ends_with?(p, ".b"), walk_dir(path_join(blue_root, pkg)))
    ),
    line_break
  )
  edit(
    path_join(dest, "Bluefile"),
    (t) -> with_tools(t, tools_for(source_text))
  )
  if not has_mutations
    edit(path_join(dest, "Bluefile"), (t) -> without_lines(t, heni_check?))
    must(exec_capture("rm", path_join(dest, "gen/heni-gate.b")), "rm heni-gate")
  end
  write_stdout(
    unlines(
      [
        "extracted #{name} to #{dest}: #{trim(must(exec_capture("git", "-C", dest, "rev-list", "--count", "HEAD"), "count"))} commits of history",
        "heni rows: #{to_s(count(heni))}, test-beside debt rows: #{to_s(count(debt))}"
      ]
    )
  )
end

@doc """
names_file: the NAMES.md of a bidama's own repository: the ledger's opening line, then each table blue's ledger holds the bidama's rows in.

    contains?(names_file(unlines(["# x", "## A", "", "| name | k |", "|---|---|", "| `x` | 1 |"]), "x"), "## A\n\n| name | k |\n|---|---|\n| `x` | 1 |\n") #=> true
"""
def names_file(text, name)
  tables = names_rows(text, name)
  unlines(
    concat_lists(
      [
        "# The bidama name ledger",
        "",
        "Every bidama and level in this repository has a row here, carried from pleme-io/blue's `bidamas/NAMES.md` when the bidama moved."
      ],
      flat_map(
        tables,
        (t) -> concat_lists(concat_lists(["", t.heading, ""], t.header), t.rows)
      )
    )
  )
end

@doc """
without_package: zenbu's Bluefile and source with a package gone: its `needs` and `use` rows, and each one-line assertion or doc example that reaches it by name or by a word it imports. An assertion over more lines is refused, naming its line.

    without_package(unlines(["use(\"a\", [:f])", "use(\"b\")", "test \"t\"", "  assert f(1) == 2", "  assert a::g == 1", "  assert b::h == 3", "end"]), "a") #=> unlines(["use(\"b\")", "test \"t\"", "  assert b::h == 3", "end"])
"""
def without_package(text, name)
  ls = split(text, line_break)
  use_line = find_first((l) -> starts_with?(l, "use(\"#{name}\""), ls)
  imported = if use_line.nil?
    []
  else
    map((w) -> strip_prefix(w, ":"), import_words(use_line))
  end
  reaches? = fn(l)
    contains?(l, "#{name}::") or any?((w) -> contains?(l, "#{w}("), imported)
  end
  open = filter(
    fn(l)
      starts_with?(trim(l), "assert ") and reaches?(l) and not balanced?(l)
    end,
    ls
  )
  if not is_empty(open)
    raise(
      :multiline,
      "an assertion over more than one line reaches #{name}: #{trim(first(open))}"
    )
  end
  kept = reject(
    fn(l)
      starts_with?(l, "use(\"#{name}\"") or
        starts_with?(l, "needs(\"#{name}\"") or
        (starts_with?(trim(l), "assert ") or contains?(l, "#=>")) and
          reaches?(l)
    end,
    ls
  )
  join(kept, line_break)
end

@doc """
import_words: the words a `use` line lists, in either spelling.

    import_words("use(\"a\", %i[f g])") #=> ["f", "g"]
    import_words("use(\"a\", [:f, :g])") #=> ["f", "g"]
    import_words("use(\"a\")") #=> []
"""
def import_words(use_line)
  if contains?(use_line, "%i[")
    reject(
      (w) -> w == "",
      split(before_first(after_first(use_line, "%i["), "]"), " ")
    )
  elsif contains?(use_line, "[")
    map(
      (w) -> strip_prefix(trim(w), ":"),
      reject(
        (w) -> trim(w) == "",
        split(before_first(after_first(use_line, "["), "]"), ",")
      )
    )
  else
    []
  end
end

@doc """
balanced?: Whether a line closes every bracket it opens.
"""
def balanced?(line)
  count(split(line, "(")) == count(split(line, ")")) and
    count(split(line, "[")) == count(split(line, "]"))
end

@doc """
with_source: the root Bluefile with a moved bidama's `source` row, after the last `source` row or else after `packages("bidamas")`; refused when the row is there already.

    with_source(unlines(["packages(\"bidamas\")", "x"]), "a") #=> unlines(["packages(\"bidamas\")", "source(\"bidama-a\", \"github:pleme-io/bidama-a\", \"bidamas\")", "x"])
"""
def with_source(text, name)
  ls = split(text, line_break)
  row = source_row(name)
  if member?(row, ls)
    raise(:pinned, "the Bluefile pins #{repo_of(name)} already")
  end
  anchors = filter(
    (i) -> starts_with?(ls[i], "source(") or ls[i] == "packages(\"bidamas\")",
    range(0, count(ls))
  )
  if is_empty(anchors)
    raise(:no_anchor, "the Bluefile has no packages(\"bidamas\") row")
  end
  at = last(anchors) + 1
  join(
    concat_lists(concat_lists(take(at, ls), [row]), drop(at, ls)),
    line_break
  )
end

@doc """
edit: `path` rewritten by `f`; a `.b` file is written in blue's one layout, so
a removed row never leaves the file for `blue fmt` to refuse.
"""
def edit(path, f)
  text = f(read_file(path))
  if ends_with?(path, ".b")
    write_program(path, text)
  else
    write_file(path, text)
  end
end

@doc """
settle_steps: What a retire runs after its edits, in order, so the checkout is whole when it returns: zenbu's lock, the root's lock, and every generated file regenerated.

    length(settle_steps("/r", "/bin/blue")) #=> 3
    first(settle_steps("/r", "/bin/blue")) #=> ["/bin/blue", "lock", "/r/bidamas/zenbu"]
"""
def settle_steps(blue_root, blue)
  [
    [blue, "lock", path_join(blue_root, "bidamas/zenbu")],
    [blue, "lock", blue_root],
    ["nix", "run", "#{blue_root}#regen"]
  ]
end

@doc """
checkout_root: The git checkout a verb edits: the top of the repository the run started in. A generate run's GEN_ROOT holds no `.git`, so the verbs never read it.
"""
def checkout_root()
  cap = exec_capture("git", "rev-parse", "--show-toplevel")
  if status_of(cap) != 0
    raise(
      :checkout,
      "gen/split.b's verbs edit a git checkout, and this run is in none: #{stderr_of(cap)}"
    )
  end
  trim(stdout_of(cap))
end

@doc """
retire_edits: what a retire changes in the checkout before it settles: the bidama's directory and sidecars gone, and the root Bluefile pinning its repository. zenbu keeps the bidama, since the distribution is blue's bidamas/ plus every source the root pins, and the facade declares all of it.
"""
def retire_edits(blue_root, name)
  dir = path_join(blue_root, "bidamas/#{name}")
  if not is_dir?(dir)
    raise(:absent, "bidamas/#{name} is not in this checkout")
  end
  must(
    exec_capture("git", "-C", blue_root, "rm", "-r", "-q", "bidamas/#{name}"),
    "git rm"
  )
  map(
    fn(m)
      must(
        exec_capture("git", "-C", blue_root, "rm", "-r", "-q", first(m)),
        "git rm #{first(m)}"
      )
    end,
    mutation_paths(blue_root, name)
  )
  edit(
    path_join(blue_root, "bidamas/heni/ratio.baseline"),
    (t) -> without_lines(t, (l) -> heni_row?(l, name))
  )
  edit(
    path_join(blue_root, "gen/test-beside.b"),
    (t) -> without_lines(t, (l) -> debt_row?(l, name))
  )
  edit(
    path_join(blue_root, "bidamas/NAMES.md"),
    (t) -> without_lines(t, (l) -> starts_with?(l, "| `#{name}` |"))
  )
  edit(path_join(blue_root, "Bluefile"), (t) -> with_source(t, name))
end

@doc """
retire: Takes a package out of blue.
"""
def retire(blue_root, name)
  retire_edits(blue_root, name)
  map(
    (step) -> must(exec_capture(*step), join(step, " ")),
    settle_steps(blue_root, self_exe)
  )
  write_stdout(
    unlines(
      [
        "retired bidamas/#{name}: it resolves through #{source_row(name)}, zenbu still declares it, zenbu and the root are locked and every generated file regenerated"
      ]
    )
  )
end

@doc """
consumers: Prints who uses a package.
"""
def consumers(name, root)
  cap = exec_capture(
    "rg",
    "--no-ignore",
    "--files-with-matches",
    "--fixed-strings",
    "--glob",
    "!**/target/**",
    "--glob",
    "!blue/**",
    "--glob",
    "!blue-*/**",
    "--glob",
    "!#{repo_of(name)}/**",
    "use(\"#{name}\"",
    root
  )
  if status_of(cap) > 1
    raise(:failed, "rg: #{trim(stderr_of(cap))}")
  end
  write_stdout(stdout_of(cap))
end

@doc """
main: Writes the plan, or runs the command the caller names.
"""
def main()
  here = getenv("GEN_ROOT", cwd)
  verb = argv_get(0)
  if verb.nil?
    write_file(getenv("GEN_OUT", path_join(here, "docs/SPLIT.md")), plan(here))
  elsif verb == "consumers"
    consumers(argv_get(1), argv_get(2))
  elsif verb == "declare"
    declare(checkout_root, argv_get(1), argv_get(2), argv_get(3))
  elsif verb == "extract"
    extract(checkout_root, argv_get(1), argv_get(2), argv_get(3), argv_get(4))
  elsif verb == "retire"
    retire(checkout_root, argv_get(1))
  else
    write_stderr(
      unlines(
        ["usage: blue run gen/split.b -- [consumers NAME ROOT | declare NAME ARCH FORGE | extract NAME DEST FORGE_BIN [SCRUB] | retire NAME]"]
      )
    )
    exit_with(64)
  end
  exit_with(0)
end

test "a bidama moves in the batch after its last dependent, and the facade last"
  g = [
    {name: "moji", needs: []},
    {name: "kazu", needs: ["moji"]},
    {name: "leaf", needs: %w[kazu moji]},
    {name: "zenbu", needs: %w[moji kazu leaf]}
  ]
  assert batches(g) == [["leaf", 1], ["kazu", 2], ["moji", 3], ["zenbu", 4]]
  assert dependents(g, "moji") == %w[kazu leaf]
  assert closure(g, ["leaf"]) == %w[kazu leaf moji]
end

test "a cycle among needs is refused, naming its members"
  g = [{name: "a", needs: ["b"]}, {name: "b", needs: ["a"]}]
  assert raises?(:cycle, () -> batches(g))
end

test "a declaration is added once: a second is refused in each catalogue"
  yaml = unlines(["- name: bidama-a", "  x: 1", "- name: theory", "  x: 2"])
  once = with_org_row(yaml, "b", "d")
  assert contains?(
    once,
    unlines(["  x: 1", "- name: bidama-b", "  description: 'd'"])
  )
  assert contains?(once, unlines(["  environments: []", "- name: theory"]))
  assert raises?(:declared, () -> with_org_row(once, "b", "d"))
  json = unlines(
    [
      "{",
      "  \"repo_count\": \"7\",",
      "  \"repos\": [",
      "    {",
      "      \"name\": \"a\"",
      "    }",
      "  ]",
      "}"
    ]
  )
  leafed = with_leaf(json, "b", "d")
  assert contains?(leafed, "\"repo_count\": \"8\"")
  assert ends_with?(
    leafed,
    unlines(["      \"topics\": \"blue,bidama,pleme-io\"", "    }", "  ]", "}"])
  )
  assert json_get(last(json_get(json_parse(leafed), :repos)), :slug) ==
    "bidama_b"
  assert raises?(:declared, () -> with_leaf(leafed, "b", "d"))
end

test "retiring a package from zenbu takes its rows and only its one-line assertions"
  src = unlines(
    [
      "use(\"ab\", [:g])",
      "use(\"a\", %i[f])",
      "test \"t\"",
      "  assert f(1) == 2",
      "  assert ab::f == 1",
      "  assert g(3) == 3",
      "end"
    ]
  )
  assert without_package(src, "a") ==
    join(
      [
        "use(\"ab\", [:g])",
        "test \"t\"",
        "  assert ab::f == 1",
        "  assert g(3) == 3",
        "end",
        ""
      ],
      line_break
    )
  multi = unlines(["use(\"a\", %i[f])", "  assert f(", "    1) == 2"])
  assert raises?(:multiline, () -> without_package(multi, "a"))
end

test "sidecar rows are read for the one package and no prefix of another"
  assert heni_rows(unlines(["heni-caught: ab 1", "heni-caught: a 2"]), "a") ==
    ["heni-caught: a 2"]
  assert debt_rows(
    unlines(["  \"unbranched: ab 1\",", "  \"unbranched: a 2\""]),
    "a"
  ) == ["unbranched: a 2"]
  assert without_lines(
    unlines(["heni-total: a 2", "heni-total: ab 1"]),
    (l) -> heni_row?(l, "a")
  ) == unlines(["heni-total: ab 1"])
end

test "bunsho reads the plan back: a row per bidama, every column", {
  kind: :rendering
}
  rows = [
    {
      name: "a",
      lines: 3,
      tier: "-",
      needs: ["b"],
      dependents: [],
      reached: false,
      batch: 1
    },
    {
      name: "b",
      lines: 5,
      tier: "foundation",
      needs: [],
      dependents: ["a"],
      reached: true,
      batch: 2
    }
  ]
  doc = parse(render_plan(rows))
  tables = filter((n) -> n[:kind] == :table, doc[:children])
  assert count(tables) == 2
  plan_rows_read = last(tables)[:children]
  assert count(plan_rows_read) == 3
  assert not any?((r) -> count(r[:children]) != 7, plan_rows_read)
end

test "retiring a package from zenbu takes the doc examples that reach it"
  src = unlines(
    ["    f(1) #=> 2", "    g(1) #=> 1", "use(\"a\", [:f])", "use(\"b\", [:g])"]
  )
  assert without_package(src, "a") ==
    join(["    g(1) #=> 1", "use(\"b\", [:g])", ""], line_break)
end

test "an edit that removes the last row of a list leaves a .b file in blue's layout"
  dir = temp_dir("split-edit")
  file = path_join(dir, "rows.b")
  write_program(
    file,
    unlines(
      [
        "ROWS = [",
        "  [\"a-package-whose-row-is-kept-in-the-ledger\", 1],",
        "  [\"b-package-whose-row-the-retire-removes\", 2]",
        "]"
      ]
    )
  )
  edit(file, (t) -> without_lines(t, (l) -> contains?(l, "b-package")))
  assert status_of(exec_capture(self_exe, "fmt", "--check", file)) == 0
  assert contains?(read_file(file), "a-package")
  assert not contains?(read_file(file), "b-package")
  rm_rf(dir)
end

test "a bidama's mutation specs are its own file and its levels' directory, each only when it exists"
  root = temp_dir("split-mutations")
  mkdir_p(path_join(root, "bidamas/heni/mutations/todokede"))
  write_file(
    path_join(root, "bidamas/heni/mutations/todokede/kinko.json"),
    "[]"
  )
  write_file(path_join(root, "bidamas/heni/mutations/kazu.json"), "[]")
  assert mutation_paths(root, "todokede") ==
    [%w[bidamas/heni/mutations/todokede/ heni/mutations/todokede/]]
  assert mutation_paths(root, "kazu") ==
    [%w[bidamas/heni/mutations/kazu.json heni/mutations/kazu.json]]
  assert mutation_paths(root, "moji") == []
  rm_rf(root)
end

test "a level's heni baseline rows travel with its bidama, and a longer name's rows do not"
  assert heni_row?("heni-caught: todokede/kinko 4", "todokede")
  assert heni_row?("heni-total: todokede 2", "todokede")
  assert not heni_row?("heni-total: todokedex 2", "todokede")
  assert not heni_row?("heni-total: kazu 2", "todokede")
end

test "a retired bidama stays in zenbu, which reaches it through the root's source pin"
  root = temp_dir("split-retire")
  zenbu_manifest = unlines(
    [
      "package(\"zenbu\", \"0.1.0\")",
      "needs(\"a\", \"^0.1\")",
      "needs(\"b\", \"^0.1\")"
    ]
  )
  zenbu_source = unlines(
    [
      "use(\"a\", [:f])",
      "use(\"b\")",
      "",
      "test \"t\"",
      "  assert f(1) == 2",
      "end"
    ]
  )
  files = [
    ["bidamas/a/a.b", unlines(["X = 1"])],
    ["bidamas/b/b.b", unlines(["Y = 2"])],
    [
      "bidamas/heni/ratio.baseline",
      unlines(["heni-total: a 1", "heni-total: b 1"])
    ],
    [
      "gen/test-beside.b",
      unlines(
        ["DEBT = [", "  \"unbranched: a 1\",", "  \"unbranched: b 1\"", "]"]
      )
    ],
    ["bidamas/NAMES.md", unlines(["| `a` | x |", "| `b` | y |"])],
    ["Bluefile", unlines(["packages(\"bidamas\")"])],
    ["bidamas/zenbu/Bluefile", zenbu_manifest],
    ["bidamas/zenbu/zenbu.b", zenbu_source]
  ]
  map(
    fn(f)
      mkdir_p(path_dirname(path_join(root, first(f))))
      write_file(path_join(root, first(f)), last(f))
    end,
    files
  )
  git = (args) -> must(exec_capture("git", "-C", root, *args), join(args, " "))
  git(%w[init -q])
  git(%w[add -A])
  git(%w[-c user.name=t -c user.email=t@t.invalid commit -q -m fixture])
  retire_edits(root, "a")
  assert not is_dir?(path_join(root, "bidamas/a"))
  assert contains?(read_file(path_join(root, "Bluefile")), source_row("a"))
  assert read_file(path_join(root, "bidamas/zenbu/Bluefile")) == zenbu_manifest
  assert read_file(path_join(root, "bidamas/zenbu/zenbu.b")) == zenbu_source
  assert not contains?(read_file(path_join(root, "bidamas/NAMES.md")), "`a`")
  rm_rf(root)
end
