@moduledoc """
process: the process wall of the ABI corpus (S5, docs/BACKENDS-ABI.md §2). Run with `--allow none`, every backend refuses it before it runs and names process.
"""

@doc """
main: Starts a process without the right to.
"""
def main()
  write_stdout(to_s(exec_capture("true")))
end
