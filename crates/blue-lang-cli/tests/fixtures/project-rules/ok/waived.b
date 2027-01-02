@doc """
quiet: The value as it came.
"""
def quiet(x)
  x
end

@doc """
loud: The value, said loudly.
"""
def loud(x)
  x
end

# waive FX0001: this one must be loud
@doc """
shout: The value, by way of the loud one on purpose.
"""
def shout(x)
  loud(x)
end

shout(1)
