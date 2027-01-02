@moduledoc """
prover: pays the goals of docs/RATTLE.md (RG.2) that follow from what a
function already tests. Rust hands it a lowered function as data; everything
is decided here. `assumptions` says what must hold where a goal stands: the
branches that lead there, what each value was computed from, and the range of
an Int. `search` looks for a proof and is trusted with nothing: it answers a
certificate, the weight each assumption takes in a sum that cannot be true,
and `accepts?` adds that sum up again. A goal with no accepted certificate
stays owed.

A constant is `[r, k]`, for r * 2^63 + k, since an Int's bounds are past what
an Int can add. A constraint is `{of:, k:, strict:}`: the weighted values `of`
plus `k` is at least zero, or above it when strict.
"""

use("ran", [:next_seed])
use("retsu", [:flat_map])
use("shuugou", [:difference])

# What a constraint is made of. ──────────────────────────────────────────

@doc """
LIMIT: The largest number that the prover adds as it is.
"""
LIMIT = 4_000_000_000_000_000_000

@doc """
ROUNDS: How many made-up programs each test tries.
"""
ROUNDS = 400

@doc """
MAKE_LISTS: the words whose answer is a list for every argument they take.
"""
MAKE_LISTS = %w[list cons append map filter take drop range split map_entries]

@doc """
NO_LISTS: What is known about lists before any test was read.
"""
NO_LISTS = {known: [], meant: []}

@doc """
konst: A whole number in two parts, so that the largest ones still fit.
"""
def konst(n)
  if n > LIMIT
    [1, n - 9_223_372_036_854_775_807 - 1]
  elsif n < -LIMIT
    [-1, n + 9_223_372_036_854_775_807 + 1]
  else
    [0, n]
  end
end

@doc """
small: The number, once it is known to be safe to add.
"""
def small(n)
  if n > LIMIT or n < -LIMIT
    raise(:too_large, "a number the prover does not add")
  end
  n
end

@doc """
k_add: The sum of two numbers in parts.
"""
def k_add(a, b)
  [small(a[0] + b[0]), small(a[1] + b[1])]
end

@doc """
k_times: A number in parts, several times.
"""
def k_times(n, a)
  [small(n * a[0]), small(n * a[1])]
end

@doc """
k_sign: -1, 0 or 1 for the sign of a constant.

    k_sign([1, -5]) #=> 1
    k_sign([0, -5]) #=> -1
"""
def k_sign(a)
  lead = if a[0] == 0
    a[1]
  else
    a[0]
  end
  if lead > 0
    1
  elsif lead < 0
    -1
  else
    0
  end
end

@doc """
trimmed: The terms that do not count zero times.
"""
def trimmed(of)
  reduce(
    fn(acc, e)
      if e[1] == 0
        acc
      else
        assoc(acc, e[0], e[1])
      end
    end,
    {},
    map_entries(of)
  )
end

@doc """
sum: two linear forms added, each a map of value to weight and a constant.

    sum({of: {"a" => 1}, k: [0, 2]}, {of: {"a" => -1}, k: [0, 3]}) #=> {k: [0, 5], of: {}}
"""
def sum(x, y)
  {
    of: trimmed(
      reduce(
        (acc, e) -> assoc(acc, e[0], small((get(acc, e[0]) or 0) + e[1])),
        x[:of],
        map_entries(y[:of])
      )
    ),
    k: k_add(x[:k], y[:k])
  }
end

@doc """
scaled: a linear form taken n times.

    scaled(-2, {of: {"a" => 1}, k: [0, 3]}) #=> {k: [0, -6], of: {"a" => -2}}
"""
def scaled(n, x)
  {
    of: trimmed(
      reduce(
        (acc, e) -> assoc(acc, e[0], small(n * e[1])),
        {},
        map_entries(x[:of])
      )
    ),
    k: k_times(n, x[:k])
  }
end

@doc """
minus: One sum less another.
"""
def minus(x, y)
  sum(x, scaled(-1, y))
end

@doc """
constant: A sum that is only a number.
"""
def constant(n)
  {of: {}, k: konst(n)}
end

@doc """
value: A sum that is only one unknown.
"""
def value(name)
  {of: {name => 1}, k: [0, 0]}
end

@doc """
at_least: The claim that one sum is no less than another.
"""
def at_least(x, y)
  assoc(minus(x, y), :strict, false)
end

@doc """
above: The claim that one sum is greater than another.
"""
def above(x, y)
  assoc(minus(x, y), :strict, true)
end

# What a function says. ──────────────────────────────────────────────────

@doc """
made_by: Which step made each value.
"""
def made_by(f)
  reduce(
    (acc, b) -> reduce((inner, i) -> assoc(inner, i["to"], i), acc, b["insts"]),
    {},
    f["blocks"]
  )
end

@doc """
int?: whether a value is an Int wherever it exists: a constant, a length, a remainder, a word that answers one, or arithmetic over Ints. `ints` are the values a test has shown to be Ints, or the goal may take for them. A declared type is not enough: nothing holds a caller to it when the program runs.

    int?({"types" => {}}, {}, [1], 1) #=> true
    int?({"types" => {"1" => "Int"}}, {}, [], 1) #=> false
"""
def int?(f, made, ints, v)
  i = get(made, v)
  if member?(v, ints)
    true
  elsif i.nil?
    false
  elsif i["op"] == "const"
    integer?(i["value"])
  elsif member?(i["op"], %w[length mod])
    true
  elsif member?(i["op"], %w[+ - *])
    every?((a) -> int?(f, made, ints, a), i["args"])
  else
    get(f["types"], to_s(v)) == "Int"
  end
end

@doc """
form: a value as a linear form: a constant, a sum, a difference or a constant multiple of Ints is opened up, and any other value stands for itself.

    form({"types" => {}}, {1 => {"op" => "const", "value" => 5}}, [], 1) #=> {k: [0, 5], of: {}}
"""
def form(f, made, ints, v)
  i = get(made, v)
  if i.nil?
    value("v#{v}")
  elsif i["op"] == "const" and integer?(i["value"])
    constant(i["value"])
  elsif i["op"] == "length"
    value("len#{i["args"][0]}")
  elsif member?(i["op"], %w[+ - *]) and int?(f, made, ints, v)
    opened(f, made, ints, v, i)
  else
    value("v#{v}")
  end
end

@doc """
opened: A step of arithmetic as a sum, where it can be one.
"""
def opened(f, made, ints, v, i)
  a = form(f, made, ints, i["args"][0])
  b = form(f, made, ints, i["args"][1])
  if i["op"] == "+"
    sum(a, b)
  elsif i["op"] == "-"
    minus(a, b)
  elsif a[:of] == {} and a[:k][0] == 0
    scaled(a[:k][1], b)
  elsif b[:of] == {} and b[:k][0] == 0
    scaled(b[:k][1], a)
  else
    value("v#{v}")
  end
end

@doc """
edges: every way control moves in a function, `[from, to, test, taken]`; `test` is the value a branch reads, nil on any other move.

    edges({"blocks" => [{"term" => {"kind" => "jump", "to" => 0}, "catch" => nil}]}) #=> [[0, 0, nil, nil]]
"""
def edges(f)
  flat_map(
    range(0, length(f["blocks"])),
    fn(at)
      b = f["blocks"][at]
      t = b["term"]
      moves = if t["kind"] == "jump"
        [[at, t["to"], nil, nil]]
      elsif t["kind"] == "branch"
        [
          [at, t["then"], t["test"], true],
          [at, t["otherwise"], t["test"], false]
        ]
      elsif t["kind"] == "switch"
        map((to) -> [at, to, nil, nil], t["to"])
      else
        []
      end
      if b["catch"].nil?
        moves
      else
        append(moves, [[at, b["catch"], nil, nil]])
      end
    end
  )
end

@doc """
dominators: for each block, the blocks every run passes to reach it, itself included.

    dominators(3, [[0, 1, nil, nil], [0, 2, nil, nil], [1, 2, nil, nil]]) #=> [[0], [0, 1], [0, 2]]
"""
def dominators(count, moves)
  all = range(0, count)
  settle_dominators(
    map(
      fn(b)
        if b == 0
          [0]
        else
          all
        end
      end,
      all
    ),
    moves
  )
end

@doc """
settle_dominators: The blocks that every path to a block must cross, worked out until nothing moves.
"""
def settle_dominators(doms, moves)
  next = map(
    fn(b)
      before = map((m) -> doms[m[0]], filter((m) -> m[1] == b, moves))
      if b == 0 or before == []
        doms[b]
      else
        shared = reduce(
          (acc, d) -> filter((x) -> member?(x, d), acc),
          before[0],
          before
        )
        filter((x) -> x == b or member?(x, shared), range(0, length(doms)))
      end
    end,
    range(0, length(doms))
  )
  if next == doms
    doms
  else
    settle_dominators(next, moves)
  end
end

@doc """
tests_before: each test a run has made, and how it came out, when it stands in a block: the branch into a block on the way that nothing else leads to.

    tests_before({"blocks" => [{"term" => {"kind" => "branch", "test" => 7, "then" => 1, "otherwise" => 2}, "catch" => nil}, {"term" => {"kind" => "ret"}, "catch" => nil}, {"term" => {"kind" => "ret"}, "catch" => nil}]}, 1) #=> [[7, true]]
"""
def tests_before(f, block)
  moves = edges(f)
  way = dominators(length(f["blocks"]), moves)[block]
  flat_map(
    way,
    fn(b)
      into = filter((m) -> m[1] == b, moves)
      if b != 0 and length(into) == 1 and into[0][2] != nil
        [[into[0][2], into[0][3]]]
      else
        []
      end
    end
  )
end

# What may be assumed where a goal stands. ───────────────────────────────

@doc """
said_by: what a test that came out `taken` says, as `{all:, apart:}`: constraints that hold, and forms that are not zero. A test that failed says nothing about a value that may be a NaN, which is below, above and equal to nothing. A test that passed says nothing either when it may have rounded: blue compares an Int with a float as floats, so 2^53 + 1 is equal to 2^53 there.
"""
def said_by(f, made, ints, lists, asked, taken)
  i = get(made, asked)
  if i.nil?
    {all: [], apart: []}
  elsif i["op"] == "not"
    said_by(f, made, ints, lists, i["args"][0], not taken)
  elsif i["op"] == "empty?"
    held = value("len#{i["args"][0]}")
    if taken
      {all: [at_least(constant(0), held)], apart: []}
    elsif member?(i["args"][0], append(lists[:known], lists[:meant]))
      {all: [at_least(held, constant(1))], apart: []}
    else
      {all: [], apart: []}
    end
  elsif member?(i["op"], %w[equal? not=]) and
      any?((v) -> no_items?(made, v), i["args"])
    beside_none(made, lists, i["args"], i["op"] == "equal?" == taken)
  elsif member?(i["op"], %w[< > <= >= equal? not=])
    compared(f, made, ints, i, taken)
  else
    {all: [], apart: []}
  end
end

@doc """
no_items?: Whether a value is known to be an empty list.
"""
def no_items?(made, v)
  i = get(made, v)
  i != nil and i["op"] == "list" and i["args"] == []
end

@doc """
beside_none: what a comparison with an empty list literal says of the other side: no items when they are the same, and at least one when they are not and the other side is known to be a list. nil is not the empty list, so without that a value unlike `[]` may still hold nothing.
"""
def beside_none(made, lists, sides, same)
  other = if no_items?(made, sides[0])
    sides[1]
  else
    sides[0]
  end
  held = value("len#{other}")
  if same
    {all: [at_least(constant(0), held)], apart: []}
  elsif member?(other, lists[:known])
    {all: [at_least(held, constant(1))], apart: []}
  else
    {all: [], apart: []}
  end
end

@doc """
EXACT: The largest whole number that a number with a point still holds exactly.
"""
EXACT = 9_007_199_254_740_992

@doc """
exact?: whether a form is a whole number a float holds exactly, so a comparison with it never rounds.

    exact?(constant(9_007_199_254_740_992)) #=> true
    exact?(constant(9_007_199_254_740_993)) #=> false
    exact?(value("a")) #=> false
"""
def exact?(x)
  x[:of] == {} and x[:k][0] == 0 and x[:k][1] <= EXACT and x[:k][1] >= -EXACT
end

@doc """
compared: What a comparison shows when it came out one way.
"""
def compared(f, made, ints, i, taken)
  a = i["args"][0]
  b = i["args"][1]
  x = form(f, made, ints, a)
  y = form(f, made, ints, b)
  both = int?(f, made, ints, a) and int?(f, made, ints, b)
  sharp = both or exact?(x) or exact?(y)
  op = i["op"]
  if op == "equal?" or op == "not="
    if op == "equal?" == taken
      if sharp
        {all: [at_least(x, y), at_least(y, x)], apart: []}
      else
        {all: [], apart: []}
      end
    else
      {all: [], apart: [assoc(minus(x, y), :whole, both)]}
    end
  elsif not sharp or not taken and not both
    {all: [], apart: []}
  else
    low_high = if (op == "<" or op == "<=") == taken
      [x, y]
    else
      [y, x]
    end
    strict = (op == "<" or op == ">") == taken
    {all: [ordered(low_high[0], low_high[1], strict, both)], apart: []}
  end
end

@doc """
ordered: The claim that one sum is below another, as sharp as whole numbers allow.
"""
def ordered(low, high, strict, both)
  if strict and both
    at_least(high, sum(low, constant(1)))
  elsif strict
    above(high, low)
  else
    at_least(high, low)
  end
end

@doc """
in_range: The claims that a sum fits in a whole number.
"""
def in_range(x)
  [
    at_least(x, constant(-9_223_372_036_854_775_807 - 1)),
    at_least(constant(9_223_372_036_854_775_807), x)
  ]
end

@doc """
about: what holds of a value by how it was made: an Int's range, a length's sign, a remainder's bounds, a list's length. A result asked to fit is left out, since its range is the question.
"""
def about(f, made, ints, lists, goal, v)
  i = get(made, v)
  asked = goal["kind"] == "fits" and v == goal["value"]
  ranged = if not asked and int?(f, made, ints, v)
    in_range(form(f, made, ints, v))
  else
    []
  end
  if i.nil?
    ranged
  elsif i["op"] == "length"
    append(ranged, [at_least(value("len#{i["args"][0]}"), constant(0))])
  elsif i["op"] == "mod" and int?(f, made, ints, v)
    append(ranged, remainder(f, made, ints, v, i))
  elsif i["op"] == "list"
    n = constant(length(i["args"]))
    held = value("len#{v}")
    append(ranged, [at_least(held, n), at_least(n, held)])
  elsif i["op"] == "cons"
    rest = value("len#{i["args"][1]}")
    one_more = sum(rest, constant(1))
    held = value("len#{v}")
    append(
      ranged,
      [at_least(held, constant(1)), at_least(rest, constant(0))],
      if member?(i["args"][1], lists[:known])
        [at_least(held, one_more), at_least(one_more, held)]
      else
        []
      end
    )
  else
    ranged
  end
end

@doc """
remainder: What is known about the rest of a division.
"""
def remainder(f, made, ints, v, i)
  by = form(f, made, ints, i["args"][1])
  if by[:of] == {} and k_sign(by[:k]) == 1
    [
      at_least(value("v#{v}"), constant(0)),
      at_least(minus(by, constant(1)), value("v#{v}"))
    ]
  else
    []
  end
end

@doc """
reads: Every value that a value is made from.
"""
def reads(made, v, seen)
  if member?(v, seen)
    seen
  else
    i = get(made, v)
    args = if i.nil?
      []
    else
      i["args"] or []
    end
    reduce((acc, a) -> reads(made, a, acc), cons(v, seen), args)
  end
end

@doc """
taken_for_ints: the values a goal may take for Ints. Only Ints overflow, so a goal that a result fits the range is about Ints or holds already.
"""
def taken_for_ints(made, goal)
  if goal["kind"] == "fits"
    get(made, goal["value"])["args"]
  else
    []
  end
end

@doc """
shown_ints: the values the tests before a goal have shown to be Ints: `integer?` that passed.

    shown_ints({3 => {"op" => "integer?", "args" => [0]}}, [[3, true]]) #=> [0]
    shown_ints({3 => {"op" => "integer?", "args" => [0]}}, [[3, false]]) #=> []
"""
def shown_ints(made, tests)
  flat_map(
    tests,
    fn(t)
      i = get(made, t[0])
      if t[1] and i != nil and i["op"] == "integer?"
        i["args"]
      else
        []
      end
    end
  )
end

@doc """
lists_at: the values a goal may take for lists: `known`, that a word here made or that passed `list?`, and `meant`, the one a goal about a list is about, since a value of another kind is a wrong type and not a list too short.
"""
def lists_at(f, made, goal)
  shown = flat_map(
    tests_before(f, goal["block"]),
    fn(t)
      i = get(made, t[0])
      if t[1] and i != nil and i["op"] == "list?"
        i["args"]
      else
        []
      end
    end
  )
  by_word = map(
    (e) -> e[0],
    filter((e) -> member?(e[1]["op"], MAKE_LISTS), map_entries(made))
  )
  {
    known: append(shown, by_word),
    meant: if goal["kind"] == "at_least"
      [goal["value"]]
    else
      []
    end
  }
end

@doc """
ints_at: The values that are whole numbers where a goal stands.
"""
def ints_at(f, made, goal)
  append(
    taken_for_ints(made, goal),
    shown_ints(made, tests_before(f, goal["block"]))
  )
end

@doc """
split?: whether a form that is not zero lies above it or below it. A NaN does neither, and `a != a` is true of one, so a form that holds no value says nothing unless it was made of Ints. A form that holds a value may be split: a proof needs that value bounded by a test that passed, which no NaN passes, or by a goal that a NaN meets.

    split?({of: {}, k: [0, 0], whole: false}) #=> false
    split?({of: {"v0" => 1}, k: [0, 0], whole: false}) #=> true
"""
def split?(x)
  x[:whole] or x[:of] != {}
end

@doc """
assumptions: everything that holds where a goal stands, as `{all:, apart:}`. The checker trusts this and the sum, and nothing else.
"""
def assumptions(f, goal)
  made = made_by(f)
  ints = ints_at(f, made, goal)
  lists = lists_at(f, made, goal)
  tests = tests_before(f, goal["block"])
  said = map((t) -> said_by(f, made, ints, lists, t[0], t[1]), tests)
  values = reduce(
    (acc, v) -> reads(made, v, acc),
    [],
    append([goal["value"]], map((t) -> t[0], tests))
  )
  {
    all: append(
      flat_map(said, (s) -> s[:all]),
      flat_map(reverse(values), (v) -> about(f, made, ints, lists, goal, v))
    ),
    apart: filter(split?, flat_map(said, (s) -> s[:apart]))
  }
end

@doc """
denials: the ways a goal could be false, each one constraint list; the goal holds when none of them can be. nil for a goal this prover does not read.
"""
def denials(f, goal)
  made = made_by(f)
  ints = ints_at(f, made, goal)
  kind = goal["kind"]
  x = form(f, made, ints, goal["value"])
  if kind == "unreached"
    [[]]
  elsif kind == "nonzero"
    [[at_least(x, constant(0)), at_least(constant(0), x)]]
  elsif kind == "at_least"
    [[at_least(constant(goal["items"] - 1), value("len#{goal["value"]}"))]]
  elsif kind == "within"
    outside(x, goal["low"], goal["high"], int?(f, made, ints, goal["value"]))
  elsif kind == "fits" and
      member?(get(made, goal["value"])["op"], %w[+ - *]) and
      get(x[:of], "v#{goal["value"]}").nil?
    outside(x, -9_223_372_036_854_775_807 - 1, 9_223_372_036_854_775_807, true)
  end
end

@doc """
outside: The ways a sum can lie outside a range.
"""
def outside(x, low, high, whole)
  if whole
    [
      [at_least(sum(constant(low), constant(-1)), x)],
      [at_least(x, sum(constant(high), constant(1)))]
    ]
  else
    [[above(constant(low), x)], [above(x, constant(high))]]
  end
end

@doc """
cases: every list of constraints that must be impossible for the goal to hold: each denial beside the assumptions, once for each side a form that is not zero may lie on. More than four such forms are left out, which only makes a proof harder.
"""
def cases(f, goal)
  held = assumptions(f, goal)
  ways = denials(f, goal)
  if ways.nil?
    nil
  else
    zero = constant(0)
    sides = reduce(
      fn(acc, x)
        flat_map(
          acc,
          (s) -> [append(s, [above(x, zero)]), append(s, [above(zero, x)])]
        )
      end,
      [[]],
      take(4, held[:apart])
    )
    flat_map(ways, (w) -> map((s) -> append(held[:all], s, w), sides))
  end
end

# The checker. ───────────────────────────────────────────────────────────

@doc """
impossible?: whether the weights add the constraints up to something that cannot be: no value left in the sum, and a constant that is below zero, or zero where one part was strict.

    impossible?([at_least(value("a"), constant(1)), at_least(constant(0), value("a"))], {0 => 1, 1 => 1}) #=> true
    impossible?([at_least(value("a"), constant(1))], {0 => 1}) #=> false
"""
def impossible?(constraints, weights)
  used = map_entries(weights)
  fair = every?(
    fn(e)
      integer?(e[1]) and e[1] > 0 and e[0] >= 0 and e[0] < length(constraints)
    end,
    used
  )
  if not fair
    false
  else
    total = reduce(
      (acc, e) -> sum(acc, scaled(e[1], constraints[e[0]])),
      constant(0),
      used
    )
    strict = any?((e) -> constraints[e[0]][:strict], used)
    sign = k_sign(total[:k])
    total[:of] == {} and (sign == -1 or strict and sign == 0)
  end
end

@doc """
accepts?: whether a certificate proves a goal: one list of weights for each case, every one of them impossible.
"""
def accepts?(f, goal, certificate)
  open = cases(f, goal)
  open != nil and
    certificate != nil and
    length(open) == length(certificate) and
    every?(
      (at) -> impossible?(open[at], certificate[at]),
      range(0, length(open))
    )
rescue _
  false
end

# The search. ────────────────────────────────────────────────────────────

@doc """
weighted: The claims, each marked with where it came from.
"""
def weighted(constraints)
  map(
    (at) -> assoc(constraints[at], :from, {at => 1}),
    range(0, length(constraints))
  )
end

@doc """
joined: Two claims added so that one unknown falls away.
"""
def joined(x, y, atom)
  a = get(x[:of], atom)
  b = -get(y[:of], atom)
  shared = gcd(a, b)
  m = floor(b / shared)
  n = floor(a / shared)
  added = sum(scaled(m, x), scaled(n, y))
  from = reduce(
    (acc, e) -> assoc(acc, e[0], small((get(acc, e[0]) or 0) + n * e[1])),
    reduce(
      (acc, e) -> assoc(acc, e[0], small(m * e[1])),
      {},
      map_entries(x[:from])
    ),
    map_entries(y[:from])
  )
  {**added, strict: x[:strict] or y[:strict], from:}
end

@doc """
found_in: The claim that cannot be true, or nil.
"""
def found_in(rows)
  hit = find(
    rows,
    fn(r)
      sign = k_sign(r[:k])
      r[:of] == {} and (sign == -1 or r[:strict] and sign == 0)
    end
  )
  if hit != nil
    hit[:from]
  end
end

@doc """
search: the weights that show constraints impossible together, or nil: values are removed one at a time, the one that costs least first, by adding each constraint that bounds it below to each that bounds it above.

    search([at_least(value("a"), constant(1)), at_least(constant(0), value("a"))]) #=> {0 => 1, 1 => 1}
"""
def search(constraints)
  removed(weighted(constraints), 0)
end

@doc """
removed: Takes the unknowns out one by one until a claim cannot be true.
"""
def removed(rows, round)
  hit = found_in(rows)
  atoms = distinct(flat_map(rows, (r) -> map((e) -> e[0], map_entries(r[:of]))))
  if hit != nil
    hit
  elsif atoms != [] and round < 40
    split = map((a) -> parted(rows, a), atoms)
    best = reduce(
      fn(acc, s)
        if s[:cost] < acc[:cost]
          s
        else
          acc
        end
      end,
      split[0],
      split
    )
    if best[:cost] <= ROUNDS
      added = flat_map(
        best[:low],
        (x) -> map((y) -> joined(x, y, best[:atom]), best[:high])
      )
      removed(append(best[:free], added), round + 1)
    end
  end
end

@doc """
parted: The claims by which way they bound one unknown.
"""
def parted(rows, atom)
  weight = (r) -> get(r[:of], atom) or 0
  low = filter((r) -> weight(r) > 0, rows)
  high = filter((r) -> weight(r) < 0, rows)
  {
    atom:,
    low:,
    high:,
    free: filter((r) -> weight(r) == 0, rows),
    cost: length(low) * length(high)
  }
end

@doc """
certificate: a proof of a goal the checker accepts, or nil.
"""
def certificate(f, goal)
  open = cases(f, goal)
  found = if open.nil?
    nil
  else
    map(search, open)
  end
  if found != nil and not member?(nil, found) and accepts?(f, goal, found)
    found
  end
rescue _
  nil
end

# What needs no sum: a claim read off the value it is about. ─────────────

@doc """
READERS: The words that read a text, by what they expect in it.
"""
READERS = {
  "an integer" => [to_int!],
  "JSON" => [json_parse, json_read, json_canonical],
  "XML" => [xml_parse]
}

@doc """
reads_as?: whether every reader of a kind takes a text, shown by running each one.

    reads_as?("42", "an integer") #=> true
    reads_as?("[1,]", "JSON") #=> false
    reads_as?("42", "a poem") #=> false
"""
def reads_as?(text, what)
  readers = get(READERS, what) or []
  readers != [] and every?((read) -> takes?(read, text), readers)
end

@doc """
takes?: Whether a reader accepts a text.
"""
def takes?(read, text)
  read(text)
  true
rescue _
  false
end

@doc """
read_off?: whether a claim shows in the value itself: a map written with the field, a text its reader takes, a list whose items are each an Int proved to be a byte.

    read_off?({"types" => {}, "blocks" => [{"insts" => [{"to" => 0, "op" => "record", "keys" => ["a"], "args" => []}], "term" => {"kind" => "leaves"}, "catch" => nil}]}, {"kind" => "has", "value" => 0, "field" => "a", "block" => 0}) #=> true
"""
def read_off?(f, goal)
  made = made_by(f)
  i = get(made, goal["value"])
  if i.nil?
    false
  elsif goal["kind"] == "has"
    i["op"] == "record" and member?(goal["field"], i["keys"])
  elsif goal["kind"] == "reads"
    i["op"] == "const" and
      string?(i["value"]) and
      reads_as?(i["value"], goal["what"])
  elsif goal["kind"] == "bytes"
    ints = ints_at(f, made, goal)
    i["op"] == "list" and
      every?(
        fn(v)
          int?(f, made, ints, v) and
            certificate(f, a_byte(v, goal["block"])) != nil
        end,
        i["args"]
      )
  else
    false
  end
end

@doc """
a_byte: The goal that a value fits in one byte.
"""
def a_byte(v, block)
  {
    "kind" => "within",
    "value" => v,
    "low" => 0,
    "high" => 255,
    "block" => block
  }
end

# What the prover says. ──────────────────────────────────────────────────

@doc """
READ: The steps that the prover understands.
"""
READ = %w[
  +
  -
  *
  mod
  length
  list
  cons
  record
  empty?
  not
  integer?
  <
  >
  <=
  >=
  equal?
  not=
  list?
]

@doc """
seen?: whether the prover reads all a value is made of: what the caller gives, a constant, and the words it has a rule for. An answer of another definition, or a value two branches make, it does not see into; nor a product of two values neither of which is a constant.

    seen?({"params" => [0]}, {}, 0) #=> true
    seen?({"params" => [0]}, {}, 1) #=> false
"""
def seen?(f, made, v)
  i = get(made, v)
  if i.nil?
    member?(v, f["params"] or [])
  elsif i["op"] == "const"
    true
  elsif not member?(i["op"], READ)
    false
  elsif i["op"] == "*" and not any?((a) -> const?(made, a), i["args"])
    false
  else
    every?((a) -> seen?(f, made, a), i["args"])
  end
end

@doc """
const?: Whether a value is written in the program.
"""
def const?(made, v)
  i = get(made, v)
  i != nil and i["op"] == "const"
end

@doc """
joined?: whether two ways lead into a block on the way to a goal: what a test said on one of them is not carried past it.
"""
def joined?(f, block)
  moves = edges(f)
  way = dominators(length(f["blocks"]), moves)[block]
  any?((b) -> length(filter((m) -> m[1] == b, moves)) > 1, way)
end

@doc """
subject_read?: whether the prover has a rule for a claim about the value it is made on.
"""
def subject_read?(f, made, goal)
  v = goal["value"]
  i = get(made, v)
  kind = goal["kind"]
  if kind == "unreached"
    true
  elsif not seen?(f, made, v)
    false
  elsif kind == "has"
    i.nil? or i["op"] == "record"
  elsif kind == "reads"
    i.nil? or i["op"] == "const"
  elsif kind == "bytes"
    i.nil? or i["op"] == "list"
  else
    denials(f, goal) != nil
  end
end

@doc """
answer: what the prover says of a goal. "proved": the checker took a proof. "owed": the prover reads everything the goal is about, and nothing in the function makes it hold, so the function owes a test or its caller a promise. "unread": something the goal is about has no rule here, which is the prover's gap and not the function's.
"""
def answer(f, goal)
  made = made_by(f)
  if read_off?(f, goal) or certificate(f, goal) != nil
    "proved"
  elsif subject_read?(f, made, goal) and
      not joined?(f, goal["block"]) and
      every?((t) -> seen?(f, made, t[0]), tests_before(f, goal["block"]))
    "owed"
  else
    "unread"
  end
rescue _
  "unread"
end

@doc """
misplaced: the values a function reads in a block that some way reaches without making them. Such a function was lowered wrong, and nothing can be proved of it.

    misplaced({"blocks" => [{"insts" => [{"to" => 1, "op" => "const", "value" => 2}, {"to" => 2, "op" => "not", "args" => [1]}], "term" => {"kind" => "ret"}, "catch" => nil}]}) #=> []
"""
def misplaced(f)
  blocks = f["blocks"]
  all = range(0, length(blocks))
  homes = reduce(
    fn(acc, b)
      reduce((inner, i) -> assoc(inner, i["to"], b), acc, blocks[b]["insts"])
    end,
    {},
    all
  )
  ways = dominators(length(blocks), edges(f))
  distinct(
    flat_map(
      all,
      fn(b)
        read = append(
          flat_map(blocks[b]["insts"], (i) -> i["args"] or []),
          [blocks[b]["term"]["test"]]
        )
        filter(
          fn(v)
            home = get(homes, v)
            home != nil and not member?(home, ways[b])
          end,
          read
        )
      end
    )
  )
end

@doc """
answers: what the prover says of each of a file's goals, from the facts as JSON, in order. A goal whose function is not there, or reads a value where it was not made, is unread.

    answers(json_stringify({"functions" => [], "goals" => []})) #=> "[]"
"""
def answers(text)
  facts = json_read(text)
  sound = filter((f) -> misplaced(f) == [], facts["functions"])
  json_stringify(
    map(
      fn(g)
        f = find(sound, (x) -> x["name"] == g["function"])
        if f.nil?
          "unread"
        else
          answer(f, g["claim"])
        end
      end,
      facts["goals"]
    )
  )
end

# The tests' own functions: a tree of comparisons over two Ints with one goal
# at each leaf, built as blocks for the prover and run directly for the truth.

@doc """
const_of: A step that gives a number.
"""
def const_of(n)
  {"op" => "const", "value" => n}
end

@doc """
roll: A number below a limit, drawn from a seed.
"""
def roll(seed, n)
  floor(seed / 65536) % n
end

@doc """
some_operand: A made-up value to compare, drawn from a seed.
"""
def some_operand(seed)
  k = roll(seed, 5)
  if k < 2
    ["param", k]
  elsif k == 2
    ["+", roll(next_seed(seed), 7) - 3]
  elsif k == 3
    ["-", nil]
  else
    ["const", roll(next_seed(seed), 9) - 4]
  end
end

@doc """
worth: What a made-up value is for two given numbers.
"""
def worth(o, a, b)
  if o[0] == "param"
    [a, b][o[1]]
  elsif o[0] == "+"
    a + o[1]
  elsif o[0] == "-"
    a - b
  elsif o[0] == "*"
    a * o[1]
  elsif o[0] == "mod"
    a % o[1]
  elsif o[0] == "mod_by"
    a % b
  else
    o[1]
  end
end

@doc """
some_product: an operand as `some_operand` draws it, or a multiple, a remainder by a constant, zero and the ones below it included, or a remainder by the other value.
"""
def some_product(seed)
  k = roll(seed, 5)
  c = roll(next_seed(seed), 9) - 3
  if k < 2
    ["*", c]
  elsif k == 2
    ["mod", c]
  elsif k == 3
    ["mod_by", nil]
  else
    some_operand(next_seed(seed))
  end
end

@doc """
holds_between: Whether a comparison holds between two values.
"""
def holds_between(op, x, y)
  if op == "<"
    x < y
  elsif op == ">"
    x > y
  elsif op == "<="
    x <= y
  elsif op == ">="
    x >= y
  elsif op == "equal?"
    x == y
  else
    x != y
  end
end

@doc """
OPS: The comparisons that the tests draw from.
"""
OPS = %w[< > <= >= equal? not=]

@doc """
some_tree: A made-up program of tests and goals, drawn from a seed.
"""
def some_tree(seed, depth)
  some_tree_of(seed, depth, some_operand, 2)
end

@doc """
some_tree_of: a tree of comparisons whose operands `pick` draws, with one of the first `kinds` goals at each leaf: not zero, from 0 to 5, or no overflow, which only a sum, a difference or a product can owe.
"""
def some_tree_of(seed, depth, pick, kinds)
  if depth == 0
    goal = pick(next_seed(seed))
    drawn = roll(next_seed(next_seed(seed)), kinds)
    {
      goal:,
      kind: if drawn == 2 and not member?(goal[0], %w[+ - *])
        1
      else
        drawn
      end
    }
  else
    s = next_seed(seed)
    {
      op: OPS[roll(s, 6)],
      turned: kinds == 3 and roll(next_seed(s), 3) == 0,
      x: pick(next_seed(s)),
      y: pick(next_seed(next_seed(next_seed(s)))),
      yes: some_tree_of(s * 3 + 1, depth - 1, pick, kinds),
      no: some_tree_of(s * 5 + 2, depth - 1, pick, kinds)
    }
  end
end

@doc """
told: The code with one more step.
"""
def told(code, made)
  assoc(
    assoc(code, :insts, append(code[:insts], [assoc(made, "to", code[:next])])),
    :next,
    code[:next] + 1
  )
end

@doc """
operand_in: The code that makes a value, and where the value is.
"""
def operand_in(code, o)
  if o[0] == "param"
    [code, o[1]]
  elsif o[0] == "const"
    [told(code, const_of(o[1])), code[:next]]
  elsif member?(o[0], %w[+ * mod])
    held = told(code, const_of(o[1]))
    [told(held, {"op" => o[0], "args" => [0, code[:next]]}), held[:next]]
  elsif o[0] == "mod_by"
    [told(code, {"op" => "mod", "args" => [0, 1]}), code[:next]]
  else
    [told(code, {"op" => "-", "args" => [0, 1]}), code[:next]]
  end
end

@doc """
closed: The code with its current block ended.
"""
def closed(code, term)
  {
    **code,
    insts: [],
    blocks: assoc(
      code[:blocks],
      code[:at],
      {"insts" => code[:insts], "term" => term, "catch" => nil}
    )
  }
end

@doc """
laid: The code of a whole made-up program.
"""
def laid(code, tree, path)
  if tree[:goal] != nil
    put = operand_in(code, tree[:goal])
    claim = if tree[:kind] == 0
      {"kind" => "nonzero"}
    elsif tree[:kind] == 1
      {"kind" => "within", "low" => 0, "high" => 5}
    else
      {"kind" => "fits"}
    end
    done = closed(put[0], {"kind" => "ret"})
    goal = assoc(assoc(claim, "value", put[1]), "block", code[:at])
    assoc(done, :goals, append(done[:goals], [{path:, goal:, tree:}]))
  else
    x = operand_in(code, tree[:x])
    y = operand_in(x[0], tree[:y])
    plain = told(y[0], {"op" => tree[:op], "args" => [x[1], y[1]]})
    asked = if tree[:turned]
      told(plain, {"op" => "not", "args" => [y[0][:next]]})
    else
      plain
    end
    yes = code[:count]
    split = closed(
      asked,
      {
        "kind" => "branch",
        "test" => asked[:next] - 1,
        "then" => if tree[:turned]
          yes + 1
        else
          yes
        end,
        "otherwise" => if tree[:turned]
          yes
        else
          yes + 1
        end
      }
    )
    left = laid(
      {**split, at: yes, count: yes + 2},
      tree[:yes],
      append(path, [[tree, true]])
    )
    laid({**left, at: yes + 1}, tree[:no], append(path, [[tree, false]]))
  end
end

@doc """
built: A made-up program as the prover reads it, with its goals.
"""
def built(tree)
  built_on({insts: [], blocks: {}, next: 2, at: 0, count: 1, goals: []}, tree)
end

@doc """
built_on: The same, after the code that is already there.
"""
def built_on(start, tree)
  code = laid(start, tree, [])
  {
    f: {
      "types" => {"0" => "Int", "1" => "Int"},
      "blocks" => map((e) -> e[1], map_entries(code[:blocks]))
    },
    goals: code[:goals]
  }
end

@doc """
asks: A block that tests something and goes one of two ways.
"""
def asks(op, args, then, otherwise)
  {
    "insts" => [{"to" => then + 1, "op" => op, "args" => args}],
    "term" => {
      "kind" => "branch",
      "test" => then + 1,
      "then" => then,
      "otherwise" => otherwise
    },
    "catch" => nil
  }
end

@doc """
LEAVES: A block where the program ends.
"""
LEAVES = {"insts" => [], "term" => {"kind" => "leaves"}, "catch" => nil}

@doc """
built_for_ints: a tree behind two tests, that each parameter is an Int.
"""
def built_for_ints(tree)
  built_on(
    {
      insts: [],
      blocks: {
        0 => asks("integer?", [0], 1, 2),
        1 => asks("integer?", [1], 3, 2),
        2 => LEAVES
      },
      next: 5,
      at: 3,
      count: 4,
      goals: []
    },
    tree
  )
end

@doc """
SPAN: The numbers that every made-up program is run with.
"""
SPAN = [-7, -5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 8]

@doc """
WHOLE_EDGES: The whole numbers where arithmetic goes wrong first.
"""
WHOLE_EDGES = [
  -9_223_372_036_854_775_807,
  -9_007_199_254_740_993,
  -1,
  0,
  1,
  5,
  9_007_199_254_740_992,
  9_007_199_254_740_993,
  9_223_372_036_854_775_807
]

@doc """
edges_of_numbers: The numbers where arithmetic goes wrong first, with and without a point.
"""
def edges_of_numbers()
  huge = 1.0e308 * 10
  append(
    WHOLE_EDGES,
    [-0.5, -0.0, 0.0, 0.5, 1.5, 4.5, 9007199254740992.0, huge, huge - huge]
  )
end

@doc """
broken_by?: whether a run with these two values reaches the goal and finds it false. A run that raises on the way never gets there.
"""
def broken_by?(g, a, b)
  here = every?(
    fn(step)
      holds_between(
        step[0][:op],
        worth(step[0][:x], a, b),
        worth(step[0][:y], a, b)
      ) == step[1]
    end,
    g[:path]
  )
  here and leaf_broken?(g[:tree], a, b)
rescue _
  false
end

@doc """
leaf_broken?: Whether two numbers break a goal.
"""
def leaf_broken?(leaf, a, b)
  if leaf[:kind] == 2
    a_run(() -> worth(leaf[:goal], a, b)) == "integer_overflow"
  else
    n = worth(leaf[:goal], a, b)
    if leaf[:kind] == 0
      n == 0
    else
      not (n >= 0 and n <= 5)
    end
  end
end

@doc """
broken_in?: Whether some pair from two lists breaks a goal.
"""
def broken_in?(g, firsts, seconds)
  any?((a) -> any?((b) -> broken_by?(g, a, b), seconds), firsts)
end

@doc """
broken_somewhere?: Whether some pair of small numbers breaks a goal.
"""
def broken_somewhere?(g)
  broken_in?(g, SPAN, SPAN)
end

@doc """
seeds_from: A list of seeds, each made from the one before.
"""
def seeds_from(from, n)
  get(
    reduce(
      fn(acc, _i)
        {seed: next_seed(acc[:seed]), seeds: append(acc[:seeds], [acc[:seed]])}
      end,
      {seed: from, seeds: []},
      range(0, n)
    ),
    :seeds
  )
end

@doc """
judged_goals: every goal of the trees drawn from the seeds, beside what the prover says of it and whether a run over the two spans breaks it.
"""
def judged_goals(seeds, tree_of, build, firsts, seconds)
  flat_map(
    seeds,
    fn(s)
      b = build(tree_of(s))
      map(
        fn(g)
          {
            proved: certificate(b[:f], g[:goal]) != nil,
            broken: broken_in?(g, firsts, seconds),
            g:
          }
        end,
        b[:goals]
      )
    end
  )
end

test "no goal is proved that some run breaks, over 1,200 generated goals, and many true ones are proved"
  js = judged_goals(
    seeds_from(41, 300),
    (s) -> some_tree(s, 2),
    built_for_ints,
    SPAN,
    SPAN
  )
  assert length(js) == 1200
  assert filter((j) -> j[:proved] and j[:broken], js) == []
  proved = length(filter((j) -> j[:proved], js))
  sound = length(filter((j) -> not j[:broken], js))
  assert proved * 10 > sound * 9
  assert length(filter((j) -> j[:broken], js)) > 300
end

@doc """
at_the_edges: a tree with its constants moved to where floats stop holding every whole number.
"""
def at_the_edges(tree)
  moved = fn(o)
    if o[0] == "const" or o[0] == "+"
      [o[0], WHOLE_EDGES[(o[1] + 4) % length(WHOLE_EDGES)]]
    else
      o
    end
  end
  if tree[:goal] != nil
    assoc(tree, :goal, moved(tree[:goal]))
  else
    {
      **tree,
      x: moved(tree[:x]),
      y: moved(tree[:y]),
      yes: at_the_edges(tree[:yes]),
      no: at_the_edges(tree[:no])
    }
  end
end

@doc """
built_for_one_int: A made-up program whose first value is known to be a whole number.
"""
def built_for_one_int(tree)
  built_on(
    {
      insts: [],
      blocks: {0 => asks("integer?", [0], 1, 2), 1 => jumps(3), 2 => LEAVES},
      next: 3,
      at: 3,
      count: 4,
      goals: []
    },
    tree
  )
end

@doc """
jumps: A block that only goes on to another.
"""
def jumps(to)
  {"insts" => [], "term" => {"kind" => "jump", "to" => to}, "catch" => nil}
end

test "no goal is proved that a run over the edges of Ints and floats breaks, whatever was tested to be an Int"
  numbers = edges_of_numbers
  seeds = seeds_from(97, 60)
  js = append(
    judged_goals(
      seeds,
      (s) -> at_the_edges(some_tree(s, 2)),
      built,
      numbers,
      numbers
    ),
    judged_goals(
      seeds,
      (s) -> at_the_edges(some_tree(s, 2)),
      built_for_one_int,
      WHOLE_EDGES,
      numbers
    ),
    judged_goals(
      seeds,
      (s) -> at_the_edges(some_tree(s, 2)),
      built_for_ints,
      WHOLE_EDGES,
      WHOLE_EDGES
    )
  )
  assert length(js) == 720
  assert filter((j) -> j[:proved] and j[:broken], js) == []
  assert length(filter((j) -> j[:proved], js)) > 50
  assert length(filter((j) -> j[:broken], js)) > 100
end

test "no goal over products and remainders is proved that a run breaks, nor one that a result fits, up to the largest Int"
  picked = (s) -> some_tree_of(s, 2, some_product, 3)
  seeds = seeds_from(1213, 40)
  wide = append(WHOLE_EDGES, SPAN)
  loose = append(edges_of_numbers, [-3, 2, 4])
  js = append(
    judged_goals(seeds, picked, built_for_ints, wide, wide),
    judged_goals(seeds, picked, built_for_one_int, wide, loose),
    judged_goals(seeds, picked, built, loose, loose)
  )
  of = fn(kind, key)
    length(filter((j) -> j[:g][:tree][:kind] == kind and get(j, key), js))
  end
  assert length(js) == 480
  assert filter((j) -> j[:proved] and j[:broken], js) == []
  assert map((k) -> of(k, :proved) > 5, [0, 1, 2]) == [true, true, true]
  assert map((k) -> of(k, :broken) > 5, [0, 1, 2]) == [true, true, true]
end

@doc """
a_run: Whether a call held, or the kind of error it raised.
"""
def a_run(f)
  f()
  "held"
rescue e
  to_s(e.kind)
end

test "a comparison that rounds proves nothing: an Int above 2^53 is at most a float below it"
  tree = {
    op: "<=",
    x: ["param", 0],
    y: ["param", 1],
    yes: {
      op: "<=",
      x: ["param", 1],
      y: ["const", 9_007_199_254_740_992],
      yes: {goal: ["+", -9_007_199_254_740_993], kind: 0},
      no: {goal: ["param", 0], kind: 0}
    },
    no: {goal: ["param", 0], kind: 0}
  }
  g = (b) -> b[:goals][0][:goal]
  loose = built_for_one_int(tree)
  whole = built_for_ints(tree)
  assert certificate(loose[:f], g(loose)).nil?
  assert certificate(whole[:f], g(whole)) != nil
end

test "a value unlike itself is a NaN, and what follows is reached"
  tree = {
    op: "not=",
    x: ["param", 0],
    y: ["param", 0],
    yes: {goal: ["param", 1], kind: 0},
    no: {goal: ["param", 0], kind: 0}
  }
  g = (b) -> b[:goals][0][:goal]
  loose = built(tree)
  whole = built_for_ints(tree)
  assert certificate(loose[:f], g(loose)).nil?
  assert certificate(whole[:f], g(whole)) != nil
  plain = built({**tree, y: ["const", 0], yes: {goal: ["param", 0], kind: 0}})
  assert certificate(plain[:f], g(plain)) != nil
end

test "a declared Int that no test has shown proves nothing: a caller may hand over a half"
  f = {
    "types" => {"0" => "Int"},
    "blocks" => [
      {
        "insts" => [
          assoc(const_of(0), "to", 1),
          {"to" => 2, "op" => ">", "args" => [0, 1]}
        ],
        "term" => {
          "kind" => "branch",
          "test" => 2,
          "then" => 1,
          "otherwise" => 2
        },
        "catch" => nil
      },
      {
        "insts" => [
          assoc(const_of(2), "to", 3),
          {"to" => 4, "op" => "*", "args" => [3, 0]},
          assoc(const_of(1), "to", 5),
          {"to" => 6, "op" => "-", "args" => [4, 5]}
        ],
        "term" => {"kind" => "ret"},
        "catch" => nil
      },
      LEAVES
    ]
  }
  assert certificate(f, {"kind" => "nonzero", "value" => 6, "block" => 1}).nil?
end

@doc """
only_block: A program of one block.
"""
def only_block(types, insts)
  {
    "types" => types,
    "blocks" => [
      {"insts" => insts, "term" => {"kind" => "ret"}, "catch" => nil}
    ]
  }
end

@doc """
fits: The goal that a value fits in a whole number.
"""
def fits(v)
  {"kind" => "fits", "value" => v, "block" => 0}
end

test "a sum fits when its parts are bounded, right up to the largest Int and not one past it"
  near = fn(n)
    only_block(
      {},
      [
        assoc(const_of(9_223_372_036_854_775_800), "to", 1),
        assoc(const_of(n), "to", 2),
        {"to" => 3, "op" => "+", "args" => [1, 2]}
      ]
    )
  end
  assert certificate(near(7), fits(3)) != nil
  assert certificate(near(8), fits(3)).nil?
  unknown = only_block(
    {"1" => "Int", "2" => "Int"},
    [{"to" => 3, "op" => "+", "args" => [1, 2]}]
  )
  assert certificate(unknown, fits(3)).nil?
end

test "a remainder is below its divisor, and a list literal is as long as it is written"
  f = only_block(
    {"1" => "Int"},
    [
      assoc(const_of(8), "to", 2),
      {"to" => 3, "op" => "mod", "args" => [1, 2]},
      {"to" => 4, "op" => "list", "args" => [1, 2]}
    ]
  )
  within = fn(high)
    {"kind" => "within", "value" => 3, "low" => 0, "high" => high, "block" => 0}
  end
  assert certificate(f, within(7)) != nil
  assert certificate(f, within(6)).nil?
  held = (n) -> {"kind" => "at_least", "value" => 4, "items" => n, "block" => 0}
  assert certificate(f, held(2)) != nil
  assert certificate(f, held(3)).nil?
end

test "a failed test says nothing about a value that may be a NaN"
  branch = fn(op)
    {
      "types" => {},
      "blocks" => [
        {
          "insts" => [
            assoc(const_of(0), "to", 1),
            {"to" => 2, "op" => op, "args" => [0, 1]}
          ],
          "term" => {
            "kind" => "branch",
            "test" => 2,
            "then" => 1,
            "otherwise" => 2
          },
          "catch" => nil
        },
        {"insts" => [], "term" => {"kind" => "ret"}, "catch" => nil},
        {"insts" => [], "term" => {"kind" => "ret"}, "catch" => nil}
      ]
    }
  end
  low = {
    "kind" => "within",
    "value" => 0,
    "low" => 0,
    "high" => 9,
    "block" => 2
  }
  small = {"kind" => "nonzero", "value" => 0, "block" => 1}
  below = branch("<")
  assert certificate(below, small) != nil
  assert said_by(below, made_by(below), [], NO_LISTS, 2, false)[:all] == []
  assert length(
    said_by(below, made_by(below), [0], NO_LISTS, 2, false)[:all]
  ) == 1
  assert certificate(below, low).nil?
end

test "the checker trusts no search: a made-up, empty, negative or misplaced certificate is refused"
  b = built_for_ints(some_tree(41, 2))
  real = find(b[:goals], (g) -> certificate(b[:f], g[:goal]) != nil)
  proof = certificate(b[:f], real[:goal])
  assert accepts?(b[:f], real[:goal], proof)
  assert not accepts?(b[:f], real[:goal], [])
  assert not accepts?(b[:f], real[:goal], map((_c) -> {}, proof))
  assert not accepts?(b[:f], real[:goal], map((_c) -> {0 => -1}, proof))
  assert not accepts?(b[:f], real[:goal], map((_c) -> {999 => 1}, proof))
  over = (n) -> at_least(value("a"), constant(n))
  under = (n) -> at_least(constant(n), value("a"))
  assert impossible?([over(2), under(1)], {0 => 1, 1 => 1})
  assert not impossible?([over(1), under(1)], {0 => 1, 1 => 1})
  assert not impossible?([over(1), over(5)], {0 => -1, 1 => 1})
  false_goal = find(b[:goals], broken_somewhere?)
  assert not accepts?(b[:f], false_goal[:goal], proof)
end

test "a block two branches reach takes nothing from either"
  f = {
    "types" => {"0" => "Int"},
    "blocks" => [
      {
        "insts" => [
          assoc(const_of(0), "to", 1),
          {"to" => 2, "op" => ">", "args" => [0, 1]}
        ],
        "term" => {
          "kind" => "branch",
          "test" => 2,
          "then" => 1,
          "otherwise" => 2
        },
        "catch" => nil
      },
      {"insts" => [], "term" => {"kind" => "jump", "to" => 2}, "catch" => nil},
      {"insts" => [], "term" => {"kind" => "ret"}, "catch" => nil}
    ]
  }
  goal = (block) -> {"kind" => "nonzero", "value" => 0, "block" => block}
  assert certificate(f, goal(1)) != nil
  assert certificate(f, goal(2)).nil?
  never_positive = {
    "kind" => "within",
    "value" => 0,
    "low" => -9_223_372_036_854_775_807 - 1,
    "high" => 0,
    "block" => 2
  }
  assert certificate(f, never_positive).nil?
end

test "a raise behind tests that cannot both hold is unreached, and one behind a test that can is not"
  f = {
    "types" => {"0" => "Int"},
    "blocks" => [
      {
        "insts" => [
          assoc(const_of(0), "to", 1),
          {"to" => 2, "op" => ">", "args" => [0, 1]}
        ],
        "term" => {
          "kind" => "branch",
          "test" => 2,
          "then" => 1,
          "otherwise" => 3
        },
        "catch" => nil
      },
      {
        "insts" => [{"to" => 3, "op" => "<", "args" => [0, 1]}],
        "term" => {
          "kind" => "branch",
          "test" => 3,
          "then" => 2,
          "otherwise" => 3
        },
        "catch" => nil
      },
      {"insts" => [], "term" => {"kind" => "leaves"}, "catch" => nil},
      {"insts" => [], "term" => {"kind" => "leaves"}, "catch" => nil}
    ]
  }
  raised = (block) -> {"kind" => "unreached", "value" => nil, "block" => block}
  assert certificate(f, raised(2)) != nil
  assert certificate(f, raised(1)).nil?
end

@doc """
branched: three blocks: `insts`, then block 1 when the value `asked` holds and block 2 when it does not.
"""
def branched(insts, asked)
  {
    "types" => {},
    "blocks" => [
      {
        "insts" => insts,
        "term" => {
          "kind" => "branch",
          "test" => asked,
          "then" => 1,
          "otherwise" => 2
        },
        "catch" => nil
      },
      LEAVES,
      LEAVES
    ]
  }
end

@doc """
nonzero_in: The goal that the first value is not zero in a block.
"""
def nonzero_in(block)
  {"kind" => "nonzero", "value" => 0, "block" => block}
end

test "a block a passed test leads to, and another block too, learns nothing from the test"
  f = branched(
    [assoc(const_of(0), "to", 1), {"to" => 2, "op" => ">", "args" => [0, 1]}],
    2
  )
  joined = assoc(f, "blocks", [f["blocks"][0], LEAVES, jumps(1)])
  assert certificate(f, nonzero_in(1)) != nil
  assert certificate(joined, nonzero_in(1)).nil?
end

test "a test turned round by not says the other thing"
  f = branched(
    [
      assoc(const_of(0), "to", 1),
      {"to" => 2, "op" => ">", "args" => [0, 1]},
      {"to" => 3, "op" => "not", "args" => [2]}
    ],
    3
  )
  assert certificate(f, nonzero_in(1)).nil?
  assert certificate(f, nonzero_in(2)) != nil
end

test "a list shown empty holds nothing, and one shown not empty holds an item"
  f = branched([{"to" => 1, "op" => "empty?", "args" => [0]}], 1)
  held = fn(block)
    {"kind" => "at_least", "value" => 0, "items" => 1, "block" => block}
  end
  assert certificate(f, held(1)).nil?
  assert certificate(f, held(2)) != nil
end

test "a remainder by a number below zero proves nothing it does not say"
  f = only_block(
    {},
    [assoc(const_of(-8), "to", 1), {"to" => 2, "op" => "mod", "args" => [0, 1]}]
  )
  within = {
    "kind" => "within",
    "value" => 2,
    "low" => 3,
    "high" => 4,
    "block" => 0
  }
  assert -7 % -8 == 1
  assert certificate(f, within).nil?
end

@doc """
between: A function that fails only for a number between zero and one.
"""
def between(a)
  if a > 0 and a < 1
    1 / 0
  end
end

@doc """
through_an_equal: A function that fails only where two numbers compare equal without being the same.
"""
def through_an_equal(a, b)
  if integer?(a) and a == b and b == 9_007_199_254_740_992
    1 / (9_007_199_254_740_993 - a)
  end
end

# The same for lists: two tests on a value the caller gives, or on that value
# with one item before it, then a goal, run over what is a list and what is not.

@doc """
THINGS: The values that the tests on lists are run with.
"""
THINGS = [
  [],
  [1],
  [1, 2],
  [1, 2, 3],
  nil,
  "",
  "a",
  "ab",
  "abc",
  :k,
  {},
  {a: 1},
  5,
  0.5,
  true
]

@doc """
thing_at: What each value of the made-up program is, for one input.
"""
def thing_at(id, x)
  if id == 0
    x
  elsif id == 1
    []
  elsif id == 2
    cons(1, x)
  elsif id < 5
    length(thing_at((id - 3) * 2, x))
  elsif id < 10
    id - 5
  else
    thing_at(floor((id - 10) / 5) + 3, x) - (id - 10) % 5
  end
end

@doc """
THING_INSTS: The steps that make those values.
"""
THING_INSTS = append(
  [
    {"to" => 1, "op" => "list", "args" => []},
    {"to" => 2, "op" => "cons", "args" => [6, 0]},
    {"to" => 3, "op" => "length", "args" => [0]},
    {"to" => 4, "op" => "length", "args" => [2]}
  ],
  append(
    map((i) -> {"to" => i, "op" => "const", "value" => i - 5}, range(5, 10)),
    map(
      fn(i)
        {
          "to" => i,
          "op" => "-",
          "args" => [floor((i - 10) / 5) + 3, 5 + (i - 10) % 5]
        }
      end,
      range(10, 20)
    )
  )
)

@doc """
list_test: A made-up test on a list, drawn from a seed.
"""
def list_test(seed)
  k = roll(seed, 10)
  s = next_seed(seed)
  if k < 2
    {op: "empty?", args: [k * 2]}
  elsif k < 5
    {op: %w[equal? not= equal?][k - 2], args: [[0, 0, 2][k - 2], 1]}
  elsif k == 5
    {op: "list?", args: [0]}
  else
    {op: OPS[roll(s, 6)], args: [3 + k % 2, 5 + roll(next_seed(s), 4)]}
  end
end

@doc """
list_goal: A made-up goal on a list, drawn from a seed.
"""
def list_goal(seed)
  s = next_seed(seed)
  if roll(seed, 2) == 0
    {
      "kind" => "at_least",
      "value" => roll(s, 2) * 2,
      "items" => 1 + roll(next_seed(s), 3)
    }
  else
    {"kind" => "nonzero", "value" => 10 + roll(s, 10)}
  end
end

@doc """
came_out: How a test comes out for one input.
"""
def came_out(t, x)
  a = thing_at(t[:args][0], x)
  if t[:op] == "empty?"
    empty?(a)
  elsif t[:op] == "list?"
    list?(a)
  else
    holds_between(t[:op], a, thing_at(t[:args][1], x))
  end
end

@doc """
list_goal_broken?: whether a run with `x` reaches the goal and finds it false. A list goal is broken by a list too short, and by nil, which the word that owes it answers in the same way; any other value is a wrong type, which is another fault.
"""
def list_goal_broken?(steps, goal, x)
  here = every?((s) -> came_out(s[0], x) == s[1], steps)
  v = thing_at(goal["value"], x)
  broken = if goal["kind"] == "nonzero"
    v == 0
  else
    v.nil? or list?(v) and length(v) < goal["items"]
  end
  here and broken
rescue _
  false
end

@doc """
list_case: A made-up program of two tests and a goal on a list.
"""
def list_case(seed)
  s = seeds_from(seed, 5)
  steps = [
    [list_test(s[0]), roll(s[1], 2) == 0],
    [list_test(s[2]), roll(s[3], 2) == 0]
  ]
  asked = map(
    fn(i)
      t = steps[i][0]
      {"to" => 30 + i, "op" => t[:op], "args" => t[:args]}
    end,
    range(0, 2)
  )
  fork = fn(i)
    {
      "kind" => "branch",
      "test" => 30 + i,
      "then" => if steps[i][1]
        i + 1
      else
        3
      end,
      "otherwise" => if steps[i][1]
        3
      else
        i + 1
      end
    }
  end
  goal = assoc(list_goal(s[4]), "block", 2)
  f = {
    "params" => [0],
    "types" => {},
    "blocks" => [
      {
        "insts" => append(THING_INSTS, asked),
        "term" => fork(0),
        "catch" => nil
      },
      {"insts" => [], "term" => fork(1), "catch" => nil},
      LEAVES,
      LEAVES
    ]
  }
  {
    steps:,
    goal:,
    proved: certificate(f, goal) != nil,
    broken: filter((x) -> list_goal_broken?(steps, goal, x), THINGS)
  }
end

@doc """
MAKERS: The ways to make a list, by the step that makes it.
"""
MAKERS = {
  "list" => [(x) -> [x]],
  "cons" => [(x) -> cons(1, x)],
  "append" => [(x) -> append(x, x), (x) -> append(x), (x) -> append([1], x)],
  "map" => [(x) -> map((y) -> y, x)],
  "filter" => [(x) -> filter((_) -> true, x)],
  "take" => [(x) -> take(1, x), (x) -> take(0, x)],
  "drop" => [(x) -> drop(1, x), (x) -> drop(0, x)],
  "range" => [(x) -> range(x), (x) -> range(0, x)],
  "split" => [(x) -> split(x, "b"), (x) -> split("abc", x)],
  "map_entries" => [(x) -> map_entries(x)]
}

test "each word that makes lists answers a list whatever it is given, or raises"
  assert filter((w) -> get(MAKERS, w).nil?, MAKE_LISTS) == []
  answers = flat_map(
    MAKE_LISTS,
    fn(w)
      flat_map(
        get(MAKERS, w),
        fn(f)
          filter((a) -> a != :raised, map((x) -> f(x) rescue :raised, THINGS))
        end
      )
    end
  )
  assert length(answers) > 40
  assert filter((a) -> not list?(a), answers) == []
end

@doc """
after_tests: A program that reaches its goal only after some tests.
"""
def after_tests(insts, tests, goal)
  steps = map(
    fn(i)
      {
        "insts" => if i == 0
          insts
        else
          []
        end,
        "term" => {
          "kind" => "branch",
          "test" => tests[i][0],
          "then" => if tests[i][1]
            i + 1
          else
            length(tests) + 1
          end,
          "otherwise" => if tests[i][1]
            length(tests) + 1
          else
            i + 1
          end
        },
        "catch" => nil
      }
    end,
    range(0, length(tests))
  )
  answer(
    {
      "params" => [0],
      "types" => {},
      "blocks" => append(steps, [LEAVES, LEAVES])
    },
    assoc(goal, "block", length(tests))
  )
end

test "a list tested empty? holds an item, a text may not, and a value unlike [] may be nil"
  insts = [
    {"to" => 1, "op" => "list", "args" => []},
    {"to" => 2, "op" => "empty?", "args" => [0]},
    {"to" => 3, "op" => "equal?", "args" => [0, 1]},
    {"to" => 4, "op" => "list?", "args" => [0]},
    {"to" => 5, "op" => "length", "args" => [0]}
  ]
  item = {"kind" => "at_least", "value" => 0, "items" => 1}
  size = {"kind" => "nonzero", "value" => 5}
  says = (tests, goal) -> after_tests(insts, tests, goal)
  assert says([[2, false]], item) == "proved"
  assert says([[2, false]], size) == "owed"
  assert says([[4, true], [2, false]], size) == "proved"
  assert says([[3, false]], item) == "owed"
  assert says([[4, true], [3, false]], item) == "proved"
  assert says([[4, true], [3, false]], size) == "proved"
  assert says([[4, false], [3, false]], item) == "owed"
end

test "no goal about a list is proved that a run breaks, over lists, texts, maps, numbers and nil"
  js = map(list_case, seeds_from(7, 1500))
  assert filter((j) -> j[:proved] and j[:broken] != [], js) == []
  assert length(filter((j) -> j[:proved], js)) > 200
  assert length(filter((j) -> j[:broken] != [], js)) > 200
end

@doc """
one_block: What the prover answers to a claim in a program of one block.
"""
def one_block(insts, claim)
  answer(
    {
      "params" => [0],
      "types" => {},
      "blocks" => [
        {"insts" => insts, "term" => {"kind" => "leaves"}, "catch" => nil}
      ]
    },
    assoc(claim, "block", 0)
  )
end

test "a field is there when the map was written with it, owed when it was not or the caller gives the map"
  has = {"kind" => "has", "field" => "a"}
  made = [{"to" => 1, "op" => "record", "keys" => ["a"], "args" => [0]}]
  assert one_block(made, assoc(has, "value", 1)) == "proved"
  assert one_block(made, {"kind" => "has", "field" => "b", "value" => 1}) ==
    "owed"
  assert one_block(made, assoc(has, "value", 0)) == "owed"
  assert one_block(made, assoc(has, "value", 9)) == "unread"
end

test "a text reads when its reader takes it, and no reader is asked about a text nobody wrote here"
  reads = {"kind" => "reads", "what" => "an integer", "value" => 1}
  text = (s) -> [{"to" => 1, "op" => "const", "value" => s}]
  assert one_block(text("42"), reads) == "proved"
  assert one_block(text("4 2"), reads) == "owed"
  assert one_block(text(42), reads) == "owed"
  assert one_block([], assoc(reads, "value", 0)) == "owed"
  assert one_block([], reads) == "unread"
  assert one_block(text("42"), assoc(reads, "what", "a poem")) == "owed"
end

test "a list is bytes when each item is an Int from 0 to 255, and the empty one is"
  bytes = {"kind" => "bytes", "value" => 9}
  of = fn(ns)
    append(
      map(
        (i) -> {"to" => i + 1, "op" => "const", "value" => ns[i]},
        range(0, length(ns))
      ),
      [{"to" => 9, "op" => "list", "args" => range(1, length(ns) + 1)}]
    )
  end
  assert one_block(of([]), bytes) == "proved"
  assert one_block(of([0, 255]), bytes) == "proved"
  assert one_block(of([0, 256]), bytes) == "owed"
  assert one_block(of([-1]), bytes) == "owed"
  assert one_block([{"to" => 9, "op" => "list", "args" => [0]}], bytes) ==
    "owed"
  assert one_block([{"to" => 9, "op" => "list", "args" => [7]}], bytes) ==
    "unread"
end

test "a goal about a word with no rule, a product of two unknowns, or a value of a test it cannot see is unread, never owed"
  zero = {"kind" => "nonzero", "value" => 2}
  assert one_block([], assoc(zero, "value", 0)) == "owed"
  assert one_block([{"to" => 2, "op" => "abs", "args" => [0]}], zero) ==
    "unread"
  assert one_block([{"to" => 2, "op" => "*", "args" => [0, 0]}], zero) ==
    "unread"
  assert one_block(
    [
      {"to" => 1, "op" => "const", "value" => 3},
      {"to" => 2, "op" => "*", "args" => [0, 1]}
    ],
    zero
  ) == "owed"
  tested = fn(insts)
    f = branched(insts, 5)
    answer(
      assoc(f, "params", [0]),
      {"kind" => "nonzero", "value" => 0, "block" => 1}
    )
  end
  assert tested([{"to" => 5, "op" => "even?", "args" => [0]}]) == "unread"
  assert tested([{"to" => 5, "op" => "empty?", "args" => [0]}]) == "owed"
end

test "a goal past a block two branches lead to is unread: what each of them tested is not carried on"
  f = {
    "params" => [0],
    "types" => {},
    "blocks" => [
      {
        "insts" => [{"to" => 5, "op" => "empty?", "args" => [0]}],
        "term" => {
          "kind" => "branch",
          "test" => 5,
          "then" => 1,
          "otherwise" => 2
        },
        "catch" => nil
      },
      {"insts" => [], "term" => {"kind" => "jump", "to" => 2}, "catch" => nil},
      {"insts" => [], "term" => {"kind" => "leaves"}, "catch" => nil}
    ]
  }
  goal = {"kind" => "nonzero", "value" => 0}
  assert answer(f, assoc(goal, "block", 2)) == "unread"
  assert answer(f, assoc(goal, "block", 1)) == "owed"
end

test "a number not shown to be an Int may lie between two Ints, and an equality with it may have rounded"
  step = fn(op, x, y, yes)
    {op:, x:, y:, yes:, no: {goal: ["param", 0], kind: 0}}
  end
  tree = step(
    ">",
    ["param", 0],
    ["const", 0],
    step("<", ["param", 0], ["const", 1], {goal: ["const", 0], kind: 0})
  )
  g = (b) -> b[:goals][0][:goal]
  loose = built(tree)
  whole = built_for_ints(tree)
  assert a_run(() -> between(0.5)) == "division_by_zero"
  assert certificate(loose[:f], g(loose)).nil?
  assert certificate(whole[:f], g(whole)) != nil
  same = step(
    "equal?",
    ["param", 0],
    ["param", 1],
    step(
      "equal?",
      ["param", 1],
      ["const", 9_007_199_254_740_992],
      {goal: ["+", -9_007_199_254_740_993], kind: 0}
    )
  )
  rounded = built_for_one_int(same)
  assert a_run(
    () -> through_an_equal(9_007_199_254_740_993, 9007199254740992.0)
  ) == "division_by_zero"
  assert certificate(rounded[:f], g(rounded)).nil?
end

test "a field is proved to be in a map exactly when the map a run makes has it, over every map of three fields"
  fields = %w[a b c]
  answers = flat_map(
    range(0, 8),
    fn(n)
      keys = map(
        (i) -> fields[i],
        filter((i) -> floor(n / [1, 2, 4][i]) % 2 == 1, range(0, 3))
      )
      made = reduce((m, k) -> assoc(m, k, 1), {}, keys)
      insts = [{"to" => 1, "op" => "record", "keys" => keys, "args" => []}]
      map(
        fn(k)
          claim = {"kind" => "has", "value" => 1, "field" => k}
          [one_block(insts, claim) == "proved", get(made, k) != nil]
        end,
        fields
      )
    end
  )
  assert length(answers) == 24
  assert filter((a) -> a[0] != a[1], answers) == []
end

@doc """
ops_of: Every kind of step that a program takes.
"""
def ops_of(f)
  flat_map(f["blocks"], (b) -> map((i) -> i["op"], b["insts"]))
end

@doc """
drawn_ops: every operation in the programs the tests above draw and run.
"""
def drawn_ops()
  numbers = flat_map(
    seeds_from(1213, 40),
    (s) -> ops_of(built_for_ints(some_tree_of(s, 2, some_product, 3))[:f])
  )
  lists = append(
    map((i) -> i["op"], THING_INSTS),
    map((s) -> list_test(s)[:op], seeds_from(7, 200))
  )
  distinct(append(numbers, lists, ["record"]))
end

test "every operation the prover reads stands in a drawn program that is run, 18 of 18, and one that does not is named"
  assert length(READ) == 18
  assert difference(READ, drawn_ops) == []
  assert difference(append(READ, ["sorted?"]), drawn_ops) == ["sorted?"]
end

test "the same seed draws the same programs and gives the same answers"
  once = fn()
    judged_goals(
      seeds_from(5, 4),
      (s) -> some_tree_of(s, 2, some_product, 3),
      built_for_ints,
      SPAN,
      SPAN
    )
  end
  assert once() == once()
end

test "a function that reads one branch's value in the other is unread, whatever its goals"
  asked = fn(there)
    [
      {"to" => 2, "op" => "integer?", "args" => [0]},
      {"to" => 3, "op" => "const", "value" => 4},
      there
    ]
  end
  fork = {"kind" => "branch", "test" => 2, "then" => 1, "otherwise" => 2}
  five = {"to" => 5, "op" => "const", "value" => 5}
  same = {"to" => 6, "op" => "+", "args" => [5, 5]}
  function = fn(before, after)
    {
      "name" => "f",
      "params" => [0],
      "types" => {},
      "blocks" => [
        {"insts" => asked(before), "term" => fork, "catch" => nil},
        {"insts" => [after], "term" => {"kind" => "leaves"}, "catch" => nil},
        {"insts" => [same], "term" => {"kind" => "leaves"}, "catch" => nil}
      ]
    }
  end
  claim = {"kind" => "nonzero", "value" => 6, "block" => 2}
  says = fn(f)
    answers(
      json_stringify(
        {"functions" => [f], "goals" => [{"function" => "f", "claim" => claim}]}
      )
    )
  end
  other = {"to" => 7, "op" => "const", "value" => 1}
  assert misplaced(function(other, five)) == [5]
  assert says(function(other, five)) == "[\"unread\"]"
  assert misplaced(function(five, other)) == []
  assert says(function(five, other)) == "[\"proved\"]"
end

test "each reader of a function sees what it shows and no more"
  made = {
    1 => const_of(5),
    2 => {"op" => "list", "args" => []},
    3 => {"op" => "*", "args" => [0, 0]},
    4 => {"op" => "a_def_of_theirs", "args" => []}
  }
  f = {
    "params" => [0],
    "blocks" => [
      {"insts" => [], "term" => jumps(1)["term"], "catch" => nil},
      LEAVES
    ]
  }
  assert map((v) -> const?(made, v), [0, 1, 2]) == [false, true, false]
  assert map((v) -> no_items?(made, v), [0, 1, 2]) == [false, false, true]
  assert map((v) -> seen?(f, made, v), [0, 1, 2, 3, 4]) ==
    [true, true, true, false, false]
  assert subject_read?(f, made, {"kind" => "reads", "value" => 1})
  assert not subject_read?(f, made, {"kind" => "reads", "value" => 2})
  assert not joined?(f, 1)
end

test "a text reads as a kind only when every reader of the kind takes it, and a kind with no reader takes none"
  assert takes?(json_parse, "[1]")
  assert not takes?(json_parse, "[1")
  assert reads_as?("[1]", "JSON")
  assert not reads_as?("[1", "JSON")
  assert not reads_as?("[1]", "a poem")
end

test "a value beside [] has no items when they are the same, and one or more only when it is known to be a list"
  made = {1 => {"op" => "list", "args" => []}}
  known = {known: [0], meant: []}
  held = value("len0")
  assert beside_none(made, NO_LISTS, [0, 1], true)[:all] ==
    [at_least(constant(0), held)]
  assert beside_none(made, NO_LISTS, [1, 0], false)[:all] == []
  assert beside_none(made, known, [1, 0], false)[:all] ==
    [at_least(held, constant(1))]
end
