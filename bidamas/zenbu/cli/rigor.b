@moduledoc """
rigor: the proof posture's judge, RG.0 of docs/RATTLE.md. `blue check` and
`blue test` hand it one file's facts as JSON: each def with its `@proof`, the
file's `@proof`, the Bluefile's `proof(mode)` and, once a posture asks for
them, the goals the IR lifts and the defs it cannot lower. The nearest
declaration wins: def, file, project, then IMPLICIT. :off says nothing,
:audit lists every goal, :strict refuses a def that holds a goal no proof
fills, by name, and its siblings still run. A def the IR cannot lower is
blue's gap: counted as debt, never refused. A raise the author wrote is listed
and never refused: only a def that promises it never raises owes that (RG.4). A declaration weaker than the
posture around it says why, or that def is refused.

    resolved(nil, nil, "strict", "off") #=> {"at" => "project", "mode" => "strict", "why" => nil}
"""

@doc """
IMPLICIT: The mode when nobody chose one.
"""
IMPLICIT = "off"

@doc """
MODES: The modes, from the loosest to the strictest.
"""
MODES = %w[off audit strict]

@doc """
LEVELS: Where a mode can be set, from the closest to the widest.
"""
LEVELS = %w[def file project implicit]

@doc """
resolved: The posture a def holds and the level that declared it: its own
`@proof`, else the file's, else the project's mode, else `implicit`.

    resolved({"mode" => "off", "why" => "wraps"}, nil, "strict", "off") #=> {"at" => "def", "mode" => "off", "why" => "wraps"}
    resolved(nil, nil, nil, "audit") #=> {"at" => "implicit", "mode" => "audit", "why" => nil}
"""
def resolved(own, file, project, implicit)
  if own != nil
    {"at" => "def", "mode" => own["mode"], "why" => own["why"]}
  elsif file != nil
    {"at" => "file", "mode" => file["mode"], "why" => file["why"]}
  elsif project != nil
    {"at" => "project", "mode" => project, "why" => nil}
  else
    {"at" => "implicit", "mode" => implicit, "why" => nil}
  end
end

@doc """
weaker?: Whether a declared mode holds less than the mode around it.

    weaker?("off", "strict") #=> true
    weaker?("strict", "off") #=> false
"""
def weaker?(mode, around)
  position(mode, MODES) < position(around, MODES)
end

@doc """
fault: Why a declaration cannot hold, or nil: a mode blue does not have, or
one weaker than the posture around it that names no reason.

    fault({"mode" => "off", "why" => nil}, "strict") #=> "`@proof :off` is weaker than :strict around it and names no reason"
    fault({"mode" => "off", "why" => "wraps"}, "strict") #=> nil
    fault({"mode" => "loose", "why" => nil}, "off") #=> "`@proof :loose` is no posture: :off, :audit or :strict"
"""
def fault(declared, around)
  mode = declared["mode"]
  if not member?(mode, MODES)
    "`@proof :#{mode}` is no posture: :off, :audit or :strict"
  elsif weaker?(mode, around) and
      (declared["why"].nil? or trim(declared["why"]) == "")
    "`@proof :#{mode}` is weaker than :#{around} around it and names no reason"
  end
end

@doc """
owner: The def a lowered function belongs to: a lambda's runtime key names
the def that made it after its last `.of.`.

    owner("%lambda.2.of.%lambda.1.of.%root/go") #=> "%root/go"
    owner("%root/add") #=> "%root/add"
"""
def owner(function)
  last(split(function, ".of."))
end

@doc """
bare: A runtime key without its module.

    bare("%root/add") #=> "add"
"""
def bare(name)
  last(split(name, "/"))
end

@doc """
declared?: Whether anything in a file's chain names a posture.

    declared?({"project" => nil, "posture" => nil, "defs" => [{"proof" => nil}]}) #=> false
"""
def declared?(facts)
  facts["project"] != nil or
    facts["posture"] != nil or
    any?((d) -> d["proof"] != nil, facts["defs"])
end

@doc """
paid?: Whether the prover discharged a goal.

    paid?({"op" => "overflow"}) #=> false
"""
def paid?(g)
  g["said"] == "proved"
end

@doc """
unread?: Whether the prover has no rule for something a goal is about, so the gap is blue's and not the def's.

    unread?({"op" => "reads", "said" => "unread"}) #=> true
    unread?({"op" => "reads", "said" => "owed"}) #=> false
"""
def unread?(g)
  g["said"] == "unread"
end

@doc """
why_unpaid: What a refused def is told of a goal nothing paid: a test it owes, or a rule the prover lacks.

    why_unpaid({"op" => "nonzero", "claim" => "the number is not zero", "said" => "owed"}) #=> "goal nonzero (the number is not zero) has no proof that fills it"
"""
def why_unpaid(g)
  goal = "goal #{g["op"]} (#{g["claim"]})"
  if unread?(g)
    "#{goal} is about something the prover cannot read"
  else
    "#{goal} has no proof that fills it"
  end
end

@doc """
judged: One def's judgment under the file's facts: its posture, the goals it
holds, whether the IR left it unlowered, and the refusal, if any.

    judged({"name" => "%root/k", "line" => 1, "proof" => nil}, {"project" => "audit", "posture" => nil, "goals" => [], "unlowered" => []}, "off")["posture"]["mode"] #=> "audit"
"""
def judged(d, facts, implicit)
  around = resolved(nil, facts["posture"], facts["project"], implicit)
  posture = resolved(d["proof"], facts["posture"], facts["project"], implicit)
  mode = posture["mode"]
  bad = if d["proof"].nil?
    nil
  else
    fault(d["proof"], around["mode"])
  end
  file_bad = if facts["posture"].nil?
    nil
  else
    fault(
      facts["posture"],
      resolved(nil, nil, facts["project"], implicit)["mode"]
    )
  end
  goals = filter((g) -> owner(g["function"]) == d["name"], facts["goals"])
  unpaid = filter((g) -> g["op"] != "raise_reached" and not paid?(g), goals)
  gap = find(facts["unlowered"], (u) -> u["name"] == d["name"])
  refusal = if bad != nil
    bad
  elsif file_bad != nil and d["proof"].nil?
    "the file's #{file_bad}"
  elsif mode == "strict" and gap.nil? and unpaid != []
    join(map(why_unpaid, unpaid), "; ")
  end
  {
    "def" => d,
    "posture" => posture,
    "goals" => if mode == "off"
      []
    else
      goals
    end,
    "gap" => if mode == "off"
      nil
    else
      gap
    end,
    "refusal" => refusal
  }
end

@doc """
lines_of: The report lines of one judgment: the posture it resolved to, each
goal under :audit, and the debt of a def the IR left unlowered.

    lines_of("a.b", {"def" => {"name" => "%root/k", "line" => 2}, "posture" => {"mode" => "off", "at" => "def"}, "goals" => [], "gap" => nil, "refusal" => nil}) #=> ["a.b:2: proof off (def): k"]
"""
def lines_of(file, j)
  at = "#{file}:#{j["def"]["line"]}: proof "
  name = bare(j["def"]["name"])
  mode = j["posture"]["mode"]
  head = ["#{at}#{mode} (#{j["posture"]["at"]}): #{name}"]
  goals = if mode == "audit"
    map(
      fn(g)
        said = "#{at}audit: #{name} goal #{g["op"]}: #{g["claim"]}"
        if paid?(g)
          "#{said} (proved)"
        elsif unread?(g)
          "#{said} (not read)"
        else
          said
        end
      end,
      j["goals"]
    )
  else
    []
  end
  debt = if j["gap"].nil?
    []
  else
    ["#{at}#{mode}: #{name} unlowered (debt): #{j["gap"]["why"]}"]
  end
  append(head, goals, debt)
end

@doc """
by_owner: each def's goals by its name, read in one pass, so a file twice as long costs twice as much to judge and no more.

    by_owner([{"function" => "%root/k", "op" => "nonzero"}]) #=> {"%root/k" => [{"function" => "%root/k", "op" => "nonzero"}]}
    by_owner([]) #=> {}
"""
def by_owner(goals)
  reduce(
    fn(acc, g)
      name = owner(g["function"])
      assoc(acc, name, append(get(acc, name) or [], [g]))
    end,
    {},
    goals
  )
end

@doc """
verdict: The judgment of a file's facts under an implicit posture: `lower`
when a def's posture asks for goals the facts do not carry yet, the report
lines, and each refused def with the text that names it and its goals.

    verdict({"file" => "a.b", "project" => nil, "posture" => nil, "defs" => [], "gathered" => false, "goals" => [], "unlowered" => []}, "off") #=> {"lines" => [], "lower" => false, "refused" => []}
"""
def verdict(facts, implicit)
  own = by_owner(facts["goals"])
  js = map(
    (d) -> judged(d, {**facts, "goals" => get(own, d["name"]) or []}, implicit),
    facts["defs"]
  )
  live = filter((j) -> j["posture"]["mode"] != "off", js)
  if not facts["gathered"] and live != []
    {"lines" => [], "lower" => true, "refused" => []}
  elsif not declared?(facts) and implicit == "off"
    {"lines" => [], "lower" => false, "refused" => []}
  else
    refused = filter((j) -> j["refusal"] != nil, js)
    gaps = filter((j) -> j["gap"] != nil, live)
    all = flat_map(live, (j) -> j["goals"])
    paid = length(filter(paid?, all))
    held = length(all) - paid
    shown = if paid > 0
      ", #{paid} proved"
    else
      ""
    end
    tally = "proof: #{length(live)} def(s) judged, #{length(refused)} refused, #{held} goal(s)#{shown}, #{length(gaps)} unlowered (debt)"
    {
      "lines" => append(
        flat_map(js, (j) -> lines_of(facts["file"], j)),
        [tally]
      ),
      "lower" => false,
      "refused" => map(
        fn(j)
          {
            "def" => bare(j["def"]["name"]),
            "text" => "#{facts["file"]}:#{j["def"]["line"]}: proof #{j["posture"]["mode"]}: #{bare(j["def"]["name"])} refused: #{j["refusal"]}"
          }
        end,
        refused
      )
    }
  end
end

@doc """
judge: The verdict on facts written as JSON, under IMPLICIT, written as JSON:
what `blue check` and `blue test` call.

    json_read(judge(json_stringify({"file" => "a.b", "defs" => [], "gathered" => false, "goals" => [], "unlowered" => []})))["lower"] #=> false
"""
def judge(text)
  json_stringify(verdict(json_read(text), IMPLICIT))
end

@doc """
facts_of: A made-up file for the tests.
"""
def facts_of(project, file, defs, goals, unlowered)
  {
    "file" => "f.b",
    "project" => project,
    "posture" => file,
    "defs" => defs,
    "gathered" => true,
    "goals" => goals,
    "unlowered" => unlowered
  }
end

@doc """
def_of: A made-up definition for the tests.
"""
def def_of(name, line, proof)
  {"name" => "%root/#{name}", "line" => line, "proof" => proof}
end

@doc """
overflow_in: The goal that a function's result fits.
"""
def overflow_in(name)
  {
    "function" => "%root/#{name}",
    "op" => "overflow",
    "claim" => "the result fits the number range"
  }
end

@doc """
refused_names: The definitions that a verdict refuses.
"""
def refused_names(v)
  map((r) -> r["def"], v["refused"])
end

@doc """
at: The facts when one mode is set at one level.
"""
def at(mode, level)
  p = {"mode" => mode, "why" => "a row of the matrix"}
  if level == "def"
    facts_of(nil, nil, [def_of("add", 1, p)], [overflow_in("add")], [])
  elsif level == "file"
    facts_of(nil, p, [def_of("add", 1, nil)], [overflow_in("add")], [])
  elsif level == "project"
    facts_of(mode, nil, [def_of("add", 1, nil)], [overflow_in("add")], [])
  else
    facts_of(nil, nil, [def_of("add", 1, nil)], [overflow_in("add")], [])
  end
end

@doc """
ROWS: What each mode must refuse at each level.
"""
ROWS = [
  ["off", "def", []],
  ["audit", "def", []],
  ["strict", "def", ["add"]],
  ["off", "file", []],
  ["audit", "file", []],
  ["strict", "file", ["add"]],
  ["off", "project", []],
  ["audit", "project", []],
  ["strict", "project", ["add"]],
  ["off", "implicit", []],
  ["audit", "implicit", []],
  ["strict", "implicit", ["add"]]
]

test "every posture at every level has a row, and each row's verdict holds"
  for_each = flat_map(MODES, (m) -> map((l) -> [m, l], LEVELS))
  assert every?(
    (ml) -> any?((r) -> r[0] == ml[0] and r[1] == ml[1], ROWS),
    for_each
  )
  assert length(ROWS) == length(for_each)
  assert every?(
    fn(r)
      v = verdict(at(r[0], r[1]), r[0])
      f = at(r[0], r[1])
      refused_names(v) == r[2] and
        get(
          resolved(f["defs"][0]["proof"], f["posture"], f["project"], r[0]),
          "at"
        ) == r[1]
    end,
    ROWS
  )
end

test "empty: a program with no partial op passes every posture at every level"
  assert every?(
    fn(r)
      f = at(r[0], r[1])
      clean = facts_of(f["project"], f["posture"], f["defs"], [], [])
      refused_names(verdict(clean, r[0])) == []
    end,
    ROWS
  )
end

test "identity: the same facts and posture give the same verdict and goal list"
  f = facts_of(
    "audit",
    nil,
    [def_of("add", 1, nil), def_of("mul", 4, nil)],
    [overflow_in("add"), overflow_in("mul")],
    []
  )
  assert verdict(f, "off") == verdict(f, "off")
  assert judge(json_stringify(f)) == judge(json_stringify(f))
  assert filter(
    (l) -> contains?(l, "goal overflow"),
    verdict(f, "off")["lines"]
  ) ==
    [
      "f.b:1: proof audit: add goal overflow: the result fits the number range",
      "f.b:4: proof audit: mul goal overflow: the result fits the number range"
    ]
end

test "independent: a def's @proof overrides the project's posture both ways"
  off_in_strict = facts_of(
    "strict",
    nil,
    [def_of("add", 1, {"mode" => "off", "why" => "wraps on purpose"})],
    [overflow_in("add")],
    []
  )
  assert refused_names(verdict(off_in_strict, "off")) == []
  assert member?(
    "f.b:1: proof off (def): add",
    verdict(off_in_strict, "off")["lines"]
  )
  strict_in_off = facts_of(
    "off",
    nil,
    [def_of("add", 1, {"mode" => "strict", "why" => nil})],
    [overflow_in("add")],
    []
  )
  assert refused_names(verdict(strict_in_off, "off")) == ["add"]
  assert member?(
    "f.b:1: proof strict (def): add",
    verdict(strict_in_off, "off")["lines"]
  )
end

test "control: a strict def with a goal is refused by name, its sibling is not"
  f = facts_of(
    "strict",
    nil,
    [def_of("add", 1, nil), def_of("keep", 5, nil)],
    [overflow_in("add")],
    []
  )
  v = verdict(f, "off")
  assert refused_names(v) == ["add"]
  assert v["refused"][0]["text"] ==
    "f.b:1: proof strict: add refused: goal overflow (the result fits the number range) has no proof that fills it"
  assert member?("f.b:5: proof strict (project): keep", v["lines"])
end

test "a def the IR cannot lower is counted as debt, never refused"
  f = facts_of(
    "strict",
    nil,
    [def_of("go", 1, nil)],
    [],
    [{"name" => "%root/go", "why" => "the IR does not lower `try` yet"}]
  )
  v = verdict(f, "off")
  assert refused_names(v) == []
  assert last(v["lines"]) ==
    "proof: 1 def(s) judged, 0 refused, 0 goal(s), 1 unlowered (debt)"
end

test "a weaker declaration with no reason is refused; with one it holds"
  bare_off = facts_of(
    "strict",
    nil,
    [def_of("add", 1, {"mode" => "off", "why" => nil}), def_of("keep", 3, nil)],
    [],
    []
  )
  assert refused_names(verdict(bare_off, "off")) == ["add"]
  file_off = facts_of(
    "strict",
    {"mode" => "audit", "why" => nil},
    [def_of("add", 1, nil)],
    [],
    []
  )
  assert refused_names(verdict(file_off, "off")) == ["add"]
end

test "nothing declared under an off default says nothing and lowers nothing"
  f = {
    "file" => "f.b",
    "project" => nil,
    "posture" => nil,
    "defs" => [def_of("add", 1, nil)],
    "gathered" => false,
    "goals" => [],
    "unlowered" => []
  }
  assert verdict(f, "off") == {"lines" => [], "lower" => false, "refused" => []}
  assert verdict(f, "strict")["lower"] == true
end

test "a raise the author wrote is listed under audit and does not refuse a strict def"
  raising = {
    "function" => "%root/add",
    "op" => "raise_reached",
    "claim" => "no run reaches this raise"
  }
  asked = fn(mode, gs)
    verdict(facts_of(mode, nil, [def_of("add", 1, nil)], gs, []), "off")
  end
  assert refused_names(asked("strict", [raising])) == []
  assert refused_names(asked("strict", [raising, overflow_in("add")])) ==
    ["add"]
  assert member?(
    "f.b:1: proof audit: add goal raise_reached: no run reaches this raise",
    asked("audit", [raising])["lines"]
  )
end

test "a goal the prover paid refuses nothing, and is shown as proved"
  paid = assoc(overflow_in("add"), "said", "proved")
  asked = fn(mode, gs)
    verdict(facts_of(mode, nil, [def_of("add", 1, nil)], gs, []), "off")
  end
  assert refused_names(asked("strict", [paid])) == []
  assert refused_names(asked("strict", [paid, overflow_in("add")])) == ["add"]
  shown = asked("audit", [paid])["lines"]
  assert member?(
    "f.b:1: proof audit: add goal overflow: the result fits the number range (proved)",
    shown
  )
  assert last(shown) ==
    "proof: 1 def(s) judged, 0 refused, 0 goal(s), 1 proved, 0 unlowered (debt)"
end

test "what a def is told of an unpaid goal says whose gap it is"
  goal = fn(said)
    {"op" => "nonzero", "claim" => "it is not zero", "said" => said}
  end
  assert map(unread?, map(goal, %w[owed unread proved])) == [false, true, false]
  assert ends_with?(why_unpaid(goal("owed")), "has no proof that fills it")
  assert ends_with?(why_unpaid(goal("unread")), "the prover cannot read")
end

test "each def gets its own goals, its lambdas' included, in the order they came"
  goal = (name, op) -> {"function" => name, "op" => op}
  mine = goal("%root/a", "nonzero")
  theirs = goal("%root/b", "nonzero")
  inner = goal("%lambda.1.of.%root/a", "overflow")
  assert by_owner([mine, theirs, inner]) ==
    {"%root/a" => [mine, inner], "%root/b" => [theirs]}
end
