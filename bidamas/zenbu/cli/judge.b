@moduledoc """
judge: what `blue check --fix` may decide without a person, and in what order it offers the rest. The check stage proves and measures each fix on a copy of the file; this program holds the list of fixes that are never applied, the criteria that order fixes of one worth, and the question a missing fact asks.

    ranked([])                       #=> []
    barred("B0099", {"writes" => []}) #=> "it grants access"
"""

use("junjo", [:sort_lists])

@doc """
UNWRITTEN: What stands where a repair leaves something for the author to say.
"""
UNWRITTEN = ":unwritten"

@doc """
NEVER: the rules whose fix is always a person's, each with why.
"""
NEVER = {
  "B0007" => "a waiver says why a person accepts a fault",
  "B0069" => "it claims a security control",
  "B0099" => "it grants access",
  "B0100" => "a waiver says why a person accepts a fault"
}

@doc """
CRITERIA: what orders two fixes that are both right, first difference first: what is measured, and what is said of the better one. The last makes the order total.
"""
CRITERIA = [
  ["gaps", "it leaves nothing for you to fill"],
  ["findings", "it adds fewer findings"],
  ["access", "it adds fewer imports and less access"],
  ["names", "it adds fewer names for what another word already does"],
  ["definitions", "it adds fewer definitions"],
  ["tokens", "it is shorter"],
  ["place", "it comes first in the file"]
]

@doc """
ASKS: what a person is asked when the program does not hold the fact a rule needs. `%` is the name the finding is about.
"""
ASKS = {
  "B0056" => "What is `%` for? Say it in its `@doc`.",
  "B0057" => "What does one call of `%` answer? Write `call #=> answer` in its `@doc`.",
  "B0058" => "What is this bidama for? Say it in its `@moduledoc`, with one example.",
  "B0104" => "What is `%` for? Say it in its `@doc`.",
  "B0059" => "What does `%` do? Its `@doc` still holds the placeholder.",
  "B0062" => "Which value belongs in this call of `%`?",
  "B0072" => "Which arguments does this call of `%` take?",
  "B0079" => "What are the values of the missing fields of `%`?",
  "B0081" => "What does the match answer for each missing arm?",
  "B0083" => "What does the host answer here, and what should the program do with it? Write that test.",
  "B0084" => "What does the other side of this seam answer? Write that test.",
  "B0085" => "What should this program write? Say it in a test.",
  "B0086" => "What should this service answer? Say it in a test.",
  "B0087" => "What should this binding answer? Say it in a test.",
  "B0088" => "What should this test's last value be? Assert it.",
  "B0089" => "What should the code answer here? The assertion holds whatever it says.",
  "B0090" => "What should `%` answer for one input? Say it in a test that targets it.",
  "B0091" => "Which input should be refused, and with what? Say it in a test.",
  "B0093" => "Which call is this assertion about? Name the definition it tests.",
  "B0094" => "What does the program answer for the arm no test builds?",
  "B0095" => "What should it answer when every optional argument is given?",
  "B0096" => "What should it answer when the flag has its other value?"
}

@doc """
ALONE: what a person is asked when every fix of a rule leaves a gap, though the rule often has one that does not.
"""
ALONE = {
  "B0001" => "What is `%`? No name in scope is near it.",
  "B0011" => "What is `%`? No definition of that package is near it."
}

@doc """
barred: why a fix is never applied, or nil. A fix that only deletes is one unless the program is proved to stay the same.

    barred("B0053", {"writes" => [""], "cuts" => ["f(1)"], "proved" => false}) #=> "it deletes code that runs"
    barred("B0053", {"writes" => [""], "cuts" => ["f(1)"], "proved" => true})  #=> nil
    barred("B0080", {"writes" => [""], "cuts" => ["return"]})                  #=> nil
    barred("B0082", {"writes" => [" -> dyn"]})          #=> "it removes the check the file asked for"
    barred("B0082", {"writes" => [" -> Int"]})          #=> nil
"""
def barred(code, fix)
  writes = fix["writes"]
  why = get(NEVER, code)
  if why != nil
    why
  elsif code == "B0082" and any?((w) -> contains?(w, "dyn"), writes)
    "it removes the check the file asked for"
  elsif not empty?(writes) and
      not any?((w) -> trim(w) != "", writes) and
      any?(
        (c) -> contains?(c, "(") and not starts_with?(c, "use("),
        fix["cuts"]
      ) and
      fix["proved"] != true
    "it deletes code that runs"
  end
end

@doc """
blank: whether a fix leaves a gap for a person to fill.

    blank({"writes" => ["assert f(1) == :unwritten"]}) #=> true
    blank({"writes" => ["nil"]})                       #=> false
    blank({"writes" => ["nil"], "gap" => true})        #=> true
"""
def blank(fix)
  fix["gap"] == true or any?((w) -> contains?(w, UNWRITTEN), fix["writes"])
end

@doc """
asked: the question a finding asks a person, or nil when it asks none.

    asked({"code" => "B0056", "name" => "f", "fixes" => []}) #=> "What is `f` for? Say it in its `@doc`."
    asked({"code" => "B0053", "name" => "f", "fixes" => []}) #=> nil
    asked({"code" => "B0001", "name" => "leng", "fixes" => [{"writes" => [], "gap" => true}]}) #=> "What is `leng`? No name in scope is near it."
"""
def asked(finding)
  name = finding["name"] or "it"
  gaps = filter(blank, finding["fixes"])
  question = get(ASKS, finding["code"])
  if question != nil
    replace(question, "%", name)
  elsif not empty?(gaps) and count(gaps) == count(finding["fixes"])
    replace(get(ALONE, finding["code"]) or gaps[0]["say"], "%", name)
  end
end

@doc """
gapped: A repair with the count of what it leaves open.
"""
def gapped(fix)
  assoc(
    fix,
    "gaps",
    if blank(fix)
      1
    else
      0
    end
  )
end

@doc """
measures: How a repair does on each measure.
"""
def measures(fix)
  map((c) -> get(fix, c[0]), CRITERIA)
end

@doc """
futile: for each finding, which of its fixes no proof can ever take, so that no copy is checked for one: a rule a person decides, and a fix that leaves a gap.

    futile([{"code" => "B0099", "fixes" => [{"writes" => ["x"]}]}]) #=> [[true]]
    futile([{"code" => "B0001", "fixes" => [{"writes" => ["x"]}, {"writes" => [], "gap" => true}]}]) #=> [[false, true]]
"""
def futile(findings)
  map(
    fn(f)
      never = get(NEVER, f["code"]) != nil
      map((x) -> never or blank(x), f["fixes"])
    end,
    findings
  )
end

@doc """
better: The first measure on which two repairs differ, or nil.
"""
def better(one, two)
  found = filter((c) -> get(one, c[0]) != get(two, c[0]), CRITERIA)
  if not empty?(found)
    found[0][1]
  end
end

@doc """
ranked: the places of the fixes, best first, each with what sets it before the next.

    ranked([{"writes" => [], "findings" => 0, "access" => 0, "names" => 0, "definitions" => 1, "tokens" => 1, "place" => 4}, {"writes" => [], "findings" => 0, "access" => 0, "names" => 0, "definitions" => 0, "tokens" => 9, "place" => 4}]) #=> [{"n" => 1, "why" => "it adds fewer definitions"}, {"n" => 0, "why" => nil}]
"""
def ranked(given)
  fixes = map(gapped, given)
  rows = sort_lists(
    map((i) -> append(measures(fixes[i]), [i]), range(count(fixes)))
  )
  order = map((r) -> r[count(CRITERIA)], rows)
  map(
    fn(i)
      after = i + 1 < count(order)
      {
        "n" => order[i],
        "why" => if after
          better(fixes[order[i]], fixes[order[i + 1]])
        end
      }
    end,
    range(count(order))
  )
end

@doc """
judged: for each finding, why each fix is barred, the order of its fixes and the question it asks.

    judged([{"code" => "B0099", "name" => nil, "fixes" => []}]) #=> [{"never" => "it grants access", "barred" => [], "ranked" => [], "gaps" => [], "asks" => nil}]
"""
def judged(findings)
  map(
    fn(f)
      {
        "never" => get(NEVER, f["code"]),
        "barred" => map((x) -> barred(f["code"], x), f["fixes"]),
        "ranked" => ranked(f["fixes"]),
        "gaps" => map(blank, f["fixes"]),
        "asks" => asked(f)
      }
    end,
    findings
  )
end

test "the order of the fixes given changes nothing about which is best"
  one = {
    "writes" => [],
    "findings" => 0,
    "access" => 0,
    "names" => 0,
    "definitions" => 0,
    "tokens" => 3,
    "place" => 1
  }
  two = {**one, "access" => 1, "tokens" => 0}
  best = (fixes) -> fixes[ranked(fixes)[0]["n"]]
  assert best([one, two]) == one
  assert best([two, one]) == one
end

test "the fix of these four rules is always a person's, whatever it writes"
  held = %w[B0007 B0069 B0099 B0100]
  sure = {"writes" => ["x"], "cuts" => [], "proved" => true}
  assert map((row) -> row[0], map_entries(NEVER)) == held
  assert filter((c) -> barred(c, sure).nil?, held) == []
end
