use("kaaneru/bpf", [:ctx_int])

@doc """
socket_len: How long a packet is.
"""
def socket_len(ctx)
  ctx_int(ctx, 0, 4)
end

@doc """
short_frame: Whether a packet is too short.
"""
def short_frame(ctx)
  if ctx_int(ctx, 0, 4) < 20
    1
  else
    0
  end
end
