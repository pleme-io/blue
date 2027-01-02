@moduledoc """
lists: the list family of the ABI corpus (docs/BACKENDS-ABI.md §3): map,
filter, fold, indexing by nth, take and drop, reversal, a stable keyed sort,
apply over a splat and append.

    blue run --quiet abi/corpus/programs/lists.b
"""

@doc """
input_value: the family's fixed input.

    input_value #=> {xs: [1, 2, 3, 4, 5]}
"""
def input_value()
  {xs: [1, 2, 3, 4, 5]}
end

@doc """
run: the family's program. Argument order is Lisp's: map(f, xs),
foldl(f, init, xs), take(n, xs).

    nth(0, run(input_value)) #=> [2, 4, 6, 8, 10]
    nth(2, run(input_value)) #=> 15
"""
def run(input)
  xs = input[:xs]
  [
    map((x) -> x * 2, xs),
    filter((x) -> x % 2 == 1, xs),
    reduce((acc, x) -> acc + x, 0, xs),
    xs[2],
    take(2, xs),
    drop(2, xs),
    reverse(xs),
    sort_keyed((x) -> -x, xs),
    max(*xs),
    append(xs, [6])
  ]
end

@doc """
expected: the family's declared expected receipt.

    nth(9, expected) #=> [1, 2, 3, 4, 5, 6]
"""
def expected()
  [
    [2, 4, 6, 8, 10],
    [1, 3, 5],
    15,
    3,
    [1, 2],
    [3, 4, 5],
    [5, 4, 3, 2, 1],
    [5, 4, 3, 2, 1],
    5,
    [1, 2, 3, 4, 5, 6]
  ]
end

@doc """
main: Prints what this family gives, and whether that is right.
"""
def main()
  v = run(input_value)
  write_stdout(
    json_stringify(
      {family: "lists", value: v, expected:, agrees: v == expected}
    )
  )
end
