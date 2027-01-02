@doc """
xs: A million numbers.
"""
xs = map((x) -> x * 3, range(1_000_000))

@doc """
evens: The even ones among them.
"""
evens = filter((x) -> x % 2 == 0, xs)

write_stdout(unlines([reduce((a, x) -> a + x, 0, evens)]))
