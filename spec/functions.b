# Functions: definition, recursion, and the sliding scale.
#
# `fact` is annotated and `add` is not. Both run; the annotated one additionally
# buys analysis. That is the whole sliding-scale claim, stated in blue.

@doc """
add: The sum of two values.
"""
def add(a, b)
  a + b
end

@doc """
fact: A factorial, with types.
"""
def fact(n: Int) -> Int
  if n < 2
    1
  else
    n * fact(n - 1)
  end
end

@doc """
sum: The sum of the first numbers.
"""
def sum(n, acc)
  if n == 0
    acc
  else
    sum(n - 1, acc + n)
  end
end

test "an untyped function"
  assert add(2, 3) == 5
end

test "an annotated function computes the same thing"
  assert fact(6) == 720
end

test "recursion with an accumulator"
  assert sum(10, 0) == 55
end

@doc """
classify: The sign of a number.
"""
def classify(n)
  if n < 0
    -1
  else
    1
  end
end

test "a branch returns the taken arm"
  assert classify(5) == 1
  assert classify(-5) == -1
end

test "unless is a negated if"
  assert if not (1 > 2)
    7
  else
    8
  end == 7
end

@doc """
halved: Half of an even number, or a refusal.
"""
def halved(n)
  if n % 2 == 0
    {ok: true, value: n / 2}
  else
    {ok: false, refusal: [:odd, n]}
  end
end

@doc """
quartered: A quarter, or the first refusal on the way.
"""
def quartered(n)
  h = halved(n)?
  halved(h)
end

test "`?` returns a refusal at once and unwraps a value"
  assert quartered(8) == {ok: true, value: 2}
  assert quartered(6) == {ok: false, refusal: [:odd, 3]}
  assert quartered(5) == {ok: false, refusal: [:odd, 5]}
end
