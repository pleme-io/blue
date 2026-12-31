@moduledoc """
watched: three watched cases for every claim the IR can make (`crates/blue-lang-ir/src/goals.rs`): `CLAIM_proved` must be proved, `CLAIM_broken` must be owed, because a run breaks it, and `CLAIM_unread` must be said to be out of the prover's sight. A prover that quietly stops proving, or that calls its own gap the def's fault, turns this red. The words of the output may change; which of the three a case is may not.
"""

use("junjo", [:sort])
use("moji", %i[includes lines])
use("retsu", %i[first flat_map])
use("shisutemu", %i[status_of stdout_of])
use("tesuto", [:needs_blue])

ANSWERS = %w[proved broken unread]

MOST = 9_223_372_036_854_775_807

# What the prover does not see into: another definition's answer. ────────

def same(x)
  x
end

# The cases. ─────────────────────────────────────────────────────────────

@proof :audit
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
def fits_broken(a, b)
  a + b
end

@proof :audit
def fits_unread(a)
  round(a)
end

@proof :audit
def nonzero_proved(a)
  if a == 0
    0
  else
    1 / a
  end
end

@proof :audit
def nonzero_broken(a)
  1 / a
end

@proof :audit
def nonzero_unread(a)
  1 / same(a)
end

@proof :audit
def atleast_proved(xs)
  if length(xs) >= 2
    second(xs)
  end
end

@proof :audit
def atleast_broken(xs)
  second(xs)
end

@proof :audit
def atleast_unread(xs)
  second(same(xs))
end

@proof :audit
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
def within_broken(n)
  shift_left(1, n)
end

@proof :audit
def within_unread(n)
  shift_left(1, same(n))
end

@proof :audit
def bytes_proved()
  bytes_text([104, 105])
end

@proof :audit
def bytes_broken(n)
  bytes_text([104, n])
end

@proof :audit
def bytes_unread(ns)
  bytes_text(same(ns))
end

@proof :audit
def reads_proved()
  to_int!("42")
end

@proof :audit
def reads_broken(s)
  to_int!(s)
end

@proof :audit
def reads_unread(s)
  to_int!(same(s))
end

@proof :audit
def has_proved()
  r = {name: "a"}
  r.name
end

@proof :audit
def has_broken(r)
  r.name
end

@proof :audit
def has_unread(r)
  same(r).name
end

@proof :audit
def unreached_proved(a)
  if a < 1
    if a > 2
      raise(:odd, "below 1 and above 2")
    end
  end
end

@proof :audit
def unreached_broken(a)
  if a < 1
    raise(:odd, "below 1")
  end
end

@proof :audit
def unreached_unread(a)
  if same(a)
    raise(:odd, "same said so")
  end
end

# A run that breaks each broken case, and one that each other case stands. ──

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

def breaks?(f)
  f()
  false
rescue _
  true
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
