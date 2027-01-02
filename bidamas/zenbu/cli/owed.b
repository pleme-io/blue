@moduledoc """
owed: `blue census`'s judge of owed tests (docs/OBLIGATION-ENGINES.md section 7). A test that declares `owes: UNIT` with the hole body `nil` is an owed stub; the census holds an exact count of stubs per ledger unit against owed.baseline, and refuses by name a unit the ledger does not hold.

    tally([]) #=> {}
"""

use("hadome", %i[keys_of parse recorded])
use("moji", %i[after_first before_first lines trim])
use("retsu", %i[first is_empty size])
use("shisutemu", [:read_or])

@doc """
KIND: The ledger's name for tests that are owed.
"""
KIND = "owed"

@doc """
REPORT: The flag that carries the report.
"""
REPORT = "--report"

@doc """
tally: the owed stubs per unit, as a map from unit to count; a paid test counts nothing.

    tally([{"unit" => "RG.0f", "owed" => true}, {"unit" => "RG.0f", "owed" => false}]) #=> {"RG.0f" => 1}
"""
def tally(owes)
  reduce(
    fn(acc, o)
      u = o["unit"]
      assoc(acc, u, (get(acc, u) or 0) + 1)
    end,
    {},
    filter((o) -> o["owed"], owes)
  )
end

@doc """
ledger_units: the unit ids a ledger file holds, one per `id: "…"` line, sorted.

    ledger_units("") #=> []
"""
def ledger_units(text)
  ids = filter((t) -> starts_with?(t, "id: \""), map(trim, lines(text)))
  sort_keyed(
    (u) -> u,
    map((t) -> before_first(after_first(t, "\""), "\""), ids)
  )
end

@doc """
known?: whether `unit` is a ledger unit: in the ledger when one is read, else a row of the baseline.

    known?("RG.0f", [], ["RG.0f"]) #=> true
"""
def known?(unit, rows, ledger)
  if ledger.nil?
    member?(unit, keys_of(rows, KIND))
  else
    member?(unit, ledger)
  end
end

@doc """
unknown_line: Says that a test owes something the ledger does not name.
"""
def unknown_line(o)
  "blue census: owes: \"#{o["unit"]}\" names no ledger unit: #{o["file"]}:#{to_s(o["line"])} test \"#{o["test"]}\""
end

@doc """
count_line: Says that the count of owed tests is not what the ledger holds.
"""
def count_line(unit, measured, held, path)
  if held.nil?
    "blue census: #{unit} has #{to_s(measured)} owed stub(s) and no row: add `#{KIND}: #{unit} #{to_s(measured)}` to #{path}"
  else
    "blue census: #{unit} measured #{to_s(measured)} owed stub(s), #{path} holds #{to_s(held)}: a stub added, removed or paid is a reviewed change; edit the row to #{to_s(measured)} if it is the intended one"
  end
end

@doc """
verdict: the judge's answer for the census's owes facts, the baseline rows and the ledger's units (nil when none is read): the lines it prints and whether it holds.

    verdict([], [], nil, "owed.baseline")[:ok] #=> true
"""
def verdict(owes, rows, ledger, path)
  counts = tally(owes)
  units = sort_keyed(
    (u) -> u,
    distinct(append(keys_of(rows, KIND), map((o) -> o["unit"], owes)))
  )
  unknown = filter((o) -> not known?(o["unit"], rows, ledger), owes)
  named = distinct(map((o) -> o["unit"], unknown))
  states = map(
    fn(u)
      {unit: u, measured: get(counts, u) or 0, held: recorded(rows, KIND, u)}
    end,
    filter((u) -> not member?(u, named), units)
  )
  off = filter((s) -> s[:measured] != (s[:held] or 0) or s[:held].nil?, states)
  paid = size(filter((o) -> not o["owed"], owes))
  source = if ledger.nil?
    "no ledger read (BLUE_LEDGER unset): a unit is known by its row in #{path}"
  else
    "ledger holds #{to_s(size(ledger))} unit(s)"
  end
  head = "owed: #{to_s(size(owes) - paid)} stub(s), #{to_s(paid)} paid, over #{to_s(size(units))} unit(s); #{source}"
  rows_out = map(
    fn(s)
      "owed #{s[:unit]}  measured #{to_s(s[:measured])}  held #{to_s(s[:held] or 0)}"
    end,
    states
  )
  refused = append(
    map(unknown_line, unknown),
    map((s) -> count_line(s[:unit], s[:measured], s[:held], path), off)
  )
  {lines: append([head], rows_out), refused:, ok: is_empty(refused)}
end

@doc """
ledger_of: The units a ledger names, or nil when there is no ledger.
"""
def ledger_of(path)
  if path == ""
    nil
  else
    ledger_units(read_or(path, ""))
  end
end

@doc """
main: Holds the owed tests to their recorded count.
"""
def main(args)
  if first(args) != REPORT
    true
  else
    report = json_read(args[1])
    path = args[2]
    v = verdict(
      report["owes"],
      parse(read_or(path, "")),
      ledger_of(getenv("BLUE_LEDGER", "")),
      path
    )
    write_stdout(unlines(v[:lines]))
    if not is_empty(v[:refused])
      write_stderr(unlines(v[:refused]))
    end
    v[:ok]
  end
end

@doc """
stub: A made-up test that is still owed.
"""
def stub(unit, file, line)
  {
    "unit" => unit,
    "file" => file,
    "line" => line,
    "test" => "t#{to_s(line)}",
    "owed" => true
  }
end

@doc """
paid: The same test once it is written.
"""
def paid(unit, file, line)
  assoc(stub(unit, file, line), "owed", false)
end

test "empty: a file with no owes: test has an owed count of 0, and holds"
  v = verdict([], parse(""), nil, "owed.baseline")
  assert tally([]) == {}
  assert v[:ok]
  assert v[:refused] == []
  assert first(v[:lines]) ==
    "owed: 0 stub(s), 0 paid, over 0 unit(s); no ledger read (BLUE_LEDGER unset): a unit is known by its row in owed.baseline"
end

test "identity: the owed counts are byte-identical over two runs and any fact order"
  facts = [
    stub("RG.0f", "a.b", 3),
    stub("BP.1", "b.b", 9),
    stub("RG.0f", "a.b", 7),
    paid("BP.1", "b.b", 12)
  ]
  rows = parse(unlines(["owed: BP.1 1", "owed: RG.0f 2"]))
  once = verdict(facts, rows, nil, "owed.baseline")
  twice = verdict(facts, rows, nil, "owed.baseline")
  turned = verdict(reverse(facts), rows, nil, "owed.baseline")
  assert once == twice
  assert once[:lines] == turned[:lines]
  assert once[:lines] ==
    [
      "owed: 3 stub(s), 1 paid, over 2 unit(s); no ledger read (BLUE_LEDGER unset): a unit is known by its row in owed.baseline",
      "owed BP.1  measured 1  held 1",
      "owed RG.0f  measured 2  held 2"
    ]
  assert once[:ok]
end

test "independent: the count per unit is the number of stubs naming it, paid tests aside"
  facts = [
    stub("RG.0f", "a.b", 1),
    stub("RG.0f", "a.b", 2),
    stub("RG.0f", "c.b", 5),
    stub("RG.0f", "c.b", 8),
    paid("RG.0f", "c.b", 11),
    stub("RG.31", "d.b", 1)
  ]
  counts = tally(facts)
  assert counts == {"RG.0f" => 4, "RG.31" => 1}
  stubs = filter((f) -> f["owed"] and f["unit"] == "RG.0f", facts)
  assert counts["RG.0f"] == size(stubs)
end

test "control: a stub removed without its count edited turns the census red"
  rows = parse(unlines(["owed: RG.0f 4"]))
  facts = [
    stub("RG.0f", "a.b", 1),
    stub("RG.0f", "a.b", 2),
    stub("RG.0f", "a.b", 3)
  ]
  v = verdict(facts, rows, nil, "owed.baseline")
  assert not v[:ok]
  assert v[:refused] ==
    ["blue census: RG.0f measured 3 owed stub(s), owed.baseline holds 4: a stub added, removed or paid is a reviewed change; edit the row to 3 if it is the intended one"]
  edited = verdict(
    facts,
    parse(unlines(["owed: RG.0f 3"])),
    nil,
    "owed.baseline"
  )
  assert edited[:ok]
end

test "control: an owes: naming no ledger unit is refused by name, its siblings still counted"
  facts = [stub("NOPE.1", "x.b", 4), stub("RG.0f", "a.b", 1)]
  rows = parse(unlines(["owed: RG.0f 1"]))
  v = verdict(facts, rows, nil, "owed.baseline")
  assert not v[:ok]
  assert v[:refused] ==
    ["blue census: owes: \"NOPE.1\" names no ledger unit: x.b:4 test \"t4\""]
  assert member?("owed RG.0f  measured 1  held 1", v[:lines])
  ledgered = verdict(
    facts,
    parse(unlines(["owed: RG.0f 1", "owed: NOPE.1 1"])),
    ["RG.0f"],
    "owed.baseline"
  )
  assert ledgered[:refused] ==
    ["blue census: owes: \"NOPE.1\" names no ledger unit: x.b:4 test \"t4\""]
end

test "a stub whose unit the ledger holds and no row records is red until its row is written"
  v = verdict([stub("RG.31", "a.b", 1)], [], ["RG.31"], "owed.baseline")
  assert v[:refused] ==
    ["blue census: RG.31 has 1 owed stub(s) and no row: add `owed: RG.31 1` to owed.baseline"]
end

test "a paid unit keeps its row at zero, and a paid test names a known unit"
  v = verdict(
    [paid("RG.0f", "a.b", 1)],
    parse(unlines(["owed: RG.0f 0"])),
    nil,
    "owed.baseline"
  )
  assert v[:ok]
  assert member?("owed RG.0f  measured 0  held 0", v[:lines])
end

test "the ledger's units are read from its id lines"
  text = unlines(
    ["  {", "    id: \"RG.31\",", "    title: \"x\",", "    id: \"RG.0\","]
  )
  assert ledger_units(text) == %w[RG.0 RG.31]
  assert ledger_units("") == []
end

test "no BLUE_LEDGER reads no ledger, and an unreadable one holds no unit"
  assert ledger_of("").nil?
  assert ledger_of("/nonexistent/ledger.b") == []
end

test "a run with no report judges nothing and holds"
  assert main([]) == true
  assert main(["--other"]) == true
end

main(argv)
