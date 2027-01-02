@moduledoc """
status: project health, the SDLC's `git status` (`docs/SDLC.md` §2 row S5).
`blue status [DIR] [--json]` reads the project at DIR (`.` by default): every
`generate` rendering is rebuilt into a temporary directory and compared byte
for byte with the tracked file, every `.b` file under DIR is checked and the
findings tallied per rule, the `test` blocks are counted and the suite is
run, and the lock is read for freshness and the sources it pins. `--json`
writes the same report as one JSON object. The exit status is the verdict:
failure when a rendering is stale, missing or failed, the lock is stale or
leaves a source unpinned or stray, a check finding is an error, or a test
fails. Nothing is written outside the temporary directory.

    tally_of("6 test(s): 5 passed, 0 failed, 1 skipped") #=> {total: 6, passed: 5, failed: 0, skipped: 1, cached: 0}
"""

use("moji", %i[after_first before_first lines])
use("mokuroku", [:tests_in_text])

use(
  "retsu",
  %i[count_where find_first first flat_map is_empty last reject size]
)

use("shisutemu", %i[blue_exe read_or status_of stdout_of])

@doc """
manifest_at: the manifest a directory's Bluefile.lock records, nil when no
lock is there.

    manifest_at("/nonexistent-status") #=> nil
"""
def manifest_at(dir)
  lock = path_join(dir, "Bluefile.lock")
  if path_exists(lock)
    json_get(json_parse(read_file(lock)), :manifest)
  end
end

@doc """
entries_of: the entries of a parsed JSON value: itself when it is a pair
list, its entries when a map holds it, [] when nil. gen/regen.b carries the
same totality.

    entries_of({"r" => {"output" => "o.md"}}) #=> [["r", {"output" => "o.md"}]]
    entries_of(nil) #=> []
"""
def entries_of(obj)
  if obj.nil?
    []
  elsif list?(obj)
    obj
  else
    map_entries(obj)
  end
end

@doc """
generated_of: [name, output, program] for every `generate` the manifest
records, as gen/regen.b reads them.

    generated_of(json_parse("{\"generated\": {\"r\": {\"output\": \"o.md\", \"program\": \"g.b\"}}}")) #=> [["r", "o.md", "g.b"]]
    generated_of(json_parse("{\"sources\": {}}")) #=> []
"""
def generated_of(manifest)
  g = json_get(manifest, :generated)
  if g.nil?
    []
  else
    map(
      fn(e)
        [first(e), json_get(last(e), :output), json_get(last(e), :program)]
      end,
      entries_of(g)
    )
  end
end

@doc """
source_names: the names a Bluefile's `source(...)` rows declare.

    source_names("source(\"dogu\", \"github:pleme-io/dogu\", \"bidamas\")") #=> ["dogu"]
    source_names("") #=> []
"""
def source_names(text)
  map(
    (l) -> first(split(after_first(l, "\""), "\"")),
    filter((l) -> starts_with?(trim(l), "source("), lines(text))
  )
end

@doc """
pinned_names: the sources the manifest pins, by name.

    pinned_names(json_parse("{\"sources\": {\"dogu\": {\"rev\": \"abc\"}}}")) #=> ["dogu"]
"""
def pinned_names(manifest)
  map(first, entries_of(json_get(manifest, :sources)))
end

@doc """
gap_of: where declared and pinned sources disagree: the unpinned, then the
stray.

    gap_of(["a", "b"], ["b", "c"]) #=> [["a"], ["c"]]
    gap_of([], []) #=> [[], []]
"""
def gap_of(declared, pinned)
  [
    reject((n) -> member?(n, pinned), declared),
    reject((n) -> member?(n, declared), pinned)
  ]
end

@doc """
b_files: every `.b` file under `dir`, sorted.

    b_files("/nonexistent-status") #=> []
"""
def b_files(dir)
  sort_keyed((p) -> p, filter((p) -> path_extension(p) == "b", walk_dir(dir)))
end

@doc """
diagnostic?: whether a `blue check --format json` line is a diagnostic: a
JSON object that carries a code. A banner or a torn line is not one.

    diagnostic?("{\"code\": \"B0001\", \"severity\": \"error\"}") #=> true
    diagnostic?("blue: something else") #=> false
    diagnostic?("") #=> false
"""
def diagnostic?(l)
  if l == ""
    false
  else
    j = json_parse(l) rescue nil
    not j.nil? and not json_get(j, :code).nil?
  end
end

@doc """
findings_of: [code, severity] for each diagnostic line a `blue check --format
json` run prints; a line that is not a diagnostic is dropped, never guessed
at.

    findings_of("{\"code\": \"B0001\", \"severity\": \"error\"}") #=> [["B0001", "error"]]
    findings_of("blue: something else\n") #=> []
    findings_of("") #=> []
"""
def findings_of(text)
  map(
    fn(l)
      j = json_parse(l)
      [json_get(j, :code), json_get(j, :severity)]
    end,
    filter(diagnostic?, lines(text))
  )
end

@doc """
tally_rows: [code, errors, warnings] per rule the findings name, by code.

    tally_rows([["B0002", "warning"], ["B0001", "error"], ["B0002", "error"]]) #=> [["B0001", 1, 0], ["B0002", 1, 1]]
    tally_rows([]) #=> []
"""
def tally_rows(pairs)
  map(
    fn(code)
      mine = filter((p) -> first(p) == code, pairs)
      [
        code,
        count_where((p) -> last(p) == "error", mine),
        count_where((p) -> last(p) == "warning", mine)
      ]
    end,
    sort_keyed((c) -> c, distinct(map(first, pairs)))
  )
end

@doc """
labelled: the count a suite summary gives `label`, 0 when it gives none.

    labelled("6 test(s): 5 passed, 1 skipped", "skipped") #=> 1
    labelled("6 test(s): 5 passed", "cached") #=> 0
"""
def labelled(line, label)
  hit = find_first(
    (p) -> ends_with?(p, " #{label}"),
    split(after_first(line, ":"), ", ")
  )
  if hit.nil?
    0
  else
    to_int(before_first(trim(hit), " "))
  end
end

@doc """
tally_of: the counts a suite summary carries — total, passed, failed,
skipped, cached — nil when the text holds no summary.

    tally_of("6 test(s): 5 passed, 0 failed, 1 skipped") #=> {total: 6, passed: 5, failed: 0, skipped: 1, cached: 0}
    tally_of("") #=> nil
"""
def tally_of(text)
  line = last(filter((l) -> contains?(l, " test(s): "), lines(text)))
  if line.nil?
    nil
  else
    {
      total: to_int(
        last(
          filter((p) -> p != "", split(before_first(line, " test(s):"), " "))
        )
      ),
      passed: labelled(line, "passed"),
      failed: labelled(line, "failed"),
      skipped: labelled(line, "skipped"),
      cached: labelled(line, "cached")
    }
  end
end

@doc """
verdict_of: Whether a generated file is what its program writes today.
"""
def verdict_of(dir, tmp, row)
  fresh = path_join(tmp, "#{first(row)}.out")
  cap = exec_with_env(
    [["GEN_OUT", fresh]],
    "env",
    "-C",
    dir,
    blue_exe,
    "run",
    "--quiet",
    row[2]
  )
  if status_of(cap) != 0
    "failed"
  elsif not path_exists(path_join(dir, row[1]))
    "missing"
  elsif read_or(fresh, nil) == read_file(path_join(dir, row[1]))
    "fresh"
  else
    "stale"
  end
end

@doc """
renderings_of: Every generated file of a project with its verdict.
"""
def renderings_of(dir, manifest)
  tmp = temp_dir("blue-status")
  map(
    (row) -> [first(row), row[1], verdict_of(dir, tmp, row)],
    generated_of(manifest)
  )
end

@doc """
check_of: How many files a project has and what the checker says about them.
"""
def check_of(dir)
  caps = map(
    (f) -> exec_capture(blue_exe, "check", "--format", "json", f),
    b_files(dir)
  )
  {
    files: size(b_files(dir)),
    rows: tally_rows(flat_map(caps, (cap) -> findings_of(stdout_of(cap))))
  }
end

@doc """
block_count: How many tests a project holds.
"""
def block_count(dir)
  reduce((n, f) -> n + tests_in_text(read_or(f, "")), 0, b_files(dir))
end

@doc """
suite_of: How the tests of a project came out.
"""
def suite_of(dir)
  cap = exec_capture(blue_exe, "test", dir)
  {ran: status_of(cap), tally: tally_of(stdout_of(cap))}
end

@doc """
lock_of: Whether the lock still says what the Bluefile says.
"""
def lock_of(dir, manifest)
  cap = exec_capture(
    blue_exe,
    "bluefile",
    "--confirm",
    path_join(dir, "Bluefile")
  )
  out = lines(stdout_of(cap))
  gaps = gap_of(
    source_names(read_or(path_join(dir, "Bluefile"), "")),
    pinned_names(manifest)
  )
  {
    status: if is_empty(out)
      "unconfirmed"
    else
      json_get(json_parse(first(out)), :status)
    end,
    unpinned: first(gaps),
    stray: last(gaps)
  }
end

@doc """
report_of: Everything there is to say about the state of a project.
"""
def report_of(dir)
  manifest = manifest_at(dir)
  {
    dir:,
    renderings: renderings_of(dir, manifest),
    check: check_of(dir),
    blocks: block_count(dir),
    suite: suite_of(dir),
    lock: lock_of(dir, manifest)
  }
end

@doc """
counts_of: the renderings whose verdict is `verdict`.

    counts_of([["r", "o.md", "stale"]], "stale") #=> 1
"""
def counts_of(renderings, verdict)
  count_where((r) -> last(r) == verdict, renderings)
end

@doc """
rendering_line: the summary row of the renderings section.

    rendering_line([]) #=> "renderings  0 declared: 0 fresh, 0 stale, 0 missing, 0 failed"
"""
def rendering_line(renderings)
  "renderings  #{size(renderings)} declared: #{counts_of(renderings, "fresh")} fresh, #{counts_of(renderings, "stale")} stale, #{counts_of(renderings, "missing")} missing, #{counts_of(renderings, "failed")} failed"
end

@doc """
lock_line: the summary row of the lock section.

    lock_line({status: "fresh", unpinned: [], stray: []}) #=> "lock        fresh; 0 unpinned, 0 stray"
"""
def lock_line(lock)
  "lock        #{lock[:status]}; #{size(lock[:unpinned])} unpinned, #{size(lock[:stray])} stray"
end

@doc """
check_line: the summary row of the check section.

    check_line({files: 2, rows: [["B0001", 1, 0]]}) #=> "check       2 files: 1 error, 0 warnings"
"""
def check_line(check)
  errors = reduce((n, r) -> n + r[1], 0, check[:rows])
  warnings = reduce((n, r) -> n + r[2], 0, check[:rows])
  "check       #{check[:files]} files: #{errors} error#{if errors == 1
  ""
else
  "s"
end}, #{warnings} warnings"
end

@doc """
suite_line: the row of the tests section; `blocks` counted from the tree, the
rest from the suite's summary.

    suite_line(3, {ran: 0, tally: {total: 3, passed: 3, failed: 0, skipped: 0, cached: 0}}) #=> "tests       3 blocks; suite: 3 passed, 0 failed, 0 skipped"
    suite_line(3, {ran: 1, tally: nil}) #=> "tests       3 blocks; suite: did not run"
"""
def suite_line(blocks, suite)
  t = suite[:tally]
  tail = if t.nil?
    "did not run"
  else
    "#{t[:passed]} passed, #{t[:failed]} failed, #{t[:skipped]} skipped"
  end
  "tests       #{blocks} blocks; suite: #{tail}"
end

@doc """
render: the human report, one line per row, the renderings that are not
fresh named under the summary.

    render({renderings: [], check: {files: 0, rows: []}, blocks: 0, suite: {ran: 0, tally: nil}, lock: {status: "fresh", unpinned: [], stray: []}}) #=> unlines(["renderings  0 declared: 0 fresh, 0 stale, 0 missing, 0 failed", "lock        fresh; 0 unpinned, 0 stray", "check       0 files: 0 errors, 0 warnings", "tests       0 blocks; suite: did not run"])
"""
def render(report)
  bad = map(
    (r) -> "  #{last(r)}  #{r[1]}",
    filter((r) -> last(r) != "fresh", report[:renderings])
  )
  rules = map(
    fn(r)
      "  #{first(r)}  #{r[1]} error#{if r[1] == 1
  ""
else
  "s"
end}, #{r[2]} warnings"
    end,
    report[:check][:rows]
  )
  unlines(
    append(
      [
        rendering_line(report[:renderings]),
        lock_line(report[:lock]),
        check_line(report[:check]),
        suite_line(report[:blocks], report[:suite])
      ],
      bad,
      rules
    )
  )
end

@doc """
healthy?: the verdict the report earns: every rendering fresh, the lock
fresh with no source gap, no check error, and a suite that ran with no
failure.

    healthy?({renderings: [], check: {files: 0, rows: []}, suite: {ran: 0, tally: {failed: 0}}, lock: {status: "fresh", unpinned: [], stray: []}}) #=> true
    healthy?({renderings: [["r", "o.md", "stale"]], check: {files: 1, rows: []}, suite: {ran: 0, tally: {failed: 0}}, lock: {status: "fresh", unpinned: [], stray: []}}) #=> false
"""
def healthy?(report)
  counts_of(report[:renderings], "fresh") == size(report[:renderings]) and
    report[:lock][:status] == "fresh" and
    is_empty(report[:lock][:unpinned]) and
    is_empty(report[:lock][:stray]) and
    reduce((n, r) -> n + r[1], 0, report[:check][:rows]) == 0 and
    not report[:suite][:tally].nil? and
    report[:suite][:tally][:failed] == 0
end

@doc """
main: Prints the state of a project, as text or as JSON.
"""
def main(args)
  plain = filter((a) -> not starts_with?(a, "--"), args)
  dir = if is_empty(plain)
    "."
  else
    first(plain)
  end
  target = if starts_with?(dir, "/")
    dir
  else
    path_join(cwd, dir)
  end
  manifest = manifest_at(target)
  if manifest.nil?
    write_stderr(
      unlines(
        [
          "blue status: no Bluefile.lock at #{target}; run `blue lock #{target}` first"
        ]
      )
    )
    false
  else
    report = report_of(target)
    if member?("--json", args)
      write_stdout(concat(json_write(report), line_break))
    else
      write_stdout(render(report))
    end
    healthy?(report)
  end
end

test "the lock's manifest is read where a lock exists, nil where none does"
  dir = temp_dir("status-manifest")
  write_file(
    path_join(dir, "Bluefile.lock"),
    "{\"manifest\": {\"generated\": {\"r\": {\"output\": \"o.md\", \"program\": \"g.b\"}}}}"
  )
  assert generated_of(manifest_at(dir)) == [%w[r o.md g.b]]
  assert manifest_at(temp_dir("status-manifest-empty")).nil?
end

test "a rendering the generator reproduces is fresh; a touched one is stale"
  if self_exe != nil
    dir = temp_dir("status-render")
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
    assert status_of(exec_capture(blue_exe, "lock", dir)) == 0
    assert lock_of(dir, manifest_at(dir)) ==
      {status: "fresh", unpinned: [], stray: []}
    assert first(renderings_of(dir, manifest_at(dir))) ==
      %w[made made.txt missing]
    assert status_of(
      exec_with_env(
        [%w[GEN_OUT made.txt]],
        "env",
        "-C",
        dir,
        blue_exe,
        "run",
        "--quiet",
        "gen.b"
      )
    ) == 0
    assert first(renderings_of(dir, manifest_at(dir))) ==
      %w[made made.txt fresh]
    write_file(path_join(dir, "made.txt"), "hand-edited")
    assert first(renderings_of(dir, manifest_at(dir))) ==
      %w[made made.txt stale]
    assert verdict_of(dir, temp_dir("status-failed"), %w[x made.txt nope.b]) ==
      "failed"
  end
end

test "check findings tally per rule, errors and warnings apart"
  one = "{\"code\": \"B0001\", \"severity\": \"error\"}"
  two = "{\"code\": \"B0002\", \"severity\": \"warning\"}"
  text = unlines([one, two, one])
  assert findings_of(text) ==
    [%w[B0001 error], %w[B0002 warning], %w[B0001 error]]
  assert tally_rows(findings_of(text)) == [["B0001", 2, 0], ["B0002", 0, 1]]
  assert tally_rows(findings_of("")) == []
end

test "the suite summary is read with each count apart"
  assert tally_of("6 test(s): 5 passed, 0 failed, 1 skipped") ==
    {total: 6, passed: 5, failed: 0, skipped: 1, cached: 0}
  assert tally_of("1 test(s): 0 passed, 0 failed, 1 cached") ==
    {total: 1, passed: 0, failed: 0, skipped: 0, cached: 1}
  assert tally_of("").nil?
end

test "declared and pinned sources leave their gap named"
  assert source_names("source(\"dogu\", \"github:pleme-io/dogu\", \"bidamas\")") ==
    ["dogu"]
  assert pinned_names(
    json_parse("{\"sources\": {\"dogu\": {\"rev\": \"abc\"}}}")
  ) == ["dogu"]
  assert pinned_names(json_parse("{\"sources\": {}}")) == []
  assert gap_of(%w[a b], %w[b c]) == [["a"], ["c"]]
end

test "test blocks are counted over the tree, and the sweep tallies what a broken file trips"
  dir = temp_dir("status-blocks")
  write_program(
    path_join(dir, "one.b"),
    unlines(
      [
        "test \"one\"",
        "  assert true",
        "end",
        "",
        "test \"two\"",
        "  assert true",
        "end"
      ]
    )
  )
  write_program(
    path_join(dir, "two.b"),
    unlines(["test \"three\"", "  assert true", "end"])
  )
  assert b_files(dir) == [path_join(dir, "one.b"), path_join(dir, "two.b")]
  assert block_count(dir) == 3
  if self_exe != nil
    write_program(
      path_join(dir, "bad.b"),
      unlines(["def f(x)", "  lenght(x)", "end"])
    )
    ck = check_of(dir)
    assert ck[:files] == 3
    assert member?(["B0001", 1, 0], ck[:rows])
    s = suite_of(dir)
    assert s[:ran] == 0
    assert s[:tally][:total] == 3
  end
end

test "the human report renders one line per row and the verdict follows the report"
  report = {
    renderings: [%w[r o.md stale]],
    check: {files: 1, rows: [["B0001", 1, 0]]},
    blocks: 2,
    suite: {
      ran: 0,
      tally: {total: 2, passed: 1, failed: 1, skipped: 0, cached: 0}
    },
    lock: {status: "stale", unpinned: ["dogu"], stray: []}
  }
  assert rendering_line(report[:renderings]) ==
    "renderings  1 declared: 0 fresh, 1 stale, 0 missing, 0 failed"
  assert lock_line(report[:lock]) == "lock        stale; 1 unpinned, 0 stray"
  assert check_line(report[:check]) ==
    "check       1 files: 1 error, 0 warnings"
  assert suite_line(report[:blocks], report[:suite]) ==
    "tests       2 blocks; suite: 1 passed, 1 failed, 0 skipped"
  assert contains?(render(report), "  stale  o.md")
  assert not healthy?(report)
end

main(argv)
