def fact(n: Int) -> Int
  if n <= 1
    1
  else
    n * fact(n - 1)
  end
end

def even?(n: Int)
  if n == 0
    true
  else
    odd?(n - 1)
  end
end

def odd?(n: Int)
  if n == 0
    false
  else
    even?(n - 1)
  end
end
