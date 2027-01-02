use("moji", %i[before_first strip_prefix trim])
use("retsu", %i[concat_lists first reject])
use("shisutemu", %i[status_of stdout_of])

@doc """
words_of: The words a file defines.
"""
def words_of(text)
  starts = filter(
    (l) -> starts_with?(l, "def ") or starts_with?(l, "defmacro "),
    split(text, line_break)
  )
  map(
    fn(l)
      rest = trim(strip_prefix(strip_prefix(l, "defmacro "), "def "))
      trim(before_first(rest, "("))
    end,
    starts
  )
end

@doc """
fixed?: Whether somebody says what became of a word.
"""
def fixed?(word, texts)
  any?(
    fn(t)
      contains?(t, "legacy_names(") and
        (contains?(t, "[\"#{word}\", ") or contains?(t, "%w[#{word} "))
    end,
    texts
  )
end

@doc """
stranded: The words that went away without a word on it.
"""
def stranded(before, after)
  now = distinct(reduce(concat_lists, [], map(words_of, after)))
  gone = reject(
    (w) -> member?(w, now),
    distinct(reduce(concat_lists, [], map(words_of, before)))
  )
  reject((w) -> fixed?(w, after), gone)
end

@doc """
git: What git printed.
"""
def git(args)
  stdout_of(exec_capture("git", *args))
end

@doc """
lines_of: The lines of a text that are not empty.
"""
def lines_of(text)
  reject((l) -> l == "", split(text, line_break))
end

@doc """
package_of: The package a path belongs to, or nil.
"""
def package_of(path)
  parts = split(path, "/")
  if count(parts) >= 3 and first(parts) == "bidamas"
    parts[1]
  end
end

@doc """
texts_at: The files of a package at a revision.
"""
def texts_at(rev, pkg)
  files = filter(
    (f) -> ends_with?(f, ".b"),
    lines_of(git(["ls-tree", "-r", "--name-only", rev, "bidamas/#{pkg}/"]))
  )
  map((f) -> git(["show", "#{rev}:#{f}"]), files)
end

@doc """
moved?: whether a package that left bidamas/ is pinned as a source in the root Bluefile, so its words still resolve through that pin and none is retired.

    moved?("henkan", "source(\"bidama-henkan\", \"github:pleme-io/bidama-henkan\", \"bidamas\")") #=> true
    moved?("henkan", "source(\"bidama-henkanx\", \"github:o/bidama-henkanx\", \"bidamas\")") #=> false
"""
def moved?(pkg, bluefile)
  contains?(bluefile, "source(\"bidama-#{pkg}\",")
end

@doc """
findings: The stranded words of every changed package.
"""
def findings(base, head)
  changed = lines_of(git(["diff", "--name-only", base, head, "--", "bidamas"]))
  bluefile = git(["show", "#{head}:Bluefile"])
  pkgs = reject(
    (p) -> moved?(p, bluefile) and texts_at(head, p) == [],
    distinct(
      reject(
        (p) -> p.nil?,
        map(package_of, filter((f) -> ends_with?(f, ".b"), changed))
      )
    )
  )
  reduce(
    concat_lists,
    [],
    map(
      fn(p)
        map((w) -> "#{p}::#{w}", stranded(texts_at(base, p), texts_at(head, p)))
      end,
      pkgs
    )
  )
end

@doc """
main: Refuses a change that drops a word and does not say so.
"""
def main()
  base = if count(argv) > 0
    first(argv)
  else
    "origin/main"
  end
  head = if count(argv) > 1
    argv[1]
  else
    "HEAD"
  end
  if status_of(exec_capture("git", "rev-parse", "--verify", "-q", base)) != 0
    write_stderr(
      unlines(
        ["retired: #{base} is not a revision here, so nothing is compared"]
      )
    )
    exit_with(2)
  end
  found = findings(base, head)
  if found == []
    nil
  else
    write_stderr(
      unlines(
        [
          "retired: #{to_s(count(found))} word(s) left with no fixer: #{join(found, ", ")}. A retired word keeps a legacy_names row [old, \"home::new\", \"args\"], so blue check --fix rewrites its callers"
        ]
      )
    )
    exit_with(1)
  end
end

test "a word that leaves with no legacy_names row is stranded"
  before = [
    unlines(
      [
        "def refuse(found)",
        "  found",
        "end",
        "",
        "def enforce(s, r, o?)",
        "  s",
        "end"
      ]
    )
  ]
  after = [unlines(["def enforce(s, r, o?)", "  s", "end"])]
  assert stranded(before, after) == ["refuse"]
end

test "a word that leaves with its fixer row is not stranded"
  before = [unlines(["def refuse(found)", "  found", "end"])]
  after = [
    unlines(
      [
        "legacy_names(",
        "  \"0.1.2\",",
        "  [[\"refuse\", \"kyohi::enforce\", \"[(fs) -> fs], {kind: :first}\"]]",
        ")",
        "",
        "def enforce(s, r, o?)",
        "  s",
        "end"
      ]
    )
  ]
  assert stranded(before, after) == []
end

test "a word moved to another bidama keeps its two-word row, which the formatter writes with %w"
  before = [unlines(["def raised(f)", "  f", "end"])]
  after = [unlines(["legacy_names(\"0.1.3\", [%w[raised kyohi::raised]])"])]
  assert stranded(before, after) == []
  assert stranded(
    before,
    [unlines(["legacy_names(\"0.1.3\", [%w[raise kyohi::raised]])"])]
  ) == ["raised"]
end

test "a word that moves to another file of its package is not stranded"
  before = [unlines(["def a()", "  1", "end"]), ""]
  after = ["", unlines(["def a()", "  1", "end"])]
  assert stranded(before, after) == []
end

test "a package that left bidamas/ for a pinned source retires none of its words"
  assert moved?(
    "a",
    unlines(
      [
        "packages(\"bidamas\")",
        "source(\"bidama-a\", \"github:o/bidama-a\", \"bidamas\")"
      ]
    )
  )
  assert not moved?("a", unlines(["packages(\"bidamas\")"]))
end

test "an indented def is a local, not a word"
  assert words_of(
    unlines(
      [
        "def f(x)",
        "  def g()",
        "    1",
        "  end",
        "end",
        "defmacro m(x)",
        "  x",
        "end"
      ]
    )
  ) == %w[f m]
end
