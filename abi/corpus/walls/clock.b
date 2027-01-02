@moduledoc """
clock: the clock wall of the ABI corpus (S5, docs/BACKENDS-ABI.md §2). Run with `--allow none`, every backend refuses it before it runs and names clock.
"""

@doc """
main: Reads the clock without the right to.
"""
def main()
  write_stdout(to_s(now))
end
