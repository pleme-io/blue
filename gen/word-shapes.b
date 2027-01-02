# waive B0085: rendering debt recorded 2026-11-13: no test of this generator declared kind: :rendering feeds its output to the output's reader yet
use("junjo", [:sort])
use("mokuroku", [:package_roots])
use("retsu", %i[first flat_map size])
use("shisutemu", %i[blue_exe status_of stderr_of stdout_of])

@doc """
foundation_of: The names of the bidamas whose lock records `tier(:foundation)`,
sorted. A lock with no tier is an extension, outside the foundation.

    foundation_of([{"manifest" => {"name" => "kazu", "tier" => "foundation"}}, {"manifest" => {"name" => "fairu", "tier" => "system"}}]) #=> ["kazu"]
    foundation_of([{"manifest" => {"name" => "gamen"}}]) #=> []
"""
def foundation_of(locks)
  sort(
    map(
      (l) -> l["manifest"]["name"],
      filter((l) -> l["manifest"]["tier"] == "foundation", locks)
    )
  )
end

@doc """
locks_under: The locks of every package.
"""
def locks_under(root)
  depth = size(split(root, "/")) + 2
  paths = filter(
    (p) -> ends_with?(p, "/Bluefile.lock") and size(split(p, "/")) == depth,
    walk_dir(root)
  )
  map((p) -> json_read(read_file(p)), paths)
end

@doc """
rank: The order in which a word is taken as the first of its shape.
"""
def rank(fact, foundation)
  if member?(fact["scope"], foundation)
    "0/#{fact["scope"]}/#{fact["name"]}"
  else
    "1/#{fact["scope"]}/#{fact["name"]}"
  end
end

@doc """
home_of: The word that a shape belongs to.
"""
def home_of(facts, foundation)
  first(sort_keyed((f) -> rank(f, foundation), facts))
end

@doc """
row_of: A shape with its word.
"""
def row_of(fact, foundation)
  [
    take_chars(fact["shape"]),
    "#{fact["scope"]}::#{fact["name"]}",
    member?(fact["scope"], foundation)
  ]
end

@doc """
take_chars: The short form of a shape.
"""
def take_chars(shape)
  join(take(16, chars(shape)), "")
end

@doc """
rows_of: Every shape with its word.
"""
def rows_of(facts, foundation)
  homes = map(
    (e) -> home_of(e[1], foundation),
    map_entries(blue::group_by(facts, (f) -> f["shape"]))
  )
  sort_keyed((r) -> r[0], map((h) -> row_of(h, foundation), homes))
end

@doc """
facts_under: Every word with its shape.
"""
def facts_under(root)
  r = exec_capture(blue_exe, "census", "--reuse", "--facts", root)
  if status_of(r) != 0
    raise(:word_shapes, stderr_of(r))
  end
  map(json_read, filter((l) -> l != "", split(stdout_of(r), line_break)))
end

@doc """
PROGRAMS: How the scope of a program begins.
"""
PROGRAMS = "%root:"

@doc """
words: the facts that are words of the distribution: a definition of a program, a file under a root rather than in a bidama (zenbu/cli's verbs, a corpus), is no word.

    words([{"scope" => "%root:zenbu/cli/status.b", "name" => "b_files"}, {"scope" => "kazu", "name" => "sum"}]) #=> [{"scope" => "kazu", "name" => "sum"}]
"""
def words(facts)
  filter((f) -> not starts_with?(f["scope"], PROGRAMS), facts)
end

@doc """
rendered: The shapes as a file.
"""
def rendered(rows)
  join(map((r) -> "#{r[0]}\t#{r[1]}\t#{r[2]}#{line_break}", rows), "")
end

@doc """
roots_of: Where packages are.
"""
def roots_of(gen_root, blue_path)
  package_roots(path_join(gen_root, "bidamas"), blue_path)
end

@doc """
main: Writes the shapes.
"""
def main()
  roots = roots_of(getenv("GEN_ROOT", "."), getenv("BLUE_PATH", ""))
  write_file(
    getenv("GEN_OUT", "bidamas/zenbu/word-shapes.tsv"),
    rendered(
      rows_of(
        words(flat_map(roots, facts_under)),
        foundation_of(flat_map(roots, locks_under))
      )
    )
  )
end

test "the roots are the checkout's bidamas, then each BLUE_PATH root, once"
  assert roots_of("/r", "") == ["/r/bidamas"]
  assert roots_of("/r", "/a::/r/bidamas:/b") == %w[/r/bidamas /a /b]
end

@doc """
fact: A word for the tests.
"""
def fact(scope, name, shape)
  {"scope" => scope, "name" => name, "shape" => shape}
end

@doc """
FOUNDATION: The packages that come first, for the tests.
"""
FOUNDATION = %w[kazu retsu]

test "each row renders as one tab-separated line, and no row as nothing"
  assert rendered([]) == ""
  assert rendered(
    [["0123456789abcdef", "kazu::sum", true], ["ff", "a::x", false]]
  ) ==
    "0123456789abcdef\tkazu::sum\ttrue#{line_break}ff\ta::x\tfalse#{line_break}"
end

test "a corpus program's definition is no word"
  facts = [
    {"scope" => "%root:seikai/corpus/pilot2.b", "name" => "pilot2"},
    {"scope" => "seikai", "name" => "run"}
  ]
  assert words(facts) == [{"scope" => "seikai", "name" => "run"}]
end

test "no definition is no row"
  assert rows_of([], FOUNDATION) == []
end

test "one shape is one row, its home the foundation bidama"
  rows = rows_of(
    [fact("souji", "sum", "aa"), fact("kazu", "sum", "aa")],
    FOUNDATION
  )
  assert size(rows) == 1
  assert first(rows) == ["aa", "kazu::sum", true]
end

test "a shape only domain bidamas hold has the first as its home, marked domain"
  rows = rows_of(
    [fact("shomei", "side", "bb"), fact("empresa", "pair", "bb")],
    FOUNDATION
  )
  assert first(rows) == ["bb", "empresa::pair", false]
end

test "rows are sorted by shape, and a shape is cut to sixteen digits"
  long = "0123456789abcdef0123"
  rows = rows_of([fact("a", "x", "ff"), fact("a", "y", long)], FOUNDATION)
  assert map((r) -> r[0], rows) == %w[0123456789abcdef ff]
end

test "the foundation is what the locks declare, and only that"
  locks = [
    {"manifest" => {"name" => "ronri", "tier" => "foundation"}},
    {"manifest" => {"name" => "kazu", "tier" => "foundation"}},
    {"manifest" => {"name" => "shisutemu", "tier" => "system"}},
    {"manifest" => {"name" => "gamen"}}
  ]
  assert foundation_of(locks) == %w[kazu ronri]
  assert foundation_of([]) == []
end

test "the distribution's foundation holds ronri, which shuugou and junjo use"
  roots = roots_of(getenv("GEN_ROOT", "."), getenv("BLUE_PATH", ""))
  found = foundation_of(flat_map(roots, locks_under))
  assert member?("ronri", found)
  assert member?("kazu", found)
  assert not member?("shisutemu", found)
end
