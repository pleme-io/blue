@doc """
double: A number times two.
"""
def double(x: Int) -> Int
  x * 2
end

@doc """
clamp: The number, held between two others.
"""
def clamp(x: Int, lo: Int, hi: Int) -> Int
  if x < lo
    lo
  elsif x > hi
    hi
  else
    x
  end
end

@doc """
area: The area of a rectangle.
"""
def area(w: Int, h: Int) -> Int
  double(w) * h
end
