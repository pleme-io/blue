@moduledoc """
errors: the error family of the ABI corpus (docs/BACKENDS-ABI.md §3): a
raise from inside a lambda caught by kind with the error bound, a re-raise
caught by an outer frame, the error read as a record, and the value-or-nil
rescue modifier. Backends must agree on what they refuse, too
(BACKENDS-ABI.md §9).

    blue run --quiet abi/corpus/programs/errors.b
"""

@doc """
input_value: the family's fixed input.

    input_value #=> {s: "bang"}
"""
def input_value()
  {s: "bang"}
end

@doc """
run: the family's program. Every raise is rescued in-family, so the receipt
is data: the kinds, the interpolated message and the fallback value.

    get(nth(0, run(input_value)), :kind) #=> :custom
    nth(1, run(input_value)) #=> :caught
    nth(2, run(input_value)) #=> nil
"""
def run(input)
  boom = () -> raise(:custom, "boom #{input[:s]}")
  first_case = begin
    boom()
  rescue :custom as e
    {kind: e.kind, message: e.message}
  end
  second_case = begin
    begin
      raise(:inner, "wrapped")
    rescue :inner as inner
      raise(inner)
    end
  rescue _e
    :caught
  end
  third_case = json_parse("{") rescue nil
  [first_case, second_case, third_case]
end

@doc """
expected: the family's declared expected receipt.

    expected #=> [{kind: :custom, message: "boom bang"}, :caught, nil]
"""
def expected()
  [{kind: :custom, message: "boom bang"}, :caught, nil]
end

@doc """
main: Prints what this family gives, and whether that is right.
"""
def main()
  v = run(input_value)
  write_stdout(
    json_stringify(
      {family: "errors", value: v, expected:, agrees: v == expected}
    )
  )
end
