@doc """
squarer: A process that sends one square.
"""
def squarer(parent, i, x)
  send(parent, [:square, i, x * x])
end

@doc """
squares: The square of every number, each from a process of its own.
"""
def squares(xs)
  me = self
  started = map((i) -> spawn(squarer, [me, i, xs[i]]), range(count(xs)))
  map((i) -> receive([:square, i, :_])[2], range(length(started)))
end
