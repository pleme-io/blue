def greet(name)
  "hello, #{name}"
end

def shout(name)
  upcase(greet(name))
end
