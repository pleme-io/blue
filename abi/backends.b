@moduledoc """
backends: the ABI conformance matrix declaration (docs/BACKENDS-ABI.md §1):
every backend blue has, one row each, live or pending with its reason. The
harness (abi/run.b) runs this file on the reference door and enumerates the
live rows from its output, so the declaration is the single source the
matrix is built from — and a declaration every backend must agree on, like
any other corpus row.

    blue run --quiet abi/backends.b
"""

@doc """
live: the backends the harness drives today, in matrix order. A live row
names the door `blue run --door` reaches it by; B0 is the reference every
other row is differentially compared against.

    map((b) -> get(b, :id), live) #=> ["B0", "B1"]
    get(find(live, (b) -> get(b, :id) == "B0"), :door) #=> "walker"
"""
def live()
  [
    {id: "B0", name: "Rust tree-walker", door: "walker", status: :live},
    {id: "B1", name: "tatara-lisp VM", door: "vm", status: :live}
  ]
end

@doc """
pending: the census rows no runner exists for yet (BACKENDS-ABI.md §1). A
pending row never appears as a matrix row and is never counted green; it is
named, with the reason, until its phase lands.

    map((b) -> get(b, :id), pending) #=> ["B2", "B3", "B4", "B5", "B6", "B7"]
    get(find(pending, (b) -> get(b, :id) == "B4"), :reason) #=> "Phase 4a"
"""
def pending()
  [
    {
      id: "B2",
      name: "WASM (blue-lang-wasm)",
      reason: "F8: no standalone runner"
    },
    {id: "B3", name: "WASI", reason: "not built"},
    {
      id: "B4",
      name: "Cranelift JIT",
      reason: "arithmetic+branch subset JIT live (blue-lang-codegen, VM-parity); full-language codegen pending"
    },
    {id: "B5", name: "LLVM AOT", reason: "Phase 4b"},
    {
      id: "B6",
      name: "kernel eBPF (--kernel)",
      reason: "kernel programs run; no seam yet"
    },
    {id: "B7", name: "heapless native", reason: "Phase 3"}
  ]
end

def main()
  write_stdout(json_stringify({live:, pending:}))
end
