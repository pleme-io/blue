@doc """
pt: A place on a plane, in whole numbers.
"""
record pt(x: Int, y: Int)

@doc """
square: A number times itself.
"""
def square(x: Int) -> Int
  x * x
end

@doc """
sum_squares: The sum of the first squares.
"""
def sum_squares(n: Int, acc: Int) -> Int
  if n == 0
    acc
  else
    sum_squares(n - 1, acc + square(n))
  end
end

@doc """
The number at a place of the row where each is the sum of the two before it.
"""
def fib(n: Int) -> Int
  if n < 2
    n
  else
    fib(n - 1) + fib(n - 2)
  end
end

@doc """
small: Whether a number is below 3.
"""
def small(n: Int) -> Bool
  n < 3
end

@doc """
big: Whether a number is above 3.
"""
def big(n: Int) -> Bool
  n > 3
end

@doc """
pick: A number, or 0.
"""
def pick(b: Bool, x: Int) -> Int
  if b
    x
  else
    0
  end
end

@doc """
area: A float times two others.
"""
def area(r: Float) -> Float
  3.5 * r * r
end

@doc """
half: Half of a float.
"""
def half(x: Float) -> Float
  x / 2
end

@doc """
wide: Whether a float is above a whole number.
"""
def wide(x: Float, n: Int) -> Bool
  x > n
end

@doc """
shout: A text with a mark and a number.
"""
def shout(s: Str, n: Int) -> Str
  "#{s}!#{n}"
end

@doc """
width: How long a text is.
"""
def width(s: Str) -> Int
  length(s)
end

@doc """
twice: A text two times.
"""
def twice(s: Str) -> Str
  concat(s, s)
end

@doc """
bang: A text with a mark.
"""
def bang(s: Str) -> Str
  "#{s}!"
end

@doc """
grown: A list with one more number.
"""
def grown(xs: List(Int), n: Int) -> List(Int)
  append(xs, [n])
end

@doc """
doubled: A list with a number added two times.
"""
def doubled(xs: List(Int), n: Int) -> List(Int)
  append(xs, [n, n])
end

@doc """
tally: How long a list is.
"""
def tally(xs: List(Int)) -> Int
  count(xs)
end

@doc """
shifted: A point further right.
"""
def shifted(p: pt, d: Int) -> pt
  pt(**p, x: p.x + d)
end

@doc """
lifted: A point further up.
"""
def lifted(p: pt, d: Int) -> pt
  pt(**p, y: p.y + d)
end

@doc """
spread: The difference of a point's two numbers.
"""
def spread(p: pt) -> Int
  p.x - p.y
end

@doc """
hits: How many remainders a list holds.
"""
def hits(xs: List(Int), n: Int, acc: Int) -> Int
  if n == 0
    acc
  else
    hits(
      xs,
      n - 1,
      if member?(n % 7, xs)
        acc + 1
      else
        acc
      end
    )
  end
end

@doc """
drain: The sum of a list, item by item.
"""
def drain(xs: List(Int), acc: Int) -> Int
  if count(xs) == 0
    acc
  else
    drain(rest(xs), acc + first(xs))
  end
end

@doc """
gauge: A meter that is on or off, with a width and a count.
"""
record gauge(on: Bool, w: Float, n: Int)

@doc """
weighed: A gauge with more weight.
"""
def weighed(g: gauge, d: Float) -> gauge
  gauge(**g, w: g.w + d)
end

@doc """
switched: A gauge turned on or off.
"""
def switched(g: gauge) -> gauge
  gauge(**g, on: not g.on)
end

@doc """
lightened: A gauge with less weight.
"""
def lightened(g: gauge, d: Float) -> gauge
  gauge(**g, w: g.w - d)
end

@doc """
tag: A label with a number.
"""
record tag(label: Str, n: Int)

@doc """
bumped: A tag with a larger number.
"""
def bumped(t: tag, d: Int) -> tag
  tag(**t, n: t.n + d)
end

@doc """
shrunk: A tag with a smaller number.
"""
def shrunk(t: tag, d: Int) -> tag
  tag(**t, n: t.n - d)
end

@doc """
relabeled: A tag with a longer label.
"""
def relabeled(t: tag, s: Str) -> tag
  tag(**t, label: "#{t.label}#{s}")
end

@doc """
bag: A list of numbers with another number beside it.
"""
record bag(xs: List(Int), n: Int)

@doc """
pushed: A bag with one more number.
"""
def pushed(b: bag, x: Int) -> bag
  bag(**b, xs: append(b.xs, [x]))
end

@doc """
pushed_twice: A bag with a number added two times.
"""
def pushed_twice(b: bag, x: Int) -> bag
  bag(**b, xs: append(b.xs, [x, x]))
end

@doc """
tallied: A bag that knows how much it holds.
"""
def tallied(b: bag) -> bag
  bag(**b, n: count(b.xs))
end

@doc """
put_word: A map with one more word.
"""
def put_word(m: Map(Str, Int), k: Str, v: Int) -> Map(Str, Int)
  assoc(m, k, v)
end

@doc """
put_double: A map with a word and twice its number.
"""
def put_double(m: Map(Str, Int), k: Str, v: Int) -> Map(Str, Int)
  assoc(m, k, v * 2)
end

@doc """
looked_up: The number of a word, and the size of the map.
"""
def looked_up(m: Map(Str, Int), k: Str) -> Int
  get(m, k) + count(m)
end

@doc """
placed: A list with one more point.
"""
def placed(ps: List(pt), x: Int) -> List(pt)
  append(ps, [pt(x, -x)])
end

@doc """
placed_twice: A list with a point added two times.
"""
def placed_twice(ps: List(pt), x: Int) -> List(pt)
  append(ps, [pt(x, -x), pt(x, -x)])
end

@doc """
swept: One point from a list of points.
"""
def swept(ps: List(pt), i: Int, acc: pt) -> pt
  if i == count(ps)
    acc
  else
    swept(ps, i + 1, pt(acc.x + ps[i].x, acc.y * ps[i].y))
  end
end

@doc """
joined: Two lists of tags with an end.
"""
def joined(ts: List(tag), us: List(tag)) -> List(tag)
  append(append(ts, us), [tag("end", count(ts))])
end

@doc """
headed: The first tag, with the length of the list.
"""
def headed(ts: List(tag)) -> tag
  tag(**first(ts), n: count(ts))
end

@doc """
scaled: Every number times another.
"""
def scaled(xs: List(Int), k: Int) -> List(Int)
  map((x) -> x * k, xs)
end

@doc """
scaled_up: The same as `scaled` with one thing changed, to see that the change is noticed.
"""
def scaled_up(xs: List(Int), k: Int) -> List(Int)
  map((x) -> x * k + 1, xs)
end

@doc """
kept: The numbers above a limit.
"""
def kept(xs: List(Int), k: Int) -> List(Int)
  filter((x) -> x > k, xs)
end

@doc """
crossed: The sum of every product of two lists.
"""
def crossed(xs: List(Int), ys: List(Int)) -> Int
  reduce((a, x) -> a + reduce((b, y) -> b + x * y, 0, ys), 0, xs)
end

@doc """
nudged: Every point further right.
"""
def nudged(ps: List(pt), d: Int) -> List(pt)
  map((q) -> pt(q.x + d, q.y), ps)
end

@doc """
held: Every number times another, through a named function.
"""
def held(xs: List(Int), k: Int) -> List(Int)
  f = (x) -> x * k
  map(f, xs)
end

@doc """
held_up: The same as `held` with one thing changed, to see that the change is noticed.
"""
def held_up(xs: List(Int), k: Int) -> List(Int)
  f = (x) -> x * k + 1
  map(f, xs)
end

@doc """
picked: The numbers above a limit, through a named test.
"""
def picked(xs: List(Int), k: Int) -> List(Int)
  over = (x) -> x > k
  filter(over, xs)
end

@doc """
applied: A named function, called two times.
"""
def applied(a: Int, k: Int) -> Int
  f = (x) -> x + k
  f(a) + f(a * 2)
end

@doc """
add_to: A function that adds a number.
"""
def add_to(k: Int) -> Fn(Int) -> Int
  (x) -> x + k
end

@doc """
apply_to: A function called with a number.
"""
def apply_to(f: Fn(Int) -> Int, x: Int) -> Int
  f(x)
end

@doc """
offset: Two functions called and added.
"""
def offset(x: Int, j: Int) -> Int
  apply_to(add_to(2), x) + apply_to((y) -> y * j, x)
end

@doc """
offset_up: The same as `offset` with one thing changed, to see that the change is noticed.
"""
def offset_up(x: Int, j: Int) -> Int
  apply_to(add_to(3), x) + apply_to((y) -> y * j, x)
end

@doc """
move_by: A function that adds twice a number.
"""
def move_by(k: Int) -> Fn(Int) -> Int
  m = k * 2
  (x) -> x + m
end

@doc """
moved: Two functions that hold a local, called and added.
"""
def moved(x: Int, j: Int) -> Int
  m = j + 1
  apply_to(move_by(x), j) + apply_to((y) -> y * m, x)
end

@doc """
moved_up: The same as `moved` with one thing changed, to see that the change is noticed.
"""
def moved_up(x: Int, j: Int) -> Int
  m = j + 2
  apply_to(move_by(x), j) + apply_to((y) -> y * m, x)
end

@doc """
suffix_with: A function that puts a text around another.
"""
def suffix_with(t: Str) -> Fn(Str) -> Str
  (s) -> "#{t}#{s}#{t}"
end

@doc """
apply_str: A function called with a text.
"""
def apply_str(f: Fn(Str) -> Str, s: Str) -> Str
  f(s)
end

@doc """
framed: A text built by two functions.
"""
def framed(s: Str, n: Int) -> Str
  m = "#{n}"
  "#{apply_str(suffix_with(s), m)}#{apply_str((u) -> "#{u}#{m}", s)}"
end

@doc """
framed_up: The same as `framed` with one thing changed, to see that the change is noticed.
"""
def framed_up(s: Str, n: Int) -> Str
  m = "#{n}"
  "#{apply_str(suffix_with(s), m)}#{apply_str((u) -> "#{u}+#{m}", s)}"
end

@doc """
toward: A function that moves a point.
"""
def toward(q: pt, xs: List(Int)) -> Fn(pt) -> pt
  (p) -> pt(p.x + count(xs), q.y)
end

@doc """
apply_pt: A function called with a point.
"""
def apply_pt(f: Fn(pt) -> pt, p: pt) -> pt
  f(p)
end

@doc """
drawn: A point moved by a function.
"""
def drawn(q: pt, n: Int) -> pt
  apply_pt(toward(q, [n, n]), pt(n, n))
end

@doc """
drawn_up: The same as `drawn` with one thing changed, to see that the change is noticed.
"""
def drawn_up(q: pt, n: Int) -> pt
  apply_pt(toward(q, [n, n, n]), pt(n, n))
end

@doc """
grow_by: A function that adds a number to a list.
"""
def grow_by(k: Int) -> Fn(List(Int)) -> List(Int)
  (ys) -> append(ys, [k])
end

@doc """
apply_list: A function called with a list.
"""
def apply_list(f: Fn(List(Int)) -> List(Int), ys: List(Int)) -> List(Int)
  f(ys)
end

@doc """
grown_by: A list grown by two functions.
"""
def grown_by(xs: List(Int), k: Int) -> List(Int)
  apply_list(grow_by(k), apply_list((ys) -> append(ys, xs), xs))
end

@doc """
grown_by_up: The same as `grown_by` with one thing changed, to see that the change is noticed.
"""
def grown_by_up(xs: List(Int), k: Int) -> List(Int)
  apply_list(grow_by(k + 1), apply_list((ys) -> append(ys, xs), xs))
end

@doc """
keyed: A function that looks a word up.
"""
def keyed(k: Str) -> Fn(Map(Str, Int)) -> Int
  (m) -> get(m, k) + count(m)
end

@doc """
apply_map: A function called with a map.
"""
def apply_map(f: Fn(Map(Str, Int)) -> Int, m: Map(Str, Int)) -> Int
  f(m)
end

@doc """
keyed_sum: Two functions over a map, added.
"""
def keyed_sum(m: Map(Str, Int), k: Str) -> Int
  apply_map(keyed(k), m) + apply_map((n) -> count(n) * 10, m)
end

@doc """
keyed_sum_up: The same as `keyed_sum` with one thing changed, to see that the change is noticed.
"""
def keyed_sum_up(m: Map(Str, Int), k: Str) -> Int
  apply_map(keyed(k), m) + apply_map((n) -> count(n) * 100, m)
end

@doc """
shifted_by: A function that adds a point to a list.
"""
def shifted_by(d: Int) -> Fn(List(pt)) -> List(pt)
  (ps) -> append(ps, [pt(d, d)])
end

@doc """
apply_pts: A function called with a list of points.
"""
def apply_pts(f: Fn(List(pt)) -> List(pt), ps: List(pt)) -> List(pt)
  f(ps)
end

@doc """
fanned: A list of points grown by two functions.
"""
def fanned(ps: List(pt), d: Int) -> List(pt)
  apply_pts(shifted_by(d), apply_pts((qs) -> append(qs, ps), ps))
end

@doc """
fanned_up: The same as `fanned` with one thing changed, to see that the change is noticed.
"""
def fanned_up(ps: List(pt), d: Int) -> List(pt)
  apply_pts(shifted_by(d + 1), apply_pts((qs) -> append(qs, ps), ps))
end

@doc """
cubed: A number times itself two times.
"""
def cubed(x: Int) -> Int
  x * x * x
end

@doc """
cubing: A function that cubes and adds.
"""
def cubing(k: Int) -> Fn(Int) -> Int
  (x) -> cubed(x) + k
end

@doc """
cubed_sum: Two functions that call another definition.
"""
def cubed_sum(x: Int, k: Int) -> Int
  apply_to(cubing(k), x) + apply_to((y) -> cubed(y + 1), x)
end

@doc """
cubed_sum_up: The same as `cubed_sum` with one thing changed, to see that the change is noticed.
"""
def cubed_sum_up(x: Int, k: Int) -> Int
  apply_to(cubing(k), x) + apply_to((y) -> cubed(y + 2), x)
end

@doc """
scaled_all: A function that scales a list.
"""
def scaled_all(k: Int) -> Fn(List(Int)) -> List(Int)
  (ys) -> map((y) -> y * k, ys)
end

@doc """
rescaled: A list scaled by a function.
"""
def rescaled(xs: List(Int), k: Int) -> List(Int)
  apply_list(scaled_all(k), xs)
end

@doc """
rescaled_up: The same as `rescaled` with one thing changed, to see that the change is noticed.
"""
def rescaled_up(xs: List(Int), k: Int) -> List(Int)
  apply_list(scaled_all(k + 1), xs)
end

@doc """
curried: A function that gives a function.
"""
def curried(k: Int) -> Fn(Int) -> Fn(Int) -> Int
  (x) -> (y) -> x * k + y
end

@doc """
apply_curried: The function that such a one gives.
"""
def apply_curried(g: Fn(Int) -> Fn(Int) -> Int, x: Int) -> Fn(Int) -> Int
  g(x)
end

@doc """
uncurried: Such a function with both its numbers.
"""
def uncurried(x: Int, y: Int) -> Int
  apply_to(apply_curried(curried(3), x), y)
end

@doc """
uncurried_up: The same as `uncurried` with one thing changed, to see that the change is noticed.
"""
def uncurried_up(x: Int, y: Int) -> Int
  apply_to(apply_curried(curried(4), x), y)
end

@doc """
twice_after: A function that calls another one two times.
"""
def twice_after(k: Int) -> Fn(Fn(Int) -> Int, Int) -> Int
  (f, x) -> f(f(x + k))
end

@doc """
apply_twice: Such a function with the one it calls.
"""
def apply_twice(
  h: Fn(Fn(Int) -> Int, Int) -> Int,
  f: Fn(Int) -> Int,
  x: Int
) -> Int
  h(f, x)
end

@doc """
twiced: A function called two times on a number.
"""
def twiced(x: Int, m: Int) -> Int
  apply_twice(twice_after(1), (z) -> z * m, x)
end

@doc """
twiced_up: The same as `twiced` with one thing changed, to see that the change is noticed.
"""
def twiced_up(x: Int, m: Int) -> Int
  apply_twice(twice_after(2), (z) -> z * m, x)
end

@doc """
twice_of: A function that calls a given one two times.
"""
def twice_of(f: Fn(Int) -> Int) -> Fn(Int) -> Int
  (x) -> f(f(x))
end

@doc """
doubled_twice: A function called four times on a number.
"""
def doubled_twice(x: Int, k: Int) -> Int
  apply_to(twice_of(twice_of((y) -> y + k)), x)
end

@doc """
doubled_twice_up: The same with two calls, to see that the change is noticed.
"""
def doubled_twice_up(x: Int, k: Int) -> Int
  apply_to(twice_of((y) -> y + k), x)
end

@doc """
tagger: A function that puts a text around another two times.
"""
def tagger(t: Str) -> Fn(Str) -> Str
  wrap = (s) -> "#{t}#{s}#{t}"
  (u) -> wrap(wrap(u))
end

@doc """
tagged: A text with stars around it.
"""
def tagged(s: Str) -> Str
  apply_str(tagger("*"), s)
end

@doc """
tagged_up: The same as `tagged` with one thing changed, to see that the change is noticed.
"""
def tagged_up(s: Str) -> Str
  apply_str(tagger("+"), s)
end

@doc """
scaled_floats: Every float times another, and a little more.
"""
def scaled_floats(xs: List(Float), k: Float) -> List(Float)
  map((x) -> x * k + 0.25, xs)
end

@doc """
scaled_floats_up: The same as `scaled_floats` with one thing changed, to see that the change is noticed.
"""
def scaled_floats_up(xs: List(Float), k: Float) -> List(Float)
  map((x) -> x * k + 1.25, xs)
end

@doc """
no_floats: A list with no floats.
"""
def no_floats() -> List(Float)
  []
end

@doc """
kept_floats: The floats above a limit.
"""
def kept_floats(xs: List(Float), t: Float) -> List(Float)
  filter((x) -> x > t, xs)
end

@doc """
float_total: The sum of floats.
"""
def float_total(xs: List(Float)) -> Float
  reduce((a, x) -> a + x, 0.0, xs)
end

@doc """
halves: Half of every number.
"""
def halves(xs: List(Int)) -> List(Float)
  map((x) -> x * 0.5, xs)
end

@doc """
nested_count: How many floats the lists hold together.
"""
def nested_count(xss: List(List(Float))) -> Int
  count(flatten(xss))
end
