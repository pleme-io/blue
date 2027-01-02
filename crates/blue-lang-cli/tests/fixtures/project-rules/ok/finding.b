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

@doc """
shout: The value, by way of the loud one.
"""
def shout(x)
  loud(x)
end

shout(1)
