@doc """
fact: The product of every number up to this one.
"""
def fact(n: Int) -> Int
  if n <= 1
    1
  else
    n * fact(n - 1)
  end
end

@doc """
even?: Whether a number is even.
"""
def even?(n: Int)
  if n == 0
    true
  else
    odd?(n - 1)
  end
end

@doc """
odd?: Whether a number is odd.
"""
def odd?(n: Int)
  if n == 0
    false
  else
    even?(n - 1)
  end
end
