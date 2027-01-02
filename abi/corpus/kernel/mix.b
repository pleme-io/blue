@moduledoc """
mix: a kernel row (docs/BACKENDS-ABI.md §1, B6), integers only, the shape a
kernel program takes. `kernel(a, b)` is the function every backend runs; B6
compiles it to BPF behind a packet entry (abi/bpf.b) and runs each input on
the pure machine. A raise is a fault, and every backend prints it as
"fault". `blue run mix.b -- inputs` prints the inputs.

    kernel(3, 3) #=> 24
    answer([9_223_372_036_854_775_807, -1]) #=> "fault"
"""

@doc """
SEED: A number that is mixed in.
"""
SEED = 7

@doc """
kernel: A sum with every kind of whole number work.
"""
def kernel(a, b)
  low = bit_and(a, 255)
  high = bit_and(b, 65535)
  product = low * high + SEED
  if product % 5 == 3
    wrapping_mul(a, b)
  elsif a > b
    a - b
  elsif a == b
    bit_xor(shift_left(low, 3), shift_right_logical(b, 60))
  else
    a + b
  end
end

@doc """
edges: The numbers where such work goes wrong first.
"""
def edges()
  [
    0,
    1,
    2,
    3,
    7,
    255,
    256,
    65535,
    -1,
    -2,
    -256,
    9_223_372_036_854_775_807,
    -9_223_372_036_854_775_807 - 1
  ]
end

@doc """
inputs: Everything the sum is run with.
"""
def inputs()
  append(
    reduce((acc, a) -> append(acc, map((b) -> [a, b], edges)), [], edges),
    map(
      fn(i)
        [
          wrapping_mul(i + 3, 2_654_435_761_000_003),
          wrapping_mul(i + 11, -7_046_029_254_000_017)
        ]
      end,
      range(0, 40)
    )
  )
end

@doc """
answer: The sum of a pair, or that it failed.
"""
def answer(pair)
  kernel(pair[0], pair[1]) rescue "fault"
end

@doc """
main: Prints the inputs, or the answers.
"""
def main()
  if argv == ["inputs"]
    write_stdout(json_stringify(inputs))
  else
    write_stdout(json_stringify(map(answer, inputs)))
  end
end
