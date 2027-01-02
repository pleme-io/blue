use("kiban", [:put_byte])

@doc """
grow: A number that grows until it no longer fits.
"""
def grow(n: Int) -> Int
  put_byte(43)
  grow(n * 1000)
end

grow(1)
