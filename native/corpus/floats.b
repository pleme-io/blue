use("kiban", %i[put_byte put_int])

@doc """
scaled: Every number times another, and a little more.
"""
def scaled(xs: List(Float), k: Float) -> List(Float)
  map((x) -> x * k + 0.25, xs)
end

@doc """
total: The sum of the numbers.
"""
def total(xs: List(Float)) -> Float
  reduce((a, x) -> a + x, 0.0, xs)
end

@doc """
above: How many numbers are above a limit.
"""
def above(xs: List(Float), t: Float) -> Int
  count(filter((x) -> x > t, xs))
end

@doc """
one_if: True as 1 and false as 0.
"""
def one_if(b: Bool) -> Int
  if b
    1
  else
    0
  end
end

@doc """
none: A list with no numbers.
"""
def none() -> List(Float)
  []
end

@doc """
XS: The numbers of this program.
"""
XS = scaled([0.5, -2.0, 3.75, 1.0], 1.5)

put_int(count(XS))
put_byte(32)
put_int(above(XS, 1.0))
put_byte(32)
put_int(one_if(total(XS) == 5.875))
put_byte(32)
put_int(one_if(XS[1] == -2.75))
put_byte(32)
put_int(count(scaled(none, 2.0)))
put_byte(32)
put_int(one_if(total(append(XS, [0.125, first(XS)])) == 7.0))
put_byte(32)

@doc """
exact_order: How a whole number and a float compare, as one number.
"""
def exact_order(n: Int, f: Float) -> Int
  one_if(n > f) +
    2 * one_if(f < n) +
    4 * one_if(n == f) +
    8 * one_if(n <= f) +
    16 * one_if(f != n)
end

put_int(exact_order(9_007_199_254_740_993, 9007199254740992.0))
put_byte(32)
put_int(exact_order(9_007_199_254_740_992, 9007199254740992.0))
put_byte(32)
put_int(exact_order(9_223_372_036_854_775_807, 9223372036854776000.0))
put_byte(32)
put_int(exact_order(-2, -2.5))
put_byte(10)
