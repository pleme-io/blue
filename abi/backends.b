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
other row is differentially compared against. A row with a `family` runs
only the corpus rows of that family, the ones its posture permits, and every
other row is ➖ for it, never green.

    map((b) -> get(b, :id), live) #=> ["B0", "B1", "B2", "B3", "B4", "B5", "B6", "B7"]
    get(find(live, (b) -> get(b, :id) == "B6"), :family) #=> "kernel"
    get(find(live, (b) -> get(b, :id) == "B2"), :runner) #=> "wasm"
    get(find(live, (b) -> get(b, :id) == "B7"), :bin_env) #=> "BLUE_BIN_HEAPLESS"
    get(find(live, (b) -> get(b, :id) == "B4"), :door) #=> "cranelift"
    get(find(live, (b) -> get(b, :id) == "B5"), :door) #=> "llvm"
    get(find(live, (b) -> get(b, :id) == "B0"), :door) #=> "walker"
"""
def live()
  [
    {id: "B0", name: "Rust tree-walker", door: "walker", status: :live},
    {id: "B1", name: "tatara-lisp VM", door: "vm", status: :live},
    {
      id: "B2",
      name: "WASM (blue-lang-wasm, no imports, in a JavaScript engine)",
      door: "wasm",
      status: :live,
      runner: "wasm"
    },
    {
      id: "B3",
      name: "WASI (blue-component under wasmtime)",
      door: "wasi",
      status: :live,
      runner: "wasi"
    },
    {
      id: "B4",
      name: "Cranelift baseline (full language)",
      door: "cranelift",
      status: :live,
      bin_env: "BLUE_BIN_HEAPLESS",
      native: true
    },
    {
      id: "B5",
      name: "LLVM baseline (full language, ORC JIT)",
      door: "llvm",
      status: :live,
      bin_env: "BLUE_BIN_NATIVE",
      native: true
    },
    {
      id: "B6",
      name: "kernel eBPF (kaaneru/bpf on the pure machine)",
      door: "bpf",
      status: :live,
      runner: "bpf",
      family: "kernel",
      native: true
    },
    {
      id: "B7",
      name: "heapless native (Cranelift)",
      door: "heapless",
      status: :live,
      bin_env: "BLUE_BIN_HEAPLESS",
      native: true
    }
  ]
end

@doc """
pending: the census rows no runner exists for yet (BACKENDS-ABI.md §1). A
pending row never appears as a matrix row and is never counted green; it is
named, with the reason, until its phase lands.

    pending #=> []
"""
def pending()
  []
end

@doc """
main: Prints the ways a program can run, and those that are still to come.
"""
def main()
  write_stdout(json_stringify({live:, pending:}))
end
