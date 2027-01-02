@doc """
CHUNKS: How many pieces the work has.
"""
CHUNKS = 64

@doc """
WORK: How much work one piece is.
"""
WORK = 50000

@doc """
EDIT: The number that is changed between two runs.
"""
EDIT = 0

@doc """
chunk: One piece of the work.
"""
def chunk(seed)
  reduce((acc, i) -> (acc * 31 + seed + i) % 1_000_003, 0, range(WORK))
end

write_stdout(
  unlines(
    [
      reduce(
        fn(a, i)
          last = if i == CHUNKS - 1
            EDIT
          else
            0
          end
          a + chunk(i * 7 + 1 + last)
        end,
        0,
        range(CHUNKS)
      )
    ]
  )
)
