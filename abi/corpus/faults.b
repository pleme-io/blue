@moduledoc """
faults: the fault-injection battery generator of the ABI corpus
(docs/BACKENDS-ABI.md §3). It derives corrupted-buffer variants from the
value battery deterministically: bit flips at declared offsets — byte 0 (the
version tag E1 reserves), the first byte after the header, the middle, and
the last byte. The flat buffer is the row's JSON rendering until blue-seam
(gap G39) ships its own layout; the generator's contract — deterministic,
declared offsets, every variant differing from its source — is what the
harness locks now, and the verifier's refusal of every variant (S2) joins
when the seam does.

    blue run --quiet abi/corpus/faults.b -- 'VALUES_JSON'
"""

use("retsu", [:flat_map])
use("shuugou", [:unique])

@doc """
HEADER_BYTES: How many bytes stand before a value.
"""
HEADER_BYTES = 1

@doc """
flat_bytes: the bytes of the flat buffer a fault corrupts, as a byte list.

    flat_bytes("AB") #=> [65, 66]
"""
def flat_bytes(text)
  hex_decode(hex_encode(text))
end

@doc """
flip_bit_zero: flip bit zero of one byte, the declared single-bit fault.

    flip_bit_zero(66) #=> 67
    flip_bit_zero(67) #=> 66
"""
def flip_bit_zero(b)
  if b % 2 == 0
    b + 1
  else
    b - 1
  end
end

@doc """
corrupted: the buffer with the byte at `at` faulted; every other byte
untouched.

    corrupted([0, 1], 0) #=> [1, 1]
    corrupted([0, 1], 1) #=> [0, 0]
"""
def corrupted(bytes, at)
  append(
    take(at, bytes),
    append([flip_bit_zero(bytes[at])], drop(at + 1, bytes))
  )
end

@doc """
offsets: the declared fault offsets for a buffer of n bytes: 0, the first
byte after the header, the middle, the last — deduplicated, in order, and
only those the buffer has.

    offsets(8) #=> [0, 1, 4, 7]
    offsets(2) #=> [0, 1]
    offsets(1) #=> [0]
"""
def offsets(n)
  sort_keyed(
    (o) -> o,
    filter(
      (o) -> o >= 0 and o < n,
      unique([0, HEADER_BYTES, floor(n / 2), n - 1])
    )
  )
end

@doc """
faults: one row per (value, offset): the value's name, the offset faulted
and the corrupted buffer as hex. The values arrive as the value battery's
parsed receipt (json_read's maps, string keys); a row whose source is nil
is skipped and named, never silently kept.

    length(faults([{"name" => "one", "json" => "1"}])) #=> 1
    get(nth(0, faults([{"name" => "one", "json" => "1"}])), :buffer) #=> "30"
    faults([{"name" => "bad", "json" => nil}]) #=> []
"""
def faults(values)
  flat_map(
    filter((row) -> row["json"] != nil, values),
    fn(row)
      map(
        fn(o)
          {
            name: row["name"],
            offset: o,
            buffer: hex_encode(corrupted(flat_bytes(row["json"]), o))
          }
        end,
        offsets(length(flat_bytes(row["json"])))
      )
    end
  )
end

@doc """
main: Prints what happens to each broken value.
"""
def main()
  write_stdout(json_stringify(faults(json_read(argv_get(0, "[]")))))
end
