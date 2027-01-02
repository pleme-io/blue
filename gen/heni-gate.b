use("hadome", %i[measurement orphans parse recorded render])

use(
  "heni",
  %i[
    fell?
    mutations
    report_text
    run
    score
    sound?
    stranded
    stranded_text
    survivors
  ]
)

use("moji", %i[includes trim])
use("mokuroku", [:blue_path_roots])
use("retsu", %i[find_first first flat_map is_empty last reject size])
use("shisutemu", [:read_or])
use("shuugou", [:unique])

@doc """
CAUGHT: The ledger row that says how many mutants the tests caught.
"""
CAUGHT = "heni-caught"

@doc """
TOTAL: The ledger row that says how many mutants there are.
"""
TOTAL = "heni-total"

@doc """
RECORD: The command that records the mutants that stand.
"""
RECORD = "blue gen/heni-gate.b record"

@doc """
off?: Whether this gate is turned off.
"""
def off?()
  v = getenv("BLUE_HENI_OFF")
  if v.nil?
    false
  elsif v == "1"
    true
  else
    raise(:heni_gate, "BLUE_HENI_OFF is \"#{v}\"; the one value it takes is 1")
  end
end

@doc """
bidamas_root: The directory of the packages.
"""
def bidamas_root()
  here = find_first(
    (r) -> path_exists(path_join(r, "heni/mutations")),
    blue_path_roots(getenv("BLUE_PATH", ""))
  )
  if here.nil?
    "bidamas"
  else
    here
  end
end

@doc """
specs: Every file of mutations.
"""
def specs()
  reject(
    (p) -> not ends_with?(p, ".json"),
    sort_keyed((p) -> p, walk_dir(path_join(bidamas_root, "heni/mutations")))
  )
end

@doc """
name_of: A file of mutations by its name.
"""
def name_of(spec_path)
  last(split(spec_path, "heni/mutations/"))
end

@doc """
key_of: The package that a file is for.
"""
def key_of(spec_path)
  replace(name_of(spec_path), ".json", "")
end

@doc """
chosen: The files to run: all, or the one that is asked for.
"""
def chosen(all, want)
  if want.nil?
    all
  else
    hit = filter((s) -> name_of(s) == want, all)
    if is_empty(hit)
      raise(
        :heni_gate,
        "HENI_SPEC is \"#{want}\"; no file heni/mutations/#{want} exists"
      )
    else
      hit
    end
  end
end

@doc """
target_of: What a mutation file mutates, as `{package:, test:}`: the package of its name, or, when its name is one file of a package, that file's directory with the file as the test to run.
"""
def target_of(spec_path)
  at = path_join(bidamas_root, key_of(spec_path))
  if path_exists(at) or not path_exists("#{at}.b")
    {package: at, test: nil}
  else
    parts = split(at, "/")
    {package: join(butlast(parts), "/"), test: "#{last(parts)}.b"}
  end
end

@doc """
package_of: The directory of that package.
"""
def package_of(spec_path)
  target_of(spec_path)[:package]
end

@doc """
baseline_path: Where the results are recorded.
"""
def baseline_path()
  path_join(bidamas_root, "heni/ratio.baseline")
end

@doc """
report: The result of one file of mutations.
"""
def report(spec_path)
  target = target_of(spec_path)
  run(
    {
      package: target[:package],
      mutations: mutations(json_parse(read_file(spec_path))),
      blue: self_exe,
      test: target[:test],
      tmp: temp_dir("heni")
    }
  )
end

@doc """
ratio_text: How many were caught, as text.
"""
def ratio_text(q)
  "#{to_s(q[:caught])}/#{to_s(q[:total])}"
end

@doc """
recorded_ratio: How many were caught when it was recorded, or nil.
"""
def recorded_ratio(rows, key)
  c = recorded(rows, CAUGHT, key)
  t = recorded(rows, TOTAL, key)
  if c.nil? or t.nil?
    nil
  else
    {caught: c, total: t}
  end
end

@doc """
survived_text: The mutants that no test caught.
"""
def survived_text(r)
  names = survivors(r)
  if is_empty(names)
    "no survivor, so a caught mutation was removed"
  else
    "survived: #{join(names, ", ")}"
  end
end

@doc """
problems: What is wrong with a result.
"""
def problems(rows, key, r)
  if not sound?(r)
    ["#{key}: #{trim(report_text(r))}"]
  else
    was = recorded_ratio(rows, key)
    now = score(r)
    if was.nil?
      [
        "#{key}: caught #{ratio_text(now)} and the baseline has no row for it; record it: #{RECORD}"
      ]
    elsif fell?(was, now)
      [
        "#{key}: caught #{ratio_text(now)}, below its recorded #{ratio_text(was)}; #{survived_text(r)}"
      ]
    elsif strict_refusal(rows, key, now) != nil
      [named_refusal(rows, {key:, r:})]
    else
      []
    end
  end
end

@doc """
strict_refusal: why one package's measured ratio breaks the strict profile (docs/COVERAGE.md CV5, S5): a package with a mutation file catches every mutant, so a package the baseline has no row for may record no survivor, and a recorded one never more survivors than it holds. nil when it holds.

    strict_refusal([], "kazu", {caught: 2, total: 2}) #=> nil
    strict_refusal([], "kazu", {caught: 1, total: 2}) #=> "kazu: 1 survivor(s), and the strict profile holds 0 for it"
"""
def strict_refusal(rows, key, q)
  was = recorded_ratio(rows, key)
  held = if was.nil?
    0
  else
    was[:total] - was[:caught]
  end
  now = q[:total] - q[:caught]
  if now > held
    "#{key}: #{to_s(now)} survivor(s), and the strict profile holds #{to_s(held)} for it"
  end
end

@doc """
named_refusal: strict_refusal for one measured package, with its survivors by name.

    named_refusal([], {key: "kazu", r: {results: [], caught: 0, survived: 0}}) #=> nil
"""
def named_refusal(rows, m)
  why = strict_refusal(rows, m[:key], score(m[:r]))
  if why != nil
    "#{why}; #{survived_text(m[:r])}"
  end
end

@doc """
survivors_held: the survivors a baseline holds as debt, across every package: the strict profile's ratchet, which only falls.

    survivors_held(parse("heni-caught: a 1\nheni-total: a 3\n")) #=> 2
"""
def survivors_held(rows)
  reduce(
    fn(n, k)
      q = recorded_ratio(rows, k)
      if q.nil?
        n
      else
        n + q[:total] - q[:caught]
      end
    end,
    0,
    unique(map((r) -> r[:key], rows))
  )
end

@doc """
rose?: Whether more were caught than is recorded.
"""
def rose?(rows, key, r)
  was = recorded_ratio(rows, key)
  was != nil and sound?(r) and fell?(score(r), was)
end

@doc """
measure: The result of each file.
"""
def measure(paths)
  map((s) -> {key: key_of(s), r: report(s)}, paths)
end

@doc """
judge: What is wrong with all of them.
"""
def judge(rows, measured)
  flat_map(measured, (m) -> problems(rows, m[:key], m[:r]))
end

@doc """
advisories: What may be recorded now.
"""
def advisories(rows, measured, keys)
  append(
    map(
      (m) -> "#{m[:key]}: caught ratio rose; bank it: #{RECORD}",
      filter((m) -> rose?(rows, m[:key], m[:r]), measured)
    ),
    map(
      fn(k)
        "#{k}: recorded, and no mutation file names it; drop it: #{RECORD}"
      end,
      orphans(rows, CAUGHT, keys)
    )
  )
end

@doc """
rendered: The results as rows.
"""
def rendered(measured)
  entries(measured, [])
end

@doc """
kept: the rows of a baseline whose key no measured package names, as entries, so a run that measured one spec rewrites that spec's rows and keeps every other.

    kept(parse("heni-caught: a 1\nheni-total: a 2\n"), []) #=> [{key: "a", caught: 1, total: 2}]
"""
def kept(rows, measured)
  names = map((m) -> m[:key], measured)
  map(
    fn(k)
      {
        key: k,
        caught: recorded(rows, CAUGHT, k),
        total: recorded(rows, TOTAL, k)
      }
    end,
    reject((k) -> member?(k, names), unique(map((r) -> r[:key], rows)))
  )
end

@doc """
entries: The results as rows, with the rows of others.
"""
def entries(measured, others)
  join(
    map(
      fn(e)
        concat(
          render(CAUGHT, [measurement(e[:key], e[:caught])]),
          render(TOTAL, [measurement(e[:key], e[:total])])
        )
      end,
      sort_keyed(
        (e) -> e[:key],
        append(
          others,
          map(
            fn(m)
              q = score(m[:r])
              {key: m[:key], caught: q[:caught], total: q[:total]}
            end,
            measured
          )
        )
      )
    ),
    ""
  )
end

@doc """
baseline_text: The record with new results.
"""
def baseline_text(old, receipt, measured, partial)
  notes = append(
    filter((l) -> starts_with?(l, "#"), split(old, line_break)),
    if receipt.nil?
      []
    else
      ["# receipt: #{receipt}"]
    end
  )
  body = if partial
    entries(measured, kept(parse(old), measured))
  else
    rendered(measured)
  end
  if is_empty(notes)
    body
  else
    concat(unlines(notes), body)
  end
end

@doc """
receipt_of: The reason that was given, or nil.
"""
def receipt_of(args)
  at = position("--receipt", args)
  if at < 0
    nil
  else
    args[at + 1] rescue nil
  end
end

@doc """
record: Records the results, and refuses a fall without a reason.
"""
def record(receipt)
  path = baseline_path
  old = read_or(path, "")
  rows = parse(old)
  want = getenv("HENI_SPEC")
  measured = measure(chosen(specs, want))
  unsound = filter((m) -> not sound?(m[:r]), measured)
  fell = filter(
    fn(m)
      was = recorded_ratio(rows, m[:key])
      was != nil and fell?(was, score(m[:r]))
    end,
    measured
  )
  strict = filter((x) -> x != nil, map((m) -> named_refusal(rows, m), measured))
  if not is_empty(unsound)
    write_stderr(unlines(judge([], unsound)))
    write_stderr(unlines(["refused: a run that is not sound records nothing"]))
    exit_with(1)
  elsif not is_empty(strict)
    write_stderr(unlines(strict))
    write_stderr(
      unlines(
        ["refused: the strict profile records no new survivor, with or without a receipt; write the test that catches it"]
      )
    )
    exit_with(1)
  elsif not is_empty(fell) and receipt.nil?
    write_stderr(unlines(judge(rows, fell)))
    write_stderr(
      unlines(["refused: a fall needs a reason: #{RECORD} --receipt \"<why>\""])
    )
    exit_with(1)
  else
    write_file(path, baseline_text(old, receipt, measured, not want.nil?))
    write_stdout(
      unlines(["recorded #{to_s(size(measured))} package(s) to #{path}"])
    )
  end
end

@doc """
touched?: whether a change to these repository paths can strand a mutation of this spec: a path inside the package it mutates, or the spec file itself.

    touched?("bidamas/heni/mutations/toride.json", ["bidamas/toride/toride.b"]) #=> true
    touched?("bidamas/heni/mutations/toride.json", ["bidamas/ukai/ukai.b"]) #=> false
    touched?("bidamas/heni/mutations/zenbu/cli/prover.json", ["bidamas/zenbu/cli/prover.b"]) #=> true
"""
def touched?(spec_path, changed)
  key = key_of(spec_path)
  any?(
    fn(p)
      starts_with?(p, "bidamas/#{key}/") or
        p == "bidamas/#{key}.b" or
        p == "bidamas/heni/mutations/#{key}.json"
    end,
    changed
  )
end

@doc """
scoped: the specs a finds check reads: every spec when no path is named, else the specs a named path touches.

    scoped(["m/a.json", "m/b.json"], []) #=> ["m/a.json", "m/b.json"]
"""
def scoped(all, changed)
  if is_empty(changed)
    all
  else
    filter((s) -> touched?(s, changed), all)
  end
end

@doc """
stranded_in: every stranded mutation across these specs, as text, one line each; empty when every mutation finds its text.
"""
def stranded_in(paths)
  join(
    map(
      fn(s)
        stranded_text(
          key_of(s),
          stranded(package_of(s), mutations(json_parse(read_file(s))))
        )
      end,
      paths
    ),
    ""
  )
end

@doc """
finds: the finds verb: every stranded mutation of the specs the changed paths touch on stderr, and exit 1 when there is one.
"""
def finds(changed)
  if off?
    write_stdout(unlines(["➖ heni finds: BLUE_HENI_OFF=1"]))
  else
    paths = scoped(specs, changed)
    bad = stranded_in(paths)
    if bad == ""
      write_stdout(
        unlines(
          [
            "✅ heni finds: every mutation of #{to_s(size(paths))} spec(s) finds its text"
          ]
        )
      )
    else
      write_stderr(bad)
      write_stderr(
        unlines(
          ["❌ heni finds: a rewrite stranded these mutations; update each find (and its replace) to the new code"]
        )
      )
      exit_with(1)
    end
  end
end

@doc """
main: Runs the command the caller names.
"""
def main()
  if argv_get(0) == "record"
    record(receipt_of(drop(1, argv)))
  elsif argv_get(0) == "finds"
    finds(drop(1, argv))
  else
    write_stderr(
      unlines(
        [
          "usage: #{RECORD} [--receipt WHY] | blue gen/heni-gate.b finds [PATH...]"
        ]
      )
    )
    exit_with(64)
  end
end

test "every package holds its recorded caught ratio"
  if not off?
    assert size(specs) >= 2
    rows = parse(read_or(baseline_path, ""))
    measured = measure(chosen(specs, getenv("HENI_SPEC")))
    map(
      (a) -> write_stderr(unlines([a])),
      advisories(rows, measured, map(key_of, specs))
    )
    bad = judge(rows, measured)
    if not is_empty(bad)
      write_stderr(unlines(bad))
    end
    assert is_empty(bad)
  end
end

test "a mutation file names the package it mutates"
  assert package_of("heni/mutations/shuusei.json") ==
    path_join(bidamas_root, "shuusei")
  assert package_of("bidamas/heni/mutations/mitoshi/keisoku.json") ==
    path_join(bidamas_root, "mitoshi/keisoku")
  assert key_of("bidamas/heni/mutations/mitoshi/keisoku.json") ==
    "mitoshi/keisoku"
end

test "a mutation file may name one file of a package, and that file's own tests judge it"
  assert target_of("bidamas/heni/mutations/zenbu/cli/prover.json") ==
    {package: path_join(bidamas_root, "zenbu/cli"), test: "prover.b"}
  assert target_of("bidamas/heni/mutations/shuusei.json")[:test].nil?
end

@doc """
fixture_run: A run's result from pairs of a number and a verdict, for the tests.
"""
def fixture_run(verdicts)
  {
    control: 0,
    refused: 0,
    blind: 0,
    results: map((v) -> {name: "m-#{to_s(v[0])}", verdict: v[1]}, verdicts)
  }
end

test "a survivor below the recorded ratio names its package and itself"
  rows = parse(unlines(["heni-caught: kazu 2", "heni-total: kazu 2"]))
  held = fixture_run([[0, :caught], [1, :caught]])
  assert judge(rows, [{key: "kazu", r: held}]) == []
  fell = fixture_run([[0, :caught], [1, :survived]])
  assert judge(rows, [{key: "kazu", r: fell}]) ==
    ["kazu: caught 1/2, below its recorded 2/2; survived: m-1"]
  grown = fixture_run([[0, :caught], [1, :caught], [2, :survived]])
  assert judge(rows, [{key: "kazu", r: grown}]) ==
    ["kazu: caught 2/3, below its recorded 2/2; survived: m-2"]
  wider = parse(unlines(["heni-caught: kazu 1", "heni-total: kazu 2"]))
  doubled = fixture_run(
    [[0, :caught], [1, :survived], [2, :caught], [3, :survived]]
  )
  assert judge(wider, [{key: "kazu", r: doubled}]) ==
    ["kazu: 2 survivor(s), and the strict profile holds 1 for it; survived: m-1, m-3"]
  assert judge([], [{key: "kazu", r: held}]) ==
    ["kazu: caught 2/2 and the baseline has no row for it; record it: blue gen/heni-gate.b record"]
  refused = assoc(held, :refused, 1)
  assert size(judge(rows, [{key: "kazu", r: refused}])) == 1
end

test "a record of one spec rewrites that spec's rows and keeps every other"
  old = unlines(
    [
      "# receipt: before",
      "heni-caught: alpha 3",
      "heni-total: alpha 4",
      "heni-caught: kazu 1",
      "heni-total: kazu 1"
    ]
  )
  held = fixture_run([[0, :caught], [1, :caught]])
  text = baseline_text(old, nil, [{key: "kazu", r: held}], true)
  assert text ==
    unlines(
      [
        "# receipt: before",
        "heni-caught: alpha 3",
        "heni-total: alpha 4",
        "heni-caught: kazu 2",
        "heni-total: kazu 2"
      ]
    )
  whole = baseline_text(old, nil, [{key: "kazu", r: held}], false)
  assert not includes(whole, "alpha")
  assert kept(parse(old), [{key: "alpha", r: held}]) ==
    [{key: "kazu", caught: 1, total: 1}]
end

test "a recorded survivor holds, and the baseline round-trips"
  rows = parse(unlines(["heni-caught: kazu 1", "heni-total: kazu 2"]))
  debt = fixture_run([[0, :caught], [1, :survived]])
  assert judge(rows, [{key: "kazu", r: debt}]) == []
  text = baseline_text(
    "# receipt: first",
    "second",
    [{key: "kazu", r: debt}],
    false
  )
  assert text ==
    unlines(
      [
        "# receipt: first",
        "# receipt: second",
        "heni-caught: kazu 1",
        "heni-total: kazu 2"
      ]
    )
  assert recorded_ratio(parse(text), "kazu") == {caught: 1, total: 2}
  better = fixture_run([[0, :caught], [1, :caught]])
  assert advisories(rows, [{key: "kazu", r: better}], ["kazu"]) ==
    ["kazu: caught ratio rose; bank it: blue gen/heni-gate.b record"]
  assert advisories(rows, [], []) ==
    ["kazu: recorded, and no mutation file names it; drop it: blue gen/heni-gate.b record"]
end

test "HENI_SPEC measures the one spec it names, refuses a name with no spec, and unset measures all"
  all = %w[b/heni/mutations/kazu.json b/heni/mutations/mitoshi/keisoku.json]
  assert chosen(all, nil) == all
  assert chosen(all, "mitoshi/keisoku.json") ==
    ["b/heni/mutations/mitoshi/keisoku.json"]
  assert chosen(all, "kazu.json") == ["b/heni/mutations/kazu.json"]
  refused = begin
    chosen(all, "mitoshi/keisoku")
  rescue e
    e.message
  end
  assert refused ==
    "HENI_SPEC is \"mitoshi/keisoku\"; no file heni/mutations/mitoshi/keisoku exists"
end

test "a finds check reads the specs a changed path touches, and names a stranded mutation"
  all = %w[
    bidamas/heni/mutations/toride.json
    bidamas/heni/mutations/kaaneru/bpf.json
  ]
  assert scoped(all, ["bidamas/toride/toride.b"]) == [first(all)]
  assert scoped(all, ["bidamas/kaaneru/bpf/bpf.b"]) == [last(all)]
  assert scoped(all, ["bidamas/heni/mutations/kaaneru/bpf.json"]) == [last(all)]
  assert scoped(all, ["docs/README.md"]) == []
  assert scoped(all, []) == all
  assert stranded_in(specs) == ""
end

test "the strict profile records no new survivor, and the committed baseline holds none"
  rows = parse(unlines(["heni-caught: kazu 1", "heni-total: kazu 2"]))
  assert strict_refusal(rows, "kazu", {caught: 2, total: 3}).nil?
  assert strict_refusal(rows, "kazu", {caught: 1, total: 3}) ==
    "kazu: 2 survivor(s), and the strict profile holds 1 for it"
  assert strict_refusal(rows, "neko", {caught: 4, total: 4}).nil?
  assert strict_refusal(rows, "neko", {caught: 3, total: 4}) ==
    "neko: 1 survivor(s), and the strict profile holds 0 for it"
  assert survivors_held(rows) == 1
  assert survivors_held(parse(read_file(baseline_path))) == 0
end
