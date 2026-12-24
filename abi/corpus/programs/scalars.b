@moduledoc """
scalars: the heapless family of the ABI corpus (docs/BACKENDS-ABI.md §3):
integer recursion, the language's `%` on every sign, comparisons, booleans
and nil as values, records read only by field, and lists read only in the
frame that made them or a frame below it, which the heapless door keeps on
its data stack and frees when the making frame returns. Every helper is in the
heapless zone, so the heapless door (B7) answers each call from native
code; `count_down` recurses past that door's depth and is answered by the
walker, and `fact_of(9)` indexes past its table, which declines to the
walker and gives nil, so the declined path is in the row too.

    blue run --quiet abi/corpus/programs/scalars.b
"""

@doc """
input_value: the family's fixed input.

    input_value #=> {a: 1071, b: 462, n: 20}
"""
def input_value()
  {a: 1071, b: 462, n: 20}
end

def gcd(a, b)
  if b == 0
    a
  else
    gcd(b, a % b)
  end
end

def fib_step(n, a, b)
  if n == 0
    a
  else
    fib_step(n - 1, b, a + b)
  end
end

def signs(a, b)
  a % b * 1000 + -a % b * 100 + a % -b * 10 + -a % -b
end

def box(a, b)
  r = {lo: min(a, b), hi: max(a, b)}
  s = {span: r.hi - r.lo, mid: r.lo + (r.hi - r.lo) % 7}
  s.span * 10 + s.mid
end

def small?(a)
  if a.nil?
    nil
  else
    abs(a) < 10
  end
end

def fact_of(i)
  t = [1, 1, 2, 6, 24, 120, 720]
  t[i]
end

def sum_from(l, i, acc)
  if i >= length(l)
    acc
  else
    sum_from(l, i + 1, acc + l[i])
  end
end

def table_sum(i)
  sum_from([3, 1, 4, 1, 5, 9, 2, 6], i, 0)
end

def count_down(n)
  if n == 0
    0
  else
    count_down(n - 1) + 1
  end
end

@doc """
run: the family's program.

    nth(0, run(input_value)) #=> 21
    nth(1, run(input_value)) #=> 6765
"""
def run(input)
  a = input[:a]
  b = input[:b]
  [
    gcd(a, b),
    fib_step(input[:n], 0, 1),
    signs(7, 3),
    box(a, b),
    small?(-4),
    small?(nil),
    small?(a),
    count_down(20000),
    fact_of(input[:n] - 15),
    fact_of(input[:n] - 11),
    table_sum(input[:n] - 20)
  ]
end

@doc """
expected: the family's declared expected receipt.

    expected #=> [21, 6765, 1212, 6552, true, nil, false, 20000, 120, nil, 31]
"""
def expected()
  [21, 6765, 1212, 6552, true, nil, false, 20000, 120, nil, 31]
end

def main()
  v = run(input_value)
  write_stdout(
    json_stringify(
      {family: "scalars", value: v, expected:, agrees: v == expected}
    )
  )
end
