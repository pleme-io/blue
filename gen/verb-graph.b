use(
  "mokuroku",
  %i[
    blue_path_roots
    graph_findings
    graph_findings_live
    graph_from_tsv
    graph_load
    graph_verdict
    unbound_probe
    untested_probe
  ]
)

use("retsu", %i[concat_lists first reject size])
use("shisutemu", %i[status_of stderr_of stdout_of])

@doc """
graph_home: Where the graph of words is kept.
"""
def graph_home()
  mokuroku::graph_home(getenv("BLUE_PATH", ""))
end

@doc """
fixture: A graph for the tests.
"""
def fixture(name)
  d = path_join(graph_home, "fixtures/#{name}")
  graph_from_tsv(
    read_file(path_join(d, "verbs.tsv")),
    read_file(path_join(d, "edges.tsv")),
    read_file(path_join(d, "contracts.tsv"))
  )
end

@doc """
lines_of: What is wrong with a graph, as lines.
"""
def lines_of(g)
  map((f) -> "#{f[:kind]}\t#{f[:subject]}", graph_findings(g))
end

test "the committed graph loads without one refusal"
  g = graph_load(graph_home)
  assert g[:refusals] == []
  assert size(g[:verbs]) > 2000
  assert size(g[:edges]) > 4000
  assert size(g[:spaces]) > 100
  assert size(g[:vocab]) > 300
end

test "the committed graph breaks no gate beyond the debt it recorded"
  g = graph_load(graph_home)
  baseline = read_file(path_join(graph_home, "graph.baseline"))
  found = graph_findings_live(g, self_exe)
  assert size(found) > 0
  assert graph_verdict(found, baseline) == []
end

test "one bad row per gate is named by that gate"
  assert lines_of(fixture("red")) ==
    [
      "g1-meaning\tfairu::read fairu::slurp",
      "g2-vocab\tfairu::fetch",
      "g4-cycle\ta::x",
      "g4-cycle\ta::y",
      "g4-wave\tfairu::write -> deeta::read",
      "g7-inverse\tjisho::put",
      "g9-dangling\tfairu::rd",
      "g9-relation\tfairu::read frobs fairu::write"
    ]
end

test "the same fixture with its bad rows removed breaks no gate"
  assert lines_of(fixture("green")) == []
  assert fixture("green")[:refusals] == []
end

@doc """
live_lines_of: The same, where blue itself is asked too.
"""
def live_lines_of(g)
  map((f) -> "#{f[:kind]}\t#{f[:subject]}", graph_findings_live(g, self_exe))
end

test "every exists row of the committed graph resolves in a live interpreter"
  g = graph_load(graph_home)
  assert unbound_probe(g, self_exe) == []
end

test "one exists row no bidama defines is named by the live probe, and no other row is"
  assert live_lines_of(fixture("unbound")) ==
    ["g10-unbound\tmoji::nothere", "g11-untested\tmoji::nothere"]
end

test "the same fixture with its unbound row removed breaks no gate"
  g = fixture("unbound")
  kept = assoc(g, :verbs, reject((r) -> r[:verb] == "nothere", g[:verbs]))
  assert live_lines_of(kept) == []
end

test "a probe with no blue to run it raises instead of reporting nothing"
  r = unbound_probe(fixture("unbound"), nil) rescue "caught"
  assert r == "caught"
  s = unbound_probe(fixture("unbound"), "/nonexistent/blue") rescue "caught"
  assert s == "caught"
end

@doc """
zed_root: A package for the tests.
"""
def zed_root(tested)
  root = path_join(temp_dir("verb-graph-zed"), "verb-graph-zed")
  rm_rf(root)
  mkdir_p(path_join(root, "zed"))
  write_file(
    path_join(root, "zed/Bluefile"),
    unlines(["package(\"zed\", \"0.1.0\")"])
  )
  write_program(
    path_join(root, "zed/zed.b"),
    join_lines(
      [
        "def lower(s)",
        "  s",
        "end",
        "",
        "def upper(s)",
        "  s",
        "end",
        "",
        "def title(s)",
        "  s",
        "end",
        "",
        tested
      ]
    )
  )
  root
end

@doc """
untested_lines: The words of that package without a test.
"""
def untested_lines(tested)
  root = zed_root(tested)
  found = untested_probe(fixture("untested"), [root])
  rm_rf(root)
  map((f) -> "#{f[:kind]}\t#{f[:subject]}", found)
end

test "one exists row with no unit test is named by the test probe, and no other row is"
  assert untested_lines(
    unlines(["test \"lower\"", "  assert lower(\"A\") == \"a\"", "end"])
  ) == ["g11-untested\tzed::upper"]
  assert untested_lines("") ==
    ["g11-untested\tzed::lower", "g11-untested\tzed::upper"]
end

test "the same package with a test for each exists row breaks no gate"
  assert untested_lines(
    unlines(
      [
        "test \"both\"",
        "  assert lower(\"A\") == \"a\"",
        "  assert upper(\"a\") == \"A\"",
        "end"
      ]
    )
  ) == []
end

test "a verb named only in a string, a comment or a def body is not tested"
  assert untested_lines(
    unlines(
      [
        "test \"words\"",
        "  # lower(x)",
        "  assert \"lower(x) upper(x)\" == \"lower(x) upper(x)\" # upper(y)",
        "end"
      ]
    )
  ) == ["g11-untested\tzed::lower", "g11-untested\tzed::upper"]
end

test "an untested exists row is debt the baseline holds and never lets grow"
  found = untested_probe(fixture("untested"), [zed_root("")])
  assert size(found) == 2
  assert size(graph_verdict(found, "")) > 0
  assert graph_verdict(found, unlines(["g11-untested: zed 2"])) == []
  assert size(graph_verdict(found, unlines(["g11-untested: zed 1"]))) > 0
end

test "every exists row of the committed graph is tested, beyond the debt recorded"
  g = graph_load(graph_home)
  baseline = read_file(path_join(graph_home, "graph.baseline"))
  found = untested_probe(g, blue_path_roots(getenv("BLUE_PATH", "")))
  assert graph_verdict(found, baseline) == []
end

test "a probe with no bidama to read raises instead of calling every verb untested"
  r = untested_probe(fixture("untested"), []) rescue "caught"
  assert r == "caught"
end

@doc """
verbs_program: The program that shows the graph.
"""
def verbs_program()
  root = getenv("GEN_ROOT", cwd)
  base = if starts_with?(root, "/")
    root
  else
    path_join(cwd, root)
  end
  path_join(base, "bidamas/zenbu/cli/verbs.b")
end

@doc """
verbs_run: Runs it. It raises when the program failed.
"""
def verbs_run(args)
  cap = exec_capture(self_exe, "run", "--quiet", verbs_program, *args)
  if status_of(cap) != 0
    raise(
      :verbs,
      "blue verbs #{join(args, " ")}: #{stderr_of(cap)}#{stdout_of(cap)}"
    )
  end
  cap
end

@doc """
unlike: A value that differs from the default.
"""
def unlike(type, default)
  if type == "str" or type == "strnil"
    "kept by import"
  elsif type == "bool"
    not default
  else
    raise(
      :unlike,
      "a #{type} row field has no value unlike its default here: give the import round trip one"
    )
  end
end

@doc """
with_every_field: A row with every field filled.
"""
def with_every_field(word, values)
  mokuroku::row_model(
    word,
    reduce(
      (acc, f) -> assoc(acc, first(f), unlike(f[1], f[3])),
      values,
      reject((f) -> f[2], get(mokuroku::row_specs, word)[:fields])
    )
  )
end

@doc """
import_fixture: A graph for the tests of reading and writing.
"""
def import_fixture()
  root = path_join(temp_dir("verb-graph-import"), "verb-graph-import")
  rm_rf(root)
  dir = path_join(root, "graph")
  mkdir_p(dir)
  verb = {
    "space" => "zed",
    "kind" => "pure",
    "shape" => "lower(s) -> str",
    "laterals" => [],
    "fleet" => nil,
    "today" => "planned",
    "wave" => 0,
    "origin" => "A"
  }
  g = {
    spaces: [
      with_every_field("space", {"name" => "zed", "status" => "ratified"})
    ],
    verbs: [
      with_every_field("verb", assoc(verb, "verb", "lower")),
      mokuroku::row_model(
        "verb",
        {
          **verb,
          "verb" => "upper",
          "shape" => "upper(s) -> str",
          "meaning" => "the text in upper case",
          "contract" => nil,
          "enabled" => true,
          "replaced_by" => nil
        }
      )
    ],
    edges: [],
    vocab: [],
    laterals: []
  }
  written = map(
    fn(w)
      path = path_join(dir, first(w))
      write_file(path, w[1])
      path
    end,
    mokuroku::graph_writes(g)
  )
  cap = exec_capture(self_exe, "fmt", "--write", *written)
  if status_of(cap) != 0
    raise(:fixture, "blue fmt --write: #{stderr_of(cap)}")
  end
  root
end

@doc """
row_texts: The files of a graph.
"""
def row_texts(dir)
  map((p) -> [path_basename(p), read_file(p)], mokuroku::graph_files(dir))
end

@doc """
import_round_trip: Whether a graph is the same after it was written and read.
"""
def import_round_trip(flags)
  root = import_fixture
  dir = path_join(root, "graph")
  out = path_join(root, "tsv")
  before = row_texts(dir)
  verbs_run(["export", "--dir", dir, "--out", out])
  verbs_run(
    concat_lists(
      concat_lists(["import", "--dir", dir], flags),
      map((t) -> path_join(out, t), %w[verbs.tsv edges.tsv contracts.tsv])
    )
  )
  after = row_texts(dir)
  g = graph_load(dir)
  rm_rf(root)
  {before:, after:, graph: g}
end

test "an export then an import changes no row file, so a field the tables do not carry survives"
  r = import_round_trip([])
  assert r[:graph][:refusals] == []
  assert map((s) -> s[:gloss], r[:graph][:spaces]) == ["kept by import"]
  assert r[:after] == r[:before]
end

test "an import with --reset rebuilds the rows from the tables alone"
  r = import_round_trip(["--reset"])
  assert map((s) -> s[:gloss], r[:graph][:spaces]) == [nil]
  assert map((v) -> v[:enabled], r[:graph][:verbs]) == [true, true]
  assert r[:after] != r[:before]
end

test "a row field of a type the round trip cannot vary is refused, not skipped"
  r = unlike("int", 0) rescue "caught"
  assert r == "caught"
end
