@moduledoc """
watched: three watched cases for every claim the IR can make (`crates/blue-lang-ir/src/goals.rs`): `CLAIM_proved` must be proved, `CLAIM_broken` must be owed, because a run breaks it, and `CLAIM_unread` must be said to be out of the prover's sight. A prover that quietly stops proving, or that calls its own gap the def's fault, turns this red. The words of the output may change; which of the three a case is may not.

The file also keeps the soundness ledger: each time the prover paid a goal that a run breaks, a wrong yes, its def stays here as `found_N` with a row in `FOUND`. The prover must never pay it again, and `docs/SOUNDNESS.md` is rendered from the rows. A row that is `mended` holds the change to blue that made the yes a right one: its run must not break any more.
"""

use("junjo", [:sort])
use("moji", %i[includes lines strip_prefix substring])
use("retsu", %i[first flat_map])
use("shisutemu", %i[status_of stdout_of])
use("tesuto", [:needs_blue])

@doc """
ANSWERS: What the prover can say.
"""
ANSWERS = %w[proved broken unread]

@doc """
MOST: The largest whole number.
"""
MOST = 9_223_372_036_854_775_807

# What the prover does not see into: another definition's answer. ────────

@doc """
same: The value itself. The prover cannot see through it.
"""
def same(x)
  x
end

# The cases. ─────────────────────────────────────────────────────────────

@proof :audit
@doc """
fits_proved: A sum that always fits.
"""
def fits_proved(a)
  if integer?(a)
    if a < 10
      if a > 0
        a + 1
      end
    end
  end
end

@proof :audit
@doc """
fits_broken: A sum that may not fit.
"""
def fits_broken(a, b)
  a + b
end

@proof :audit
@doc """
fits_unread: A value the prover cannot judge.
"""
def fits_unread(a)
  round(a)
end

@proof :audit
@doc """
nonzero_proved: A division that is never by zero.
"""
def nonzero_proved(a)
  if a == 0
    0
  else
    1 / a
  end
end

@proof :audit
@doc """
nonzero_broken: A division that may be by zero.
"""
def nonzero_broken(a)
  1 / a
end

@proof :audit
@doc """
nonzero_unread: A division the prover cannot judge.
"""
def nonzero_unread(a)
  1 / same(a)
end

@proof :audit
@doc """
atleast_proved: A second item that is always there.
"""
def atleast_proved(xs)
  if length(xs) >= 2
    second(xs)
  end
end

@proof :audit
@doc """
atleast_broken: A second item that may be missing.
"""
def atleast_broken(xs)
  second(xs)
end

@proof :audit
@doc """
atleast_unread: A second item the prover cannot judge.
"""
def atleast_unread(xs)
  second(same(xs))
end

@proof :audit
@doc """
within_proved: A shift that is always in range.
"""
def within_proved(n)
  if integer?(n)
    if n >= 0
      if n < 64
        shift_left(1, n)
      end
    end
  end
end

@proof :audit
@doc """
within_broken: A shift that may be out of range.
"""
def within_broken(n)
  shift_left(1, n)
end

@proof :audit
@doc """
within_unread: A shift the prover cannot judge.
"""
def within_unread(n)
  shift_left(1, same(n))
end

@proof :audit
@doc """
bytes_proved: Bytes that are always bytes.
"""
def bytes_proved()
  bytes_text([104, 105])
end

@proof :audit
@doc """
bytes_broken: A number that may be no byte.
"""
def bytes_broken(n)
  bytes_text([104, n])
end

@proof :audit
@doc """
bytes_unread: Bytes the prover cannot judge.
"""
def bytes_unread(ns)
  bytes_text(same(ns))
end

@proof :audit
@doc """
reads_proved: A text that always reads as a number.
"""
def reads_proved()
  to_int!("42")
end

@proof :audit
@doc """
reads_broken: A text that may be no number.
"""
def reads_broken(s)
  to_int!(s)
end

@proof :audit
@doc """
reads_unread: A text the prover cannot judge.
"""
def reads_unread(s)
  to_int!(same(s))
end

@proof :audit
@doc """
has_proved: A field that is always there.
"""
def has_proved()
  r = {name: "a"}
  r.name
end

@proof :audit
@doc """
has_broken: A field that may be missing.
"""
def has_broken(r)
  r.name
end

@proof :audit
@doc """
has_unread: A field the prover cannot judge.
"""
def has_unread(r)
  same(r).name
end

@proof :audit
@doc """
unreached_proved: An error that can never come.
"""
def unreached_proved(a)
  if a < 1
    if a > 2
      raise(:odd, "below 1 and above 2")
    end
  end
end

@proof :audit
@doc """
unreached_broken: An error that can come.
"""
def unreached_broken(a)
  if a < 1
    raise(:odd, "below 1")
  end
end

@proof :audit
@doc """
unreached_unread: An error the prover cannot judge.
"""
def unreached_unread(a)
  if same(a)
    raise(:odd, "same said so")
  end
end

# A run that breaks each broken case, and one that each other case stands. ──

@doc """
BREAKS: A call that breaks each goal, to show that the no was right.
"""
BREAKS = {
  "fits" => () -> fits_broken(MOST, 1),
  "nonzero" => () -> nonzero_broken(0),
  "atleast" => () -> atleast_broken([1]),
  "within" => () -> within_broken(64),
  "bytes" => () -> bytes_broken(300),
  "reads" => () -> reads_broken("forty two"),
  "has" => () -> has_broken({nome: "a"}),
  "unreached" => () -> unreached_broken(0)
}

@doc """
STANDS: Calls that hold each goal, to show that the yes was right.
"""
STANDS = {
  "fits" => [() -> fits_proved(9), () -> fits_unread(2.5)],
  "nonzero" => [() -> nonzero_proved(0), () -> nonzero_unread(2)],
  "atleast" => [() -> atleast_proved([]), () -> atleast_unread([1, 2])],
  "within" => [() -> within_proved(63), () -> within_unread(3)],
  "bytes" => [() -> bytes_proved, () -> bytes_unread([104])],
  "reads" => [() -> reads_proved, () -> reads_unread("42")],
  "has" => [() -> has_proved, () -> has_unread({name: "a"})],
  "unreached" => [() -> unreached_proved(0), () -> unreached_unread(false)]
}

@doc """
breaks?: Whether a call fails.
"""
def breaks?(f)
  f()
  false
rescue _
  true
end

# The soundness ledger: every wrong yes, as a def the prover once paid. ──

@proof :audit
@doc """
found_1: A wrong yes: large numbers that round.
"""
def found_1(a, b)
  if integer?(a) and a <= b and b <= 9_007_199_254_740_992
    1 / (9_007_199_254_740_993 - a)
  end
end

@proof :audit
@doc """
found_2: A wrong yes: a half in place of a whole number.
"""
def found_2(n: Int)
  if n > 0
    1 / (2 * n - 1)
  end
end

@proof :audit
@doc """
found_3: A wrong yes: a value that is not itself.
"""
def found_3(a, b)
  if a != a
    1 / b
  end
end

@proof :audit
@doc """
found_4: A wrong yes: a thing that is not empty and has no length.
"""
def found_4(s)
  if not empty?(s)
    1 / length(s)
  end
end

@proof :audit
@doc """
found_5: A wrong yes: a length after something was put in front.
"""
def found_5(x)
  1 / (length(cons(1, x)) - length(x))
end

@proof :audit
@doc """
found_6: A wrong yes: a list that is not empty and is no list.
"""
def found_6(xs)
  if xs != []
    butlast(xs)
  end
end

@proof :audit
@doc """
found_7: A wrong yes: a name that was given a new value in one branch.
"""
def found_7(a, b)
  if integer?(b)
    a = 1
    a
  else
    5 % (a - 2)
  end
end

@doc """
FOUND: Every wrong yes that was found, with its story.
"""
FOUND = [
  {
    id: 1,
    on: "2026-12-30",
    goal: "nonzero",
    believed: "a comparison is exact",
    shown: "an Int and a float compare as floats, so 2^53 + 1 is at most 2^53",
    run: () -> found_1(9_007_199_254_740_993, 9007199254740992.0),
    mended: "2027-01-01: an Int and a float compare as the numbers they are"
  },
  {
    id: 2,
    on: "2026-12-30",
    goal: "nonzero",
    believed: "a parameter declared `Int` is one",
    shown: "nothing holds a caller to it when the program runs, so it may be a half",
    run: () -> found_2(json_parse("0.5"))
  },
  {
    id: 3,
    on: "2026-12-30",
    goal: "nonzero",
    believed: "two unequal numbers lie one above the other",
    shown: "a NaN is unequal to itself and lies nowhere",
    run: () -> found_3(not_a_number, 0)
  },
  {
    id: 4,
    on: "2026-12-30",
    goal: "nonzero",
    believed: "what is not `empty?` has a length above 0",
    shown: "the empty string is not `empty?`, and its length is 0",
    run: () -> found_4("")
  },
  {
    id: 5,
    on: "2026-12-30",
    goal: "nonzero",
    believed: "`cons(1, x)` is one longer than `x`",
    shown: "`cons(1, \"ab\")` holds 2 items",
    run: () -> found_5("ab")
  },
  {
    id: 6,
    on: "2026-12-30",
    goal: "nonempty",
    believed: "what is not `[]` holds an item",
    shown: "nil is not `[]`, and `butlast` of nil raises",
    run: () -> found_6(nil)
  },
  {
    id: 7,
    on: "2026-12-31",
    goal: "nonzero",
    believed: "`else` reads the value `if` gave a name",
    shown: "each branch starts from the names that held before the test",
    run: () -> found_7(2, json_parse("0.5"))
  }
]

@doc """
not_a_number: A number that is no number.
"""
def not_a_number()
  huge = 1.0e308 * 10
  huge - huge
end

@doc """
paid_again: the rows of the ledger whose goal the prover pays once more, or says nothing of, by the def that holds them.

    paid_again([{id: 1, goal: "nonzero"}], "a.b:2: proof audit: found_1 goal nonzero: the number is not zero (proved)") #=> ["found_1"]
    paid_again([{id: 1, goal: "nonzero"}], "a.b:2: proof audit: found_1 goal nonzero: the number is not zero") #=> []
    paid_again([{id: 1, goal: "nonzero"}], "") #=> ["found_1"]
"""
def paid_again(rows, out)
  map(
    (r) -> "found_#{r.id}",
    filter(
      fn(r)
        own = filter(
          (l) -> includes(l, "audit: found_#{r.id} goal #{r.goal}: "),
          lines(out)
        )
        own == [] or any?((l) -> ends_with?(l, "(proved)"), own)
      end,
      rows
    )
  )
end

@doc """
unrecorded: the defs a source keeps as a wrong yes and the ledger has no row for, and the rows with no def.

    unrecorded([{id: 1}], unlines(["def found_1(a)", "def found_2(a)"])) #=> ["found_2"]
    unrecorded([{id: 1}, {id: 2}], "def found_1(a)") #=> ["found_2"]
"""
def unrecorded(rows, source)
  kept = map(
    (l) -> first(split(strip_prefix(l, "def "), "(")),
    filter((l) -> starts_with?(l, "def found_"), lines(source))
  )
  told = map((r) -> "found_#{r.id}", rows)
  append(
    filter((k) -> not member?(k, told), kept),
    filter((t) -> not member?(t, kept), told)
  )
end

@doc """
by_month: how many wrong yeses each month found, the first month first.

    by_month([{on: "2026-12-30"}, {on: "2027-01-02"}, {on: "2026-12-31"}]) #=> [["2026-12", 2], ["2027-01", 1]]
    by_month([]) #=> []
"""
def by_month(rows)
  months = map((r) -> substring(r.on, 0, 7), rows)
  map((m) -> [m, length(filter((x) -> x == m, months))], sort(distinct(months)))
end

@doc """
page: the soundness ledger as a page.
"""
def page(rows)
  unlines(
    append(
      [
        "---",
        "kind: reference",
        "summary: every goal the prover paid and a run broke, by month, with what it believed and what blue does (generated)",
        "---",
        "",
        "# The soundness ledger",
        "",
        "Rendered from `gen/watched.b` by `nix run .#regen`.",
        "",
        "A **wrong yes** is a goal the prover paid and a run breaks. Each one ever found is a",
        "row here, and its def stays in `gen/watched.b`, where the prover must never pay it",
        "again. How goals are paid: [OBLIGATION-ENGINES.md](OBLIGATION-ENGINES.md).",
        "",
        "| Month | Wrong yeses found |",
        "|---|---|"
      ],
      map((m) -> "| #{m[0]} | #{m[1]} |", by_month(rows)),
      [
        "",
        "| # | Found | The goal | What the prover believed | What blue does |",
        "|---|---|---|---|---|"
      ],
      map(
        (r) -> "| #{r.id} | #{r.on} | #{r.goal} | #{r.believed} | #{r.shown} |",
        rows
      )
    )
  )
end

@doc """
main: Writes the page on what the prover can be trusted with.
"""
def main()
  write_file(getenv("GEN_OUT", "docs/SOUNDNESS.md"), page(FOUND))
end

# The gate. ──────────────────────────────────────────────────────────────

@doc """
claims: every claim the IR can make, read from the enum that names them, in lower case.

    claims(unlines(["pub enum Claim {", "    Fits {", "        result: ValueId,", "    },", "    NonZero {", "    },", "}", "    Other {"])) #=> ["fits", "nonzero"]
    claims("") #=> []
"""
def claims(source)
  after = split(source, "pub enum Claim {")
  if length(after) < 2
    []
  else
    body = first(split(after[1], unlines(["", "}"])))
    map(
      (l) -> downcase(first(split(trim(l), " "))),
      filter(
        fn(l)
          starts_with?(l, "    ") and
            not starts_with?(l, "     ") and
            ends_with?(l, " {")
        end,
        lines(body)
      )
    )
  end
end

@doc """
said_of: what `blue check` said of a def's one goal: "proved", "unread", or "broken" for one that is owed; nil for a def with no goal line.

    said_of("a.b:3: proof audit: f goal nonzero: the number is not zero (proved)", "f") #=> "proved"
    said_of("a.b:3: proof audit: f goal nonzero: the number is not zero (not read)", "f") #=> "unread"
    said_of("a.b:3: proof audit: f goal nonzero: the number is not zero", "f") #=> "broken"
    said_of("", "f") #=> nil
"""
def said_of(out, name)
  own = filter((l) -> includes(l, "proof audit: #{name} goal "), lines(out))
  if length(own) != 1
    nil
  elsif ends_with?(own[0], "(proved)")
    "proved"
  elsif ends_with?(own[0], "(not read)")
    "unread"
  else
    "broken"
  end
end

@doc """
wrong: every case that is missing or that the prover answers with another of the three, one line each.

    wrong(["has"], "")[0] #=> "has_proved: no case, or more than one goal in it"
"""
def wrong(claims, out)
  flat_map(
    claims,
    fn(c)
      flat_map(
        ANSWERS,
        fn(answer)
          name = "#{c}_#{answer}"
          said = said_of(out, name)
          if said.nil?
            ["#{name}: no case, or more than one goal in it"]
          elsif said != answer
            ["#{name}: the prover says #{said}"]
          else
            []
          end
        end
      )
    end
  )
end

@doc """
goals_source: The Rust file with the goals.
"""
def goals_source()
  read_file(
    path_join(getenv("GEN_ROOT", "."), "crates/blue-lang-ir/src/goals.rs")
  )
end

test "every claim the IR can make has a run that breaks it, and runs its other two cases stand"
  named = claims(goals_source)
  assert length(named) > 7
  assert sort(map(first, map_entries(BREAKS))) == sort(named)
  assert sort(map(first, map_entries(STANDS))) == sort(named)
  assert filter((e) -> not breaks?(e[1]), map_entries(BREAKS)) == []
  assert filter((e) -> any?(breaks?, e[1]), map_entries(STANDS)) == []
end

test "the prover proves, owes and says it cannot read, each where it must, twice the same"
  needs_blue(self_exe)
  here = path_join(getenv("GEN_ROOT", "."), "gen/watched.b")
  ask = () -> exec_capture(self_exe, "check", here)
  said = ask()
  assert status_of(said) == 0
  assert wrong(claims(goals_source), stdout_of(said)) == []
  assert stdout_of(ask()) == stdout_of(said)
end

@doc """
out_of: What the audit prints, for the tests.
"""
def out_of(answers)
  unlines(
    map(
      fn(a)
        "a.b:1: proof audit: has_#{a[0]} goal field_present: the record carries the field `name`#{a[1]}"
      end,
      answers
    )
  )
end

test "a prover that says no to everything, or yes to everything, or blames the def for its own gap, is caught"
  good = [["proved", " (proved)"], ["broken", ""], ["unread", " (not read)"]]
  assert wrong(["has"], out_of(good)) == []
  assert wrong(["has"], out_of(map((a) -> [a[0], ""], good))) ==
    ["has_proved: the prover says broken", "has_unread: the prover says broken"]
  assert wrong(["has"], out_of(map((a) -> [a[0], " (proved)"], good))) ==
    ["has_broken: the prover says proved", "has_unread: the prover says proved"]
end

test "a claim with a case missing is named"
  assert wrong(["has"], out_of([["proved", " (proved)"], ["broken", ""]])) ==
    ["has_unread: no case, or more than one goal in it"]
  assert wrong(["new_claim"], "") ==
    map((a) -> "new_claim_#{a}: no case, or more than one goal in it", ANSWERS)
end

test "each wrong yes is broken by its run, and the ledger counts the runs that broke"
  map((r) -> assert [r.id, breaks?(r.run)] == [r.id, r[:mended].nil?], FOUND)
  assert reduce((n, m) -> n + m[1], 0, by_month(FOUND)) == length(FOUND)
end

test "a wrong yes with no row, and a row with no def, is named"
  source = read_file(path_join(getenv("GEN_ROOT", "."), "gen/watched.b"))
  assert unrecorded(FOUND, source) == []
  assert unrecorded(drop(1, FOUND), source) == ["found_1"]
end

test "the prover pays no wrong yes again"
  needs_blue(self_exe)
  here = path_join(getenv("GEN_ROOT", "."), "gen/watched.b")
  assert paid_again(FOUND, stdout_of(exec_capture(self_exe, "check", here))) ==
    []
end

test "each row of the page has as many cells as its table's head", {
  kind: :rendering
}
  rows = filter((l) -> starts_with?(l, "| "), lines(page(FOUND)))
  cells = map((l) -> length(split(l, " | ")), rows)
  assert distinct(cells) == [2, 5]
  assert length(filter((n) -> n == 5, cells)) == length(FOUND) + 1
end

test "a ledger with no row is a page with no month, and the same rows are the same bytes"
  assert not includes(page([]), "| 20")
  assert page(FOUND) == page(FOUND)
end
