@doc """
step: The runs so far with one more letter.
"""
def step(out, ch)
  if out != [] and last(out)[0] == ch
    append(butlast(out), [[ch, last(out)[1] + 1]])
  else
    append(out, [[ch, 1]])
  end
end

@doc """
run_length: Each letter of a text with how often it comes in a row.
"""
def run_length(s)
  reduce(step, [], chars(s))
end
