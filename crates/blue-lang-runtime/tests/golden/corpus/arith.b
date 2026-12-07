def double(x: Int) -> Int
  x * 2
end

def clamp(x: Int, lo: Int, hi: Int) -> Int
  if x < lo
    lo
  elsif x > hi
    hi
  else
    x
  end
end

def area(w: Int, h: Int) -> Int
  double(w) * h
end
