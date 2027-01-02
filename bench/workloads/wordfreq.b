@doc """
words: The words of the file.
"""
words = split(downcase(trim(read_file(argv[0]))), " ")

@doc """
counts: How often each word comes.
"""
counts = frequencies(words)

@doc """
ranked: The words, the most frequent first.
"""
ranked = sort_keyed(
  (p) -> -p[1],
  map((w) -> [w, get(counts, w)], distinct(words))
)

write_stdout(unlines([take(3, ranked)]))
