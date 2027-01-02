@moduledoc """
run: the ABI conformance harness (docs/BACKENDS-ABI.md §4). It enumerates
the live backends from the declaration (abi/backends.b), runs every corpus
row on each through `blue run --door`, captures the receipt — exit, stdout,
and the door receipt naming which evaluator actually ran — and
differentially compares every backend against B0, the tree-walker. The
seam rows (S1 round-trip, S2 fault battery) run once against blue-seam
itself through `blue seam`, the marshal boundary every backend shares, and
form the matrix's blue-seam column. The matrix is written to
abi/matrix.json and printed as a table; the verdict is green only when
every live row executed on its declared door, no receipt diverged, and no
fault was accepted. An absent result is a result about the probe, never a
pass.

    blue run abi/run.b

`checks.abi-conformance` holds the committed matrix fresh and the verdict
green; the door receipt is read back on every row so a run that silently
took another door cannot read as executed.
"""

use("jisho", [:from_entries])
use("moji", %i[drop_chars ends_with includes starts_with take_chars trim])
use("retsu", [:last])
use("shisutemu", %i[blue_exe read_or status_of stdout_of])
use("shuugou", [:unique])

@doc """
REFERENCE_ID: The way of running that the others are compared with.
"""
REFERENCE_ID = "B0"

@doc """
REFERENCE_DOOR: The setting that runs a program that way.
"""
REFERENCE_DOOR = "walker"

@doc """
SEAM_ID: The name of the way through the seam.
"""
SEAM_ID = "SEAM"

@doc """
SEAM_DOOR: The setting that runs a program that way.
"""
SEAM_DOOR = "seam"

@doc """
SCHEMA: The name of the matrix's form.
"""
SCHEMA = "blue-abi-matrix/1"

@doc """
WASM_STACK: How much stack a wasm program gets.
"""
WASM_STACK = 268_435_456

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
    length(program_ids) #=> 7
"""
def program_ids()
  ids_under("corpus/programs")
end

@doc """
wall_ids: the S5 capability walls, one per file under corpus/walls, sorted.

    length(wall_ids) #=> 5
"""
def wall_ids()
  ids_under("corpus/walls")
end

@doc """
ids_under: The programs in a part of the corpus.
"""
def ids_under(sub)
  sort_keyed(
    (p) -> p,
    map(
      fn(path)
        name = last(split(path, "/"))
        "#{sub}/#{take_chars(name, length(name) - 2)}"
      end,
      filter((f) -> ends_with(f, ".b"), walk_dir(path_join(abi_root, sub)))
    )
  )
end

@doc """
kernel_ids: the kernel rows, integers only, the family B6's posture permits.

    kernel_ids #=> ["corpus/kernel/mix"]
"""
def kernel_ids()
  ids_under("corpus/kernel")
end

@doc """
row_ids: every corpus row the matrix runs, in order: the declaration, the
value battery, the seam rows (S1 round-trip, S2 fault battery), then the
program families, then the kernel rows. A seam row's input is the value
battery's reference receipt, written to the scratch directory for `blue
seam` to read.

    nth(0, row_ids) #=> "backends"
"""
def row_ids()
  append(
    %w[backends corpus/values seam/roundtrip seam/battery],
    append(program_ids, kernel_ids)
  )
end

@doc """
permits?: whether a backend's posture permits a row: a backend with no
`family` runs every row, and one with a family runs only that family's.

    permits?({"id" => "B1"}, "corpus/values") #=> true
    permits?({"id" => "B6", "family" => "kernel"}, "corpus/kernel/mix") #=> true
    permits?({"id" => "B6", "family" => "kernel"}, "corpus/values") #=> false
"""
def permits?(backend, id)
  backend["family"].nil? or starts_with(id, "corpus/#{backend["family"]}/")
end

@doc """
whole_language: the backends that run every row, so the seam triangles and
the language walls hold for them.

    map((b) -> b["id"], whole_language([{"id" => "B1"}, {"id" => "B6", "family" => "kernel"}])) #=> ["B1"]
"""
def whole_language(backends)
  filter((b) -> b["family"].nil?, backends)
end

@doc """
outside_posture: the receipt of a row a backend's posture does not permit:
not run, and never counted as a pass or a failure.

    outside_posture({"id" => "B6", "family" => "kernel"}, "corpus/values")[:posture] #=> "kernel"
"""
def outside_posture(backend, id)
  {
    backend: backend["id"],
    row: id,
    executed: false,
    posture: backend["family"],
    exit: nil,
    stdout: nil,
    door: nil,
    door_ok: false,
    answered: nil
  }
end

@doc """
seam_row?: whether a row runs once against blue-seam itself rather than
once per backend door. The seam is the marshal boundary every backend
shares, not a backend of its own.

    seam_row?("seam/roundtrip") #=> true
    seam_row?("corpus/values") #=> false
"""
def seam_row?(id)
  starts_with(id, "seam/")
end

@doc """
run_words: the command that runs one row. A backend row runs through
`--door`: it names the evaluator, `--door-receipt` writes which one
actually ran, and `--quiet` drops the final value so stdout is the receipt
alone. A seam row runs `blue seam roundtrip` or `blue seam battery`. A row
that takes arguments passes them after `--`.
"""
def run_words(backend, id, receipt_path, flags)
  program = path_join(abi_root, "#{id}.b")
  if seam_row?(id)
    [blue_exe, "seam", last(split(id, "/"))]
  elsif backend["runner"] == "bpf"
    append(
      [blue_exe, "run", "--quiet", path_join(abi_root, "bpf.b"), "--"],
      ["--door-receipt", receipt_path, program]
    )
  elsif backend["runner"] == "wasm"
    append(
      [
        getenv("BLUE_NODE", nil),
        path_join(abi_root, "../crates/blue-lang-wasm/host/run.mjs"),
        getenv("BLUE_WASM", nil)
      ],
      append(flags, ["--door-receipt", receipt_path, program])
    )
  elsif backend["runner"] == "wasi"
    append(
      [
        getenv("BLUE_WASMTIME", nil),
        "run",
        "-C",
        "cache=n",
        "-S",
        "cli-exit-with-code",
        "-W",
        "max-wasm-stack=#{WASM_STACK}",
        "--dir",
        path_dirname(program),
        "--dir",
        path_dirname(receipt_path),
        getenv("BLUE_COMPONENT", nil)
      ],
      append(flags, ["--door-receipt", receipt_path, program])
    )
  else
    append(
      [exe_of(backend), "run", "--quiet"],
      append(
        flags,
        ["--door", backend["door"], "--door-receipt", receipt_path, program]
      )
    )
  end
end

@doc """
exe_of: the blue a backend row runs on: the binary running this harness,
or, for a backend that lives in a host variant, the binary its `bin_env`
names. An unset variable is nil, and a row that cannot spawn is red.

    exe_of({"id" => "B0", "door" => "walker"}) == blue_exe #=> true
    exe_of({"id" => "BX", "door" => "x", "bin_env" => "ABI_NO_SUCH_BIN"}) #=> nil
"""
def exe_of(backend)
  if backend["bin_env"].nil?
    blue_exe
  else
    getenv(backend["bin_env"], nil)
  end
end

@doc """
answered_of: how many calls a row's door answered from native code, read
back from its door receipt; nil when the door keeps no such count.

    answered_of("/tmp/abi-no-such-receipt.json") #=> nil
"""
def answered_of(receipt_path)
  text = read_or(receipt_path, nil)
  if text.nil?
    nil
  else
    json_read(text)["answered"] rescue nil
  end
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
that is the door it declared. A seam row's door is blue-seam itself — its
receipt schema is the door receipt, checked in the battery tests. A row
that cannot spawn is a receipt that says so; it is never a pass.
"""
def run_row(backend, id, args, scratch, index)
  receipt_path = path_join(scratch, "#{backend["id"]}-#{index}.json")
  words = append(run_words(backend, id, receipt_path, []), append(["--"], args))
  cap = exec_capture(*words) rescue nil
  if cap.nil?
    {
      backend: backend["id"],
      row: id,
      executed: false,
      exit: nil,
      stdout: nil,
      door: nil,
      door_ok: false,
      answered: nil
    }
  elsif seam_row?(id)
    {
      backend: backend["id"],
      row: id,
      executed: true,
      exit: status_of(cap),
      stdout: stdout_of(cap),
      door: SEAM_DOOR,
      door_ok: true,
      answered: nil
    }
  else
    door = door_of(receipt_path)
    {
      backend: backend["id"],
      row: id,
      executed: true,
      exit: status_of(cap),
      stdout: stdout_of(cap),
      door:,
      door_ok: door == backend["door"],
      answered: answered_of(receipt_path),
      why: if door.nil?
        trim(cap.stderr)
      end
    }
  end
end

@doc """
reference_shape: The reference as a way of running.
"""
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
pending_rows: the rows a pending backend holds, which must be none.

    pending_rows([{backend: "B9", row: "x"}], [{"id" => "B9"}]) #=> [{backend: "B9", row: "x"}]
    pending_rows([{backend: "B1", row: "x"}], []) #=> []
"""
def pending_rows(rows, pending)
  ids = map((b) -> b["id"], pending)
  filter((r) -> member?(r[:backend], ids), rows)
end

@doc """
why_of: what a row that wrote no receipt said on stderr, as a suffix.

    why_of({why: "no node"}) #=> ": no node"
    why_of({why: ""}) #=> ""
    why_of({}) #=> ""
"""
def why_of(r)
  if r[:why].nil? or r[:why] == ""
    ""
  else
    ": #{r[:why]}"
  end
end

@doc """
execution_failures: the reasons a row did not execute as declared: the
spawn failed, the run exited non-zero, or the door receipt names another
door than the one asked for.

    execution_failures([{backend: "B1", row: "backends", executed: false, exit: nil, stdout: nil, door: nil, door_ok: false}]) #=> ["B1/backends: did not execute"]
    execution_failures([{backend: "B1", row: "backends", executed: true, exit: 0, stdout: "", door: "vm", door_ok: true}]) #=> []
    execution_failures([{backend: "B3", row: "backends", executed: true, exit: 1, stdout: "", door: nil, door_ok: false}]) #=> ["B3/backends: exit 1, wrote no door receipt"]
    execution_failures([{backend: "B2", row: "backends", executed: true, exit: 1, stdout: "", door: nil, door_ok: false, why: "no node"}]) #=> ["B2/backends: exit 1, wrote no door receipt: no node"]
    execution_failures([{backend: "B1", row: "backends", executed: true, exit: 0, stdout: "", door: "walker", door_ok: false}]) #=> ["B1/backends: ran door walker, declared another"]
"""
def execution_failures(rows)
  retsu::flat_map(
    rows,
    fn(r)
      if not r[:posture].nil?
        []
      elsif not r[:executed]
        ["#{r[:backend]}/#{r[:row]}: did not execute"]
      elsif r[:door].nil?
        [
          "#{r[:backend]}/#{r[:row]}: exit #{r[:exit]}, wrote no door receipt#{why_of(r)}"
        ]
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
never an accommodation (BACKENDS-ABI.md §9). A seam row is its own
reference — one marshal boundary, nothing to diverge from.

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
      if r[:backend] == REFERENCE_ID or
          seam_row?(r[:row]) or
          not r[:posture].nil?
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
silent_failures: a backend declared `native` must answer at least one call
from native code across the corpus. A native door whose every row ran on
the walker agrees with B0 vacuously, and a vacuous agreement is not a pass.

    silent_failures([{backend: "B7", row: "x", answered: 0}], [{"id" => "B7", "native" => true}]) #=> ["B7: no row was answered natively"]
    silent_failures([{backend: "B7", row: "x", answered: 3}], [{"id" => "B7", "native" => true}]) #=> []
    silent_failures([{backend: "B1", row: "x", answered: nil}], [{"id" => "B1"}]) #=> []
"""
def answered_count(row)
  if row[:answered].nil?
    0
  else
    row[:answered]
  end
end

@doc """
silent_failures: The ways that should answer and never did.
"""
def silent_failures(rows, backends)
  retsu::flat_map(
    filter((b) -> b["native"] == true, backends),
    fn(b)
      answered = reduce(
        (acc, r) -> acc + answered_count(r),
        0,
        filter((r) -> r[:backend] == b["id"], rows)
      )
      if answered == 0
        ["#{b["id"]}: no row was answered natively"]
      else
        []
      end
    end
  )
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
  values_path = path_join(scratch, "corpus-values.json")
  write_file(values_path, values_stdout)
  row_args = {
    "seam/roundtrip" => [values_path],
    "seam/battery" => [values_path]
  }
  rows = retsu::flat_map(
    retsu::enumerate(ids),
    fn(pair)
      if seam_row?(pair[1])
        [
          run_row(
            {"id" => SEAM_ID, "door" => SEAM_DOOR},
            pair[1],
            get(row_args, pair[1]),
            scratch,
            pair[0]
          )
        ]
      else
        map(
          fn(b)
            if permits?(b, pair[1])
              run_row(b, pair[1], get(row_args, pair[1]), scratch, pair[0])
            else
              outside_posture(b, pair[1])
            end
          end,
          backends
        )
      end
    end
  )
  s3 = triangles(whole_language(backends), scratch)
  s5 = walls(whole_language(backends), scratch)
  e = evolution(whole_language(backends), scratch)
  reasons = append(
    append(failures(rows), silent_failures(rows, backends)),
    append(
      triangle_failures(s3),
      append(wall_failures(s5), evolution_failures(e))
    )
  )
  {
    schema: SCHEMA,
    verdict: if reasons == []
      "green"
    else
      "red"
    end,
    backends:,
    rows:,
    triangles: s3,
    walls: s5,
    evolution: e,
    failures: reasons
  }
end

@doc """
triangle: the S3 receipt for one ordered pair of live backends: `from`
emits the value battery as a seam buffer, `to` takes it and emits it again,
`from` takes that back. The pair agrees when all three runs exit clean and
all three buffers are the same bytes.

    triangle_agrees?(["ab", "ab", "ab"], [0, 0, 0]) #=> true
    triangle_agrees?(["ab", "ac", "ab"], [0, 0, 0]) #=> false
    triangle_agrees?(["ab", "ab", "ab"], [0, 1, 0]) #=> false
"""
def triangle_agrees?(buffers, exits)
  every?((e) -> e == 0, exits) and
    length(unique(buffers)) == 1 and
    not retsu::first(buffers).nil?
end

@doc """
triangles: Whether every way reads what every other one wrote.
"""
def triangles(backends, scratch)
  emits = from_entries(
    map(
      fn(b)
        [
          b["id"],
          run_row(b, "corpus/values", ["emit"], scratch, "s3-#{b["id"]}")
        ]
      end,
      backends
    )
  )
  retsu::flat_map(
    backends,
    fn(from)
      a = get(emits, from["id"])
      map(
        fn(to)
          b = run_row(
            to,
            "corpus/values",
            ["take", a[:stdout] or ""],
            scratch,
            "s3-#{from["id"]}-#{to["id"]}"
          )
          c = run_row(
            from,
            "corpus/values",
            ["take", b[:stdout] or ""],
            scratch,
            "s3-#{from["id"]}-#{to["id"]}-back"
          )
          {
            from: from["id"],
            to: to["id"],
            agrees: triangle_agrees?(
              [a[:stdout], b[:stdout], c[:stdout]],
              [a[:exit], b[:exit], c[:exit]]
            )
          }
        end,
        retsu::reject((t) -> t["id"] == from["id"], backends)
      )
    end
  )
end

@doc """
wall_holds?: an S5 wall holds on a backend when the run, held to no
capability, exits non-zero, prints nothing, and its refusal names the
wall's capability.

    wall_holds?("corpus/walls/clock", 1, "", "`now` reaches the host (clock), which this run does not allow") #=> true
    wall_holds?("corpus/walls/clock", 0, "1", "") #=> false
    wall_holds?("corpus/walls/clock", 1, "", "`x` reaches the host (network), which") #=> false
    wall_holds?("corpus/walls/clock", 1, "0", "reaches the host (clock)") #=> false
"""
def wall_holds?(id, status, stdout, stderr)
  status != 0 and
    stdout == "" and
    includes(stderr or "", "reaches the host (#{last(split(id, "/"))})")
end

@doc """
walls: Whether every way refuses what a program has no right to.
"""
def walls(backends, scratch)
  retsu::flat_map(
    wall_ids,
    fn(id)
      map(
        fn(b)
          name = last(split(id, "/"))
          words = run_words(
            b,
            id,
            path_join(scratch, "wall-#{b["id"]}-#{name}.json"),
            %w[--allow none]
          )
          cap = exec_capture(*words) rescue nil
          {
            backend: b["id"],
            wall: name,
            holds: not cap.nil? and
              wall_holds?(id, status_of(cap), stdout_of(cap), cap.stderr)
          }
        end,
        backends
      )
    end
  )
end

@doc """
wall_failures: every backend whose wall does not hold.

    wall_failures([{backend: "B3", wall: "clock", holds: false}]) #=> ["S5 B3/clock: the wall does not hold"]
    wall_failures([{backend: "B3", wall: "clock", holds: true}]) #=> []
"""
def wall_failures(ws)
  map(
    (w) -> "S5 #{w[:backend]}/#{w[:wall]}: the wall does not hold",
    retsu::reject((w) -> w[:holds], ws)
  )
end

@doc """
CATALOGUES: The sets of values, the second with more than the first.
"""
CATALOGUES = %w[shipping overlap-fixture]

@doc """
version_cell_holds?: one cross-version cell (docs/BACKENDS-ABI.md §7, E5) holds when
a cell that must read exits 0 with the expected buffer, and a cell that
must refuse exits non-zero, prints nothing, and names its fault.

    version_cell_holds?({expect: "v2hex"}, 0, "v2hex", "") #=> true
    version_cell_holds?({expect: "v2hex"}, 0, "v1hex", "") #=> false
    version_cell_holds?({refuses: "bad_version: 2"}, 1, "", "seam_take: bad_version: 2") #=> true
    version_cell_holds?({refuses: "bad_version: 2"}, 0, "v2hex", "") #=> false
    version_cell_holds?({refuses: "bad_tag"}, 1, "", "seam_take: bad_version: 2") #=> false
"""
def version_cell_holds?(cell, status, stdout, stderr)
  if cell[:refuses].nil?
    status == 0 and stdout == cell[:expect]
  else
    status != 0 and stdout == "" and includes(stderr or "", cell[:refuses])
  end
end

@doc """
version_cells: the cells every consumer runs, from the buffers B0 emitted:
a v1 buffer under a consumer that also holds v2, a v2 buffer under a v1
consumer, a v2 buffer under a v2 consumer, a v1 buffer carrying the tag v2
added, and a version no catalogue holds.

    map((c) -> c[:name], version_cells("01aa", "02bb")) #=> ["v1→v1+v2", "v2→v1", "v2→v1+v2", "v1+tag10→v1+v2", "v3→v1+v2"]
    get(nth(3, version_cells("01aa", "02bb")), :buffer) #=> "01bb"
"""
def version_cells(v1, v2)
  body = drop_chars(v2, 2)
  [
    {name: "v1→v1+v2", buffer: v1, catalogue: "overlap-fixture", expect: v2},
    {
      name: "v2→v1",
      buffer: v2,
      catalogue: "shipping",
      refuses: "bad_version: 2"
    },
    {name: "v2→v1+v2", buffer: v2, catalogue: "overlap-fixture", expect: v2},
    {
      name: "v1+tag10→v1+v2",
      buffer: concat("01", body),
      catalogue: "overlap-fixture",
      refuses: "bad_tag"
    },
    {
      name: "v3→v1+v2",
      buffer: concat("03", body),
      catalogue: "overlap-fixture",
      refuses: "bad_version: 3"
    }
  ]
end

@doc """
emitted: What every way writes for a set of values.
"""
def emitted(backends, catalogue, scratch)
  map(
    fn(b)
      r = run_row(
        b,
        "corpus/values",
        ["emit", catalogue],
        scratch,
        "e5-#{b["id"]}-#{catalogue}"
      )
      {backend: b["id"], catalogue:, exit: r[:exit], stdout: r[:stdout]}
    end,
    backends
  )
end

@doc """
emitter_failures: every backend whose emission under a catalogue differs
from B0's, or did not exit clean: the cross-version cells run each
consumer against one buffer per version, so every emitter must agree on it.

    emitter_failures([{backend: "B0", catalogue: "c", exit: 0, stdout: "x"}, {backend: "B1", catalogue: "c", exit: 0, stdout: "x"}]) #=> []
    emitter_failures([{backend: "B0", catalogue: "c", exit: 0, stdout: "x"}, {backend: "B1", catalogue: "c", exit: 0, stdout: "y"}]) #=> ["E5 B1 emits another c buffer than B0"]
"""
def emitter_failures(emits)
  reference = retsu::first(emits)
  map(
    fn(e)
      "E5 #{e[:backend]} emits another #{e[:catalogue]} buffer than #{reference[:backend]}"
    end,
    retsu::reject(
      (e) -> e[:exit] == 0 and e[:stdout] == reference[:stdout],
      emits
    )
  )
end

@doc """
retired_emissions: the retired tags (deprecated or removed in the version a
catalogue emits) that its measured emission still carries: E3's measured
half. A retired tag with a live emitter is never deleted.

    retired_emissions({emits: 2, versions: [{version: 2, tags: [{code: 2, standing: :deprecated}, {code: 10, standing: :live}]}]}, [0, 10]) #=> []
    retired_emissions({emits: 2, versions: [{version: 2, tags: [{code: 2, standing: :deprecated}, {code: 10, standing: :live}]}]}, [2, 10]) #=> [2]
    retired_emissions({emits: 1, versions: [{version: 1, tags: [{code: 2, standing: :live}]}]}, [2]) #=> []
"""
def retired_emissions(schema, tags)
  version = find(schema[:versions], (v) -> v[:version] == schema[:emits])
  retired = map(
    (t) -> t[:code],
    filter((t) -> t[:standing] != :live, version[:tags])
  )
  filter((code) -> member?(code, retired), tags)
end

@doc """
evolution: Whether old and new can read each other.
"""
def evolution(backends, scratch)
  reference = retsu::first(backends)
  emits = map((c) -> emitted(backends, c, scratch), CATALOGUES)
  v1 = retsu::first(emits[0])[:stdout] or ""
  v2 = retsu::first(emits[1])[:stdout] or ""
  cells = retsu::flat_map(
    backends,
    fn(b)
      map(
        fn(cell)
          words = run_words(
            b,
            "corpus/values",
            path_join(scratch, "e5-#{b["id"]}-#{cell[:name]}.json"),
            []
          )
          cap = exec_capture(
            *append(
              words,
              append(["--"], ["take", cell[:buffer], cell[:catalogue]])
            )
          ) rescue
            nil
          {
            backend: b["id"],
            cell: cell[:name],
            holds: not cap.nil? and
              version_cell_holds?(
                cell,
                status_of(cap),
                stdout_of(cap),
                cap.stderr
              )
          }
        end,
        version_cells(v1, v2)
      )
    end
  )
  catalogues = map(
    fn(i)
      name = CATALOGUES[i]
      schema = seam_schema(name)
      buffer = retsu::first(emits[i])[:stdout] or ""
      tags = run_row(
        reference,
        "corpus/values",
        ["tags", buffer, name],
        scratch,
        "e3-#{name}"
      )
      measured = json_parse(tags[:stdout] or "null")
      {
        name:,
        emits: schema[:emits],
        faults: schema[:faults],
        emitted_tags: measured,
        retired_emitted: if measured.nil?
          nil
        else
          retired_emissions(schema, measured)
        end
      }
    end,
    range(0, length(CATALOGUES))
  )
  {cells:, catalogues:, emitters: retsu::flat_map(emits, (e) -> e)}
end

@doc """
evolution_failures: every way the evolution section breaks §7: a catalogue
fault (E3's static half), a retired tag still emitted or an unmeasured
emission (E3's measured half), an emitter that disagrees, or a
cross-version cell that does not hold (E2, E5).

    evolution_failures({cells: [], catalogues: [], emitters: []}) #=> []
    evolution_failures({cells: [{backend: "B1", cell: "v2→v1", holds: false}], catalogues: [], emitters: []}) #=> ["E5 B1/v2→v1: the cell does not hold"]
    evolution_failures({cells: [], catalogues: [{name: "c", faults: ["x"], retired_emitted: [2]}], emitters: []}) #=> ["E3 c: x", "E3 c: emits retired tag 2"]
    evolution_failures({cells: [], catalogues: [{name: "c", faults: [], retired_emitted: nil}], emitters: []}) #=> ["E3 c: its emission was not measured"]
"""
def evolution_failures(e)
  static = retsu::flat_map(
    e[:catalogues],
    (c) -> map((f) -> "E3 #{c[:name]}: #{f}", c[:faults])
  )
  measured = retsu::flat_map(
    e[:catalogues],
    fn(c)
      if c[:retired_emitted].nil?
        ["E3 #{c[:name]}: its emission was not measured"]
      else
        map(
          (t) -> "E3 #{c[:name]}: emits retired tag #{t}",
          c[:retired_emitted]
        )
      end
    end
  )
  cells = map(
    (c) -> "E5 #{c[:backend]}/#{c[:cell]}: the cell does not hold",
    retsu::reject((c) -> c[:holds], e[:cells])
  )
  append(
    append(static, measured),
    append(emitter_failures_of(e[:emitters]), cells)
  )
end

@doc """
emitter_failures_of: The ways that write something else than the others.
"""
def emitter_failures_of(emits)
  retsu::flat_map(
    unique(map((x) -> x[:catalogue], emits)),
    (c) -> emitter_failures(filter((x) -> x[:catalogue] == c, emits))
  )
end

@doc """
changelog: abi/CHANGELOG.md, the seam schema's history rendered from the
shipping catalogue (E4): one section per version with its note and its
tags. A schema change and its corpus rows land in one commit, and this
file is regenerated with them, never hand-written.

    starts_with(changelog({name: "shipping", emits: 1, versions: []}), "# The seam schema") #=> true
"""
def changelog(schema)
  sections = map(
    fn(v)
      rows = map(
        fn(t)
          replacement = if t[:replacement].nil?
            ""
          else
            " → `#{t[:replacement]}`"
          end
          "| #{t[:code]} | `#{t[:name]}` | #{t[:layout]} | #{t[:standing]}#{replacement} |"
        end,
        v[:tags]
      )
      join(
        append(
          [
            "## Version #{v[:version]}",
            "",
            v[:note],
            "",
            "| Tag | Name | Layout | Standing |",
            "|---|---|---|---|"
          ],
          rows
        ),
        line_break
      )
    end,
    reverse(schema[:versions])
  )
  join(
    append(
      [
        "# The seam schema",
        "",
        "Generated by `blue run abi/run.b` from the `#{schema[:name]}` catalogue in `crates/blue-seam/src/schema.rs`; never edit it by hand. Writers emit version #{schema[:emits]}. Law: docs/BACKENDS-ABI.md §7.",
        ""
      ],
      [join(sections, concat(line_break, line_break))]
    ),
    line_break
  )
end

@doc """
triangle_failures: every ordered pair whose triangle disagrees.

    triangle_failures([{from: "B0", to: "B1", agrees: false}]) #=> ["S3 B0→B1: the triangle disagrees"]
    triangle_failures([{from: "B0", to: "B1", agrees: true}]) #=> []
"""
def triangle_failures(ts)
  map(
    (t) -> "S3 #{t[:from]}→#{t[:to]}: the triangle disagrees",
    retsu::reject((t) -> t[:agrees], ts)
  )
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
mark: a held property as ✅, any other as ❌.

    mark(true) #=> "✅"
    mark(false) #=> "❌"
    mark(nil) #=> "❌"
"""
def mark(held)
  if held == true
    "✅"
  else
    "❌"
  end
end

@doc """
row_mark: one row's mark in the table: ✅ executed on the declared door
with a clean exit, ❌ otherwise.

    row_mark({executed: true, door_ok: true, exit: 0}) #=> "✅"
    row_mark({executed: true, door_ok: false, exit: 0}) #=> "❌"
    row_mark({executed: false, posture: "kernel"}) #=> "➖"
"""
def row_mark(receipt)
  if receipt[:posture].nil?
    mark(receipt[:executed] and receipt[:door_ok] and receipt[:exit] == 0)
  else
    "➖"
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
  seam_line = "SEAM blue-seam (#{SEAM_DOOR}): #{join(map(row_mark, filter((r) -> r[:backend] == SEAM_ID, m[:rows])), " ")}"
  s3_line = "S3 triangles (#{length(m[:triangles] or [])} ordered pairs): #{join(map((t) -> mark(t[:agrees]), m[:triangles] or []), " ")}"
  e5_cells = (m[:evolution] or {})[:cells] or []
  e5_line = "E5 versions (#{length(e5_cells)} consumer cells): #{join(map((c) -> mark(c[:holds]), e5_cells), " ")}"
  s5_line = "S5 walls (#{length(m[:walls] or [])} backend walls): #{join(map((w) -> mark(w[:holds]), m[:walls] or []), " ")}"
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
        append(live_lines, [seam_line, s3_line, s5_line, e5_line]),
        append(pending_lines, append([verdict_line], failure_lines))
      )
    ),
    line_break
  )
end

@doc """
main: Runs the whole matrix, and writes it down.
"""
def main()
  m = matrix
  write_stdout(table(m))
  write_stdout(line_break)
  write_file(
    path_join(abi_root, "matrix.json"),
    concat(matrix_json, line_break)
  )
  write_file(
    path_join(abi_root, "CHANGELOG.md"),
    concat(changelog(seam_schema("shipping")), line_break)
  )
  if m[:verdict] == "green"
    exit_with(0)
  else
    exit_with(1)
  end
end

test "the committed changelog is what the shipping catalogue renders"
  assert concat(changelog(seam_schema("shipping")), line_break) ==
    read_or(path_join(abi_root, "CHANGELOG.md"), nil)
end

test "every cross-version cell holds on every backend, and no retired tag is emitted"
  e = matrix[:evolution]
  assert length(e[:cells]) == 5 * length(whole_language(live_backends))
  assert every?((c) -> c[:holds], e[:cells])
  assert evolution_failures(e) == []
  fixture = find(e[:catalogues], (c) -> c[:name] == "overlap-fixture")
  assert member?(10, fixture[:emitted_tags])
  assert not member?(2, fixture[:emitted_tags])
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
      r[:posture].nil? and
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
  assert every?((b) -> b["reason"] != nil, pending)
  assert pending_rows(m[:rows], pending) == []
  assert pending_rows([{backend: "B9", row: "x"}], [{"id" => "B9"}]) != []
end

test "the seam round-trip covers every corpus value and refuses nothing"
  scratch = temp_dir("abi-seam-s1")
  values_stdout = get(
    run_row(reference_shape, "corpus/values", [], scratch, 0),
    :stdout
  )
  values_path = path_join(scratch, "values.json")
  write_file(values_path, values_stdout)
  stdout = get(
    run_row(
      {"id" => SEAM_ID, "door" => SEAM_DOOR},
      "seam/roundtrip",
      [values_path],
      scratch,
      1
    ),
    :stdout
  )
  receipt = json_read(stdout)
  assert receipt["rows"] == length(json_read(values_stdout))
  assert receipt["failures"] == []
end

test "the seam fault battery is deterministic and refuses every row with its typed name"
  scratch = temp_dir("abi-seam-s2")
  values_stdout = get(
    run_row(reference_shape, "corpus/values", [], scratch, 0),
    :stdout
  )
  values_path = path_join(scratch, "values.json")
  write_file(values_path, values_stdout)
  first_run = get(
    run_row(
      {"id" => SEAM_ID, "door" => SEAM_DOOR},
      "seam/battery",
      [values_path],
      scratch,
      1
    ),
    :stdout
  )
  second_run = get(
    run_row(
      {"id" => SEAM_ID, "door" => SEAM_DOOR},
      "seam/battery",
      [values_path],
      scratch,
      2
    ),
    :stdout
  )
  assert first_run == second_run
  receipt = json_read(first_run)
  assert receipt["rows"] > 0
  assert receipt["refused"] == receipt["rows"]
  assert receipt["mismatches"] == []
end

test "B6 refuses a kernel row that reaches the host, naming the word, and prints nothing"
  scratch = temp_dir("abi-b6-wall")
  row = path_join(scratch, "clock.b")
  write_program(
    row,
    unlines(
      [
        "def kernel(a, b)",
        "  a + b + now",
        "end",
        "",
        "def inputs()",
        "  [[1, 2]]",
        "end",
        "",
        "def main()",
        "  write_stdout(json_stringify(map((p) -> kernel(p[0], p[1]), inputs)))",
        "end"
      ]
    )
  )
  cap = exec_capture(
    blue_exe,
    "run",
    "--quiet",
    path_join(abi_root, "bpf.b"),
    "--",
    "--door-receipt",
    path_join(scratch, "door.json"),
    row
  )
  assert status_of(cap) != 0
  assert stdout_of(cap) == ""
  assert includes(cap.stderr, "`now` has no lowering")
end
