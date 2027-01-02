@moduledoc """
strings: the string family of the ABI corpus (docs/BACKENDS-ABI.md §3):
length, case, reversal, split with empty fields kept (okite D0012), join,
total ordering by compare, and concatenation.

    blue run --quiet abi/corpus/programs/strings.b
"""

@doc """
input_value: the family's fixed input.

    input_value #=> {s: "hello", t: "help"}
"""
def input_value()
  {s: "hello", t: "help"}
end

@doc """
run: the family's program.

    nth(5, run(input_value)) #=> "he--o"
    run({s: "a", t: "a"}) #=> [1, "A", "a", "a", ["a"], "a", 0, "aa"]
"""
def run(input)
  s = input[:s]
  t = input[:t]
  [
    length(s),
    upcase(s),
    downcase(s),
    reverse(s),
    split(s, "l"),
    join(split(s, "l"), "-"),
    compare(s, t),
    concat(s, t)
  ]
end

@doc """
expected: the family's declared expected receipt.

    expected #=> [5, "HELLO", "hello", "olleh", ["he", "", "o"], "he--o", -1, "hellohelp"]
"""
def expected()
  [5, "HELLO", "hello", "olleh", ["he", "", "o"], "he--o", -1, "hellohelp"]
end

@doc """
main: Prints what this family gives, and whether that is right.
"""
def main()
  v = run(input_value)
  write_stdout(
    json_stringify(
      {family: "strings", value: v, expected:, agrees: v == expected}
    )
  )
end
