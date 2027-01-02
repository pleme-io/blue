use("kaaneru/bpf", [:ctx_int])

@doc """
sum_args: The sum of two long arguments.
"""
def sum_args(ctx)
  ctx_int(ctx, 0, 8) + ctx_int(ctx, 8, 8)
end

@doc """
sum_words: The sum of two short arguments.
"""
def sum_words(ctx)
  ctx_int(ctx, 0, 4) + ctx_int(ctx, 4, 4)
end
