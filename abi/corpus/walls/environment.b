@moduledoc """
environment: the environment wall of the ABI corpus (S5, docs/BACKENDS-ABI.md §2). Run with `--allow none`, every backend refuses it before it runs and names environment.
"""

def main()
  write_stdout(to_s(getenv("HOME")))
end
