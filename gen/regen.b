use("eigyou/haibi", [:files])
use("fairu", [:write_tree])
use("kakehashi/hyouka", [:store_words])
use("mokuroku", %i[catalog_of registered_only render_markdown])
use("retsu", %i[concat_lists first flat_map is_empty last])
use("shisutemu", %i[blue_exe status_of stderr_of stdout_of])
use("tesuto")

# regen: rewrite every file blue generates for this repository, in place.
#
#   nix run .#regen        (from the repository root)
#
# What to generate is not listed here. It is read from Bluefile.lock, blue's
# evaluation of ./Bluefile: the catalogue path from `catalog`, and every
# generated file from `generate`. The flake reads the same lock to build and
# gate each file, so regen and the checks cannot disagree about what exists.
# Bluefile.lock itself has its own command: `blue lock .`.
#
# The paths after `--` narrow it to those files (gen/merge.b regenerates one).

@doc """
only: The files that are asked for, or none for all.
"""
only = argv

@doc """
wanted?: Whether a file is asked for.
"""
def wanted?(path)
  only == [] or member?(path, only)
end

@doc """
manifest: What the lock says of this project.
"""
def manifest()
  json_get(json_parse(read_file("Bluefile.lock")), :manifest)
end

# [name, output, program] for every `generate` in the Bluefile.
@doc """
generated: Every generated file with its program.
"""
def generated()
  g = json_get(manifest, :generated)
  if g.nil?
    []
  else
    map(
      fn(entry)
        [
          first(entry),
          json_get(last(entry), :output),
          json_get(last(entry), :program)
        ]
      end,
      g
    )
  end
end

@doc """
roots_path: Where programs look for packages.
"""
def roots_path(packages, dir, inherited)
  own = map((p) -> path_join(dir, p), packages or [])
  join(
    filter(
      (r) -> r != nil and r != "",
      concat_lists(
        append(own, [inherited]),
        source_roots(read_file("Bluefile.lock"))
      )
    ),
    ":"
  )
end

@doc """
source_roots: the package root of each source a Bluefile.lock pins, in its store path, so a generator reads a bidama that left bidamas/ through blue's pin of it; a pin not on this machine is fetched by its revision (nix flake prefetch), and one that cannot be is refused.

    source_roots("{\"manifest\": {\"sources\": {}}, \"sources\": {}}") #=> []
"""
def source_roots(lock_text)
  lock = json_parse(lock_text)
  declared = json_get(json_get(lock, :manifest), :sources)
  pins = json_get(lock, :sources)
  if count(pins) == 0
    []
  else
    map(
      fn(p)
        root = path_join(
          json_get(p[1], :storePath),
          json_get(json_get(declared, p[0]), :dir)
        )
        if not is_dir?(root)
          exec_capture(
            "nix",
            "flake",
            "prefetch",
            "#{json_get(p[1], :url)}/#{json_get(p[1], :rev)}"
          )
        end
        if not is_dir?(root)
          raise(
            :unpinned,
            "#{p[0]} is pinned at #{root}, which this machine does not hold and nix flake prefetch could not fetch; run blue lock ."
          )
        end
        root
      end,
      pins
    )
  end
end

@doc """
head_checks: the checks `nix/ship-tier.json` runs on this tree's core (`checks.head`); none where the file or the list is absent.

    head_checks("{\"checks\": {\"head\": [\"generated-x-fresh\"]}}") #=> ["generated-x-fresh"]
    head_checks("{}") #=> []
"""
def head_checks(text)
  checks = json_get(json_parse(text), :checks)
  if checks.nil? or json_get(checks, :head).nil?
    []
  else
    json_get(checks, :head)
  end
end

@doc """
generator_blue: the blue that runs generator `name`: `head` when its check reads this tree's core (it is in `heads`) and a head blue is given, else `own`.

    generator_blue("obligation-debt", ["generated-obligation-debt-fresh"], "/h/blue", "/s/blue") #=> "/h/blue"
    generator_blue("docs", ["generated-obligation-debt-fresh"], "/h/blue", "/s/blue") #=> "/s/blue"
    generator_blue("obligation-debt", ["generated-obligation-debt-fresh"], "", "/s/blue") #=> "/s/blue"
    generator_blue("obligation-debt", [], "/h/blue", "/s/blue") #=> "/s/blue"
"""
def generator_blue(name, heads, head, own)
  if head != nil and head != "" and member?("generated-#{name}-fresh", heads)
    head
  else
    own
  end
end

@doc """
tier_heads: The checks that need the blue of this tree.
"""
def tier_heads()
  if path_exists("nix/ship-tier.json")
    head_checks(read_file("nix/ship-tier.json"))
  else
    []
  end
end

@doc """
head_system: the system whose nix build renders generator `name`, when its check reads this tree's core (it is in `heads`), no head blue is given and `system` names one; nil otherwise, and generator_blue's blue runs it. gen/land.b passes its land's system as BLUE_REGEN_HEAD_SYSTEM, so a land's regen commits the bytes `checks.generated-<name>-fresh` renders.

    head_system("obligation-debt", ["generated-obligation-debt-fresh"], nil, "x86_64-linux") #=> "x86_64-linux"
    head_system("obligation-debt", ["generated-obligation-debt-fresh"], "", "x86_64-linux") #=> "x86_64-linux"
    head_system("obligation-debt", ["generated-obligation-debt-fresh"], "/h/blue", "x86_64-linux") #=> nil
    head_system("docs", ["generated-obligation-debt-fresh"], nil, "x86_64-linux") #=> nil
    head_system("obligation-debt", ["generated-obligation-debt-fresh"], nil, "") #=> nil
    head_system("obligation-debt", ["generated-obligation-debt-fresh"], nil, nil) #=> nil
"""
def head_system(name, heads, head, system)
  if (head.nil? or head == "") and
      system != nil and
      system != "" and
      member?("generated-#{name}-fresh", heads)
    system
  end
end

@doc """
built_words: the nix command that renders generator `name` for `system` as the flake's `packages.<system>.generated-<name>`, the derivation its fresh check compares against, in the store `store` names (kakehashi::hyouka::store_words; BLUE_REGEN_HEAD_STORE, the land's BLUE_LAND_STORE), else the local one.

    built_words("obligation-debt", "x86_64-linux", nil) #=> ["nix", "build", "--no-link", "--print-out-paths", ".#packages.x86_64-linux.generated-obligation-debt"]
    built_words("d", "x86_64-linux", "ssh-ng://rio") #=> ["nix", "build", "--no-link", "--print-out-paths", "--store", "ssh-ng://rio", "--eval-store", "auto", ".#packages.x86_64-linux.generated-d"]
"""
def built_words(name, system, store)
  concat_lists(
    concat_lists(%w[nix build --no-link --print-out-paths], store_words(store)),
    [".#packages.#{system}.generated-#{name}"]
  )
end

@doc """
read_words: the nix command that prints the store file `path` from the store `store` names, else the local one: a build in a remote store leaves nothing on this machine to read.

    read_words("/nix/store/a", nil) #=> ["nix", "store", "cat", "/nix/store/a"]
    read_words("/nix/store/a", "ssh-ng://rio") #=> ["nix", "store", "cat", "--store", "ssh-ng://rio", "/nix/store/a"]
"""
def read_words(path, store)
  if store.nil? or store == ""
    ["nix", "store", "cat", path]
  else
    ["nix", "store", "cat", "--store", store, path]
  end
end

@doc """
nix_out: What nix printed. It raises when nix failed.
"""
def nix_out(words, g)
  cap = exec_capture(*words)
  if status_of(cap) != 0
    raise(
      :regen,
      "#{join(words, " ")} failed; #{g[1]} was not rewritten: #{stderr_of(cap)}"
    )
  end
  stdout_of(cap)
end

@doc """
regenerate_built: Takes a generated file from a build.
"""
def regenerate_built(g, system)
  store = getenv("BLUE_REGEN_HEAD_STORE")
  path = trim(nix_out(built_words(g[0], system, store), g))
  write_file(g[1], nix_out(read_words(path, store), g))
  g[1]
end

@doc """
regenerate: Writes one generated file.
"""
def regenerate(g)
  system = head_system(
    g[0],
    tier_heads,
    getenv("BLUE_HEAD"),
    getenv("BLUE_REGEN_HEAD_SYSTEM")
  )
  if system != nil
    regenerate_built(g, system)
  else
    regenerate_here(g)
  end
end

# Run one generator with $GEN_OUT set to the output the lock names, so the
# declaration, not the program's own default, decides where the file goes.
@doc """
regenerate_here: Writes one with its program, on this machine.
"""
def regenerate_here(g)
  status = exec_check(
    "env",
    "GEN_OUT=#{g[1]}",
    "BLUE_PATH=#{roots_path(json_get(manifest, :packages), cwd, getenv("BLUE_PATH"))}",
    generator_blue(g[0], tier_heads, getenv("BLUE_HEAD"), blue_exe),
    "run",
    g[2]
  )
  if status != 0
    raise(:regen, "#{g[2]} exited #{to_s(status)}; #{g[1]} was not rewritten")
  end
  g[1]
end

@doc """
inputs_of: The files an entry reads.
"""
def inputs_of(entry)
  i = json_get(entry, :inputs)
  if i.nil?
    []
  else
    i
  end
end

@doc """
entries_of: Entries as a list.
"""
def entries_of(obj)
  if list?(obj)
    obj
  else
    map_entries(obj)
  end
end

@doc """
inputs_of_packages: The directories of the packages.
"""
def inputs_of_packages()
  p = json_get(manifest, :packages)
  if p.nil?
    []
  else
    p
  end
end

@doc """
read_paths: Everything that some program reads.
"""
def read_paths()
  g = json_get(manifest, :generated)
  c = json_get(manifest, :checks)
  inputs = concat_lists(
    if g.nil?
      []
    else
      flat_map(entries_of(g), (e) -> inputs_of(last(e)))
    end,
    if c.nil?
      []
    else
      flat_map(entries_of(c), (e) -> inputs_of(last(e)))
    end
  )
  distinct(concat_lists(inputs_of_packages, inputs))
end

@doc """
untracked_files: The files there that git does not know.
"""
def untracked_files(paths)
  if is_empty(paths) or not path_exists(".git")
    []
  else
    cap = exec_capture(
      "git",
      "ls-files",
      "--others",
      "--exclude-standard",
      "--",
      *paths
    )
    if status_of(cap) != 0
      []
    else
      filter((l) -> l != "", split(stdout_of(cap), line_break))
    end
  end
end

@doc """
untracked_setting: What to do about those.
"""
def untracked_setting()
  v = getenv("BLUE_REGEN_UNTRACKED", "refuse")
  if v != "refuse" and v != "allow"
    raise(
      :regen_setting,
      "BLUE_REGEN_UNTRACKED is \"#{v}\"; it takes refuse (the default) or allow"
    )
  end
  v
end

@doc """
untracked: The files that git does not know.
"""
untracked = untracked_files(read_paths)

if untracked != [] and untracked_setting == "refuse"
  raise(
    :untracked,
    "regen reads files the flake cannot see, because git does not track them: #{join(untracked, ", ")}. Run `git add` on them, then regen again; BLUE_REGEN_UNTRACKED=allow renders without them"
  )
end

# The catalogue covers the project's own `packages` roots, not every root on
# BLUE_PATH: a project composed over the public distribution catalogues only
# its own packages (the flake renders the same roots; nix/project.nix).
@doc """
catalog: Where the catalogue is written, or nil.
"""
catalog = json_get(manifest, :catalog)

@doc """
registered_catalog: The packages that are registered.
"""
def registered_catalog(catalog)
  records = catalog_of(json_get(manifest, :packages))
  ledger = path_join(path_dirname(catalog), "NAMES.md")
  if path_exists(ledger)
    registered_only(read_file(ledger), records)
  else
    records
  end
end

@doc """
written: The catalogue, when it was written.
"""
written = if catalog.nil? or not wanted?(catalog)
  []
else
  write_file(catalog, render_markdown(registered_catalog(catalog)))
  [catalog]
end

@doc """
written: The same with every generated file.
"""
written = concat_lists(
  written,
  map(regenerate, filter((g) -> wanted?(g[1]), generated))
)

# Every `workload` file, rendered from the same lock by blue itself.
@doc """
workloads: The declared workloads, or nil.
"""
workloads = json_get(manifest, :workloads)

@doc """
written: The same with the workloads.
"""
written = if workloads.nil? or only != []
  written
else
  if exec_check(blue_exe, "workload", "render", "--write") != 0
    raise(:regen, "blue workload render --write failed")
  end
  concat_lists(written, map((w) -> json_get(last(w), :output), workloads))
end

@doc """
written: The same with the registries.
"""
written = if json_get(manifest, :registries).nil? or only != []
  written
else
  if exec_check(blue_exe, "registry", "render", "--write") != 0
    raise(:regen, "blue registry render --write failed")
  end
  concat_lists(
    written,
    map((r) -> json_get(last(r), :output), json_get(manifest, :registries))
  )
end

@doc """
lock_manifest: What the lock says of this project.
"""
lock_manifest = json_read(read_file("Bluefile.lock"))["manifest"]

@doc """
written: The same with the services.
"""
written = if lock_manifest["services"].nil? or only != []
  written
else
  concat_lists(
    written,
    map(
      fn(e)
        out = second(e)["output"]
        rm_rf(out)
        write_tree(out, files(first(e), lock_manifest["version"], second(e)))
        out
      end,
      map_entries(lock_manifest["services"])
    )
  )
end

write_file("/dev/stderr", unlines(["regen: rewrote #{join(written, ", ")}"]))

test "a generator's BLUE_PATH holds every pinned source's package root"
  dir = temp_dir("regen-sources")
  mkdir_p(path_join(dir, "store/bidamas"))
  lock = json_stringify(
    {
      manifest: {
        sources: {"bidama-a" => {url: "github:o/bidama-a", dir: "bidamas"}}
      },
      sources: {"bidama-a" => {storePath: path_join(dir, "store")}}
    }
  )
  assert source_roots(lock) == [path_join(dir, "store/bidamas")]
  gone = json_stringify(
    {
      manifest: {
        sources: {"bidama-a" => {url: "github:o/bidama-a", dir: "bidamas"}}
      },
      sources: {
        "bidama-a" => {
          storePath: path_join(dir, "missing"),
          url: "path:#{path_join(dir, "nowhere")}",
          rev: "0"
        }
      }
    }
  )
  assert tesuto::raises?(:unpinned, () -> source_roots(gone))
end
