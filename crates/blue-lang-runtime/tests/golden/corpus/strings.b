@doc """
greet: A greeting for a name.
"""
def greet(name)
  "hello, #{name}"
end

@doc """
shout: A name in capitals.
"""
def shout(name)
  upcase(greet(name))
end
