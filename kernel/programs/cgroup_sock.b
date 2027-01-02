use("kaaneru/bpf", [:ctx_int])

@doc """
ICMP: The number of the protocol for pings.
"""
ICMP = 1

@doc """
no_ping_socket: Refuses a socket for pings.
"""
def no_ping_socket(ctx)
  if ctx_int(ctx, 12, 4) == ICMP
    0
  else
    1
  end
end
