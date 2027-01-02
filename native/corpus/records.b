use("kiban", %i[put_byte put_int])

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
area: The area of a shape, 0 for a point.
"""
def area(s) -> Int
  if circle?(s)
    s.r * s.r * 3
  elsif rect?(s)
    s.w * s.h
  else
    0
  end
end

@doc """
shift: A point further up.
"""
def shift(p: point, d: Int) -> point
  point(**p, y: p.y + d)
end

@doc """
mirror: A point with its two numbers exchanged.
"""
def mirror(p: point) -> point
  point({x: p.y, y: p.x})
end

@doc """
pick: A shape by its number.
"""
def pick(n: Int)
  if n % 3 == 0
    circle(n)
  elsif n % 3 == 1
    rect(n, n + 1)
  else
    point(n, -n)
  end
end

@doc """
P: The point of this program.
"""
P = point(3, 4)

put_int(area(circle(2)))

put_byte(32)
put_int(area(rect(3, 4)))
put_byte(32)
put_int(area(P))
put_byte(32)
put_int(shift(P, 10).y)
put_byte(32)
put_int(mirror(P).x)
put_byte(32)
put_int(area(pick(4)))
put_byte(32)
put_int(area(pick(6)))
put_byte(32)
put_int(area(pick(8)))
put_byte(32)
put_int(pick(8).x)
put_byte(32)

if point(1, 2) == point(1, 2)
  put_int(1)
  put_byte(32)
end

if mirror(P) != P
  put_int(2)
  put_byte(32)
end

put_byte(10)
