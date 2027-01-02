use("kazu", [:max_of])
use("moji", [:words])

@doc """
longest_word: How long the longest word is.
"""
def longest_word(text)
  max_of(map(length, words(text)))
end
