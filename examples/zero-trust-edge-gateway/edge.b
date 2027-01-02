@moduledoc """
edge: the kernel wall. An XDP program drops a frame too short to carry a
header and a frame to the denied port, before user space sees either. The
decision is the pure `admits?`, which the program inlines; `main` answers
the same definition on the walker, so `proof.b` holds the kernel to it.

    blue run edge.b -- 64 443 3 443
    blue run edge.b -- --kernel 64 443 3 443
"""

use("baito", [:int_bytes])
use("kaaneru/bpf", %i[compile packet_int packet_len xdp_drop xdp_pass])
use("retsu", [:repeat])

@doc """
DENIED_PORT: The port that the edge never lets in.
"""
DENIED_PORT = 23

@doc """
HEADER: The fewest bytes a packet needs to be read.
"""
HEADER = 4

@doc """
admits?: whether a frame of `len` bytes to `port` reaches user space.

    admits?(64, 443) #=> true
    admits?(64, 23) #=> false
    admits?(3, 443) #=> false
"""
def admits?(len, port)
  len >= HEADER and port != DENIED_PORT
end

@doc """
edge: Lets a packet pass only when the rule admits it.
"""
def edge(ctx)
  if packet_len(ctx) >= HEADER and
      admits?(packet_len(ctx), packet_int(ctx, 0, 2))
    xdp_pass
  else
    xdp_drop
  end
end

@doc """
program: the XDP program compiled from `edge`.
"""
def program()
  compile("edge.b", {entry: :edge, kind: :xdp, on_fault: xdp_drop})
end

@doc """
frame: a frame of `len` bytes to `port`.

    length(frame(443, 64)) #=> 64
    frame(443, 3) #=> [1, 187, 0]
"""
def frame(port, len)
  take(len, append(int_bytes(port, 2, :big), repeat(0, 62)))
end

@doc """
verdicts: whether each [len, port] pair reaches user space: on the kernel's
compiled program when `kernel` is set, else from `admits?` on the walker.
"""
def verdicts(kernel, pairs)
  if kernel
    p = program
    map(
      fn(pair)
        kaaneru::bpf::run(p, {packet: frame(pair[1], pair[0])}).ret == xdp_pass
      end,
      pairs
    )
  else
    map((pair) -> admits?(pair[0], pair[1]), pairs)
  end
end

@doc """
main: Says for each packet whether it passes, in blue or as the kernel would.
"""
def main()
  kernel = argv[0] == "--kernel"
  nums = map(
    to_int,
    drop(
      if kernel
        1
      else
        0
      end,
      argv
    )
  )
  pairs = map((i) -> [nums[i * 2], nums[i * 2 + 1]], range(0, length(nums) / 2))
  write_stdout(to_s(verdicts(kernel, pairs)))
end

test "the kernel drops the denied port and a runt, and passes the rest"
  p = program
  ran = (port, len) -> kaaneru::bpf::run(p, {packet: frame(port, len)}).ret
  assert ran(DENIED_PORT, 64) == xdp_drop
  assert ran(443, 3) == xdp_drop
  assert ran(443, 64) == xdp_pass
end
