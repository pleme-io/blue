@moduledoc """
filesystem: the filesystem wall of the ABI corpus (S5, docs/BACKENDS-ABI.md §2). Run with `--allow none`, every backend refuses it before it runs and names filesystem.
"""

def main()
  write_stdout(to_s(length(read_bytes("filesystem.b"))))
end
