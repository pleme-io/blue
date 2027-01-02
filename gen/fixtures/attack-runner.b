@moduledoc """
attack-runner: the end of every program `gen/attacks.b` draws. Each def is called with each value a caller may hand it, and each way it failed is written once, with the first values that did it.
"""

@doc """
HUGE: A number too large to be finite.
"""
HUGE = 1.0e308 * 10

@doc """
NUMBERS: The numbers every made-up program is run with.
"""
NUMBERS = [
  0,
  1,
  -1,
  2,
  3,
  5,
  64,
  0.5,
  -0.5,
  HUGE,
  HUGE - HUGE,
  9_223_372_036_854_775_807,
  -9_223_372_036_854_775_807 - 1,
  9_007_199_254_740_993,
  9007199254740992.0
]

@doc """
THINGS: The other values it is run with.
"""
THINGS = [[], [1], [1, 2], [1, 2, 3], nil, "", "ab", {a: 1}]

@doc """
came: The kind of error a run ended with, or nil.
"""
def came(f, a, b, xs)
  f(a, b, xs)
  nil
rescue e
  to_s(e.kind)
end

@doc """
noted: The errors so far, each with the first values that caused it.
"""
def noted(seen, f, a, b, xs)
  k = came(f, a, b, xs)
  if k.nil? or get(seen, k) != nil
    seen
  else
    assoc(seen, k, "#{a} #{b} #{xs}")
  end
end

@doc """
failures: Every kind of error a program can end with.
"""
def failures(f)
  reduce(
    fn(s, a)
      reduce(
        (t, b) -> reduce((u, xs) -> noted(u, f, a, b, xs), t, THINGS),
        s,
        NUMBERS
      )
    end,
    {},
    NUMBERS
  )
end

@doc """
runs: Runs every program, and prints how each one failed.
"""
def runs(all)
  flat = map(
    fn(t)
      map((e) -> print("#{t[0]}|#{e[0]}|#{e[1]}"), map_entries(failures(t[1])))
    end,
    all
  )
  length(flat)
end
