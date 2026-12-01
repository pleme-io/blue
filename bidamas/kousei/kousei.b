@moduledoc """
kousei (構成) — a system composed entry by entry: each entry checked, configured off, tuned or refused alone, then judged into what stands.

A declaration is a list of entries. A schema maps each kind to a field
table. `judge` refuses each bad entry on its own and lets its valid siblings
stand, so one typo never takes a whole declaration down.

    record_whys(get(schema_fixture, :plane), "x") #=> ["the value is not a record"]
"""

use("kyohi", %i[refusal standing])
use("retsu", %i[contains flat_map index_of is_empty size zip_with])

@doc """
verdict: nil when ok, else why.
"""
def verdict(ok, why)
  if ok
    nil
  else
    why
  end
end

def flag()
  (v) -> verdict(boolean?(v), "#{v} is not true or false")
end

def text()
  (v) -> verdict(string?(v) and length(v) > 0, "#{v} is not text")
end

def one_of(choices)
  fn(v)
    verdict(
      contains(choices, v),
      "#{v} is not one of #{join(map(to_s, choices), ", ")}"
    )
  end
end

def int_in(lo, hi)
  fn(v)
    verdict(
      integer?(v) and v >= lo and v <= hi,
      "#{v} is not a whole number in #{lo}..#{hi}"
    )
  end
end

@doc """
list_of: Every element passes `check`; the first failure is the why.
"""
def list_of(check)
  fn(v)
    if not list?(v)
      "#{v} is not a list"
    else
      first_why(check, v)
    end
  end
end

def first_why(check, xs)
  whys = filter((w) -> w != nil, map((x) -> check(x), xs))
  if is_empty(whys)
    nil
  else
    whys[0]
  end
end

@doc """
field: A field of a record: its key and its check, optional unless `required`.
"""
def field(key, check)
  {key:, check:, required: false}
end

def required(f)
  assoc(f, :required, true)
end

@doc """
record_whys: Why a record breaks its table: missing required fields, bad values, and keys the table does not know. An `:open` table holds any record, because the host that reads it checks its fields.

    record_whys(get(schema_fixture, :plane), "x") #=> ["the value is not a record"]
    record_whys(:open, {any: 1}) #=> []
"""
def record_whys(table, m)
  if not map?(m)
    ["the value is not a record"]
  elsif table == :open
    []
  else
    keys = map((f) -> f[:key], table)
    known = map(
      fn(f)
        v = get(m, f[:key])
        if v.nil?
          verdict(not f[:required], "#{f[:key]} is required")
        else
          w = f[:check](v)
          verdict(w.nil?, "#{f[:key]}: #{w}")
        end
      end,
      table
    )
    extra = map(
      (p) -> "#{p[0]} is not a field",
      filter((p) -> not contains(keys, p[0]), map_entries(m))
    )
    filter((w) -> w != nil, append(known, extra))
  end
end

@doc """
loosened: A record table that checks only the fields it is given. An `:open` table stays open.

    loosened(:open) #=> :open
"""
def loosened(table)
  if table == :open
    table
  else
    map((f) -> assoc(f, :required, false), table)
  end
end

def entry(kind, name, value)
  {entry: kind, name:, value:}
end

def kind_of(e)
  e[:entry]
end

def name_of(e)
  e[:name]
end

def value_of(e)
  e[:value]
end

@doc """
config: An entry that sets fields of one config group of the host; the host checks each field alone.

    config(:layout, {padding: 12}).value #=> {padding: 12}
"""
def config(group, fields)
  entry(:config, to_s(group), fields)
end

@doc """
off: Declared, and configured off: it stays in the declaration and does nothing.
"""
def off(kind, name)
  entry(:off, name, {target: kind})
end

@doc """
tune: Fields laid over an entry declared earlier.
"""
def tune(kind, name, fields)
  entry(:tune, name, {target: kind, fields:})
end

def where(e)
  "#{kind_of(e)} #{name_of(e)}"
end

def refuse(fault, e, why)
  refusal(fault, "#{where(e)}: #{why}")
end

def overlay(base, fields)
  reduce((acc, p) -> assoc(acc, p[0], p[1]), base, map_entries(fields))
end

def targets?(t, e)
  kind_of(e) == value_of(t)[:target] and name_of(e) == name_of(t)
end

def duplicate_marks(es)
  ids = map((e) -> [kind_of(e), name_of(e)], es)
  map(
    fn(i)
      if index_of(ids, ids[i]) < i
        [refuse(:duplicate, es[i], "declared twice; the first stands")]
      else
        []
      end
    end,
    range(0, size(es))
  )
end

def entry_marks(schema, es)
  map(
    fn(e)
      table = get(schema, kind_of(e))
      if table.nil?
        [refuse(:unknown_kind, e, "no such kind")]
      else
        map((w) -> refuse(:invalid, e, w), record_whys(table, value_of(e)))
      end
    end,
    es
  )
end

def tune_marks(schema, t, es)
  table = get(schema, value_of(t)[:target])
  if not any?((e) -> targets?(t, e), es)
    [refuse(:unknown_entry, t, "nothing declared to tune")]
  else
    map(
      (w) -> refuse(:invalid, t, w),
      record_whys(loosened(table), value_of(t)[:fields])
    )
  end
end

def tuned(e, tunes)
  reduce(
    fn(acc, t)
      if targets?(t, acc)
        entry(
          kind_of(acc),
          name_of(acc),
          overlay(value_of(acc), value_of(t)[:fields])
        )
      else
        acc
      end
    end,
    e,
    tunes
  )
end

def zipped(xs, ys)
  zip_with(append, xs, ys)
end

@doc """
judge: The declaration judged against `schema`: `accepted` (tuned, not off), `off`, and `refusals`, each refusal scoped to its entry.
"""
def judge(schema, entries)
  shaped = filter((e) -> map?(e) and kind_of(e) != nil, entries)
  malformed = map(
    (e) -> refusal(:invalid, "#{e} is not an entry"),
    filter((e) -> not (map?(e) and kind_of(e) != nil), entries)
  )
  offs = filter((e) -> kind_of(e) == :off, shaped)
  tunes = filter((e) -> kind_of(e) == :tune, shaped)
  plain = filter((e) -> kind_of(e) != :off and kind_of(e) != :tune, shaped)
  marks = zipped(duplicate_marks(plain), entry_marks(schema, plain))
  base = standing(plain, marks)
  tune_bad = map((t) -> tune_marks(schema, t, base), tunes)
  good_tunes = standing(tunes, tune_bad)
  retuned = map((e) -> tuned(e, good_tunes), base)
  after = map(
    fn(e)
      map(
        (w) -> refuse(:invalid, e, w),
        record_whys(get(schema, kind_of(e)), value_of(e))
      )
    end,
    retuned
  )
  sound = standing(retuned, after)
  off_bad = map(
    fn(o)
      if any?((e) -> targets?(o, e), sound)
        []
      else
        [refuse(:unknown_entry, o, "nothing declared to configure off")]
      end
    end,
    offs
  )
  good_offs = standing(offs, off_bad)
  is_off = (e) -> any?((o) -> targets?(o, e), good_offs)
  {
    accepted: filter((e) -> not is_off(e), sound),
    off: filter(is_off, sound),
    refusals: append(
      malformed,
      flat_map(marks, (r) -> r),
      flat_map(tune_bad, (r) -> r),
      flat_map(after, (r) -> r),
      flat_map(off_bad, (r) -> r)
    )
  }
end

@doc """
of_kind: The accepted entries of one kind.
"""
def of_kind(judged, kind)
  filter((e) -> kind_of(e) == kind, judged[:accepted])
end

@doc """
refers: A reference rule: each accepted `from_kind` entry names in `key` (one name, or a list of names) an accepted `to_kind` entry.

    refers(:writers, :bucket, :bucket) #=> {from: :writers, field: :bucket, to: :bucket}
"""
def refers(from_kind, key, to_kind)
  {from: from_kind, field: key, to: to_kind}
end

@doc """
names_in: A field's value as a list of names: nothing when absent, the list when it is one, else the one name.

    names_in("a") #=> ["a"]
"""
def names_in(v)
  if v.nil?
    []
  elsif list?(v)
    v
  else
    [v]
  end
end

@doc """
dangling: For each entry, a refusal per name it refers to that no entry of the rule's target kind in `es` holds.

    dangling([], []) #=> []
"""
def dangling(rules, es)
  map(
    fn(e)
      flat_map(
        filter((r) -> r[:from] == kind_of(e), rules),
        fn(r)
          there = map(name_of, filter((x) -> kind_of(x) == r[:to], es))
          map(
            (n) -> refuse(:unknown_entry, e, "no #{r[:to]} #{n}"),
            filter(
              (n) -> not contains(there, n),
              names_in(get(value_of(e), r[:field]))
            )
          )
        end
      )
    end,
    es
  )
end

@doc """
linked: The entries whose references all reach a standing entry, and a refusal for each reference that does not; an entry that names a refused entry is refused in turn.

    linked([], []) #=> {standing: [], refusals: []}
"""
def linked(rules, es)
  reduce(
    fn(acc, _)
      marks = dangling(rules, acc[:standing])
      {
        standing: standing(acc[:standing], marks),
        refusals: append(acc[:refusals], flat_map(marks, (r) -> r))
      }
    end,
    {standing: es, refusals: []},
    range(0, size(es))
  )
end

@doc """
reserved_marks: For each entry, a refusal when its kind is `refers`. `render` no longer calls it, since its rules are their own parameter and `refers` is an ordinary kind; a host that still keeps rules in its renderers map applies it itself.

    reserved_marks([entry(:refers, "x", {})]) #=> [[[:invalid, "refers x: refers holds the reference rules, never a kind"]]]
"""
def reserved_marks(es)
  map(
    fn(e)
      if kind_of(e) == :refers
        [refuse(:invalid, e, "refers holds the reference rules, never a kind")]
      else
        []
      end
    end,
    es
  )
end

@doc """
render: The capability shape in one word: the declaration judged against `schema`, each reference rule in `rules` (one `refers` rule or a list, none when absent) checked, and each standing entry rendered by `renderers[kind]` as `(entry, judged)` into a list of parts. `judged` holds only the standing entries, so `of_kind` reads siblings. A kind with no renderer renders nothing; every refusal is scoped to its entry.

    render(schema_fixture, [], {}) #=> {parts: [], refusals: []}
    render(store_schema, [], {}, store_rules) #=> {parts: [], refusals: []}
"""
def render(schema, declaration, renderers, rules?)
  j = judge(schema, declaration)
  links = linked(names_in(rules), j[:accepted])
  view = assoc(j, :accepted, links[:standing])
  {
    parts: flat_map(
      links[:standing],
      fn(e)
        r = get(renderers, kind_of(e))
        if r.nil?
          []
        else
          r(e, view)
        end
      end
    ),
    refusals: append(j[:refusals], links[:refusals])
  }
end

def schema_fixture()
  {
    plane: [
      required(field(:listen, text)),
      field(:surfaces, list_of(one_of(%i[ingest ui])))
    ],
    rule: [field(:enabled, flag)]
  }
end

def fixture()
  [
    entry(:plane, "external", {listen: "127.0.0.1:8443", surfaces: [:ingest]}),
    entry(:plane, "internal", {listen: "127.0.0.1:8444", surfaces: [:ui]}),
    entry(:rule, "segregation", {enabled: true})
  ]
end

def faults(j)
  map((r) -> r[0], j[:refusals])
end

test "a clean declaration stands whole"
  j = judge(schema_fixture, fixture)
  assert size(j[:accepted]) == 3
  assert j[:refusals] == []
  assert j[:off] == []
end

test "a bad entry is refused alone and its siblings stand"
  j = judge(
    schema_fixture,
    append(
      fixture,
      [
        entry(:plane, "broken", {surfaces: [:nope]}),
        entry(:widget, "x", {}),
        entry(:rule, "segregation", {enabled: false}),
        42
      ]
    )
  )
  assert size(j[:accepted]) == 3
  assert faults(j) == %i[invalid invalid invalid unknown_kind duplicate]
  assert value_of(j[:accepted][2]) == {enabled: true}
end

test "a config entry names its group as text and carries its fields whole"
  e = config(:layout, {padding: 12, unknown: "kept"})
  assert kind_of(e) == :config
  assert name_of(e) == "layout"
  assert value_of(e) == {padding: 12, unknown: "kept"}
end

test "off keeps the entry declared and out of what is accepted"
  j = judge(schema_fixture, append(fixture, [off(:plane, "internal")]))
  assert map(name_of, j[:accepted]) == %w[external segregation]
  assert map(name_of, j[:off]) == ["internal"]
  j2 = judge(schema_fixture, append(fixture, [off(:plane, "nowhere")]))
  assert faults(j2) == [:unknown_entry]
  assert size(j2[:accepted]) == 3
end

test "a tune lays fields over its entry, and a bad tune is refused alone"
  j = judge(
    schema_fixture,
    append(
      fixture,
      [
        tune(:plane, "external", {surfaces: %i[ingest ui]}),
        tune(:plane, "external", {listen: 7}),
        tune(:plane, "ghost", {listen: "x"})
      ]
    )
  )
  assert value_of(of_kind(j, :plane)[0])[:surfaces] == %i[ingest ui]
  assert value_of(of_kind(j, :plane)[0])[:listen] == "127.0.0.1:8443"
  assert faults(j) == %i[invalid unknown_entry]
end

test "an open kind reaches the host whatever its fields, and off, tune and duplicates still judge it"
  schema = {group: :open}
  j = judge(
    schema,
    [
      entry(:group, "a", {width: "not a number", brand_new: 1}),
      entry(:group, "b", {x: 1}),
      entry(:group, "b", {x: 2}),
      entry(:group, "c", "no record"),
      tune(:group, "a", {width: 7}),
      off(:group, "b")
    ]
  )
  assert map(name_of, j[:accepted]) == ["a"]
  assert value_of(j[:accepted][0]) == {width: 7, brand_new: 1}
  assert map(name_of, j[:off]) == ["b"]
  assert faults(j) == %i[duplicate invalid]
end

test "unknown fields and missing required fields are reasons, not crashes"
  assert record_whys(schema_fixture[:plane], {surfaces: []}) ==
    ["listen is required"]
  assert record_whys(schema_fixture[:plane], {listen: "a", port: 1}) ==
    ["port is not a field"]
  assert record_whys(schema_fixture[:plane], "x") ==
    ["the value is not a record"]
end

test "zipped joins two lists of marks position by position"
  assert zipped([], []) == []
  assert zipped([[1], []], [[2], [3]]) == [[1, 2], [3]]
end

@doc """
store_schema: A schema the render tests use: buckets, writers that name a bucket, and mirrors that name writers.

    size(map_entries(store_schema)) #=> 3
"""
def store_schema()
  {
    bucket: [field(:locked, flag)],
    writers: [
      required(field(:bucket, text)),
      required(field(:arns, list_of(text)))
    ],
    mirror: [required(field(:of, list_of(text)))]
  }
end

@doc """
store_renderers: The render tests' renderers: a bucket lists its writers' ARNs and a mirror counts the standing mirrors.

    size(map_entries(store_renderers)) #=> 2
"""
def store_renderers()
  {
    bucket: fn(b, j)
      mine = filter(
        (w) -> value_of(w)[:bucket] == name_of(b),
        of_kind(j, :writers)
      )
      append([name_of(b)], flat_map(mine, (w) -> value_of(w)[:arns]))
    end,
    mirror: (m, j) -> ["mirror #{name_of(m)} of #{size(of_kind(j, :mirror))}"]
  }
end

@doc """
store_rules: The render tests' reference rules: writers name a bucket, and mirrors name writers.

    size(store_rules) #=> 2
"""
def store_rules()
  [refers(:writers, :bucket, :bucket), refers(:mirror, :of, :writers)]
end

test "an empty declaration renders nothing and refuses nothing"
  assert render(schema_fixture, [], {}) == {parts: [], refusals: []}
  assert render(store_schema, [], store_renderers, store_rules) ==
    {parts: [], refusals: []}
end

test "an identity renderer gives the accepted entries, and a kind with no renderer gives nothing"
  same = (e, _) -> [e]
  r = render(schema_fixture, fixture, {plane: same, rule: same})
  assert r[:parts] == judge(schema_fixture, fixture)[:accepted]
  assert r[:refusals] == []
  assert map(name_of, render(schema_fixture, fixture, {rule: same})[:parts]) ==
    ["segregation"]
end

test "a renderer reads its standing siblings through the judged view"
  r = render(
    store_schema,
    [
      entry(:bucket, "evidence", {locked: true}),
      entry(:bucket, "scratch", {}),
      entry(:writers, "box", {bucket: "evidence", arns: %w[arn:a arn:b]}),
      entry(:writers, "ci", {bucket: "evidence", arns: ["arn:c"]}),
      entry(:mirror, "copy", {of: %w[box ci]})
    ],
    store_renderers,
    store_rules
  )
  assert r[:parts] ==
    ["evidence", "arn:a", "arn:b", "arn:c", "scratch", "mirror copy of 1"]
  assert r[:refusals] == []
end

test "a dangling reference is refused alone, its target's siblings render, and what names it falls in turn"
  r = render(
    store_schema,
    [
      entry(:bucket, "evidence", {}),
      entry(:writers, "box", {bucket: "evidence", arns: ["arn:a"]}),
      entry(:writers, "lost", {bucket: "nowhere", arns: ["arn:x"]}),
      entry(:mirror, "copy", {of: %w[box lost]}),
      entry(:mirror, "solo", {of: ["box"]}),
      entry(:bucket, "gone", {}),
      entry(:writers, "late", {bucket: "gone", arns: ["arn:g"]}),
      off(:bucket, "gone")
    ],
    store_renderers,
    store_rules
  )
  assert r[:parts] == ["evidence", "arn:a", "mirror solo of 1"]
  assert map(kyohi::why, r[:refusals]) ==
    [
      "writers lost: no bucket nowhere",
      "writers late: no bucket gone",
      "mirror copy: no writers lost"
    ]
  assert faults(r) == %i[unknown_entry unknown_entry unknown_entry]
end

test "an entry of kind refers renders like any other kind"
  r = render(
    {refers: :open, bucket: :open},
    [entry(:refers, "x", {to: "evidence"}), entry(:bucket, "evidence", {})],
    {refers: (e, _) -> ["refers #{name_of(e)}"]},
    [refers(:refers, :to, :bucket)]
  )
  assert r == {parts: ["refers x"], refusals: []}
end

test "the reference helpers each answer alone"
  assert names_in(nil) == []
  assert names_in(%w[a b]) == %w[a b]
  rule = refers(:writers, :bucket, :bucket)
  assert rule == {from: :writers, field: :bucket, to: :bucket}
  lost = entry(:writers, "lost", {bucket: "nowhere", arns: []})
  b = entry(:bucket, "evidence", {})
  assert dangling([rule], [b, lost]) ==
    [[], [[:unknown_entry, "writers lost: no bucket nowhere"]]]
  assert linked([rule], [b, lost])[:standing] == [b]
  assert reserved_marks([b]) == [[]]
end
