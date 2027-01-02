@moduledoc """
bounds: the execution bounds a program's run measures to (W5.2 of
docs/FACTS.md). `blue bounds FILE` runs FILE once on the tree-walker, which
counts every step, reads the steps and the bytes it allocated from
`--timings`, and proposes `bounds({steps:, alloc_bytes:})` at ten times each,
rounded up to a power of ten. The allocated bytes are a total, never less
than the live bytes the bound holds, so the proposal has room. `--accept`
writes the proposal into the nearest Bluefile above FILE and locks it; a
Bluefile that already declares bounds is left to its author, since a
proposal never widens one. Nothing is written without `--accept`.

`blue bounds FILE --budget NAME=BYTES`, given once per definition, holds a
definition to what one call of it may allocate, its callees included, as the
mean over its calls in one run (BD.4 of docs/BLOOD.md). The run goes to its
end, so one definition over its budget stops no other; each one over is
named, and so is one that never ran, since nothing was measured.

    proposed(1234) #=> 100000
"""

use("moji", [:lines])
use("retsu", %i[first is_empty last rest])

@doc """
ACCEPT: The flag that writes the proposed bounds down.
"""
ACCEPT = "--accept"

@doc """
REPORT: How the line that carries the profile begins.
"""
REPORT = "{\"file\":"

@doc """
WALKED: The settings that make a run measure every call, with no shortcuts.
"""
WALKED = [%w[BLUE_DOOR walker], %w[BLUE_MEMO off], %w[BLUE_NATIVE off]]

@doc """
proposed: the bound for a measured `n`: ten times it, rounded up to a power of ten,
at least 1000.

    proposed(0) #=> 1000
    proposed(99) #=> 1000
    proposed(1001) #=> 100000
"""
def proposed(n)
  reduce(
    fn(b, _)
      if b < n * 10
        b * 10
      else
        b
      end
    end,
    1000,
    range(19)
  )
end

@doc """
measured: the number a `--timings` report gives a row, or nil when it has none.

    measured(unlines(["steps    534", "bytes    27921"]), "bytes") #=> 27921
    measured("", "steps") #=> nil
"""
def measured(report, row)
  hit = find(lines(report), (l) -> starts_with?(l, "#{row} "))
  if hit.nil?
    nil
  else
    to_int(trim(drop_prefix(hit, row)))
  end
end

@doc """
drop_prefix: `text` without its first `n` characters, `n` the length of `prefix`.

    drop_prefix("steps 5", "steps") #=> " 5"
"""
def drop_prefix(text, prefix)
  join(drop(length(prefix), chars(text)), "")
end

@doc """
line_of: the Bluefile line a proposal is written as.

    line_of(1000, 100000) #=> "bounds({steps: 1000, alloc_bytes: 100000})"
"""
def line_of(steps, bytes)
  "bounds({steps: #{steps}, alloc_bytes: #{bytes}})"
end

@doc """
bluefile_of: the nearest Bluefile at or above `dir`, or nil.

    bluefile_of("/") #=> nil
"""
def bluefile_of(dir)
  here = path_join(dir, "Bluefile")
  if path_exists(here)
    here
  elsif dir == "/" or dir == "" or dir == "."
    nil
  else
    bluefile_of(path_dirname(dir))
  end
end

@doc """
absolute: `file` as a path from the root: as it is when it starts at `/`, else
from the working directory.

    absolute("/a/b.b") #=> "/a/b.b"
"""
def absolute(file)
  if starts_with?(file, "/")
    file
  else
    path_join(cwd, file)
  end
end

@doc """
accept: Writes the proposed bounds into the project's Bluefile.
"""
def accept(file, line)
  bluefile = bluefile_of(path_dirname(absolute(file)))
  if bluefile.nil?
    write_stderr(
      unlines(
        [
          "blue bounds: #{file} is in no project; there is no Bluefile to hold bounds"
        ]
      )
    )
    false
  elsif contains?(read_file(bluefile), "bounds(")
    write_stderr(
      unlines(
        [
          "blue bounds: #{bluefile} already declares bounds; a proposal never widens them, so its author edits that line"
        ]
      )
    )
    false
  else
    write_file(bluefile, concat(read_file(bluefile), unlines([line])))
    locked = exec_capture(self_exe, "lock", path_dirname(bluefile))
    write_stdout(unlines(["wrote #{line} to #{bluefile}"]))
    locked.status == 0
  end
end

@doc """
budgets_in: each `--budget NAME=BYTES` of the arguments as [name, bytes]; one that is not a name and a whole number raises :bad_budget.

    budgets_in(["a.b", "--budget", "built=1000"]) #=> [["built", 1000]]
    budgets_in(["a.b"]) #=> []
"""
def budgets_in(args)
  if length(args) == 0
    []
  elsif first(args) == "--budget"
    cons(budget_of(argument(args, 1)), budgets_in(drop(2, args)))
  else
    budgets_in(rest(args))
  end
end

@doc """
argument: The argument at a place, or an empty text.
"""
def argument(args, at)
  if length(args) > at
    args[at]
  else
    ""
  end
end

@doc """
budget_of: one NAME=BYTES as [name, bytes].

    budget_of("a?=5") #=> ["a?", 5]
"""
def budget_of(text)
  parts = split(text, "=")
  bytes = to_int(argument(parts, 1)) rescue nil
  if length(parts) != 2 or parts[0] == "" or bytes.nil? or bytes < 0
    raise(:bad_budget, "--budget takes NAME=BYTES, not `#{text}`")
  end
  [parts[0], bytes]
end

@doc """
over_budget: what each budget finds in the rows of `blue profile --json`: a line for each definition over it or never called, and none for one within it.

    over_budget([["f", 10]], [{"name" => "f", "line" => 1, "file" => "a.b", "calls" => 2, "inclusive_bytes" => 20}]) #=> []
    over_budget([["f", 5]], [{"name" => "p::f", "line" => 1, "file" => "a.b", "calls" => 2, "inclusive_bytes" => 20}]) #=> ["a.b:1: f allocates 10 bytes a call, over its budget of 5"]
    over_budget([["g", 10]], []) #=> ["g never ran, so its budget of 10 bytes a call measured nothing"]
"""
def over_budget(budgets, rows)
  retsu::flat_map(
    budgets,
    fn(b)
      mine = filter((r) -> called?(r["name"], b[0]), rows)
      if is_empty(mine)
        [
          "#{b[0]} never ran, so its budget of #{b[1]} bytes a call measured nothing"
        ]
      else
        map(
          fn(r)
            "#{r["file"]}:#{r["line"]}: #{b[0]} allocates #{a_call(r)} bytes a call, over its budget of #{b[1]}"
          end,
          filter((r) -> a_call(r) > b[1], mine)
        )
      end
    end
  )
end

@doc """
called?: whether a profile's row is of the definition a budget names: by its name alone, or by its whole path. A function written inside it has a row of its own, `fn in NAME`, which the budget does not name.

    called?("walk::total", "total") #=> true
    called?("walk::total", "walk::total") #=> true
    called?("walk::subtotal", "total") #=> false
    called?("fn in walk::total", "total") #=> false
"""
def called?(row, name)
  row == name or ends_with?(row, "::#{name}") and not contains?(row, " ")
end

@doc """
a_call: The bytes that one call uses on average, rounded up.
"""
def a_call(row)
  ceiling(row["inclusive_bytes"] / row["calls"])
end

@doc """
report_in: the report at the end of what `blue profile --json` printed, after whatever the program itself wrote, or nil when there is none.

    report_in("204") #=> nil
"""
def report_in(text)
  parts = split(text, REPORT)
  if length(parts) > 1
    json_read("#{REPORT}#{last(parts)}") rescue nil
  end
end

@doc """
hold: Runs a file under the given budgets and says whether each one held.
"""
def hold(file, budgets)
  ran = exec_with_env(
    WALKED,
    self_exe,
    "profile",
    file,
    "--json",
    "--no-memo",
    "--top",
    "1000000"
  )
  report = report_in(ran.stdout)
  if ran.status != 0 or report.nil?
    write_stderr(
      unlines(
        [
          "blue bounds: #{file} did not run to its end; nothing to measure",
          ran.stderr
        ]
      )
    )
    false
  else
    over = over_budget(budgets, report["functions"])
    write_stdout(
      unlines(
        append(
          over,
          [
            "#{length(budgets) - length(over)} of #{length(budgets)} within budget"
          ]
        )
      )
    )
    is_empty(over)
  end
end

@doc """
main: Proposes memory bounds for a file, writes them, or holds it to them.
"""
def main(args)
  if is_empty(args)
    write_stderr(
      unlines(["usage: blue bounds FILE [--accept] [--budget NAME=BYTES ...]"])
    )
    false
  elsif not is_empty(budgets_in(args))
    hold(first(args), budgets_in(args))
  else
    file = first(args)
    ran = exec_with_env(WALKED, self_exe, "run", "--quiet", "--timings", file)
    steps = measured(ran.stderr, "steps")
    bytes = measured(ran.stderr, "bytes")
    if ran.status != 0 or steps.nil? or bytes.nil?
      write_stderr(
        unlines(
          [
            "blue bounds: #{file} did not run to its end; nothing to measure",
            ran.stderr
          ]
        )
      )
      false
    else
      line = line_of(proposed(steps), proposed(bytes))
      write_stdout(
        unlines(
          [
            "#{file} ran in #{steps} steps and allocated #{bytes} bytes",
            "proposed: #{line}"
          ]
        )
      )
      if member?(ACCEPT, rest(args))
        accept(file, line)
      else
        true
      end
    end
  end
end

test "a measured run is proposed at ten times, rounded up to a power of ten"
  assert proposed(534) == 10000
  assert proposed(27921) == 1_000_000
  assert line_of(proposed(534), proposed(27921)) ==
    "bounds({steps: 10000, alloc_bytes: 1000000})"
end

test "a definition over its budget is named, and one within it is not"
  row = fn(name, calls, bytes)
    {
      "name" => name,
      "line" => 4,
      "file" => "a.b",
      "calls" => calls,
      "inclusive_bytes" => bytes
    }
  end
  rows = [row("wide", 2, 21), row("slim", 2, 20)]
  assert over_budget([["wide", 10], ["slim", 10]], rows) ==
    ["a.b:4: wide allocates 11 bytes a call, over its budget of 10"]
end

test "a budget that is not a name and a whole number is refused"
  refused = (t) -> budget_of(t) rescue :refused
  assert map(refused, ["f", "f=", "=5", "f=x", "f=-1", "f=1=2", ""]) ==
    %i[refused refused refused refused refused refused refused]
end

test "the report is read after what the program printed, line ending or not"
  report = "#{REPORT}\"a.b\",\"functions\":[]}"
  read = {"file" => "a.b", "functions" => []}
  assert report_in("204#{report}") == read
  assert report_in("204#{line_break}#{report}#{line_break}") == read
end

main(argv)
