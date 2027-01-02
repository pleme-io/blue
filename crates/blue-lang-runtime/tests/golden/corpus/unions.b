@doc """
sh: A square or a circle.
"""
union sh = sq(s: Int) | ci(r: Int)

@doc """
id: The shape as it came.
"""
def id(v: sh) -> sh
  v
end
