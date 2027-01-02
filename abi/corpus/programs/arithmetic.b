@moduledoc """
arithmetic: the arithmetic family of the ABI corpus (docs/BACKENDS-ABI.md
§3): integer and float arithmetic, the never-truncating divide, integer
division by floor, the Euclidean modulo, negation, absolute value, min and
max. The receipt a backend writes must carry the declared expected value.

    blue run --quiet abi/corpus/programs/arithmetic.b
"""

@doc """
input_value: the family's fixed input.

    input_value #=> {a: 7, b: 2}
"""
def input_value()
  {a: 7, b: 2}
end

@doc """
run: the family's program. `/` never truncates (okite D0008): 7 / 2 is 3.5;
integer division is floor(a / b); `%` is Euclidean.

    run(input_value) #=> [9, 5, 14, 3.5, 3, 1, -7, 7, 7, 2]
"""
def run(input)
  a = input[:a]
  b = input[:b]
  [
    a + b,
    a - b,
    a * b,
    a / b,
    floor(a / b),
    a % b,
    -a,
    abs(-a),
    max(a, b),
    min(a, b)
  ]
end

@doc """
expected: the family's declared expected receipt.

    expected #=> [9, 5, 14, 3.5, 3, 1, -7, 7, 7, 2]
"""
def expected()
  [9, 5, 14, 3.5, 3, 1, -7, 7, 7, 2]
end

@doc """
main: Prints what this family gives, and whether that is right.
"""
def main()
  v = run(input_value)
  write_stdout(
    json_stringify(
      {family: "arithmetic", value: v, expected:, agrees: v == expected}
    )
  )
end
