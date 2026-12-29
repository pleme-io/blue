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

# What a constraint is made of. ──────────────────────────────────────────

LIMIT = 4_000_000_000_000_000_000

ROUNDS = 400

def konst(n)
  if n > LIMIT
    [1, n - 9_223_372_036_854_775_807 - 1]
  elsif n < -LIMIT
    [-1, n + 9_223_372_036_854_775_807 + 1]
  else
    [0, n]
  end
end

def small(n)
  if n > LIMIT or n < -LIMIT
    raise(:too_large, "a number the prover does not add")
  end
  n
end

def k_add(a, b)
  [small(a[0] + b[0]), small(a[1] + b[1])]
end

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

def minus(x, y)
  sum(x, scaled(-1, y))
end

def constant(n)
  {of: {}, k: konst(n)}
end

def value(name)
  {of: {name => 1}, k: [0, 0]}
end

def at_least(x, y)
  assoc(minus(x, y), :strict, false)
end

def above(x, y)
  assoc(minus(x, y), :strict, true)
end

# What a function says. ──────────────────────────────────────────────────

def made_by(f)
  reduce(
    (acc, b) -> reduce((inner, i) -> assoc(inner, i["to"], i), acc, b["insts"]),
    {},
    f["blocks"]
  )
end

@doc """
int?: whether a value is an Int wherever it exists: said by its type, a constant, a length, or arithmetic over Ints. `ints` are values the goal itself may take for Ints.

    int?({"types" => {"1" => "Int"}}, {}, [], 1) #=> true
"""
def int?(f, made, ints, v)
  i = get(made, v)
  if member?(v, ints) or get(f["types"], to_s(v)) == "Int"
    true
  elsif i.nil?
    false
  elsif i["op"] == "const"
    integer?(i["value"])
  elsif i["op"] == "length"
    true
  else
    member?(i["op"], %w[+ - * mod]) and
      every?((a) -> int?(f, made, ints, a), i["args"])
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
said_by: what a test that came out `taken` says, as `{all:, apart:}`: constraints that hold, and forms that are not zero. A test that failed says nothing about a value that may be a NaN, which is below, above and equal to nothing.
"""
def said_by(f, made, ints, asked, taken)
  i = get(made, asked)
  if i.nil?
    {all: [], apart: []}
  elsif i["op"] == "not"
    said_by(f, made, ints, i["args"][0], not taken)
  elsif i["op"] == "empty?"
    held = value("len#{i["args"][0]}")
    if taken
      {all: [at_least(constant(0), held)], apart: []}
    else
      {all: [at_least(held, constant(1))], apart: []}
    end
  elsif member?(i["op"], %w[< > <= >= equal? not=])
    compared(f, made, ints, i, taken)
  else
    {all: [], apart: []}
  end
end

def compared(f, made, ints, i, taken)
  a = i["args"][0]
  b = i["args"][1]
  x = form(f, made, ints, a)
  y = form(f, made, ints, b)
  a_int = int?(f, made, ints, a)
  b_int = int?(f, made, ints, b)
  both = a_int and b_int
  op = i["op"]
  if op == "equal?" or op == "not="
    if op == "equal?" == taken
      if a_int or b_int
        {all: [at_least(x, y), at_least(y, x)], apart: []}
      else
        {all: [], apart: []}
      end
    else
      {all: [], apart: [minus(x, y)]}
    end
  elsif not taken and not both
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

def ordered(low, high, strict, both)
  if strict and both
    at_least(high, sum(low, constant(1)))
  elsif strict
    above(high, low)
  else
    at_least(high, low)
  end
end

def in_range(x)
  [
    at_least(x, constant(-9_223_372_036_854_775_807 - 1)),
    at_least(constant(9_223_372_036_854_775_807), x)
  ]
end

@doc """
about: what holds of a value by how it was made: an Int's range, a length's sign, a remainder's bounds, a list's length. A result asked to fit is left out, since its range is the question.
"""
def about(f, made, ints, goal, v)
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
    one_more = sum(value("len#{i["args"][1]}"), constant(1))
    held = value("len#{v}")
    append(
      ranged,
      [at_least(held, one_more), at_least(one_more, held)],
      [at_least(value("len#{i["args"][1]}"), constant(0))]
    )
  else
    ranged
  end
end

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
assumptions: everything that holds where a goal stands, as `{all:, apart:}`. The checker trusts this and the sum, and nothing else.
"""
def assumptions(f, goal)
  made = made_by(f)
  ints = taken_for_ints(made, goal)
  tests = tests_before(f, goal["block"])
  said = map((t) -> said_by(f, made, ints, t[0], t[1]), tests)
  values = reduce(
    (acc, v) -> reads(made, v, acc),
    [],
    append([goal["value"]], map((t) -> t[0], tests))
  )
  {
    all: append(
      flat_map(said, (s) -> s[:all]),
      flat_map(reverse(values), (v) -> about(f, made, ints, goal, v))
    ),
    apart: flat_map(said, (s) -> s[:apart])
  }
end

@doc """
denials: the ways a goal could be false, each one constraint list; the goal holds when none of them can be. nil for a goal this prover does not read.
"""
def denials(f, goal)
  made = made_by(f)
  ints = taken_for_ints(made, goal)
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
  if not fair or used == []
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

def weighted(constraints)
  map(
    (at) -> assoc(constraints[at], :from, {at => 1}),
    range(0, length(constraints))
  )
end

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

@doc """
proved: which of a file's goals are paid, from the facts as JSON: a list of true and false, one for each goal, in order. A goal whose function is not there is not paid.

    proved(json_stringify({"functions" => [], "goals" => []})) #=> "[]"
"""
def proved(text)
  facts = json_read(text)
  json_stringify(
    map(
      fn(g)
        f = find(facts["functions"], (x) -> x["name"] == g["function"])
        f != nil and g["claim"] != nil and certificate(f, g["claim"]) != nil
      end,
      facts["goals"]
    )
  )
end

# The tests' own functions: a tree of comparisons over two Ints with one goal
# at each leaf, built as blocks for the prover and run directly for the truth.

def const_of(n)
  {"op" => "const", "value" => n}
end

def roll(seed, n)
  floor(seed / 65536) % n
end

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

def worth(o, a, b)
  if o[0] == "param"
    [a, b][o[1]]
  elsif o[0] == "+"
    a + o[1]
  elsif o[0] == "-"
    a - b
  else
    o[1]
  end
end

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

OPS = %w[< > <= >= equal? not=]

def some_tree(seed, depth)
  if depth == 0
    {
      goal: some_operand(next_seed(seed)),
      kind: roll(next_seed(next_seed(seed)), 2)
    }
  else
    s = next_seed(seed)
    {
      op: OPS[roll(s, 6)],
      x: some_operand(next_seed(s)),
      y: some_operand(next_seed(next_seed(next_seed(s)))),
      yes: some_tree(s * 3 + 1, depth - 1),
      no: some_tree(s * 5 + 2, depth - 1)
    }
  end
end

def told(code, made)
  assoc(
    assoc(code, :insts, append(code[:insts], [assoc(made, "to", code[:next])])),
    :next,
    code[:next] + 1
  )
end

def operand_in(code, o)
  if o[0] == "param"
    [code, o[1]]
  elsif o[0] == "const"
    [told(code, const_of(o[1])), code[:next]]
  elsif o[0] == "+"
    held = told(code, const_of(o[1]))
    [told(held, {"op" => "+", "args" => [0, code[:next]]}), held[:next]]
  else
    [told(code, {"op" => "-", "args" => [0, 1]}), code[:next]]
  end
end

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

def laid(code, tree, path)
  if tree[:goal] != nil
    put = operand_in(code, tree[:goal])
    claim = if tree[:kind] == 0
      {"kind" => "nonzero"}
    else
      {"kind" => "within", "low" => 0, "high" => 5}
    end
    done = closed(put[0], {"kind" => "ret"})
    goal = assoc(assoc(claim, "value", put[1]), "block", code[:at])
    assoc(done, :goals, append(done[:goals], [{path:, goal:, tree:}]))
  else
    x = operand_in(code, tree[:x])
    y = operand_in(x[0], tree[:y])
    asked = told(y[0], {"op" => tree[:op], "args" => [x[1], y[1]]})
    yes = code[:count]
    split = closed(
      asked,
      {
        "kind" => "branch",
        "test" => y[0][:next],
        "then" => yes,
        "otherwise" => yes + 1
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

def built(tree)
  code = laid(
    {insts: [], blocks: {}, next: 2, at: 0, count: 1, goals: []},
    tree,
    []
  )
  {
    f: {
      "types" => {"0" => "Int", "1" => "Int"},
      "blocks" => map((e) -> e[1], map_entries(code[:blocks]))
    },
    goals: code[:goals]
  }
end

SPAN = [-7, -5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 8]

def broken_somewhere?(g)
  any?(
    fn(a)
      any?(
        fn(b)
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
          n = worth(g[:tree][:goal], a, b)
          held = if g[:tree][:kind] == 0
            n != 0
          else
            n >= 0 and n <= 5
          end
          here and not held
        end,
        SPAN
      )
    end,
    SPAN
  )
end

def judged_goals(from, trees)
  walk = reduce(
    fn(acc, _i)
      {seed: next_seed(acc[:seed]), seeds: append(acc[:seeds], [acc[:seed]])}
    end,
    {seed: from, seeds: []},
    range(0, trees)
  )
  flat_map(
    walk[:seeds],
    fn(s)
      b = built(some_tree(s, 2))
      map(
        fn(g)
          {
            proved: certificate(b[:f], g[:goal]) != nil,
            broken: broken_somewhere?(g),
            g:
          }
        end,
        b[:goals]
      )
    end
  )
end

test "no goal is proved that some run breaks, over 1,200 generated goals, and many true ones are proved"
  js = judged_goals(41, 300)
  assert length(js) == 1200
  assert filter((j) -> j[:proved] and j[:broken], js) == []
  proved = length(filter((j) -> j[:proved], js))
  sound = length(filter((j) -> not j[:broken], js))
  assert proved * 10 > sound * 9
  assert length(filter((j) -> j[:broken], js)) > 300
end

def only_block(types, insts)
  {
    "types" => types,
    "blocks" => [
      {"insts" => insts, "term" => {"kind" => "ret"}, "catch" => nil}
    ]
  }
end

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
  branch = fn(types, op)
    {
      "types" => types,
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
  assert certificate(branch({}, "<"), small) != nil
  assert certificate(branch({"0" => "Int"}, "<"), small) != nil
  assert get(
    said_by(branch({}, "<"), made_by(branch({}, "<")), [], 2, false),
    :all
  ) == []
  assert length(
    get(
      said_by(
        branch({"0" => "Int"}, "<"),
        made_by(branch({"0" => "Int"}, "<")),
        [],
        2,
        false
      ),
      :all
    )
  ) == 1
  assert certificate(branch({}, "<"), low).nil?
end

test "the checker trusts no search: a made-up, empty, negative or misplaced certificate is refused"
  b = built(some_tree(41, 2))
  real = find(b[:goals], (g) -> certificate(b[:f], g[:goal]) != nil)
  proof = certificate(b[:f], real[:goal])
  assert accepts?(b[:f], real[:goal], proof)
  assert not accepts?(b[:f], real[:goal], [])
  assert not accepts?(b[:f], real[:goal], map((_c) -> {}, proof))
  assert not accepts?(b[:f], real[:goal], map((_c) -> {0 => -1}, proof))
  assert not accepts?(b[:f], real[:goal], map((_c) -> {999 => 1}, proof))
  over = (n) -> at_least(value("a"), constant(n))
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
