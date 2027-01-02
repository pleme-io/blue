@moduledoc """
maps: the map family of the ABI corpus (docs/BACKENDS-ABI.md §3): a read of
a present key, a read of an absent key as nil, extension by assoc, the
ordered entry walk by map_entries, and a mixed-key map read by its key kind.

    blue run --quiet abi/corpus/programs/maps.b
"""

@doc """
input_value: the family's fixed input.

    input_value #=> {m: {a: 1, b: 2}}
"""
def input_value()
  {m: {a: 1, b: 2}}
end

@doc """
run: the family's program. map_entries orders by key and is total over every
key kind; assoc never mutates.

    nth(0, run(input_value)) #=> 1
    nth(1, run(input_value)) #=> nil
"""
def run(input)
  m = input[:m]
  [
    m[:a],
    m[:zz],
    assoc(m, :c, 3),
    map_entries(m),
    {"s" => 1}["s"],
    m[:b] + m[:a]
  ]
end

@doc """
expected: the family's declared expected receipt.

    nth(3, expected) #=> [[:a, 1], [:b, 2]]
"""
def expected()
  [1, nil, {a: 1, b: 2, c: 3}, [[:a, 1], [:b, 2]], 1, 3]
end

@doc """
main: Prints what this family gives, and whether that is right.
"""
def main()
  v = run(input_value)
  write_stdout(
    json_stringify({family: "maps", value: v, expected:, agrees: v == expected})
  )
end
