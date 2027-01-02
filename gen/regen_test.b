use("retsu", [:size])
use("shisutemu", %i[read_or status_of stderr_of stdout_of])
use("tesuto", [:needs_blue])

@doc """
regen_program: The program under test.
"""
def regen_program()
  root = getenv("GEN_ROOT", cwd)
  if starts_with?(root, "/")
    path_join(root, "gen/regen.b")
  else
    path_join(path_join(cwd, root), "gen/regen.b")
  end
end

@doc """
git: What git did in a directory. It raises when git failed.
"""
def git(dir, args)
  cap = exec_capture("git", "-C", dir, *args)
  if status_of(cap) != 0
    raise(:git, stderr_of(cap))
  end
  cap
end

@doc """
fixture: A project for the tests, with a file git does not know.
"""
def fixture()
  dir = path_join(temp_dir("regen-untracked"), "regen-untracked")
  mkdir_p(path_join(dir, "bidamas/zed"))
  write_file(
    path_join(dir, "Bluefile"),
    unlines(
      [
        "package(\"fixture\", \"0.1.0\")",
        "packages(\"bidamas\")",
        "catalog(\"bidamas/CATALOG.md\")",
        "check(\"unit\", \"t.b\", [\"notes\"])"
      ]
    )
  )
  write_file(
    path_join(dir, "bidamas/zed/Bluefile"),
    unlines(["package(\"zed\", \"0.1.0\")"])
  )
  write_program(
    path_join(dir, "bidamas/zed/zed.b"),
    unlines(
      [
        "@moduledoc \"\"\"",
        "zed: a fixture package.",
        "",
        "    one #=> 1",
        "\"\"\"",
        "",
        "@doc \"\"\"",
        "one: The number one.",
        "",
        "    one #=> 1",
        "\"\"\"",
        "def one()",
        "  1",
        "end"
      ]
    )
  )
  write_program(
    path_join(dir, "t.b"),
    unlines(["test \"one\"", "  assert true", "end"])
  )
  mkdir_p(path_join(dir, "notes"))
  write_file(path_join(dir, "notes/n.txt"), unlines(["a note"]))
  if status_of(exec_capture(self_exe, "lock", dir)) != 0
    raise(:fixture, "blue lock failed in #{dir}")
  end
  git(".", ["init", "-q", "-b", "main", dir])
  git(dir, %w[add Bluefile Bluefile.lock t.b])
  dir
end

@doc """
regen_in: Runs the program in a project.
"""
def regen_in(dir, env)
  exec_with_env(
    env,
    "env",
    "-C",
    dir,
    self_exe,
    "run",
    "--quiet",
    regen_program
  )
end

@doc """
generating_fixture: A project that writes a file.
"""
def generating_fixture()
  dir = path_join(temp_dir("regen-self"), "regen-self")
  mkdir_p(path_join(dir, "fake"))
  write_file(
    path_join(dir, "Bluefile"),
    unlines(
      [
        "package(\"fixture\", \"0.1.0\")",
        "generate(\"made\", \"made.txt\", \"gen.b\")"
      ]
    )
  )
  write_program(
    path_join(dir, "gen.b"),
    unlines(
      [
        "@moduledoc \"\"\"",
        "gen: the fixture's generator, which writes made.",
        "",
        "    join(%w[ma de], \"\") #=> \"made\"",
        "\"\"\"",
        "",
        "write_file(getenv(\"GEN_OUT\"), \"made\")"
      ]
    )
  )
  fake = path_join(dir, "fake/blue")
  write_file(
    fake,
    unlines(["#!/bin/sh", "touch '#{path_join(dir, "fake-ran")}'", "exit 7"])
  )
  exec_check("chmod", "+x", fake)
  if status_of(exec_capture(self_exe, "lock", dir)) != 0
    raise(:fixture, "blue lock failed in #{dir}")
  end
  dir
end

@doc """
fake_first: The setting that puts made-up tools first.
"""
def fake_first(dir)
  ["PATH", "#{path_join(dir, "fake")}:#{getenv("PATH")}"]
end

@doc """
rooted_fixture: A project that finds a package outside it.
"""
def rooted_fixture()
  dir = fixture
  outside = path_join(temp_dir("regen-outside"), "regen-outside")
  mkdir_p(outside)
  write_program(
    path_join(outside, "uses.b"),
    unlines(["use(\"zed\", [:one])", "", "write_stdout(to_s(one))"])
  )
  write_file(
    path_join(dir, "Bluefile"),
    unlines(
      [
        "package(\"fixture\", \"0.1.0\")",
        "packages(\"bidamas\")",
        "generate(\"made\", \"made.txt\", \"gen.b\")"
      ]
    )
  )
  write_program(
    path_join(dir, "gen.b"),
    unlines(
      [
        "@moduledoc \"\"\"",
        "gen: the fixture's generator; a blue it starts reads the project's zed.",
        "",
        "    join(%w[ma de], \"\") #=> \"made\"",
        "\"\"\"",
        "",
        "r = exec_capture(self_exe, \"run\", \"--quiet\", \"#{path_join(outside, "uses.b")}\")",
        "write_file(getenv(\"GEN_OUT\"), second(second(r)))"
      ]
    )
  )
  if status_of(exec_capture(self_exe, "lock", dir)) != 0
    raise(:fixture, "blue lock failed in #{dir}")
  end
  git(dir, %w[add Bluefile Bluefile.lock gen.b bidamas notes])
  dir
end

test "a blue a generator starts resolves the project's packages, as nix's generate does"
  needs_blue(self_exe)
  dir = rooted_fixture
  cap = regen_in(dir, [])
  assert status_of(cap) == 0
  assert read_or(path_join(dir, "made.txt"), nil) == "1"
  rm_rf(dir)
end

test "regen spawns the blue running it, not a blue first on PATH"
  needs_blue(self_exe)
  dir = generating_fixture
  cap = regen_in(dir, [fake_first(dir)])
  assert not path_exists(path_join(dir, "fake-ran"))
  assert status_of(cap) == 0
  assert read_or(path_join(dir, "made.txt"), nil) == "made"
  rm_rf(dir)
end

test "BLUE_SPAWN_FROM_PATH=1 spawns the blue on PATH"
  needs_blue(self_exe)
  dir = generating_fixture
  cap = regen_in(dir, [fake_first(dir), %w[BLUE_SPAWN_FROM_PATH 1]])
  assert status_of(cap) != 0
  assert path_exists(path_join(dir, "fake-ran"))
  assert not path_exists(path_join(dir, "made.txt"))
  rm_rf(dir)
end

test "regen refuses a package git does not track, and names its files"
  needs_blue(self_exe)
  dir = fixture
  cap = regen_in(dir, [])
  assert status_of(cap) != 0
  assert contains?(stderr_of(cap), "bidamas/zed/zed.b")
  assert contains?(stderr_of(cap), "notes/n.txt")
  assert not path_exists(path_join(dir, "bidamas/CATALOG.md"))
  rm_rf(dir)
end

test "regen renders once the package is tracked"
  needs_blue(self_exe)
  dir = fixture
  git(dir, %w[add bidamas notes])
  cap = regen_in(dir, [])
  assert status_of(cap) == 0
  assert contains?(read_file(path_join(dir, "bidamas/CATALOG.md")), "zed")
  rm_rf(dir)
end

test "allow renders without the refusal, and an unknown setting is refused"
  needs_blue(self_exe)
  dir = fixture
  assert status_of(regen_in(dir, [%w[BLUE_REGEN_UNTRACKED allow]])) == 0
  bad = regen_in(dir, [%w[BLUE_REGEN_UNTRACKED maybe]])
  assert status_of(bad) != 0
  assert contains?(stderr_of(bad), "BLUE_REGEN_UNTRACKED")
  rm_rf(dir)
end

@doc """
history_of: What blue knows of a file's history.
"""
def history_of(file)
  cap = exec_capture(self_exe, "obligations", "history", file)
  if status_of(cap) != 0
    raise(:history, stderr_of(cap))
  end
  stdout_of(cap)
end

@doc """
rows_in: How many rows a file has.
"""
def rows_in(text)
  size(
    filter((l) -> l != "" and not starts_with?(l, "#"), split(text, line_break))
  )
end

@doc """
head_fixture: A project whose file comes from a build.
"""
def head_fixture()
  dir = path_join(temp_dir("regen-head"), "regen-head")
  mkdir_p(path_join(dir, "nix"))
  mkdir_p(path_join(dir, "fake"))
  write_file(
    path_join(dir, "Bluefile"),
    unlines(
      [
        "package(\"fixture\", \"0.1.0\")",
        "generate(\"debt\", \"debt.tsv\", \"gen.b\", [\"debt.tsv\"])"
      ]
    )
  )
  write_file(
    path_join(dir, "nix/ship-tier.json"),
    "{\"checks\": {\"head\": [\"generated-debt-fresh\"]}}"
  )
  write_program(
    path_join(dir, "gen.b"),
    unlines(
      [
        "@moduledoc \"\"\"",
        "gen: the fixture's generator on the land's own blue, whose registry is older than the head's: it appends a stale row.",
        "",
        "    join(%w[st ale], \"\") #=> \"stale\"",
        "\"\"\"",
        "",
        "write_file(getenv(\"GEN_OUT\"), join([read_file(getenv(\"GEN_OUT\")), unlines([\"9\\tregen\\tSTALE\"])], \"\"))"
      ]
    )
  )
  nix = path_join(dir, "fake/nix")
  write_file(
    nix,
    unlines(
      [
        "#!/bin/sh",
        "echo \"$*\" >> '#{path_join(dir, "nix.log")}'",
        "[ \"$1\" = store ] && exec cat \"$3\"",
        "'#{self_exe}' obligations history '#{path_join(dir, "debt.tsv")}' > '#{path_join(dir, "built.tsv")}' || exit 1",
        "echo '#{path_join(dir, "built.tsv")}'"
      ]
    )
  )
  exec_check("chmod", "+x", nix)
  write_file(
    path_join(dir, "debt.tsv"),
    history_of(path_join(dir, "absent.tsv"))
  )
  if status_of(exec_capture(self_exe, "lock", dir)) != 0
    raise(:fixture, "blue lock failed in #{dir}")
  end
  git(".", ["init", "-q", "-b", "main", dir])
  git(dir, %w[add Bluefile Bluefile.lock gen.b debt.tsv nix])
  dir
end

@doc """
head_regen: Runs the program there, for a system.
"""
def head_regen(dir, system)
  regen_in(
    dir,
    [
      ["PATH", "#{path_join(dir, "fake")}:#{getenv("PATH")}"],
      ["BLUE_REGEN_HEAD_SYSTEM", system]
    ]
  )
end

test "OG.1 empty: a regen whose registry did not move adds no row, because the head generator is rendered by its nix build, not the land's own blue"
  needs_blue(self_exe)
  dir = head_fixture
  before = read_file(path_join(dir, "debt.tsv"))
  cap = head_regen(dir, "test-system")
  assert status_of(cap) == 0
  assert read_file(path_join(dir, "debt.tsv")) == before
  assert rows_in(before) == 1
  assert contains?(
    read_or(path_join(dir, "nix.log"), ""),
    ".#packages.test-system.generated-debt"
  )
  rm_rf(dir)
end

test "OG.1 identity: two regens give the same bytes, and the fresh check's render of them adds nothing"
  needs_blue(self_exe)
  dir = head_fixture
  file = path_join(dir, "debt.tsv")
  assert status_of(head_regen(dir, "test-system")) == 0
  once = read_file(file)
  assert status_of(head_regen(dir, "test-system")) == 0
  assert read_file(file) == once
  assert history_of(file) == once
  rm_rf(dir)
end

test "OG.1 independent: the regenerated file holds as many rows as blue obligations history prints for it"
  needs_blue(self_exe)
  dir = head_fixture
  file = path_join(dir, "debt.tsv")
  assert status_of(head_regen(dir, "test-system")) == 0
  assert rows_in(read_file(file)) == rows_in(history_of(file))
  rm_rf(dir)
end

test "OG.1 control: a file missing its last row is stale to the fresh check's render, and the whole file is not"
  needs_blue(self_exe)
  dir = head_fixture
  file = path_join(dir, "debt.tsv")
  whole = read_file(file)
  assert history_of(file) == whole
  write_file(file, unlines(["# seq\torigin\tdebt"]))
  assert history_of(file) != read_file(file)
  rm_rf(dir)
end

test "the land's own blue renders a head generator when no system is named: the old path, which leaves a row the fresh check does not render"
  needs_blue(self_exe)
  dir = head_fixture
  file = path_join(dir, "debt.tsv")
  assert status_of(head_regen(dir, "")) == 0
  assert contains?(read_file(file), "STALE")
  assert not path_exists(path_join(dir, "nix.log"))
  rm_rf(dir)
end
