@doc """
N: Which number is asked for.
"""
N = 27

@doc """
fib: A Fibonacci number, the slow way.
"""
def fib(n)
  if n < 2
    n
  else
    fib(n - 1) + fib(n - 2)
  end
end

write_stdout(unlines([fib(N)]))
