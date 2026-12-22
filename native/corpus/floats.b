use("kiban", %i[put_byte put_int])

def scaled(xs: List(Float), k: Float) -> List(Float)
  map((x) -> x * k + 0.25, xs)
end

def total(xs: List(Float)) -> Float
  reduce((a, x) -> a + x, 0.0, xs)
end

def above(xs: List(Float), t: Float) -> Int
  count(filter((x) -> x > t, xs))
end

def one_if(b: Bool) -> Int
  if b
    1
  else
    0
  end
end

def none() -> List(Float)
  []
end

XS = scaled([0.5, -2.0, 3.75, 1.0], 1.5)
put_int(count(XS))
put_byte(32)
put_int(above(XS, 1.0))
put_byte(32)
put_int(one_if(total(XS) == 5.875))
put_byte(32)
put_int(one_if(XS[1] == -2.75))
put_byte(32)
put_int(count(scaled(none, 2.0)))
put_byte(32)
put_int(one_if(total(append(XS, [0.125, first(XS)])) == 7.0))
put_byte(10)
