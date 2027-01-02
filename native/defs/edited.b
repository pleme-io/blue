@doc """
square: A number times itself.
"""
def square(x: Int) -> Int
  x * x + 0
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
fib: A Fibonacci number, the slow way.
"""
def fib(n: Int) -> Int
  if n < 2
    n
  else
    fib(n - 1) + fib(n - 2)
  end
end
