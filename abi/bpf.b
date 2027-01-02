@moduledoc """
bpf: the B6 runner (docs/BACKENDS-ABI.md §1). A kernel row defines
`kernel(a, b)` and `inputs`. This puts `kernel` behind an XDP entry that
reads `a` and `b` from the packet and writes the answer back, compiles it
through `kaaneru/bpf`'s compiler, and runs every input on the pure machine,
the one `kernel/suite.b` holds to real kernels. It prints what the row's
own `main` prints, and its door receipt counts the inputs the machine
answered.

    blue run abi/bpf.b -- --door-receipt RECEIPT ROW.b
"""

use("baito", %i[bytes_int int_bytes])
use("kaaneru/bpf", [:compile])
use("moji", %i[lines starts_with])
use("retsu", %i[drop_while first repeat rest])
use("shisutemu", %i[blue_exe status_of stdout_of])

@doc """
entry: the definition put after a kernel row: its packet entry.

    length(entry) #=> 5
"""
def entry()
  [
    "",
    "def kernel_entry(ctx)",
    "  packet_put(ctx, 16, 8, kernel(packet_int(ctx, 0, 8), packet_int(ctx, 8, 8)))",
    "  xdp_pass",
    "end"
  ]
end

@doc """
body: a row's lines without its `@moduledoc`, which must open a file, so
the generated file can open with its `use`.

    body(["@moduledoc \"\"\"", "doc", "\"\"\"", "", "def f()", "end"]) #=> ["", "def f()", "end"]
    body(["def f()", "end"]) #=> ["def f()", "end"]
"""
def body(lines)
  if starts_with(first(lines) or "", "@moduledoc")
    rest(drop_while((l) -> l != "\"\"\"", rest(lines)))
  else
    lines
  end
end

@doc """
packet: the 64 bytes one input travels in: `a` and `b` big-endian at 0 and 8.

    length(packet([1, 2])) #=> 64
"""
def packet(pair)
  append(
    int_bytes(pair[0], 8, :big),
    append(int_bytes(pair[1], 8, :big), repeat(0, 48))
  )
end

@doc """
answer_of: what the machine's run of one input answers: "fault" when the
program returned 0, the faulting return, else the integer at byte 16.

    answer_of({ret: 0}) #=> "fault"
"""
def answer_of(st)
  if st[:ret] == 0
    "fault"
  else
    bytes_int(kaaneru::bpf::packet_of(st), 16, 8, :big, true)
  end
end

@doc """
entry_file: The program as the kernel can run it, in a file.
"""
def entry_file(row)
  path = path_join(temp_dir("abi-bpf"), "kernel_entry.b")
  write_program(
    path,
    unlines(
      append(
        ["use(\"kaaneru/bpf\", %i[packet_int packet_put xdp_pass])"],
        append(body(lines(read_file(row))), entry)
      )
    )
  )
  path
end

@doc """
inputs_of: What the program must be run with.
"""
def inputs_of(row)
  cap = exec_capture(
    blue_exe,
    "run",
    "--quiet",
    "--door",
    "walker",
    row,
    "--",
    "inputs"
  )
  if status_of(cap) != 0
    raise(:abi_bpf, "#{row} gave no inputs: #{cap.stderr}")
  end
  json_read(stdout_of(cap))
end

@doc """
receipt: How the program was run.
"""
def receipt(answered)
  {
    answered:,
    constructs: ["kernel"],
    door: "bpf",
    format: "blue-door",
    version: 1,
    why: "kernel(a, b) compiled to BPF by kaaneru/bpf behind an XDP entry, run on the pure machine"
  }
end

@doc """
main: Runs a program of the matrix as a kernel program.
"""
def main()
  args = argv
  if length(args) < 3 or
      args[0] != "--door-receipt" or
      not (drop(3, args) == [] or drop(3, args) == ["--"])
    raise(:abi_bpf, "bpf.b takes --door-receipt RECEIPT ROW.b")
  end
  row = args[2]
  compiled = compile(
    entry_file(row),
    {entry: :kernel_entry, kind: :xdp, on_fault: 0}
  )
  answers = map(
    (pair) -> answer_of(kaaneru::bpf::run(compiled, {packet: packet(pair)})),
    inputs_of(row)
  )
  write_file(args[1], json_stringify(receipt(length(answers))))
  write_stdout(json_stringify(answers))
end
