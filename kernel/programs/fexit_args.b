use("kaaneru/bpf", %i[ctx_int declare_map map_put])

@doc """
SEEN: An argument and the answer of a call.
"""
SEEN = declare_map(:fexit_seen, :array, 4, 8, 2)

@doc """
on_return: Keeps both when the call ends.
"""
def on_return(ctx)
  map_put(SEEN, 0, ctx_int(ctx, 0, 8))
  map_put(SEEN, 1, ctx_int(ctx, 8, 8))
  0
end
