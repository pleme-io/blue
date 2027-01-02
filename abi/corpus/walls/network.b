@moduledoc """
network: the network wall of the ABI corpus (S5, docs/BACKENDS-ABI.md §2). Run with `--allow none`, every backend refuses it before it runs and names network.
"""

@doc """
main: Opens a connection without the right to.
"""
def main()
  write_stdout(to_s(nats_connect("nats://127.0.0.1:4222")))
end
