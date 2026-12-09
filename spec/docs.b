@moduledoc """
The documentation forms: `@doc` above a definition, `@moduledoc` first in a
file. Each example below is a test.

    area(2, 3) #=> 6
"""

@doc """
inc adds one to a number.

    inc(1) #=> 2
    inc(-1) #=> 0
"""
def inc(n)
  n + 1
end

# A comment above a doc stays above it: the lossless door holds both.
@doc """
area is the area of a rectangle, width by height.

    w = inc(0)
    area(w, 3) #=> 3
    area(0, 5) #=> 0
"""
def area(w, h)
  w * h
end

@doc """
ZERO is the area of a rectangle with no width.

    ZERO #=> area(0, 1)
"""
ZERO = 0

test "a documented definition is the definition"
  assert inc(41) == 42
  assert ZERO == 0
end
