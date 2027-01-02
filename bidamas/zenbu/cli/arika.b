use("eigyou/kyuuji", %i[mcp_answer mcp_handler mcp_server mcp_tool serve])
use("gitto")

use("junni", %i[invert score])
use("khipu", %i[decoded encoded iri literal pattern question typed var])

use("kyohi", [:raised])
use("moji", %i[capitalize drop_chars take_chars])
use("retsu", %i[first flat_map is_empty push size])
use("shomei", [:ct_root])

@doc """
LIMIT: The most matches of one kind that are shown.
"""
LIMIT = 12

@doc """
meaning: What it means that two definitions match at this tier.
"""
def meaning(tier)
  if tier == "T0"
    "an exact copy of"
  elsif tier == "T1"
    "the code of"
  else
    "through a wrapper, the code of"
  end
end

@doc """
import_line: The line that brings the matching word into reach.
"""
def import_line(h)
  "use(\"#{h["package"]}\", [:#{h["name"]}])"
end

@doc """
advice: What to do about a match: use the word, or move the shape down first.
"""
def advice(h)
  if h["fix"] == "import"
    "use the word: #{import_line(h)}"
  else
    "a domain word: move the shape down to a foundation bidama, then both use it; until then #{import_line(h)}"
  end
end

@doc """
hit_line: One match as a line, with its place and the advice.
"""
def hit_line(file, d, h)
  id = h["id"] or h["word"]
  "#{file}:#{to_s(d["line"])}: def #{d["name"]} is #{meaning(h["tier"])} #{h["word"]} (#{h["tier"]}, #{id}); #{advice(h)}"
end

@doc """
hit_lines: A line for every match in a file.
"""
def hit_lines(facts)
  flat_map(
    facts["defs"],
    (d) -> map((h) -> hit_line(facts["file"], d, h), d["hits"])
  )
end

@doc """
like_text: What the search for copies found, for a person to read.
"""
def like_text(facts)
  if facts["outcome"] == "blind"
    ["arika: blind on #{facts["file"]}: #{facts["why"]}"]
  elsif facts["outcome"] == "empty"
    [
      "arika: no blue word has the shape of a definition in #{facts["file"]} (#{to_s(size(facts["defs"]))} checked)"
    ]
  else
    hit_lines(facts)
  end
end

@doc """
like_hook: The same matches as advice for an editor, and nothing when there are none.
"""
def like_hook(facts)
  if facts["outcome"] == "found"
    append(
      map((l) -> "arika: #{l}", hit_lines(facts)),
      ["arika: this is advice; nothing is blocked"]
    )
  else
    []
  end
end

@doc """
bare: A word without the name of its package.
"""
def bare(word)
  retsu::last(split(word, "::"))
end

@doc """
catalog_row: The word and its meaning from one line of the catalogue, or nil.
"""
def catalog_row(line)
  cells = split(line, "|")
  if size(cells) < 3 or not starts_with?(trim(cells[1]), "`")
    nil
  else
    code = split(trim(cells[1]), "`")[1]
    word = first(split(code, "("))
    gloss = trim(cells[size(cells) - 2])
    if contains?(word, "::")
      {"word" => word, "gloss" => gloss}
    end
  end
end

@doc """
catalog_rows: Every word that the catalogue lists.
"""
def catalog_rows(text)
  filter((r) -> r != nil, map(catalog_row, split(text, line_break)))
end

@doc """
has?: Whether a text holds another, whatever the capitals.
"""
def has?(text, q)
  contains?(downcase(text), downcase(q))
end

@doc """
by_name: The words that are called exactly this.
"""
def by_name(words, q)
  filter((w) -> w["word"] == q or bare(w["word"]) == q, words)
end

@doc """
by_part: The words whose name holds the query but is not the query.
"""
def by_part(words, q)
  filter(
    (w) -> has?(bare(w["word"]), q) and bare(w["word"]) != q and w["word"] != q,
    words
  )
end

@doc """
by_old: The words that once had this name.
"""
def by_old(moves, q)
  filter((m) -> m["old"] == q or bare(m["old"]) == q, moves)
end

@doc """
by_gloss: The words whose meaning holds the query but whose name does not.
"""
def by_gloss(rows, q)
  filter((r) -> has?(r["gloss"], q) and not has?(bare(r["word"]), q), rows)
end

@doc """
kind: Whether a word belongs to the foundation or to a domain.
"""
def kind(w)
  if w["foundation"]
    "foundation"
  else
    "domain"
  end
end

@doc """
word_matches: Everything that answers a query, by how it matched.
"""
def word_matches(facts, rows)
  q = facts["query"]
  {
    "query" => q,
    "names" => by_name(facts["words"], q),
    "old" => by_old(facts["moves"], q),
    "parts" => take(LIMIT, by_part(facts["words"], q)),
    "glosses" => take(LIMIT, by_gloss(rows, q)),
    "catalog" => if facts["catalog"].nil?
      "blind"
    else
      "found"
    end,
    "blind" => facts["blind"]
  }
end

@doc """
word_text: The matches of a query, for a person to read.
"""
def word_text(m)
  q = m["query"]
  out = append(
    append(
      map((w) -> "T5 name    #{w["word"]} (#{kind(w)})", m["names"]),
      map(
        (o) -> "T5 old     #{o["old"]} is #{o["word"]} since #{o["since"]}",
        m["old"]
      )
    ),
    append(
      map((w) -> "T5 part    #{w["word"]} (#{kind(w)})", m["parts"]),
      map((r) -> "T5 gloss   #{r["word"]}: #{r["gloss"]}", m["glosses"])
    )
  )
  tail = if m["catalog"] == "blind"
    ["arika: glosses blind: no CATALOG.md beside the bidamas on the load path"]
  else
    []
  end
  if is_empty(out)
    append(["arika: no blue word is named or glossed `#{q}`"], tail)
  else
    append(out, tail)
  end
end

@doc """
read_catalog: The meanings of the words, from the facts or from the catalogue file.
"""
def read_catalog(facts)
  if facts["glosses"] != nil
    facts["glosses"]
  elsif facts["catalog"].nil?
    []
  else
    catalog_rows(read_file(facts["catalog"]))
  end
end

@doc """
main: Answers one search, or lists the tools that an assistant can call.
"""
def main()
  if size(argv) > 0 and argv[0] == "tools"
    write_stdout(unlines([json_stringify(tool_list)]))
    true
  elsif size(argv) > 3 and member?(argv[0], FACT_VERBS)
    over_facts(argv[0], argv[1], json_read(argv[2]), json_read(argv[3]))
  elsif size(argv) < 3
    true
  elsif argv[0] == "emit"
    emit(argv[1], json_read(argv[2]), argv[3])
  elsif size(argv) > 3
    answer(argv[0], argv[1], json_read(argv[2]), stale(json_read(argv[3])))
  else
    answer(argv[0], argv[1], json_read(argv[2]), nil)
  end
end

@doc """
answer: Prints the answer of one search in the form that was asked for.
"""
def answer(verb, mode, facts, why)
  if why != nil
    refuse(mode, facts, why)
  elsif verb == "like" and mode == "--json"
    write_stdout(unlines([json_stringify(facts)]))
  elsif verb == "like" and mode == "--hook"
    out = like_hook(facts)
    if not is_empty(out)
      write_stdout(unlines(out))
    end
  elsif verb == "like"
    write_stdout(unlines(like_text(facts)))
  elsif verb == "word"
    m = word_matches(facts, read_catalog(facts))
    if mode == "--json"
      write_stdout(unlines([json_stringify(m)]))
    else
      write_stdout(unlines(word_text(m)))
    end
  else
    raise(
      :usage,
      "usage: blue arika like FILE[:LINE] | blue arika word NAME | blue arika emit ROOT"
    )
  end
  true
end

@doc """
refusal: The answer when the facts cannot be trusted, with the reason.
"""
def refusal(facts, why)
  {
    "outcome" => "blind",
    "file" => facts["file"],
    "query" => facts["query"],
    "why" => why,
    "defs" => [],
    "snapshot_root" => facts["snapshot_root"]
  }
end

@doc """
refuse: Prints that the search is blind, and why.
"""
def refuse(mode, facts, why)
  r = refusal(facts, why)
  if mode == "--json"
    write_stdout(unlines([json_stringify(r)]))
  else
    write_stdout(unlines(["arika: blind: #{why}"]))
  end
end

@doc """
stale: Why the facts do not match their own header, or nil when they do.
"""
def stale(check)
  root = "b3:#{snapshot_root_of(units_of(check["rows"]))}"
  if root == check["root"]
    nil
  else
    "the facts hash to #{root}, not the header's #{check["root"]}; the index is stale: rebuild the facts (nix build .#arika-facts) or regenerate the header (nix run .#regen)"
  end
end

@doc """
leaf_of: The hash of one row of facts.
"""
def leaf_of(row)
  blake3_hex(json_stringify(row))
end

@doc """
unit_of: The rows of one package with the hash over all of them.
"""
def unit_of(entry)
  rows = entry[1]
  {
    "leaves" => size(rows),
    "package" => entry[0],
    "unit_root" => "b3:#{ct_root(map(leaf_of, rows))}",
    "rows" => rows
  }
end

@doc """
units_of: The rows of facts, package by package.
"""
def units_of(rows)
  map(unit_of, map_entries(blue::group_by(rows, (r) -> r["package"])))
end

@doc """
hex_of: A hash without the name of its kind.
"""
def hex_of(b3)
  retsu::last(split(b3, ":"))
end

@doc """
snapshot_root_of: One hash over the facts of every package.
"""
def snapshot_root_of(units)
  ct_root(map((u) -> hex_of(u["unit_root"]), units))
end

@doc """
unit_line: One package as a line of the header.
"""
def unit_line(u)
  "{\"leaves\":#{to_s(u["leaves"])},\"package\":#{json_stringify(u["package"])},\"unit_root\":\"#{u["unit_root"]}\"}"
end

@doc """
header_text: The header that says what the facts hold and what they hash to.
"""
def header_text(facts, units)
  head = "{\"blind\":#{json_stringify(facts["blind"])},\"definitions\":#{to_s(facts["definitions"])},\"format\":\"arika/1\",\"leaves\":#{to_s(size(facts["rows"]))},\"repo\":#{json_stringify(facts["repo"])},\"shape_root\":#{json_stringify(facts["shape_root"])},\"shapes\":#{to_s(facts["shapes"])},\"snapshot_root\":\"b3:#{snapshot_root_of(units)}\",\"units\":["
  "#{head}#{line_break}#{join(map(unit_line, units), ",#{line_break}")}#{line_break}]}#{line_break}"
end

@doc """
facts_text: Every row of facts, one per line.
"""
def facts_text(units)
  unlines(map(json_stringify, flat_map(units, (u) -> u["rows"])))
end

@doc """
covered!: Refuses facts that hold fewer or more rows than there are definitions.
"""
def covered!(facts)
  if size(facts["rows"]) != facts["definitions"]
    raise(
      :arika_coverage,
      "the emitter gave #{to_s(size(facts["rows"]))} rows for #{to_s(facts["definitions"])} definitions; every definition the engine sees is one leaf"
    )
  end
end

@doc """
emit: Writes the header, and the facts beside it when asked.
"""
def emit(header, facts, facts_out)
  covered!(facts)
  units = units_of(facts["rows"])
  write_file(header, header_text(facts, units))
  if facts_out != ""
    write_file(facts_out, facts_text(units))
  end
  write_stdout(
    unlines(
      [
        "arika: wrote #{header}: #{to_s(size(facts["rows"]))} words in #{to_s(size(units))} units, #{to_s(size(facts["blind"]))} files blind"
      ]
    )
  )
  true
end

@doc """
FACT_VERBS is the verbs answered from the facts alone: each takes the facts' check (root and rows) and refuses stale facts as blind.

    member?("find", FACT_VERBS) #=> true
"""
FACT_VERBS = %w[
  find
  get
  uses
  why
  context
  groups
  changed
  golden
  quads
  ask
  mcp
  serve
]

@doc """
BLUE_IRI is the IRI space blue's own facts are written in.

    BLUE_IRI #=> "urn:blue:"
"""
BLUE_IRI = "urn:blue:"

@doc """
RDF_TYPE is rdf:type.

    RDF_TYPE #=> "http://www.w3.org/1999/02/22-rdf-syntax-ns#type"
"""
RDF_TYPE = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type"

@doc """
XSD_INTEGER is xsd:integer.

    ends_with?(XSD_INTEGER, "#integer") #=> true
"""
XSD_INTEGER = "http://www.w3.org/2001/XMLSchema#integer"

@doc """
MIN_GROUP is the smallest definition, in nodes, `groups` puts in a group: B0070's threshold, below which a shared shape is too small to name a word.

    MIN_GROUP #=> 12
"""
MIN_GROUP = 12

@doc """
node is the IRI of one thing of `kind` in blue's space, its name encoded.

    node("def", "retsu::first") #=> iri("urn:blue:def:retsu::first")
"""
def node(kind, name)
  iri("#{BLUE_IRI}#{kind}:#{encoded(name)}")
end

@doc """
prop is the IRI of one of blue's predicates.

    prop("reaches") #=> iri("urn:blue:p:reaches")
"""
def prop(name)
  iri("#{BLUE_IRI}p:#{name}")
end

@doc """
fact is one quad in the snapshot's graph.

    fact(node("def", "a::x"), prop("gloss"), literal("x"), nil)[:o] #=> literal("x")
"""
def fact(s, p, o, g)
  khipu::quad(s, p, o, g)
end

@doc """
test_node is the IRI of one test: its file and line.

    test_node({"file" => "a/a.b", "line" => 3}) #=> iri("urn:blue:test:a/a.b:3")
"""
def test_node(t)
  node("test", "#{t["file"]}:#{to_s(t["line"])}")
end

@doc """
test_quads are what one test says about the definition it names: it is a test (a block or a doc example), its name, and that it exercises `d`.

    size(test_quads({"file" => "a.b", "line" => 1, "name" => "t", "doc" => false}, node("def", "a::x"), nil)) #=> 3
"""
def test_quads(t, d, g)
  n = test_node(t)
  kind = if t["doc"]
    "DocExample"
  else
    "Test"
  end
  [
    fact(n, iri(RDF_TYPE), node("class", kind), g),
    fact(n, prop("name"), literal(t["name"]), g),
    fact(n, prop("exercises"), d, g)
  ]
end

@doc """
row_quads are one definition's facts as quads: its kind, package, file, line and hash, its gloss, every capability it reaches, every word it calls, and every test that names it.

    size(row_quads({"word" => "a::x", "kind" => "function", "package" => "a", "file" => "a.b", "line" => 1, "def_hash" => "b3:0", "gloss" => nil, "reach" => ["network"], "calls" => [], "tests" => []}, nil)) #=> 6
"""
def row_quads(row, g)
  d = node("def", row["word"])
  base = [
    fact(d, iri(RDF_TYPE), node("class", capitalize(row["kind"])), g),
    fact(d, prop("package"), node("package", row["package"]), g),
    fact(d, prop("file"), literal(row["file"]), g),
    fact(d, prop("line"), typed(to_s(row["line"]), XSD_INTEGER), g),
    fact(d, prop("defHash"), literal(row["def_hash"]), g)
  ]
  glossed = if row["gloss"].nil?
    base
  else
    push(base, fact(d, prop("gloss"), literal(row["gloss"]), g))
  end
  append(
    append(
      append(
        glossed,
        map(
          (c) -> fact(d, prop("reaches"), node("capability", c), g),
          row["reach"] or []
        )
      ),
      map((w) -> fact(d, prop("calls"), node("def", w), g), row["calls"] or [])
    ),
    flat_map(row["tests"] or [], (t) -> test_quads(t, d, g))
  )
end

@doc """
rule_quads are one check rule's facts: it is a rule, its slug, severity and law.

    size(rule_quads({"code" => "B0070", "slug" => "reuse", "severity" => "warning", "law" => "use the word"}, nil)) #=> 4
"""
def rule_quads(rule, g)
  r = node("rule", rule["code"])
  [
    fact(r, iri(RDF_TYPE), node("class", "Rule"), g),
    fact(r, prop("slug"), literal(rule["slug"]), g),
    fact(r, prop("severity"), literal(rule["severity"]), g),
    fact(r, prop("law"), literal(rule["law"]), g)
  ]
end

@doc """
blue_quads: blue's definitions, tests, docs and rules as quads in the graph of the snapshot root. A test that names several words says it is a test once per word; the store holds each statement once.

    blue_quads([], [], "b3:00") #=> []
"""
def blue_quads(rows, rules, root)
  g = node("snapshot", root)
  append(
    flat_map(rows, (r) -> row_quads(r, g)),
    flat_map(rules, (r) -> rule_quads(r, g))
  )
end

@doc """
untested_question asks which definitions reach `capability` and are named by no test or doc example.

    untested_question("network")[:vars] #=> ["d"]
"""
def untested_question(capability)
  question(
    ["d"],
    [pattern(var("d"), prop("reaches"), node("capability", capability))],
    [[pattern(var("t"), prop("exercises"), var("d"))]],
    {}
  )
end

@doc """
question_named is the khipu question a name stands for, or nil: `untested-CAPABILITY` is untested_question.

    question_named("untested-network")[:vars] #=> ["d"]
"""
def question_named(name)
  if starts_with?(name, "untested-")
    untested_question(drop_chars(name, 9))
  end
end

@doc """
word_of is the word a definition IRI names.

    word_of(node("def", "a::<=>")) #=> "a::<=>"
"""
def word_of(t)
  decoded(drop_chars(t[:value], size(chars("#{BLUE_IRI}def:"))))
end

@doc """
find_docs are the documents `find` indexes, one per word: its name with underscores as spaces, its package and its gloss.

    find_docs([{"word" => "retsu::running_sum", "name" => "running_sum", "package" => "retsu", "gloss" => "totals"}]) #=> [["retsu::running_sum", "running sum retsu totals"]]
"""
def find_docs(rows)
  map(
    fn(r)
      [
        r["word"],
        "#{replace(r["name"], "_", " ")} #{r["package"]} #{r["gloss"] or ""}"
      ]
    end,
    first_rows(rows)
  )
end

@doc """
first_rows keeps the first row of each word.

    size(first_rows([{"word" => "a"}, {"word" => "a"}])) #=> 1
"""
def first_rows(rows)
  map((e) -> first(e[1]), map_entries(blue::group_by(rows, (r) -> r["word"])))
end

@doc """
row_brief is a row as an answer names it: word, id, gloss, file and line.

    row_brief({"word" => "a::x", "id" => "i", "gloss" => nil, "file" => "a.b", "line" => 2})["line"] #=> 2
"""
def row_brief(r)
  {
    "word" => r["word"],
    "id" => r["id"],
    "gloss" => r["gloss"],
    "file" => r["file"],
    "line" => r["line"]
  }
end

@doc """
by_word is the first row of each word, by word.

    by_word([{"word" => "a"}])["a"] #=> {"word" => "a"}
"""
def by_word(rows)
  reduce((m, r) -> assoc(m, r["word"], r), {}, reverse(rows))
end

@doc """
find_answer: The words whose name, package or gloss match `text`, ranked by BM25 (junni), at most `limit`.

    find_answer("x", 5, [])["hits"] #=> []
"""
def find_answer(text, limit, rows)
  index = invert(find_docs(rows), {})
  words = by_word(rows)
  {
    "query" => text,
    "hits" => map(
      fn(h)
        assoc(
          row_brief(get(words, h[:id])),
          "score",
          round(h[:score] * 1000) / 1000.0
        )
      end,
      score(index, [text], {limit:})
    )
  }
end

@doc """
resolve_word is the word a readable id or a word names, or nil.

    resolve_word("blue:blue:a::x@0123", [{"word" => "a::x", "id" => "blue:blue:a::x@0123"}]) #=> "a::x"
"""
def resolve_word(target, rows)
  found = retsu::find_first(
    (r) -> r["word"] == target or r["id"] == target,
    rows
  )
  if found != nil
    found["word"]
  end
end

@doc """
get_answer: Every row of a word (by word or readable id); none when nothing has that name.

    get_answer("a::x", [{"word" => "a::x", "id" => "i"}])["rows"] #=> [{"word" => "a::x", "id" => "i"}]
"""
def get_answer(target, rows)
  w = resolve_word(target, rows)
  {
    "query" => target,
    "word" => w,
    "rows" => filter((r) -> r["word"] == w, rows)
  }
end

@doc """
uses_answer: The definitions that call a word (by word or readable id), each once.

    uses_answer("a::x", [{"word" => "a::y", "id" => "j", "gloss" => nil, "file" => "a.b", "line" => 1, "calls" => ["a::x"]}])["callers"][0]["word"] #=> "a::y"
"""
def uses_answer(target, rows)
  w = resolve_word(target, rows) or target
  {
    "query" => target,
    "word" => w,
    "callers" => map(
      row_brief,
      first_rows(filter((r) -> member?(w, r["calls"] or []), rows))
    )
  }
end

@doc """
groups_answer: The functions of `min` nodes or more that share one computed shape across two or more words (T2, B0070's own question across the whole tree), largest group first.

    groups_answer(12, [])["groups"] #=> []
"""
def groups_answer(min, rows)
  eligible = filter(
    fn(r)
      r["kind"] == "function" and r["shape"] != nil and (r["size"] or 0) >= min
    end,
    first_rows(rows)
  )
  groups = filter(
    (g) -> size(g["words"]) > 1,
    map(
      fn(e)
        {
          "shape" => e[0],
          "size" => first(e[1])["size"],
          "words" => map((r) -> r["word"], e[1])
        }
      end,
      map_entries(blue::group_by(eligible, (r) -> r["shape"]))
    )
  )
  {"min" => min, "groups" => sort_keyed((g) -> -size(g["words"]), groups)}
end

@doc """
changed_answer: How a package's words moved between two sets of facts: words added, words removed, and words whose definition hash moved, each saying whether its code moved or only its doc or names.

    changed_answer("a", [], [{"word" => "a::x", "package" => "a"}])["added"] #=> ["a::x"]
"""
def changed_answer(package, old_rows, new_rows)
  olds = by_word(filter((r) -> r["package"] == package, old_rows))
  news = by_word(filter((r) -> r["package"] == package, new_rows))
  both = filter((e) -> get(olds, e[0]) != nil, map_entries(news))
  moved = filter((e) -> get(olds, e[0])["def_hash"] != e[1]["def_hash"], both)
  {
    "package" => package,
    "added" => map(
      first,
      filter((e) -> get(olds, e[0]).nil?, map_entries(news))
    ),
    "removed" => map(
      first,
      filter((e) -> get(news, e[0]).nil?, map_entries(olds))
    ),
    "moved" => map(
      fn(e)
        {"word" => e[0], "code" => get(olds, e[0])["shape"] != e[1]["shape"]}
      end,
      moved
    )
  }
end

@doc """
ask_answer: The words a named khipu question answers over blue's quads, which it writes to the store at `store` and asks through DuckDB. An unknown name is refused.

    raised(() -> ask_answer("nope", "/x", [], [], "b3:00")) #=> :arika_question
"""
def ask_answer(name, store, rows, rules, root)
  q = question_named(name)
  if q.nil?
    raise(
      :arika_question,
      "no question named #{name}; the questions are untested-CAPABILITY (network, filesystem, process, ...)"
    )
  end
  s = khipu::load(store, blue_quads(rows, rules, root))
  {
    "question" => name,
    "quads" => s[:quads],
    "answers" => map((a) -> word_of(a["d"]), khipu::ask(s, q))
  }
end

@doc """
golden_answer: Each golden question asked through `find`, and the ones whose expected word is no longer the top hit (G5): `[intent, word]` pairs in, `{asked, lost}` out.

    golden_answer([["running", "a::running_sum"]], [fixture_row("a", "running_sum", [], [], [])])["lost"] #=> []
"""
def golden_answer(questions, rows)
  index = invert(find_docs(rows), {})
  tops = map(
    (q) -> [q[0], q[1], (first(score(index, [q[0]], {limit: 1})) or {})[:id]],
    questions
  )
  {
    "asked" => size(questions),
    "lost" => map(
      (t) -> {"intent" => t[0], "want" => t[1], "found" => t[2]},
      filter((t) -> t[1] != t[2], tops)
    )
  }
end

@doc """
PLANS are the documents whose lines record why a word exists, beside the
facts' root: the roadmap and the horizon.

    PLANS #=> ["docs/ROADMAP.md", "docs/HORIZON.md"]
"""
PLANS = %w[docs/ROADMAP.md docs/HORIZON.md]

@doc """
COMMIT_LIMIT is how many commits, newest first, each history search reads.

    COMMIT_LIMIT #=> 8
"""
COMMIT_LIMIT = 8

@doc """
NO_REASON is what `why` answers for a word whose doc, history and plans were
all read and none says why it exists: absence stated, never a guess.

    NO_REASON #=> "no recorded reason"
"""
NO_REASON = "no recorded reason"

@doc """
IDENT is the characters a word's name continues with.

    contains?(IDENT, "_") #=> true
"""
IDENT = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_"

@doc """
package_tail is the last segment of a package path: the name a document calls the package by.

    package_tail("eigyou/kyuuji") #=> "kyuuji"
"""
def package_tail(package)
  retsu::last(split(package, "/"))
end

@doc """
bounded? is whether `needle` occurs in `text` with no name character just before it and none (nor `?` or `!`) just after it.

    bounded?("see kumo::fetch.", "kumo::fetch") #=> true
    bounded?("see kumo::fetch_all", "kumo::fetch") #=> false
"""
def bounded?(text, needle)
  parts = split(text, needle)
  any?(
    fn(i)
      before = parts[i - 1]
      after = parts[i]
      (before == "" or not contains?(IDENT, retsu::last(chars(before)))) and
        (after == "" or not contains?("#{IDENT}?!", first(chars(after))))
    end,
    range(1, size(parts))
  )
end

@doc """
names_word? is whether a text names a word: as `package::name`, or as the name in backticks with its package named in the same text.

    names_word?("kumo::fetch reads a page", "kumo", "fetch") #=> true
    names_word?("`fetch` in kumo", "kumo", "fetch") #=> true
    names_word?("`fetch` alone", "kumo", "fetch") #=> false
"""
def names_word?(text, package, name)
  tail = package_tail(package)
  bounded?(text, "#{tail}::#{name}") or
    (contains?(text, "`#{name}`") or contains?(text, "`#{name}(")) and
      bounded?(text, tail)
end

@doc """
naming_piece is the cell or sentence of a line that names the word, trimmed: the line itself when no one piece does.

    naming_piece("| a | kumo::fetch reads. Other | b |", "kumo", "fetch") #=> "kumo::fetch reads"
"""
def naming_piece(line, package, name)
  pieces = filter(
    (p) -> p != "",
    map(trim, flat_map(split(line, "|"), (c) -> split(c, ". ")))
  )
  retsu::find_first(
    (p) -> names_word?(p, package, name) or contains?(p, "`#{name}`"),
    pieces
  ) or trim(line)
end

@doc """
doc_prose is a @doc's prose: its lines that are not examples (indented four spaces), trimmed and joined; nil when there is none.

    doc_prose(unlines(["f: one.", "more.", "", "    f(1) #=> 1"])) #=> "f: one. more."
    doc_prose(nil) #=> nil
"""
def doc_prose(doc)
  if doc != nil
    ls = filter(
      (l) -> l != "",
      map(
        trim,
        filter((l) -> not starts_with?(l, "    "), split(doc, line_break))
      )
    )
    if not is_empty(ls)
      join(ls, " ")
    end
  end
end

@doc """
plan_lines are the lines of one plan document that name a word, each cited by its file and line.

    plan_lines("docs/R.md", unlines(["x", "| kumo::fetch | built |"]), "kumo", "fetch") #=> [{"source" => "plan", "cite" => "docs/R.md:2", "text" => "kumo::fetch"}]
"""
def plan_lines(file, text, package, name)
  ls = split(text, line_break)
  map(
    fn(i)
      {
        "source" => "plan",
        "cite" => "#{file}:#{to_s(i + 1)}",
        "text" => naming_piece(ls[i], package, name)
      }
    end,
    filter((i) -> names_word?(ls[i], package, name), range(0, size(ls)))
  )
end

@doc """
written_needle is the text whose first appearance in a definition's file is the commit that wrote it.

    written_needle({"kind" => "function", "name" => "f"}) #=> "def f("
    written_needle({"kind" => "value", "name" => "LIMIT"}) #=> "LIMIT = "
"""
def written_needle(row)
  if row["kind"] == "function"
    "def #{row["name"]}("
  elsif row["kind"] == "value"
    "#{row["name"]} = "
  else
    row["name"]
  end
end

@doc """
short_oid: The first twelve characters of a commit's name.
"""
def short_oid(oid)
  take_chars(oid, 12)
end

@doc """
commit_reason: The line of a commit that says why a word exists, or nil.
"""
def commit_reason(dir, c, row)
  m = gitto::message(dir, c.oid) or ""
  if names_word?(m, row["package"], row["name"])
    line = retsu::find_first(
      fn(l)
        bounded?(l, "#{package_tail(row["package"])}::#{row["name"]}") or
          contains?(l, "`#{row["name"]}`")
      end,
      split(m, line_break)
    ) or c.subject
    {
      "source" => "commit",
      "cite" => "commit #{short_oid(c.oid)}",
      "text" => naming_piece(line, row["package"], row["name"])
    }
  end
end

@doc """
plan_evidence: What the plans say about a word, or why a plan could not be read.
"""
def plan_evidence(dir, row)
  map(
    fn(p)
      path = path_join(dir, "..", p)
      if is_file?(path)
        {"found" => plan_lines(p, read_file(path), row["package"], row["name"])}
      else
        {"blind" => {"source" => "plan", "why" => "#{p} is not beside #{dir}"}}
      end
    end,
    PLANS
  )
end

@doc """
history_evidence: What the commits say about a word.
"""
def history_evidence(dir, row)
  tail = package_tail(row["package"])
  name = row["name"]
  named = distinct(
    append(
      gitto::list(dir, {grep: ["#{tail}::#{name}"], limit: COMMIT_LIMIT}),
      gitto::list(dir, {grep: ["`#{name}`", tail], limit: COMMIT_LIMIT})
    )
  )
  oldest = retsu::last(
    gitto::list(dir, {pickaxe: written_needle(row), path: row["file"]})
  )
  {
    "commits" => filter(
      (r) -> r != nil,
      map((c) -> commit_reason(dir, c, row), named)
    ),
    "written" => if oldest != nil
      {
        "source" => "written",
        "cite" => "commit #{short_oid(oldest.oid)}",
        "text" => "#{oldest.subject} (the oldest commit that wrote `#{written_needle(row)}` in #{row["file"]})"
      }
    end
  }
end

@doc """
why_evidence reads what records why a word exists, beyond its facts: the commits whose message names it and the one that first wrote it (the git history holding `dir`), and the plan lines that name it. A source it cannot read is blind, never empty.

    why_evidence("/nonexistent/arika", {"package" => "a", "name" => "x", "kind" => "function", "file" => "a/a.b"})["history"] #=> {"blind" => "/nonexistent/arika is in no git history"}
"""
def why_evidence(dir, row)
  history = if gitto::out_or(dir, %w[rev-parse --git-dir], nil).nil?
    {"blind" => "#{dir} is in no git history"}
  else
    {"found" => history_evidence(dir, row)}
  end
  {"history" => history, "plans" => plan_evidence(dir, row)}
end

@doc """
why_judged answers why a word exists and is shaped as it is, from its facts and the evidence: the reasons recorded for it (its @doc, the commits and plan lines that name it), each cited; what pins its shape (the tests that name it, the definitions that call it, the commit that first wrote it); the sources it could not read. The outcome is `found` when a reason is recorded, `blind` when none was found but a source could not be read, `no recorded reason` when every source was read and none says why, and `none` when no word has that name.

    why_judged("a::x", [], {})["outcome"] #=> "none"
"""
def why_judged(target, rows, ev)
  w = resolve_word(target, rows)
  if w.nil?
    {"query" => target, "word" => nil, "outcome" => "none"}
  else
    row = get(by_word(rows), w)
    prose = doc_prose(row["doc"]) or row["gloss"]
    doc = if prose != nil
      [
        {
          "source" => "doc",
          "cite" => "#{row["file"]}:#{to_s(row["line"])}",
          "text" => prose
        }
      ]
    else
      []
    end
    history = ev["history"] or {}
    found_history = history["found"] or {}
    plans = ev["plans"] or []
    reasons = append(
      append(doc, found_history["commits"] or []),
      flat_map(plans, (p) -> p["found"] or [])
    )
    blind = append(
      if history["blind"] != nil
        [{"source" => "history", "why" => history["blind"]}]
      else
        []
      end,
      filter((b) -> b != nil, map((p) -> p["blind"], plans))
    )
    outcome = if not is_empty(reasons)
      "found"
    elsif not is_empty(blind)
      "blind"
    else
      NO_REASON
    end
    {
      "query" => target,
      "word" => w,
      "outcome" => outcome,
      "reasons" => reasons,
      "pins" => append(
        append(
          map(
            fn(t)
              {
                "source" => if t["doc"]
                  "example"
                else
                  "test"
                end,
                "cite" => "#{t["file"]}:#{to_s(t["line"])}",
                "text" => t["name"]
              }
            end,
            row["tests"] or []
          ),
          map(
            fn(c)
              {
                "source" => "caller",
                "cite" => "#{c["file"]}:#{to_s(c["line"])}",
                "text" => c["word"]
              }
            end,
            uses_answer(w, rows)["callers"]
          )
        ),
        filter((x) -> x != nil, [found_history["written"]])
      ),
      "blind" => blind
    }
  end
end

@doc """
why_answer is why_judged over the evidence read beside the facts' root `dir`.

    why_answer("nope::nothing", [], "/nonexistent/arika")["outcome"] #=> "none"
"""
def why_answer(target, rows, dir)
  w = resolve_word(target, rows)
  ev = if w.nil?
    {}
  else
    why_evidence(dir, get(by_word(rows), w))
  end
  why_judged(target, rows, ev)
end

@doc """
why_lines is a why answer as text: the verdict, then one cited line per reason, pin and blind source.

    why_lines({"query" => "a::x", "word" => nil, "outcome" => "none"}) #=> ["arika: no word `a::x`"]
"""
def why_lines(a)
  if a["outcome"] == "none"
    ["arika: no word `#{a["query"]}`"]
  else
    cited = (x) -> "#{x["source"]}  #{x["cite"]}  #{x["text"]}"
    append(
      append(["#{a["word"]}: #{a["outcome"]}"], map(cited, a["reasons"])),
      append(
        map(cited, a["pins"]),
        map((b) -> "blind  #{b["source"]}: #{b["why"]}", a["blind"])
      )
    )
  end
end

@doc """
CONTEXT_LIST is the most callers, tests, laws and callees a context answer names; each list also says how many there are.

    CONTEXT_LIST #=> 8
"""
CONTEXT_LIST = 8

@doc """
CONTEXT_DOC is the most characters of a word's doc a context answer carries.

    CONTEXT_DOC #=> 1200
"""
CONTEXT_DOC = 1200

@doc """
CONTEXT_BYTES is the bound on a context answer as JSON: a model can always take the whole answer.

    CONTEXT_BYTES #=> 8192
"""
CONTEXT_BYTES = 8192

@doc """
capped is at most CONTEXT_LIST of a list, with how many there are.

    capped([1, 2])["total"] #=> 2
"""
def capped(xs)
  {"total" => size(xs), "shown" => take(CONTEXT_LIST, xs)}
end

@doc """
cited is a row or a test as a context answer names it: its name, file and line.

    cited("a::x", {"file" => "a.b", "line" => 3}) #=> {"word" => "a::x", "file" => "a.b", "line" => 3}
"""
def cited(word, r)
  {"word" => word, "file" => r["file"], "line" => r["line"]}
end

@doc """
law_rows are the `law_` definitions that call a word: the laws that hold it.

    law_rows("a::x", [{"word" => "a::law_x", "name" => "law_x", "calls" => ["a::x"]}]) #=> [{"word" => "a::law_x", "name" => "law_x", "calls" => ["a::x"]}]
"""
def law_rows(w, rows)
  first_rows(
    filter(
      fn(r)
        starts_with?(retsu::last(split(r["word"], "::")), "law_") and
          member?(w, r["calls"] or [])
      end,
      rows
    )
  )
end

@doc """
context_answer: One bounded answer a model can write against: a word's id, kind, import line, doc, reach, the laws that hold it, its callers, its tests and what it calls, each list at most CONTEXT_LIST with its total, the whole at most CONTEXT_BYTES as JSON; `none` when no word has that name.

    context_answer("a::x", [])["outcome"] #=> "none"
"""
def context_answer(target, rows)
  w = resolve_word(target, rows)
  if w.nil?
    {"query" => target, "word" => nil, "outcome" => "none"}
  else
    row = get(by_word(rows), w)
    parts = split(w, "::")
    doc = doc_prose(row["doc"]) or row["gloss"]
    a = {
      "query" => target,
      "word" => w,
      "outcome" => "found",
      "id" => row["id"],
      "kind" => row["kind"],
      "file" => row["file"],
      "line" => row["line"],
      "import" => import_line(
        {"package" => first(parts), "name" => retsu::last(parts)}
      ),
      "doc" => if doc.nil?
        nil
      else
        take_chars(doc, CONTEXT_DOC)
      end,
      "reach" => row["reach"] or [],
      "laws" => capped(map((r) -> cited(r["word"], r), law_rows(w, rows))),
      "callers" => capped(
        map((c) -> cited(c["word"], c), uses_answer(w, rows)["callers"])
      ),
      "tests" => capped(map((t) -> cited(t["name"], t), row["tests"] or [])),
      "calls" => capped(row["calls"] or [])
    }
    if size(json_stringify(a)) > CONTEXT_BYTES
      assoc(a, "doc", row["gloss"])
    else
      a
    end
  end
end

@doc """
context_lines is a context answer as text: the word and its import, its doc, then each list with its total.

    context_lines({"query" => "a::x", "word" => nil, "outcome" => "none"}) #=> ["arika: no word `a::x`"]
"""
def context_lines(a)
  if a["outcome"] == "none"
    ["arika: no word `#{a["query"]}`"]
  else
    listed = fn(label, c)
      append(
        ["#{label} (#{to_s(size(c["shown"]))} of #{to_s(c["total"])}):"],
        map(
          fn(x)
            if x["word"] != nil
              "  #{x["word"]}  (#{x["file"]}:#{to_s(x["line"])})"
            else
              "  #{x}"
            end
          end,
          c["shown"]
        )
      )
    end
    flat_map(
      [
        [
          "#{a["word"]}  #{a["kind"]}  (#{a["file"]}:#{to_s(a["line"])})",
          a["import"],
          "doc: #{a["doc"] or "none"}",
          "reach: #{join(a["reach"], ", ")}"
        ],
        listed("laws", a["laws"]),
        listed("callers", a["callers"]),
        listed("tests", a["tests"]),
        listed("calls", a["calls"])
      ],
      (x) -> x
    )
  end
end

@doc """
TOOLS is the arika service's schema in blue: each tool's name, the verb it answers with, what it answers, and its arguments. The MCP tool list (`blue arika tools`, docs/arika-tools.json) is rendered from it and nothing else.

    size(TOOLS) #=> 8
"""
TOOLS = [
  {
    name: "blue_word_find",
    verb: "find",
    about: "Blue words whose name, package or doc gloss match an intent, ranked by BM25",
    args: [
      {
        name: "text",
        type: "string",
        required: true,
        about: "the intent, in words"
      },
      {
        name: "limit",
        type: "integer",
        required: false,
        about: "at most this many hits (default 12)"
      }
    ]
  },
  {
    name: "blue_word_get",
    verb: "get",
    about: "Every fact of one blue word: id, hashes, shape, gloss, file, line, calls, reach, tests",
    args: [
      {
        name: "word",
        type: "string",
        required: true,
        about: "pkg::name or a readable id"
      }
    ]
  },
  {
    name: "blue_word_uses",
    verb: "uses",
    about: "The blue definitions that call a word",
    args: [
      {
        name: "word",
        type: "string",
        required: true,
        about: "pkg::name or a readable id"
      }
    ]
  },
  {
    name: "blue_word_why",
    verb: "why",
    about: "Why a blue word exists and is shaped as it is: the reasons recorded for it (its @doc, the commits and ROADMAP/HORIZON lines that name it), what pins it (tests, callers, the commit that wrote it), each cited; `no recorded reason` when every source was read and none says why",
    args: [
      {
        name: "word",
        type: "string",
        required: true,
        about: "pkg::name or a readable id"
      }
    ]
  },
  {
    name: "blue_word_context",
    verb: "context",
    about: "One bounded answer to write against a blue word: its id, kind, import line, doc, reach, the laws that hold it, its callers, its tests and what it calls, each list capped with its total, the whole at most 8192 bytes of JSON",
    args: [
      {
        name: "word",
        type: "string",
        required: true,
        about: "pkg::name or a readable id"
      }
    ]
  },
  {
    name: "blue_word_groups",
    verb: "groups",
    about: "Functions that share one computed shape across words: copies a word could replace",
    args: [
      {
        name: "min",
        type: "integer",
        required: false,
        about: "the smallest size in nodes (default 12)"
      }
    ]
  },
  {
    name: "blue_word_changes",
    verb: "changed",
    about: "How a package's words moved since an older facts file: added, removed, code or doc moved",
    args: [
      {
        name: "package",
        type: "string",
        required: true,
        about: "the package path"
      },
      {
        name: "since",
        type: "string",
        required: true,
        about: "the older facts.jsonl, on the server"
      }
    ]
  },
  {
    name: "blue_word_ask",
    verb: "ask",
    about: "A named question over blue's knowledge graph: untested-CAPABILITY is the definitions that reach the capability and that no test names",
    args: [
      {
        name: "question",
        type: "string",
        required: true,
        about: "untested-network, untested-filesystem, ..."
      }
    ]
  }
]

@doc """
tool_schema is a tool's arguments as a JSON Schema object.

    tool_schema(TOOLS[2])["required"] #=> ["word"]
"""
def tool_schema(t)
  {
    "type" => "object",
    "properties" => reduce(
      fn(m, a)
        assoc(m, a[:name], {"type" => a[:type], "description" => a[:about]})
      end,
      {},
      t[:args]
    ),
    "required" => map((a) -> a[:name], filter((a) -> a[:required], t[:args])),
    "additionalProperties" => false
  }
end

@doc """
tool_list is the MCP tool list rendered from TOOLS.

    first(tool_list)["name"] #=> "blue_word_find"
"""
def tool_list()
  map((t) -> mcp_tool(t[:name], t[:about], tool_schema(t)), TOOLS)
end

@doc """
tool_call answers one tool call from the facts, through the verb its TOOLS row names.

    tool_call("blue_word_groups", {}, {"rows" => [], "rules" => [], "root" => "b3:00"})["groups"] #=> []
"""
def tool_call(name, args, ctx)
  t = retsu::find_first((x) -> x[:name] == name, TOOLS)
  verb_answer(t[:verb], args, ctx)
end

@doc """
verb_answer is one fact verb's answer, its arguments read as the CLI and the tools both give them.

    verb_answer("groups", {}, {"rows" => [], "rules" => [], "root" => "b3:00"})["min"] #=> 12
"""
def verb_answer(verb, q, ctx)
  rows = ctx["rows"]
  out = if verb == "find"
    find_answer(q["text"], q["limit"] or LIMIT, rows)
  elsif verb == "get"
    get_answer(q["word"], rows)
  elsif verb == "uses"
    uses_answer(q["word"], rows)
  elsif verb == "why"
    why_answer(q["word"], rows, ctx["dir"] or "bidamas")
  elsif verb == "context"
    context_answer(q["word"], rows)
  elsif verb == "groups"
    groups_answer(q["min"] or MIN_GROUP, rows)
  elsif verb == "changed"
    changed_answer(q["package"], facts_rows(q["since"]), rows)
  elsif verb == "golden"
    golden_answer(q["questions"], rows)
  else
    ask_answer(q["question"], ctx["store"], rows, ctx["rules"], ctx["root"])
  end
  assoc(out, "snapshot_root", ctx["root"])
end

@doc """
facts_rows reads a facts file: one JSON row per line.

    facts_rows(nil) #=> []
"""
def facts_rows(path)
  if path.nil?
    []
  else
    map(json_read, filter((l) -> l != "", split(read_file(path), line_break)))
  end
end

@doc """
arika_server is the MCP server over one set of facts: TOOLS, answered by tool_call.

    arika_server({"rows" => [], "rules" => [], "root" => "b3:00"})[:name] #=> "arika"
"""
def arika_server(ctx)
  mcp_server(
    "arika",
    "0.1.0",
    tool_list,
    (name, args) -> tool_call(name, args, ctx)
  )
end

@doc """
fresh_root is the root the facts hash to, or the refusal when the header names another: nil header means the facts were built in this process.

    fresh_root({"root" => nil, "rows" => []})[:root] #=> "b3:#{ct_root([])}"
"""
def fresh_root(check)
  root = "b3:#{snapshot_root_of(units_of(check["rows"]))}"
  if check["root"].nil? or check["root"] == root
    {root:}
  else
    {why: stale(check), root: check["root"]}
  end
end

@doc """
fact_lines is a fact verb's answer as text.

    fact_lines("groups", {"groups" => []}) #=> ["arika: no shape is shared by two words"]
"""
def fact_lines(verb, a)
  if verb == "find"
    lines_or(
      map(
        fn(h)
          "#{h["word"]}  #{h["gloss"] or ""}  (#{h["file"]}:#{to_s(h["line"])})"
        end,
        a["hits"]
      ),
      "arika: no word matches `#{a["query"]}`"
    )
  elsif verb == "get"
    lines_or(map(json_stringify, a["rows"]), "arika: no word `#{a["query"]}`")
  elsif verb == "uses"
    lines_or(
      map(
        (c) -> "#{c["word"]}  (#{c["file"]}:#{to_s(c["line"])})",
        a["callers"]
      ),
      "arika: nothing calls #{a["word"]}"
    )
  elsif verb == "why"
    why_lines(a)
  elsif verb == "context"
    context_lines(a)
  elsif verb == "groups"
    lines_or(
      map(
        (g) -> "#{to_s(g["size"])} nodes: #{join(g["words"], ", ")}",
        a["groups"]
      ),
      "arika: no shape is shared by two words"
    )
  elsif verb == "golden"
    lines_or(
      map(
        fn(l)
          "lost     #{l["intent"]}: #{l["want"]}, found #{to_s(l["found"])}"
        end,
        a["lost"]
      ),
      "arika: #{to_s(a["asked"])} golden questions keep their top hit"
    )
  elsif verb == "changed"
    append(
      append(
        map((w) -> "added    #{w}", a["added"]),
        map((w) -> "removed  #{w}", a["removed"])
      ),
      map(
        fn(m)
          "moved    #{m["word"]} (#{if m["code"]
  "code"
else
  "doc or names only"
end})"
        end,
        a["moved"]
      )
    )
  else
    lines_or(a["answers"], "arika: no definition answers #{a["question"]}")
  end
end

@doc """
lines_or is the lines, or the one line saying there are none.

    lines_or([], "none") #=> ["none"]
"""
def lines_or(lines, none)
  if is_empty(lines)
    [none]
  else
    lines
  end
end

@doc """
over_facts answers a fact verb: refused as blind when the facts are stale; `quads` writes N-Quads, `mcp` answers one JSON-RPC request, `serve` serves the tools over Streamable HTTP; the rest print their answer as text or JSON.

    over_facts("groups", "--json", {}, {"root" => nil, "rows" => []}) #=> true
"""
def over_facts(verb, mode, q, check)
  fresh = fresh_root(check)
  if fresh[:why] != nil
    refuse(mode, q, fresh[:why])
  else
    ctx = {
      "rows" => check["rows"],
      "rules" => q["rules"] or [],
      "root" => fresh[:root],
      "store" => q["store"],
      "dir" => q["dir"]
    }
    if verb == "quads"
      lines = map(
        (x) -> khipu::write_quad(x, ""),
        blue_quads(ctx["rows"], ctx["rules"], ctx["root"])
      )
      write_file(q["out"], unlines(distinct(lines)))
      write_stdout(unlines(["arika: wrote #{q["out"]}"]))
    elsif verb == "mcp"
      out = mcp_answer(arika_server(ctx), q["request"])
      if out != nil
        write_stdout(unlines([json_stringify(out)]))
      end
    elsif verb == "serve"
      serve(q["addr"], "/healthz", mcp_handler(arika_server(ctx)))
    else
      a = verb_answer(verb, q, ctx)
      if mode == "--json"
        write_stdout(unlines([json_stringify(a)]))
      else
        write_stdout(unlines(fact_lines(verb, a)))
      end
    end
  end
  true
end

@doc """
hit: A made-up match for the tests.
"""
def hit(tier, fix)
  {
    "word" => "retsu::running_sum",
    "package" => "retsu",
    "name" => "running_sum",
    "foundation" => fix == "import",
    "fix" => fix,
    "tier" => tier,
    "id" => "blue:blue:retsu::running_sum@0123456789ab"
  }
end

@doc """
found: A made-up answer with these matches, for the tests.
"""
def found(hits)
  {
    "outcome" => "found",
    "file" => "a.b",
    "defs" => [{"name" => "totals", "line" => 3, "hits" => hits}]
  }
end

test "a found copy names the word, its id and the import line"
  l = first(like_text(found([hit("T1", "import")])))
  assert contains?(l, "a.b:3: def totals is the code of retsu::running_sum")
  assert contains?(l, "T1, blue:blue:retsu::running_sum@0123456789ab")
  assert contains?(l, "use(\"retsu\", [:running_sum])")
end

test "each tier reads as what it proves"
  assert contains?(
    first(like_text(found([hit("T0", "import")]))),
    "an exact copy of"
  )
  assert contains?(
    first(like_text(found([hit("T2", "import")]))),
    "through a wrapper"
  )
end

test "a domain word says move down"
  assert contains?(
    first(like_text(found([hit("T1", "move_down")]))),
    "move the shape down"
  )
end

test "the hook is silent unless a word is found, and never claims to block"
  assert like_hook({"outcome" => "empty", "defs" => []}) == []
  assert like_hook({"outcome" => "blind", "why" => "x"}) == []
  out = like_hook(found([hit("T1", "import")]))
  assert size(out) == 2
  assert retsu::last(out) == "arika: this is advice; nothing is blocked"
end

test "blind is said, never read as empty"
  l = first(
    like_text({"outcome" => "blind", "file" => "a.b", "why" => "no parse"})
  )
  assert contains?(l, "blind")
end

test "a catalogue row reads as its word and gloss; a package row is no word"
  row = "| `retsu::running_sum(xs)` |  |  |  | running_sum: Running totals |"
  assert catalog_row(row) ==
    {"word" => "retsu::running_sum", "gloss" => "running_sum: Running totals"}
  assert catalog_row("| [`retsu`](#retsu) | 0.1.0 | — | 1 | 2 | lists |").nil?
  assert catalog_row("# Bidama catalogue").nil?
end

test "a word is found by name, old spelling, part and gloss, in that order"
  facts = {
    "query" => "sum",
    "words" => [
      {"word" => "kazu::sum", "foundation" => true},
      {"word" => "retsu::running_sum", "foundation" => true},
      {"word" => "ran::roll", "foundation" => false}
    ],
    "moves" => [
      {"old" => "angou::sum", "word" => "kazu::sum", "since" => "0.1.1"}
    ],
    "catalog" => "CATALOG.md",
    "blind" => []
  }
  rows = [{"word" => "ran::roll", "gloss" => "roll: the sum of dice"}]
  m = word_matches(facts, rows)
  assert map((w) -> w["word"], m["names"]) == ["kazu::sum"]
  assert map((o) -> o["word"], m["old"]) == ["kazu::sum"]
  assert map((w) -> w["word"], m["parts"]) == ["retsu::running_sum"]
  assert map((r) -> r["word"], m["glosses"]) == ["ran::roll"]
  out = word_text(m)
  assert first(out) == "T5 name    kazu::sum (foundation)"
end

test "facts that hash to the header's root pass; one changed fact is refused"
  rows = [
    {"package" => "a", "word" => "a::x", "gloss" => "x"},
    {"package" => "b", "word" => "b::y", "gloss" => "y"}
  ]
  root = "b3:#{snapshot_root_of(units_of(rows))}"
  assert stale({"root" => root, "rows" => rows}).nil?
  edited = [rows[0], {"package" => "b", "word" => "b::y", "gloss" => "z"}]
  assert contains?(stale({"root" => root, "rows" => edited}), "stale")
end

test "no catalogue makes the gloss tier blind, not empty"
  facts = {
    "query" => "zzz",
    "words" => [],
    "moves" => [],
    "catalog" => nil,
    "blind" => []
  }
  out = word_text(word_matches(facts, []))
  assert contains?(retsu::last(out), "glosses blind")
end

@doc """
fixture_row is a facts row for the tests: a function of `package`, with its reach, calls and tests.

    fixture_row("a", "x", [], [], [])["word"] #=> "a::x"
"""
def fixture_row(package, name, reach, calls, tests)
  {
    "word" => "#{package}::#{name}",
    "id" => "blue:blue:#{package}::#{name}@000000000000",
    "package" => package,
    "name" => name,
    "kind" => "function",
    "def_hash" => "b3:#{name}",
    "shape" => "b3:shape-#{name}",
    "size" => 20,
    "file" => "#{package}/#{package}.b",
    "line" => 1,
    "gloss" => "#{name}: a fixture word",
    "reach" => reach,
    "calls" => calls,
    "tests" => tests,
    "legacy" => []
  }
end

@doc """
a_test is a test block entry of a facts row, for the tests.

    a_test("t")["doc"] #=> false
"""
def a_test(name)
  {"file" => "a/a.b", "line" => 9, "name" => name, "doc" => false}
end

test "a definition that reaches the network with no test is answered; a test removes it"
  store = path_join(getenv("TMPDIR", "/tmp"), "arika-test-untested.jsonl")
  rows = [
    fixture_row("a", "fetch", ["network"], [], []),
    fixture_row("a", "post", ["network"], [], [a_test("posts")]),
    fixture_row("a", "pure", [], [], []),
    fixture_row("a", "wrap", ["network"], ["a::fetch"], [])
  ]
  answer = ask_answer("untested-network", store, rows, [], "b3:00")
  assert answer["answers"] == %w[a::fetch a::wrap]
  tested = [
    fixture_row("a", "fetch", ["network"], [], [a_test("fetches")]),
    rows[1],
    rows[2],
    rows[3]
  ]
  assert get(
    ask_answer("untested-network", store, tested, [], "b3:00"),
    "answers"
  ) == ["a::wrap"]
end

test "rules and doc examples are quads, and every quad is in the snapshot's graph"
  rule = {
    "code" => "B0070",
    "slug" => "reuse",
    "severity" => "warning",
    "law" => "x"
  }
  doc = {
    "file" => "a/a.b",
    "line" => 2,
    "name" => "@doc fetch example 1",
    "doc" => true
  }
  qs = blue_quads([fixture_row("a", "fetch", [], [], [doc])], [rule], "b3:00")
  assert every?((q) -> q[:g] == node("snapshot", "b3:00"), qs)
  assert member?(node("class", "DocExample"), map((q) -> q[:o], qs))
  assert member?(node("rule", "B0070"), map((q) -> q[:s], qs))
end

test "find ranks a word by its gloss and name; groups and changes read the rows"
  rows = [
    fixture_row("a", "running_sum", [], [], []),
    fixture_row("b", "fetch", [], [], [])
  ]
  assert first(find_answer("running", 3, rows)["hits"])["word"] ==
    "a::running_sum"
  same = [
    rows[0],
    assoc(
      fixture_row("b", "totals", [], [], []),
      "shape",
      "b3:shape-running_sum"
    )
  ]
  assert first(groups_answer(12, same)["groups"])["words"] ==
    %w[a::running_sum b::totals]
  assert groups_answer(30, same)["groups"] == []
  newer = [
    assoc(rows[1], "def_hash", "b3:other"),
    fixture_row("b", "new", [], [], [])
  ]
  c = changed_answer("b", rows, newer)
  assert c["added"] == ["b::new"]
  assert c["moved"] == [{"word" => "b::fetch", "code" => false}]
  assert get(
    nth(
      0,
      get(
        uses_answer(
          "a::fetch",
          [fixture_row("a", "wrap", [], ["a::fetch"], [])]
        ),
        "callers"
      )
    ),
    "word"
  ) == "a::wrap"
end

test "the MCP tools are rendered from TOOLS and answered by their verbs"
  names = map((t) -> t["name"], tool_list)
  assert names == map((t) -> t[:name], TOOLS)
  ctx = {
    "rows" => [fixture_row("a", "running_sum", [], [], [])],
    "rules" => [],
    "root" => "b3:00"
  }
  call = {
    "jsonrpc" => "2.0",
    "id" => 1,
    "method" => "tools/call",
    "params" => {
      "name" => "blue_word_find",
      "arguments" => {"text" => "running"}
    }
  }
  out = mcp_answer(arika_server(ctx), call)
  assert first(out["result"]["structuredContent"]["hits"])["word"] ==
    "a::running_sum"
end

test "why cites each recorded reason, and a word with none answers no recorded reason"
  fetch = assoc(
    fixture_row("a", "fetch", [], [], [a_test("fetches")]),
    "doc",
    unlines(["fetch: the body of a page.", "", "    fetch(1) #=> 1"])
  )
  bare_row = assoc(
    assoc(fixture_row("a", "bare", [], ["a::fetch"], []), "gloss", nil),
    "doc",
    nil
  )
  rows = [fetch, bare_row]
  read = {
    "history" => {
      "found" => {
        "commits" => [
          {
            "source" => "commit",
            "cite" => "commit 0123456789ab",
            "text" => "a::fetch reads pages"
          }
        ],
        "written" => nil
      }
    },
    "plans" => [{"found" => []}]
  }
  f = why_judged("a::fetch", rows, read)
  assert f["outcome"] == "found"
  assert map((r) -> r["source"], f["reasons"]) == %w[doc commit]
  assert first(f["reasons"])["text"] == "fetch: the body of a page."
  assert first(f["reasons"])["cite"] == "a/a.b:1"
  assert map((p) -> p["text"], f["pins"]) == %w[fetches a::bare]
  empty = {
    "history" => {"found" => {"commits" => [], "written" => nil}},
    "plans" => [{"found" => []}]
  }
  b = why_judged("a::bare", rows, empty)
  assert b["outcome"] == NO_REASON
  assert b["reasons"] == []
  assert contains?(
    join(why_lines(b), line_break),
    "a::bare: no recorded reason"
  )
  unread = assoc(empty, "history", {"blind" => "no git"})
  assert why_judged("a::bare", rows, unread)["outcome"] == "blind"
end

test "a plan line names a word by its path or by its name in backticks beside its package"
  text = unlines(
    [
      "| a | kumo::fetch reads | b |",
      "kumo::fetch_all is another word",
      "`fetch` is kumo's reader. It is old.",
      "`fetch` alone names nothing"
    ]
  )
  ls = plan_lines("docs/P.md", text, "kumo", "fetch")
  assert map((l) -> l["cite"], ls) == %w[docs/P.md:1 docs/P.md:3]
  assert map((l) -> l["text"], ls) ==
    ["kumo::fetch reads", "`fetch` is kumo's reader"]
end
