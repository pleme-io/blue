use("kiban", %i[put_byte put_int])

@doc """
N: How many shapes are made.
"""
N = 1_000_000

@doc """
point: A place on a plane.
"""
record point(x, y)

@doc """
circle: A circle by its radius.
"""
record circle(r)

@doc """
rect: A rectangle by its width and height.
"""
record rect(w, h)

@doc """
area: The area of a shape.
"""
def area(s) -> Int
  if circle?(s)
    s.r * s.r * 3
  elsif rect?(s)
    s.w * s.h
  else
    s.x - s.y
  end
end

@doc """
pick: A shape by its number.
"""
def pick(n: Int)
  if n % 3 == 0
    circle(n % 100)
  elsif n % 3 == 1
    rect(n % 50, n % 7)
  else
    point(n % 11, n % 13)
  end
end

@doc """
nudge: A point further right.
"""
def nudge(p: point, d: Int) -> point
  point(**p, x: p.x + d)
end

@doc """
walk: The sum over many shapes.
"""
def walk(i: Int, acc: Int) -> Int
  if i == 0
    acc
  else
    walk(i - 1, acc + area(pick(i)) + nudge(point(i, i), 1).x)
  end
end

put_int(walk(N, 0))
put_byte(10)
