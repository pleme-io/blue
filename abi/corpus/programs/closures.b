@moduledoc """
closures: the closure family of the ABI corpus (docs/BACKENDS-ABI.md §3):
a lambda that captures its environment, a higher-order function that
returns a function, composition, and closures crossed with fold and map.

    blue run --quiet abi/corpus/programs/closures.b
"""

@doc """
input_value: the family's fixed input.

    input_value #=> {n: 3}
"""
def input_value()
  {n: 3}
end

@doc """
run: the family's program. A closure carries its environment: add_n(4) is 7
whatever n was bound to elsewhere; twice(add_n)(1) applies it twice.

    nth(0, run(input_value)) #=> 7
    nth(1, run(input_value)) #=> 7
"""
def run(input)
  n = input[:n]
  add_n = (x) -> x + n
  twice = (f) -> (x) -> f(f(x))
  compose = (f, g) -> (x) -> f(g(x))
  [
    add_n(4),
    twice(add_n)(1),
    compose(add_n, add_n)(0),
    reduce((acc, x) -> acc + add_n(x), 0, [1, 2, 3]),
    map((x) -> add_n(x) * 2, [0, 1])
  ]
end

@doc """
expected: the family's declared expected receipt.

    expected #=> [7, 7, 6, 15, [6, 8]]
"""
def expected()
  [7, 7, 6, 15, [6, 8]]
end

@doc """
main: Prints what this family gives, and whether that is right.
"""
def main()
  v = run(input_value)
  write_stdout(
    json_stringify(
      {family: "closures", value: v, expected:, agrees: v == expected}
    )
  )
end
