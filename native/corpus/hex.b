use("kiban", %i[put_byte put_int])

@doc """
SEED: The number the bytes are made from.
"""
SEED = 7

@doc """
CASES: How many lists are tried.
"""
CASES = 64

@doc """
digit: The letter of a hexadecimal digit.
"""
def digit(n: Int) -> Int
  if n < 10
    48 + n
  else
    87 + n
  end
end

@doc """
nibble: The value of such a letter.
"""
def nibble(c: Int) -> Int
  if c < 58
    c - 48
  else
    c - 87
  end
end

@doc """
encode: Bytes as hexadecimal letters.
"""
def encode(bytes: List, i: Int, out: List) -> List
  if i == count(bytes)
    out
  else
    encode(
      bytes,
      i + 1,
      append(append(out, [digit(floor(bytes[i] / 16))]), [digit(bytes[i] % 16)])
    )
  end
end

@doc """
decode: Hexadecimal letters as bytes.
"""
def decode(text: List, i: Int, out: List) -> List
  if i >= count(text)
    out
  else
    decode(
      text,
      i + 2,
      append(out, [nibble(text[i]) * 16 + nibble(text[i + 1])])
    )
  end
end

@doc """
bytes_of: Made-up bytes, the same each time.
"""
def bytes_of(seed: Int, n: Int, i: Int, xs: List) -> List
  if i == n
    xs
  else
    bytes_of(
      seed,
      n,
      i + 1,
      append(xs, [(seed * 31 + i * 17 + i * i * seed) % 256])
    )
  end
end

@doc """
same: 1 when two lists are equal, and 0 when not.
"""
def same(a: List, b: List, i: Int) -> Int
  if i == count(a)
    1
  elsif a[i] != b[i]
    0
  else
    same(a, b, i + 1)
  end
end

@doc """
show: Prints letters and a line break.
"""
def show(xs: List, i: Int) -> Int
  if i == count(xs)
    put_byte(10)
  else
    put_byte(xs[i])
    show(xs, i + 1)
  end
end

@doc """
trial: 1 when a list comes back as it was.
"""
def trial(bytes: List) -> Int
  show(encode(bytes, 0, []), 0)
  same(bytes, decode(encode(bytes, 0, []), 0, []), 0)
end

@doc """
run: How many lists came back as they were.
"""
def run(k: Int, held: Int) -> Int
  if k == CASES
    held
  else
    run(k + 1, held + trial(bytes_of(SEED + k, k % 40, 0, [])))
  end
end

put_int(run(0, 0))
put_byte(10)
