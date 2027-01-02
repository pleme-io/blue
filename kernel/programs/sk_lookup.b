use("kaaneru/bpf", [:ctx_int])

@doc """
AF_INET: The number of IPv4.
"""
AF_INET = 2

@doc """
IPPROTO_TCP: The number of TCP.
"""
IPPROTO_TCP = 6

@doc """
SK_DROP: The answer that refuses a connection.
"""
SK_DROP = 0

@doc """
SK_PASS: The answer that lets a connection through.
"""
SK_PASS = 1

@doc """
sk_lookup: Refuses connections to port 80.
"""
def sk_lookup(ctx)
  family = ctx_int(ctx, 8, 4)
  protocol = ctx_int(ctx, 12, 4)
  port = ctx_int(ctx, 60, 4)
  if family == AF_INET and protocol == IPPROTO_TCP and port == 80
    SK_DROP
  else
    SK_PASS
  end
end
