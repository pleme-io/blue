use("kiban", %i[put_byte put_int])

@doc """
SPAN: A number from a sum.
"""
SPAN = 7 * 6 - 2

@doc """
HALF: A number from a division.
"""
HALF = floor(SPAN / 3)

@doc """
pick: One of two numbers, by a test of many parts.
"""
def pick(a: Int, b: Int) -> Int
  if a != b and not (a > b) or a == 0
    a
  else
    b
  end
end

@doc """
K: The number that was printed.
"""
K = put_int(HALF)

put_byte(32)
put_int(-7 % 3)
put_byte(32)
put_int(7 % -3)
put_byte(32)
put_int(floor(-7 / 2))
put_byte(32)
put_int(floor(7 / -2))
put_byte(32)
put_int(floor(-8 / 2))
put_byte(32)
put_int(pick(3, 5))
put_byte(32)
put_int(pick(5, 3))
put_byte(32)
put_int(pick(0, -1))
put_byte(32)
put_int(K * 2)
put_byte(32)
put_int(SPAN)
put_byte(32)
put_byte(10)
