@moduledoc """
run: the ABI conformance harness (docs/BACKENDS-ABI.md §4). It enumerates
the live backends from the declaration (abi/backends.b), runs every corpus
row on each through `blue run --door`, captures the receipt — exit, stdout,
and the door receipt naming which evaluator actually ran — and
differentially compares every backend against B0, the tree-walker. The
matrix is written to abi/matrix.json and printed as a table; the verdict is
green only when every live row executed on its declared door and no receipt
diverged. An absent result is a result about the probe, never a pass.

    blue run abi/run.b

`checks.abi-conformance` holds the committed matrix fresh and the verdict
green; the door receipt is read back on every row so a run that silently
took another door cannot read as executed.
"""

use("moji", %i[ends_with includes starts_with take_chars])
use("retsu", [:last])
use("shisutemu", %i[blue_exe read_or status_of stdout_of])

REFERENCE_ID = "B0"

REFERENCE_DOOR = "walker"

SCHEMA = "blue-abi-matrix/1"

@doc """
abi_root: the corpus tree this harness reads: $GEN_ROOT/abi under a nix
check, the working tree's abi/ beside it.

    string?(abi_root) #=> true
"""
def abi_root()
  path_join(getenv("GEN_ROOT", cwd), "abi")
end

@doc """
program_ids: the corpus program rows, one per family file under
corpus/programs, sorted so the matrix is deterministic (walk_dir orders
nothing).

    program_ids == sort_keyed((p) -> p, program_ids) #=> true
    length(program_ids) #=> 6
"""
def program_ids()
  dir = path_join(abi_root, "corpus/programs")
  sort_keyed(
    (p) -> p,
    map(
      fn(path)
        name = last(split(path, "/"))
        "corpus/programs/#{take_chars(name, length(name) - 2)}"
      end,
      filter((f) -> ends_with(f, ".b"), walk_dir(dir))
    )
  )
end

@doc """
row_ids: every corpus row the matrix runs, in order: the declaration, the
value battery, the fault battery, then the program families. The fault
battery's input is the value battery's reference receipt.

    nth(0, row_ids) #=> "backends"
"""
def row_ids()
  append(%w[backends corpus/values corpus/faults], program_ids)
end

@doc """
run_words: the command that runs one row on one backend. `--door` names the
evaluator, `--door-receipt` writes which one actually ran, and `--quiet`
drops the final value so stdout is the receipt alone. A row that takes
arguments passes them after `--`.
"""
def run_words(backend, id, receipt_path)
  [
    blue_exe,
    "run",
    "--quiet",
    "--door",
    backend["door"],
    "--door-receipt",
    receipt_path,
    path_join(abi_root, "#{id}.b")
  ]
end

@doc """
door_of: the door a row's run actually took, read back from its door
receipt; nil when the receipt is missing or unreadable. This is the second
probe: an exit status of zero says nothing about which evaluator ran.

    door_of("/tmp/abi-no-such-receipt.json") #=> nil
"""
def door_of(receipt_path)
  text = read_or(receipt_path, nil)
  if text.nil?
    nil
  else
    json_read(text)["door"] rescue nil
  end
end

@doc """
run_row: one (backend, row) execution and its receipt: whether it executed
at all, its exit status, its stdout, the door the receipt names and whether
that is the door it declared. A row that cannot spawn is a receipt that
says so; it is never a pass.
"""
def run_row(backend, id, args, scratch, index)
  receipt_path = path_join(scratch, "#{backend["id"]}-#{index}.json")
  words = append(run_words(backend, id, receipt_path), append(["--"], args))
  cap = exec_capture(*words) rescue nil
  door = door_of(receipt_path)
  if cap.nil?
    {
      backend: backend["id"],
      row: id,
      executed: false,
      exit: nil,
      stdout: nil,
      door: nil,
      door_ok: false
    }
  else
    {
      backend: backend["id"],
      row: id,
      executed: true,
      exit: status_of(cap),
      stdout: stdout_of(cap),
      door:,
      door_ok: door == backend["door"]
    }
  end
end

def reference_shape()
  {"id" => REFERENCE_ID, "door" => REFERENCE_DOOR}
end

@doc """
declaration: the matrix declaration, read by running abi/backends.b on the
reference door. The declaration is the single source the matrix's rows are
enumerated from; a declaration that cannot run cannot be worked around, and
the run raises.
"""
def declaration()
  scratch = temp_dir("abi-declaration")
  receipt = run_row(reference_shape, "backends", [], scratch, 0)
  if receipt[:stdout].nil?
    raise(:abi_declaration, "abi/backends.b produced no receipt to enumerate")
  end
  json_read(receipt[:stdout])
end

@doc """
live_backends: the declared live backends, in matrix order, exactly as
abi/backends.b declares them. A declaration with no live row raises: an
empty matrix would read green, and absence is never a pass.
"""
def live_backends()
  live = declaration["live"]
  if live.nil? or live == []
    raise(:abi_declaration, "abi/backends.b declares no live backend")
  end
  live
end

@doc """
execution_failures: the reasons a row did not execute as declared: the
spawn failed, the run exited non-zero, or the door receipt names another
door than the one asked for.

    execution_failures([{backend: "B1", row: "backends", executed: false, exit: nil, stdout: nil, door: nil, door_ok: false}]) #=> ["B1/backends: did not execute"]
    execution_failures([{backend: "B1", row: "backends", executed: true, exit: 0, stdout: "", door: "vm", door_ok: true}]) #=> []
"""
def execution_failures(rows)
  retsu::flat_map(
    rows,
    fn(r)
      if not r[:executed]
        ["#{r[:backend]}/#{r[:row]}: did not execute"]
      elsif not r[:door_ok]
        ["#{r[:backend]}/#{r[:row]}: ran door #{r[:door]}, declared another"]
      elsif r[:exit] != 0
        ["#{r[:backend]}/#{r[:row]}: exit #{r[:exit]}"]
      else
        []
      end
    end
  )
end

@doc """
divergences_of: every live backend row whose receipt differs from the
reference's on exit or stdout. Divergence between backends is a defect,
never an accommodation (BACKENDS-ABI.md §9).

    divergences_of([{backend: "B0", row: "backends", exit: 0, stdout: "a"}, {backend: "B1", row: "backends", exit: 0, stdout: "a"}]) #=> []
    divergences_of([{backend: "B0", row: "backends", exit: 0, stdout: "a"}, {backend: "B1", row: "backends", exit: 0, stdout: "b"}]) #=> ["B1/backends: stdout differs from B0"]
"""
def divergences_of(rows)
  refs = reduce(
    (acc, r) -> assoc(acc, r[:row], r),
    {},
    filter((r) -> r[:backend] == REFERENCE_ID, rows)
  )
  retsu::flat_map(
    rows,
    fn(r)
      if r[:backend] == REFERENCE_ID
        []
      else
        ref = get(refs, r[:row])
        if ref.nil?
          [
            "#{r[:backend]}/#{r[:row]}: no #{REFERENCE_ID} row to compare against"
          ]
        elsif r[:exit] != ref[:exit]
          [
            "#{r[:backend]}/#{r[:row]}: exit #{r[:exit]}, #{REFERENCE_ID} had #{ref[:exit]}"
          ]
        elsif r[:stdout] != ref[:stdout]
          ["#{r[:backend]}/#{r[:row]}: stdout differs from #{REFERENCE_ID}"]
        else
          []
        end
      end
    end
  )
end

@doc """
failures: every reason the matrix is red: rows that did not execute as
declared, and rows that diverged from the reference.

    failures([]) #=> []
"""
def failures(rows)
  append(execution_failures(rows), divergences_of(rows))
end

@doc """
verdict_of: green only when no row failed; a backend without a green row is
a prototype, whatever it compiles (BACKENDS-ABI.md §0).

    verdict_of([]) #=> "green"
    verdict_of([{backend: "B1", row: "backends", executed: false, exit: nil, stdout: nil, door: nil, door_ok: false}]) #=> "red"
"""
def verdict_of(rows)
  if failures(rows) == []
    "green"
  else
    "red"
  end
end

@doc """
matrix: the whole conformance matrix: the declaration, one receipt per
(backend, row), the failure reasons and the verdict. The fault battery's
input is the value battery's reference receipt, so its derivation is part
of what the backends must agree on.
"""
def matrix()
  scratch = temp_dir("abi-matrix")
  backends = live_backends
  ids = row_ids
  if ids == []
    raise(:abi_declaration, "the corpus declares no row to run")
  end
  values_stdout = get(
    run_row(reference_shape, "corpus/values", [], scratch, 0),
    :stdout
  )
  row_args = {"corpus/faults" => [values_stdout]}
  rows = retsu::flat_map(
    retsu::enumerate(ids),
    fn(pair)
      map(
        (b) -> run_row(b, pair[1], get(row_args, pair[1]), scratch, pair[0]),
        backends
      )
    end
  )
  {
    schema: SCHEMA,
    verdict: verdict_of(rows),
    backends:,
    rows:,
    failures: failures(rows)
  }
end

@doc """
matrix_json: the machine form written to abi/matrix.json: canonical JSON,
keys sorted, no timestamps, so a fresh run either matches the committed copy
byte for byte or the committed copy is stale.
"""
def matrix_json()
  json_stringify(matrix)
end

@doc """
row_mark: one row's mark in the table: ✅ executed on the declared door
with a clean exit, ❌ otherwise.

    row_mark({executed: true, door_ok: true, exit: 0}) #=> "✅"
    row_mark({executed: true, door_ok: false, exit: 0}) #=> "❌"
"""
def row_mark(receipt)
  if receipt[:executed] and receipt[:door_ok] and receipt[:exit] == 0
    "✅"
  else
    "❌"
  end
end

@doc """
table: the human form of the matrix: one line per live backend with its
mark per row, the pending census as ➖ rows with their reasons, and the
verdict with every failure named.

    starts_with(table({verdict: "green", backends: [], rows: [], failures: []}), "blue ABI conformance matrix") #=> true
"""
def table(m)
  live_lines = map(
    fn(b)
      "#{b["id"]} #{b["name"]} (#{b["door"]}): #{join(map(row_mark, filter((r) -> r[:backend] == b["id"], m[:rows])), " ")}"
    end,
    m[:backends]
  )
  pending_lines = retsu::flat_map(
    declaration["pending"],
    (b) -> ["#{b["id"]} #{b["name"]}: ➖ pending — #{b["reason"]}"]
  )
  failure_lines = map((f) -> "  #{f}", m[:failures])
  verdict_line = if m[:verdict] == "green"
    "verdict: ✅ green (#{length(row_ids)} rows, #{length(m[:backends])} live backends)"
  else
    "verdict: ❌ red"
  end
  join(
    append(
      ["blue ABI conformance matrix (#{SCHEMA})"],
      append(
        live_lines,
        append(pending_lines, append([verdict_line], failure_lines))
      )
    ),
    line_break
  )
end

def main()
  m = matrix
  write_stdout(table(m))
  write_stdout(line_break)
  write_file(
    path_join(abi_root, "matrix.json"),
    concat(matrix_json, line_break)
  )
  if m[:verdict] == "green"
    exit_with(0)
  else
    exit_with(1)
  end
end

test "the committed matrix is what a fresh run writes"
  assert concat(matrix_json, line_break) ==
    read_or(path_join(abi_root, "matrix.json"), nil)
end

test "every live backend executed every corpus row on the door it declared"
  m = matrix
  assert execution_failures(m[:rows]) == []
  assert m[:verdict] == "green"
end

test "every program family's receipt carries its declared expected value"
  m = matrix
  bad = filter(
    fn(r)
      starts_with(r[:row], "corpus/programs/") and
        not includes(r[:stdout], "\"agrees\":true")
    end,
    m[:rows]
  )
  assert bad == []
end

test "a divergent receipt is a red verdict, never a green one"
  rows = [
    {
      backend: "B0",
      row: "backends",
      executed: true,
      exit: 0,
      stdout: "a",
      door: "walker",
      door_ok: true
    },
    {
      backend: "B1",
      row: "backends",
      executed: true,
      exit: 0,
      stdout: "b",
      door: "vm",
      door_ok: true
    }
  ]
  assert divergences_of(rows) == ["B1/backends: stdout differs from B0"]
  assert verdict_of(rows) == "red"
end

test "an unexecuted row is a red verdict, and so is a row that ran another door"
  unexecuted = [
    {
      backend: "B0",
      row: "backends",
      executed: true,
      exit: 0,
      stdout: "a",
      door: "walker",
      door_ok: true
    },
    {
      backend: "B1",
      row: "backends",
      executed: false,
      exit: nil,
      stdout: nil,
      door: nil,
      door_ok: false
    }
  ]
  assert verdict_of(unexecuted) == "red"
  wrong_door = [
    {
      backend: "B0",
      row: "backends",
      executed: true,
      exit: 0,
      stdout: "a",
      door: "walker",
      door_ok: true
    },
    {
      backend: "B1",
      row: "backends",
      executed: true,
      exit: 0,
      stdout: "a",
      door: "walker",
      door_ok: false
    }
  ]
  assert verdict_of(wrong_door) == "red"
end

test "a pending backend is named with its reason and never holds a row"
  m = matrix
  pending = declaration["pending"]
  pending_ids = map((b) -> b["id"], pending)
  assert pending_ids != []
  assert every?((b) -> b["reason"] != nil, pending)
  assert filter((r) -> member?(r[:backend], pending_ids), m[:rows]) == []
end

test "the fault battery is deterministic and every variant differs from its source"
  scratch = temp_dir("abi-faults")
  values_stdout = get(
    run_row(reference_shape, "corpus/values", [], scratch, 0),
    :stdout
  )
  first_run = get(
    run_row(reference_shape, "corpus/faults", [values_stdout], scratch, 1),
    :stdout
  )
  second_run = get(
    run_row(reference_shape, "corpus/faults", [values_stdout], scratch, 2),
    :stdout
  )
  assert first_run == second_run
  variants = json_read(first_run)
  sources = reduce(
    (acc, row) -> assoc(acc, row["name"], row["json"]),
    {},
    json_read(values_stdout)
  )
  assert variants != []
  assert every?(
    (v) -> v["buffer"] != hex_encode(get(sources, v["name"])),
    variants
  )
end
