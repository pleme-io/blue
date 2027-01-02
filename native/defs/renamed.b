@doc """
square: A number times itself.
"""
def square(x: Int) -> Int
  x * x
end

@doc """
sum_squares: The sum of the first squares.
"""
def sum_squares(n: Int, acc: Int) -> Int
  if n == 0
    acc
  else
    sum_squares(n - 1, acc + square(n))
  end
end

@doc """
fibonacci: A Fibonacci number, under another name.
"""
def fibonacci(n: Int) -> Int
  if n < 2
    n
  else
    fibonacci(n - 1) + fibonacci(n - 2)
  end
end
