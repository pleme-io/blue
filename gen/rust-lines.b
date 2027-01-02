@moduledoc """
rust-lines: the Rust ratchet, every line of every `crates/*/src/**/*.rs`, held by the hadome ledger gen/rust-lines.baseline. The count may not rise without a receipt, and a fall of more than SLACK lines below the row is red until a record banks it, so the baseline follows every gain down. blue grows by moving Rust into blue; this is the gate that keeps the move one way.

    tally([["crates/a/src/lib.rs", 3], ["crates/a/tests/t.rs", 9]]) #=> 3
"""

use("hadome", %i[failures measurement parse row shrunk])
use("hikisuu", [:flag])
use("kyohi", %i[ok? refusal_of value])
use("moji", %i[includes lines])
use("retsu", %i[first is_empty last size])
use("shisutemu", [:read_or])

@doc """
KIND: The name of the rows this gate records.
"""
KIND = "rust-lines"

@doc """
KEY: What is counted.
"""
KEY = "crates"

@doc """
BASELINE: The file of the record.
"""
BASELINE = "gen/rust-lines.baseline"

@doc """
SLACK: How far the count may fall before it must be recorded.
"""
SLACK = 100

@doc """
RECORD: The command that records.
"""
RECORD = "blue gen/rust-lines.b record [--receipt \"<kind>: <why>\"]"

@doc """
in_src?: whether a path is Rust source of a crate, under crates/NAME/src.

    in_src?("crates/blue-lang-fmt/src/lib.rs") #=> true
    in_src?("crates/blue-lang-fmt/tests/laws.rs") #=> false
    in_src?("crates/blue-lang-fmt/build.rs") #=> false
"""
def in_src?(path)
  starts_with?(path, "crates/") and
    includes(path, "/src/") and
    ends_with?(path, ".rs")
end

@doc """
tally: the lines of the files that are Rust source, from [path, lines] pairs.

    tally([]) #=> 0
"""
def tally(files)
  reduce(
    fn(acc, f)
      if in_src?(first(f))
        acc + last(f)
      else
        acc
      end
    end,
    0,
    files
  )
end

@doc """
measured: the ledger's one row for the tree at `at`: the lines of its Rust source.

    measured("no/such/root") #=> [{kind: "rust-lines", key: "crates", size: 0}]
"""
def measured(at)
  files = if path_exists(path_join(at, "crates"))
    map(
      (p) -> [p, size(lines(read_or(path_join(at, p), "")))],
      filter(
        in_src?,
        map((p) -> replace(p, "#{at}/", ""), walk_dir(path_join(at, "crates")))
      )
    )
  else
    []
  end
  [row(KIND, KEY, tally(files))]
end

@doc """
unbanked: the rows that fell more than SLACK below their record, each as the message that names the record.

    unbanked([row("rust-lines", "crates", 500)], [measurement("crates", 450)]) #=> []
"""
def unbanked(rows, ms)
  map(
    fn(m)
      "#{KIND}: #{m[:key]} measures #{to_s(m[:size])}, more than #{to_s(SLACK)} below its recorded row; bank the fall: #{RECORD}"
    end,
    filter(
      (m) -> m[:size] + SLACK < hadome::recorded(rows, KIND, m[:key]),
      shrunk(rows, KIND, ms)
    )
  )
end

@doc """
judged: every message that makes the ratchet red: a rise or a new row, and an unbanked fall.

    judged([row("rust-lines", "crates", 10)], [measurement("crates", 10)]) #=> []
"""
def judged(rows, ms)
  append(map((f) -> f[1], failures(rows, KIND, ms)), unbanked(rows, ms))
end

@doc """
record: Records the count, and refuses a rise without a reason.
"""
def record(receipt)
  at = getenv("GEN_ROOT", ".")
  got = hadome::record(path_join(at, BASELINE), measured(at), {receipt:})
  if ok?(got)
    write_stdout(
      unlines(["recorded #{to_s(value(got))} row(s) in #{BASELINE}"])
    )
  else
    write_stderr(unlines([second(refusal_of(got)), "usage: #{RECORD}"]))
    exit_with(1)
  end
end

@doc """
main: Records, or says how it is called.
"""
def main()
  if argv_get(0) == "record"
    record(flag(argv, "--receipt"))
  else
    write_stderr(unlines(["usage: #{RECORD}"]))
    exit_with(64)
  end
end

test "the Rust lines hold at the baseline: no rise, no new row, no unbanked fall"
  at = getenv("GEN_ROOT", ".")
  rows = parse(read_or(path_join(at, BASELINE), ""))
  ms = measured(at)
  bad = judged(rows, ms)
  if not is_empty(bad)
    write_stderr(unlines(bad))
  end
  assert is_empty(bad)
  assert ms[0][:size] > 10000
end

test "a rise is red, a hold is green, a fall inside the slack is green and past it red"
  rows = [row(KIND, KEY, 1000)]
  assert judged(rows, [measurement(KEY, 1000)]) == []
  assert size(judged(rows, [measurement(KEY, 1001)])) == 1
  assert judged(rows, [measurement(KEY, 1000 - SLACK)]) == []
  assert size(judged(rows, [measurement(KEY, 999 - SLACK)])) == 1
  assert size(judged([], [measurement(KEY, 1)])) == 1
end

test "only lines under a crate's src count"
  assert tally(
    [
      ["crates/k/src/a.rs", 4],
      ["crates/k/src/m/b.rs", 6],
      ["crates/k/build.rs", 50],
      ["crates/k/tests/t.rs", 70],
      ["crates/k/src/data.json", 90]
    ]
  ) == 10
end

test "the ratchet measures a tree it is not standing in"
  away = path_join(temp_dir("rust-lines"), "away")
  mkdir_p(path_join(away, "crates/tiny/src"))
  write_file(path_join(away, "crates/tiny/src/lib.rs"), unlines(%w[a b c]))
  assert measured(away) == [row(KIND, KEY, 3)]
  rm_rf(away)
end

test "record banks a fall with no receipt and refuses a rise without one"
  away = path_join(temp_dir("rust-lines"), "record")
  mkdir_p(path_join(away, "crates/k/src"))
  mkdir_p(path_join(away, "gen"))
  write_file(path_join(away, "crates/k/src/lib.rs"), unlines(%w[a b]))
  path = path_join(away, BASELINE)
  write_file(path, unlines(["rust-lines: crates 9"]))
  assert value(hadome::record(path, measured(away), {})) == 1
  assert read_file(path) == unlines(["rust-lines: crates 2"])
  write_file(path_join(away, "crates/k/src/lib.rs"), unlines(%w[a b c]))
  assert kyohi::kinds([refusal_of(hadome::record(path, measured(away), {}))]) ==
    [:unreceipted]
  rm_rf(away)
end
