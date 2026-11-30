@moduledoc """
values: the value battery of the ABI corpus (docs/BACKENDS-ABI.md §3):
every primitive, every composite, nesting to depth 5, unicode edge cases
(emoji, combining marks, RTL), and the empty-and-single case of every
collection. Started, not exhaustive: each row is named, and a feature that
lands without its row is not a feature.

The seam's marshal round-trip (S1) consumes this battery once blue-seam
exists (gap G39); until then the harness proves both doors render every row
identically, text and JSON.

    blue run --quiet abi/corpus/values.b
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
row_receipt: one corpus row as evidence: its name, blue's own rendering of
the value, and its JSON. The fault battery derives its buffers from the JSON
column; the text column covers what JSON cannot carry.

    get(row_receipt({name: "int-one", value: 1}), :json) #=> "1"
    get(row_receipt({name: "string-ascii", value: "hi"}), :text) #=> "hi"
"""
def row_receipt(row)
  v = row[:value]
  {name: row[:name], text: to_s(v), json: json_stringify(v)}
end

def main()
  write_stdout(json_stringify(map(row_receipt, corpus)))
end
