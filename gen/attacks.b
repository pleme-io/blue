@moduledoc """
attacks: the prover attacked with whole programs. Defs are drawn as source text, tests around one word that may fail, `blue check` says which goals it proves, and each def runs at the edges of what a caller may hand it. A def whose every goal is proved and that still fails is a wrong yes: it goes into `gen/watched.b` as the next `found_N`.
"""

use("moji", %i[includes lines])
use("ran", %i[pick seeds])
use("shisutemu", %i[status_of stdout_of])
use("tesuto", [:needs_blue])

# What an attack is made of. ─────────────────────────────────────────────

@doc """
deep: the seed of the k-th part of what a seed draws.

    deep(5, 1) == deep(5, 2) #=> false
"""
def deep(seed, k)
  (seed * 69069 + k * 104_729 + 1) % 4_294_967_296
end

@doc """
one_of: one of a list of ways, picked by a seed and only then built.

    one_of(3, [() -> "a"]) #=> "a"
"""
def one_of(seed, ways)
  way = pick(seed, ways)
  way()
end

@doc """
CONSTANTS: The numbers that a made-up program may hold.
"""
CONSTANTS = %w[0 1 2 3 5 -1 -2 64 9_007_199_254_740_993]

@doc """
number: a number as source: a parameter, a constant, or a sum, a difference, a multiple, a remainder or a length of one.
"""
def number(seed, depth)
  sub = (k) -> number(deep(seed, k), depth - 1)
  c = pick(deep(seed, 9), CONSTANTS)
  if depth == 0
    pick(seed, ["a", "b", "a", c])
  else
    one_of(
      seed,
      [
        () -> "a",
        () -> "b",
        () -> c,
        () -> "(#{sub(1)} + #{c})",
        () -> "(#{sub(1)} - #{sub(2)})",
        () -> "(#{sub(1)} * #{c})",
        () -> "(#{sub(1)} % #{pick(deep(seed, 8), %w[2 3 -2 b])})",
        () -> "length(xs)",
        () -> "length(append(xs, [1]))",
        () -> "length(cons(a, xs))"
      ]
    )
  end
end

@doc """
asked: a test as source, over the numbers and the list.
"""
def asked(seed, depth)
  sub = (k) -> asked(deep(seed, k), depth - 1)
  op = pick(deep(seed, 5), %w[< > <= >= == !=])
  two = () -> "#{number(deep(seed, 3), 1)} #{op} #{number(deep(seed, 4), 1)}"
  plain = [
    two,
    two,
    () -> "a #{op} 0",
    () -> "integer?(a)",
    () -> "integer?(b)",
    () -> "list?(xs)",
    () -> "empty?(xs)",
    () -> "xs != []",
    () -> "length(xs) #{op} 1"
  ]
  if depth == 0
    one_of(seed, plain)
  else
    one_of(
      seed,
      append(
        plain,
        [
          () -> "(#{sub(1)} and #{sub(2)})",
          () -> "(#{sub(1)} or #{sub(2)})",
          () -> "not (#{sub(1)})"
        ]
      )
    )
  end
end

@doc """
aim: the word an attack hopes to break, as source.
"""
def aim(seed)
  x = number(deep(seed, 1), 2)
  y = number(deep(seed, 2), 1)
  pick(
    seed,
    [
      "1 / #{x}",
      "1 / #{x}",
      "#{x} + #{y}",
      "#{x} - #{y}",
      "#{x} * 2",
      "5 % #{x}",
      "shift_left(1, #{x})",
      "butlast(xs)",
      "butlast(cons(a, xs))",
      "butlast(drop(1, xs))",
      "raise(:reached, \"here\")"
    ]
  )
end

@doc """
body: tests around an aim, with now and then a name bound again on the way.
"""
def body(seed, depth)
  sub = (k) -> body(deep(seed, k), depth - 1)
  guard = asked(deep(seed, 6), 1)
  bound = (d) -> number(deep(seed, 7), d)
  when_so = () -> join_lines(["if #{guard}", sub(1), "end"])
  if depth == 0
    aim(seed)
  else
    one_of(
      seed,
      [
        when_so,
        when_so,
        () -> join_lines(["if #{guard}", "0", "else", sub(1), "end"]),
        () -> join_lines(["if #{guard}", sub(1), "else", sub(2), "end"]),
        () -> join_lines(["a = #{bound(1)}", sub(1)]),
        fn()
          join_lines(["b = if #{guard}", bound(0), "else", "1", "end", sub(1)])
        end,
        () -> join_lines(["xs = drop(1, xs)", sub(1)])
      ]
    )
  end
end

@doc """
program: one def for each seed, `t0` and on, and a list of them all to run.
"""
def program(drawn, runner)
  names = map((i) -> "t#{i}", range(0, length(drawn)))
  defs = map(
    fn(i)
      unlines(
        ["@proof :audit", "def #{names[i]}(a, b, xs)", body(drawn[i], 3), "end"]
      )
    end,
    range(0, length(drawn))
  )
  runs = map((n) -> "  [\"#{n}\", #{n}]", names)
  unlines(
    [
      runner,
      unlines(defs),
      "def main()",
      "runs([",
      join(runs, unlines([","])),
      "])",
      "end"
    ]
  )
end

# What is held against the prover. ───────────────────────────────────────

@doc """
OWED: the goal each way of failing breaks. Any other failure is a value of the wrong kind, which is another fault.
"""
OWED = {
  "division_by_zero" => "nonzero",
  "integer_overflow" => "overflow",
  "out_of_range" => "in_range",
  "native_fn" => "nonempty",
  "reached" => "raise_reached"
}

@doc """
unpaid: the goals of a kind that `blue check` leaves unproved in a def.

    unpaid(["a.b:2: proof audit: t1 goal nonzero: the number is not zero"], "t1", "nonzero") #=> 1
    unpaid(["a.b:2: proof audit: t1 goal nonzero: the number is not zero (proved)"], "t1", "nonzero") #=> 0
"""
def unpaid(said, name, goal)
  length(
    filter(
      fn(l)
        includes(l, "audit: #{name} goal #{goal}: ") and
          not ends_with?(l, "(proved)")
      end,
      said
    )
  )
end

@doc """
wrong_yeses: each failure of a run that no unproved goal of its kind had foretold, as the run wrote it.

    wrong_yeses(["a.b:2: proof audit: t1 goal nonzero: the number is not zero (proved)"], ["t1|division_by_zero|0 0 []"]) #=> ["t1|division_by_zero|0 0 []"]
    wrong_yeses(["a.b:2: proof audit: t1 goal nonzero: the number is not zero"], ["t1|division_by_zero|0 0 []"]) #=> []
    wrong_yeses([], ["t1|type_mismatch|0 0 []"]) #=> []
"""
def wrong_yeses(said, ran)
  filter(
    fn(l)
      parts = split(l, "|")
      goal = get(OWED, parts[1])
      goal != nil and unpaid(said, parts[0], goal) == 0
    end,
    ran
  )
end

@doc """
runner: The program that runs the made-up ones.
"""
def runner()
  read_file(path_join(getenv("GEN_ROOT", "."), "gen/fixtures/attack-runner.b"))
end

@doc """
checked: What the checker says of a program.
"""
def checked(source)
  path = path_join(temp_dir("attacks"), "attacks.b")
  write_program(path, source)
  exec_capture(self_exe, "fmt", "--write", path)
  {path:, out: exec_capture(self_exe, "check", path)}
end

@doc """
OPENED: the seeds that once drew a wrong yes, each kept for good.
"""
OPENED = [3_016_374_206, 1_361_215_360, 3_428_435_002, 3_002_446_583]

@doc """
attacked: what `blue check` says of the defs drawn from a list of seeds, and each way a run of them failed, both as lines.
"""
def attacked(drawn)
  said = checked(program(drawn, runner))
  ran = exec_capture(self_exe, "run", "--quiet", said.path)
  {
    ok: status_of(said.out) == 0 and status_of(ran) == 0,
    said: lines(stdout_of(said.out)),
    ran: map(
      (l) -> replace(l, "\"", ""),
      filter((l) -> includes(l, "|"), lines(stdout_of(ran)))
    )
  }
end

@doc """
foretold: the failures that an unproved goal had foretold.

    foretold(["a.b:2: proof audit: t1 goal nonzero: the number is not zero"], ["t1|division_by_zero|0 0 []", "t1|type_mismatch|0 0 []"]) #=> ["t1|division_by_zero|0 0 []"]
"""
def foretold(said, ran)
  bad = wrong_yeses(said, ran)
  filter((l) -> get(OWED, split(l, "|")[1]) != nil and not member?(l, bad), ran)
end

@doc """
main: Attacks the prover with made-up programs, and prints every wrong yes.
"""
def main()
  n = to_int!(getenv("ATTACKS", "200"))
  a = attacked(seeds(to_int!(getenv("SEED", "11")), n))
  bad = wrong_yeses(a.said, a.ran)
  print(
    "#{n} defs, #{length(foretold(a.said, a.ran))} failures foretold, #{length(bad)} wrong yeses"
  )
  map(print, bad)
  nil
end

test "no drawn def fails in a way its goals had not foretold, and a prover that says yes to everything is caught"
  needs_blue(self_exe)
  a = attacked(append(seeds(11, 40), OPENED))
  told = foretold(a.said, a.ran)
  assert a.ok
  assert wrong_yeses(a.said, a.ran) == []
  assert length(told) > 20
  assert wrong_yeses(map((l) -> "#{l} (proved)", a.said), told) == told
end

test "the same seed draws the same defs, another draws others, and no seed draws none"
  assert program(seeds(5, 3), "") == program(seeds(5, 3), "")
  assert program(seeds(5, 3), "") != program(seeds(6, 3), "")
  assert not includes(program([], ""), "@proof")
end

test "a file of 3,000 defs is judged to its end: the work grows with the file, not with its square"
  needs_blue(self_exe)
  source = unlines(
    map(
      (i) -> unlines(["@proof :audit", "def f#{i}(a)", "  1 / a", "end"]),
      range(0, 3000)
    )
  )
  out = checked(source).out
  assert status_of(out) == 0
  assert includes(stdout_of(out), "3000 def(s) judged")
end
