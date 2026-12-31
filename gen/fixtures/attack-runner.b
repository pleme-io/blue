@moduledoc """
attack-runner: the end of every program `gen/attacks.b` draws. Each def is called with each value a caller may hand it, and each way it failed is written once, with the first values that did it.
"""

HUGE = 1.0e308 * 10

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

THINGS = [[], [1], [1, 2], [1, 2, 3], nil, "", "ab", {a: 1}]

def came(f, a, b, xs)
  f(a, b, xs)
  nil
rescue e
  to_s(e.kind)
end

def noted(seen, f, a, b, xs)
  k = came(f, a, b, xs)
  if k.nil? or get(seen, k) != nil
    seen
  else
    assoc(seen, k, "#{a} #{b} #{xs}")
  end
end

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

def runs(all)
  flat = map(
    fn(t)
      map((e) -> print("#{t[0]}|#{e[0]}|#{e[1]}"), map_entries(failures(t[1])))
    end,
    all
  )
  length(flat)
end
