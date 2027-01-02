use("kiban", %i[put_byte put_int])

@doc """
N: Which number is asked for.
"""
N = 30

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

put_int(fib(N))
put_byte(10)
