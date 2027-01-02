@moduledoc """
values: the value battery of the ABI corpus (docs/BACKENDS-ABI.md §3):
every primitive, every composite, nesting to depth 5, unicode edge cases
(emoji, combining marks, RTL), and the empty-and-single case of every
collection. Started, not exhaustive: each row is named, and a feature that
lands without its row is not a feature.

The seam's marshal round-trip (S1) consumes this battery through the wire
column, the lossless tagged transport for the classes plain JSON flattens
(keyword, symbol, record); the harness proves both doors render every row
identically, text and JSON.

    blue run --quiet abi/corpus/values.b
"""

@doc """
point: A place on a plane.
"""
record point(x, y)

@doc """
corpus: the named value battery, one map per value. Forty rows: the
primitives (nil, booleans, Ints, Floats, strings with unicode edge cases,
keywords, a symbol), the composites (lists, maps, records), the empty and
single case of every collection, and nesting to depth 5 for lists, maps and
mixed composites.

    length(corpus) #=> 40
    get(nth(0, corpus), :name) #=> "nil"
    get(find(corpus, (r) -> get(r, :name) == "list-nested"), :value) #=> [1, [2, [3, [4, [5]]]]]
"""
def corpus()
  [
    {name: "nil", value: nil},
    {name: "true", value: true},
    {name: "false", value: false},
    {name: "int-zero", value: 0},
    {name: "int-one", value: 1},
    {name: "int-negative", value: -1},
    {name: "int-large", value: 1_000_000_000_000},
    {name: "float-zero", value: 0.0},
    {name: "float-half", value: 0.5},
    {name: "float-negative", value: -2.75},
    {name: "float-integral", value: 4.0},
    {name: "string-empty", value: ""},
    {name: "string-single", value: "a"},
    {name: "string-ascii", value: "hello, world!"},
    {name: "string-escaped", value: "tab\tquote\"backslash\\"},
    {name: "string-latin", value: "café"},
    {name: "string-cjk", value: "日本語"},
    {name: "string-emoji", value: "🐸🚀"},
    {name: "string-combining", value: "égal"},
    {name: "string-rtl", value: "שלום"},
    {name: "string-arabic", value: "العربية"},
    {name: "string-mixed", value: "a🐸éش"},
    {name: "keyword", value: :done},
    {name: "keyword-bang", value: :ok!},
    {name: "symbol", value: first(read_forms("sym-name"))},
    {name: "list-empty", value: []},
    {name: "list-single", value: [1]},
    {name: "list-of-empty", value: [[]]},
    {name: "list-mixed", value: [1, "two", :three, nil, true]},
    {name: "list-nested", value: [1, [2, [3, [4, [5]]]]]},
    {name: "map-empty", value: {}},
    {name: "map-single", value: {a: 1}},
    {name: "map-string-key", value: {"s" => 1}},
    {name: "map-mixed-keys", value: {a: 1, "k" => 2}},
    {name: "map-keyword-value", value: {mode: :fast}},
    {name: "map-nested", value: {a: {b: {c: {d: {e: 1}}}}}},
    {name: "record-point", value: point(1, 2)},
    {name: "record-unicode", value: point("café", 0.5)},
    {name: "record-nested", value: point(point(1, 2), point(3, 4))},
    {name: "composite-nested", value: {a: [1, {b: [2, {c: 3}]}]}}
  ]
end

@doc """
wire_of: the lossless tagged wire form of a value, the transport the seam's
S1 rows consume: every atom carries its class (`$t`), lists and maps carry
their elements, map entries as [key, value] pairs. A plain JSON column
flattens keyword, symbol and record; this one does not.

    wire_of(nil) #=> {"$t" => "nil"}
    wire_of(:done) #=> {"$t" => "kw", "v" => :done}
"""
def wire_of(v)
  if v.nil?
    {"$t" => "nil"}
  elsif v == true or v == false
    {"$t" => "bool", "v" => v}
  elsif integer?(v)
    {"$t" => "int", "v" => v}
  elsif float?(v)
    {"$t" => "float", "v" => v}
  elsif string?(v)
    {"$t" => "str", "v" => v}
  elsif keyword?(v)
    {"$t" => "kw", "v" => v}
  elsif symbol?(v)
    {"$t" => "sym", "v" => v}
  elsif list?(v)
    {"$t" => "list", "e" => map(wire_of, v)}
  elsif map?(v)
    {
      "$t" => "map",
      "e" => map((p) -> [wire_of(p[0]), wire_of(p[1])], map_entries(v))
    }
  else
    {"$t" => "nil"}
  end
end

@doc """
row_receipt: one corpus row as evidence: its name, blue's own rendering of
the value, its JSON, and its wire form. The seam rows consume the wire
column; the fault battery derives its buffers from what blue-seam emits.

    get(row_receipt({name: "int-one", value: 1}), :json) #=> "1"
    get(row_receipt({name: "string-ascii", value: "hi"}), :text) #=> "hi"
"""
def row_receipt(row)
  v = row[:value]
  {name: row[:name], text: to_s(v), json: json_stringify(v), wire: wire_of(v)}
end

@doc """
exchange: the battery's side of the S3 triangle and of the cross-version
rows (docs/BACKENDS-ABI.md §2, §7). `["emit"]` is the whole corpus as one
seam buffer, in hex; `["take", hex]` takes the buffer back, refuses it
unless it holds this side's own corpus, and emits it again. Equal hex from
every side is the triangle. A last word names the seam catalogue the side
reads and emits under, `shipping` when it is absent; `["tags", hex,
catalogue]` is the tags the buffer carries, as JSON.

    exchange(["take", exchange(["emit"])]) == exchange(["emit"]) #=> true
    exchange(["take", exchange(["emit"]), "overlap-fixture"]) == exchange(["emit", "overlap-fixture"]) #=> true
    exchange(["tags", exchange(["emit", "overlap-fixture"]), "overlap-fixture"]) #=> "[0,1,3,4,6,7,8,9,10]"
"""
def exchange(args)
  values = map((r) -> r[:value], corpus)
  verb = first(args)
  if verb == "emit" and length(args) <= 2
    seam_emit(values, args[1] or "shipping")
  elsif verb == "take" and (length(args) == 2 or length(args) == 3)
    catalogue = args[2] or "shipping"
    taken = seam_take(args[1], catalogue)
    if taken != values
      raise(:abi_exchange, "the buffer holds another value than this corpus")
    end
    seam_emit(taken, catalogue)
  elsif verb == "tags" and length(args) == 3
    json_stringify(seam_tags(args[1], args[2]))
  else
    raise(
      :abi_exchange,
      "exchange takes [\"emit\"], [\"take\", hex] or [\"tags\", hex, catalogue], each with a catalogue last"
    )
  end
end

@doc """
main: Prints every value as it travels, or trades one with another program.
"""
def main()
  if argv == []
    write_stdout(json_stringify(map(row_receipt, corpus)))
  else
    write_stdout(exchange(argv))
  end
end
