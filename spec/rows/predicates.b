# Equality and the predicates: `==` is value equality (okite D0001), `!=` its
# negation (D0002), membership uses it (D0003), and every value has exactly one
# kind (D0010).

row("eq.numbers_by_value", "4 == 4.0", value("true"))

row(
  "eq.numbers_exactly",
  "[9007199254740993 == 9007199254740992.0, 9007199254740992 == 9007199254740992.0, 9223372036854775807 == 9223372036854775808.0, 0 == -0.0]",
  value("[false, true, false, true]")
)

row(
  "order.numbers_exactly",
  "[9007199254740993 > 9007199254740992.0, 9007199254740993 <= 9007199254740992.0, 9223372036854775807 < 9223372036854775808.0, -2 > -2.5]",
  value("[true, false, true, true]")
)

row(
  "order.compare_exactly",
  "[compare(9007199254740993, 9007199254740992.0), compare(9007199254740992.0, 9007199254740993)]",
  value("[1, -1]")
)

row(
  "eq.membership_exactly",
  "[member?(9007199254740993, [9007199254740992.0]), length(distinct([9007199254740993, 9007199254740992.0, 4, 4.0]))]",
  value("[false, 3]")
)

row(
  "eq.not_equal",
  "[1 != 2, 1 != 1.0]",
  value("[true, false]"),
  covers("op:!=", "okite:D0002")
)

row("eq.nil_only_nil", "[nil == false, nil == nil]", value("[false, true]"))

row(
  "eq.functions_by_identity",
  join_lines(["f = fn(x) x end", "g = fn(x) x end", "[f == f, f == g]"]),
  value("[true, false]")
)

row(
  "eq.functions_by_identity.local",
  join_lines(
    [
      "def probe()",
      "  f = (x) -> x",
      "  g = (x) -> x",
      "  [f == f, f == g, f != g, [f] == [f], {k: f} == {k: f}]",
      "end",
      "",
      "probe"
    ]
  ),
  value("[true, false, true, true, true]")
)

row(
  "eq.functions_by_identity.distinct_and_member",
  join_lines(
    [
      "def probe()",
      "  f = (x) -> x",
      "  g = (x) -> x",
      "  [length(distinct([f, f, g])), member?(f, [g, f]), member?(f, [g])]",
      "end",
      "",
      "probe"
    ]
  ),
  value("[2, true, false]")
)

row(
  "eq.functions_by_identity.returned",
  join_lines(
    [
      "def make()",
      "  (x) -> x",
      "end",
      "",
      "def probe()",
      "  f = make",
      "  g = make",
      "  [f == f, f == g, eq?(f, f), eq?(f, g)]",
      "end",
      "",
      "probe"
    ]
  ),
  value("[true, false, true, false]")
)

row("eq.equal_p", "equal?([1], [1.0])", value("true"), covers("builtin:equal?"))
row("eq.eq_p", "eq?(:a, :a)", value("true"), covers("builtin:eq?"))

row(
  "pred.one_kind",
  join_lines(
    [
      "# waive B0036: the row covers this name itself",
      "[first(map(nil?, [nil])), bool?(true), integer?(1), float?(1.0), string?(\"s\"), keyword?(:k), list?([]), map?({})]"
    ]
  ),
  value("[true, true, true, true, true, true, true, true]"),
  covers(
    "builtin:nil?",
    "builtin:bool?",
    "builtin:integer?",
    "builtin:float?",
    "builtin:string?",
    "builtin:keyword?"
  )
)

row(
  "pred.integer_not_float",
  "[integer?(1.0), float?(1)]",
  value("[false, false]")
)

row("pred.atom", "atom?(1)", value("true"), covers("builtin:atom?"))

row(
  "pred.boolean",
  "boolean?(false)",
  value("true"),
  covers("builtin:boolean?")
)

row("pred.cast", "cast(:int, 3)", value("3"), covers("builtin:cast"))
row("pred.cast.float", "cast(:float, 5)", value("5.0"))
row("pred.integer.float_is_not", "integer?(1.0)", value("false"))

row(
  "pred.chan",
  "chan?(chan())",
  value("true"),
  covers("builtin:chan?", "builtin:chan")
)

row(
  "pred.empty",
  "[empty?([]), empty?([1])]",
  value("[true, false]"),
  covers("builtin:empty?")
)

row("pred.even", "even?(4)", value("true"), covers("builtin:even?"))
row("pred.foreign", "foreign?(1)", value("false"), covers("builtin:foreign?"))
row("pred.go", "go?(1)", value("false"), covers("builtin:go?"))
row("pred.is", "is?(3, :int)", value("true"), covers("builtin:is?"))

row(
  "pred.negative",
  "negative?(-1)",
  value("true"),
  covers("builtin:negative?")
)

row("pred.null", "null?(nil)", value("true"), covers("builtin:null?"))

row(
  "pred.number",
  "[number?(1), number?(1.5), number?(\"1\")]",
  value("[true, true, false]"),
  covers("builtin:number?")
)

row("pred.odd", "odd?(3)", value("true"), covers("builtin:odd?"))
row("pred.pair", "pair?([1])", value("true"), covers("builtin:pair?"))

row(
  "pred.positive",
  "positive?(0)",
  value("false"),
  covers("builtin:positive?")
)

row(
  "pred.procedure",
  "[procedure?(fn(x) x end), procedure?(1)]",
  value("[true, false]"),
  covers("builtin:procedure?")
)

row(
  "pred.procedure.local",
  join_lines(
    [
      "def twice(x)",
      "  x * 2",
      "end",
      "",
      "def probe()",
      "  f = (x) -> x",
      "  [",
      "    procedure?(f),",
      "    foreign?(f),",
      "    procedure?(twice),",
      "    foreign?(twice),",
      "    procedure?(1)",
      "  ]",
      "end",
      "",
      "probe"
    ]
  ),
  value("[true, false, true, false, false]")
)

row(
  "pred.promise",
  "promise?(delay(1))",
  value("true"),
  covers("builtin:promise?", "builtin:delay")
)

row(
  "pred.some",
  join_lines(
    ["# waive B0036: the row covers this name itself", "[some?(nil), some?(0)]"]
  ),
  value("[false, true]"),
  covers("builtin:some?")
)

row("pred.symbol", "symbol?(:k)", value("false"), covers("builtin:symbol?"))
row("pred.the", "the(:int, 3)", value("3"), covers("builtin:the"))
row("pred.zero", "zero?(0)", value("true"), covers("builtin:zero?"))
# A symbol may end in `?` or `!`, as a name may, so an import list can name
# a predicate: `use("isshou/nisshi", [:pair?])`.
row("pred.keyword_bang", "[:done!, :pair?]", value("[:done!, :pair?]"))

row(
  "pred.type_of",
  "type_of(1)",
  value(":int"),
  pending("G12", fails(:check, "B0001"))
)
