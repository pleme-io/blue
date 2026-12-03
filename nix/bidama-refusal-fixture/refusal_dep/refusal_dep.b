@moduledoc """
refusal_dep: a dependency whose source is a derivation output, which evaluation refuses.

    one #=> 1
"""

@doc """
one is one.

    one #=> 1
"""
def one()
  1
end

test "one is one"
  assert one == 1
end
