@moduledoc """
repair: the fixes of blue's own rules, written in blue. The check stage hands it one file's text, its trees with their places, and each finding that carries no fix; `repairs` answers the edits that put each right. A fix is `sure` only when the program means what it meant; any other is a suggestion that `blue check --fix` never applies. A test it writes is red until a person says what the code answers.

    repairs({"text" => "", "forms" => [], "found" => [], "levels" => {}, "package" => false}) #=> []
"""

use("moji", [:text_of])
use("retsu", %i[first last rest zip])

@doc """
UNWRITTEN: What stands where a repair leaves something for the author to say.
"""
UNWRITTEN = ":unwritten"

@doc """
cut: the text between two places of a list of characters.

    cut(["a", "b", "c"], 1, 3) #=> "bc"
"""
def cut(cs, from, to)
  text_of(cs, from, to)
end

@doc """
quoted: the names a message holds between backticks.

    quoted("`a` of `b`") #=> ["a", "b"]
"""
def quoted(text)
  parts = split(text or "", "`")
  map((i) -> parts[i], filter((i) -> i % 2 == 1, range(count(parts))))
end

@doc """
between: the text after one mark and before the next, or nil when either is missing.

    between("a (b) c", "(", ")") #=> "b"
    between("a", "(", ")") #=> nil
"""
def between(text, open, close)
  at = text_index(text, open, 0)
  if at >= 0
    from = at + count(chars(open))
    to = text_index(text, close, from)
    if to >= 0
      cut(chars(text), from, to)
    end
  end
end

@doc """
edit: what to write between two places of the file.

    edit(1, 2, "x") #=> {"from" => 1, "to" => 2, "new" => "x"}
"""
def edit(from, to, new)
  {"from" => from, "to" => to, "new" => new}
end

@doc """
suggest: a fix a person has to agree with.

    suggest("write `x`", [])["sure"] #=> false
"""
def suggest(say, edits)
  {"say" => say, "sure" => false, "edits" => edits}
end

@doc """
settle: a fix that keeps what the program means.

    settle("write `x`", [])["sure"] #=> true
"""
def settle(say, edits)
  {"say" => say, "sure" => true, "edits" => edits}
end

@doc """
only: a suggestion whose rivals are every other way there is, with the reason no other is right.

    only(suggest("x", []), "it is the one field left")["only"] #=> "it is the one field left"
"""
def only(fix, why)
  assoc(fix, "only", why)
end

@doc """
taken: a suggestion whose value the author of the program wrote, with the place it was read.

    taken(suggest("x", []), "line 3")["from"] #=> "line 3"
"""
def taken(fix, place)
  assoc(fix, "from", place)
end

@doc """
stand_in: a suggestion that writes a stand-in for a value only a person knows.

    stand_in(suggest("x", []))["gap"] #=> true
"""
def stand_in(fix)
  assoc(fix, "gap", true)
end

@doc """
one_slip: whether one slip of the hand makes a name of another: a letter left out, added or changed, or two that changed places. A name of fewer than four letters is too short to tell.

    one_slip("nmae", "name")      #=> true
    one_slip("verbos", "verbose") #=> true
    one_slip("id", "in")          #=> false
    one_slip("first", "last")     #=> false
"""
def one_slip(a, b)
  if a == b or count(chars(a)) < 4 or count(chars(b)) < 4
    false
  else
    same = likeness(a, b)
    x = drop(same, chars(a))
    y = drop(same, chars(b))
    turned = count(x) > 1 and
      count(y) > 1 and
      x[0] == y[1] and
      x[1] == y[0] and
      drop(2, x) == drop(2, y)
    drop(1, x) == drop(1, y) or drop(1, x) == y or x == drop(1, y) or turned
  end
end

@doc """
slipped: the one name of a list that is one slip from what was written, or nil when none or several are.

    slipped("nmae", ["id", "name"])    #=> "name"
    slipped("nams", ["name", "names"]) #=> nil
"""
def slipped(name, options)
  near = filter((o) -> one_slip(name, o), options)
  if count(near) == 1
    first(near)
  end
end

@doc """
among: a fix that writes one name of a closed list, as the only one there is when that name alone is one slip away.

    among("nmae", "name", ["id", "name"], suggest("x", []))["only"] #=> "`name` is the one name it can be that is one slip from `nmae`"
    among("a", "name", ["id", "name"], suggest("x", []))["only"]    #=> nil
"""
def among(old, new, known, fix)
  if slipped(old, known) == new
    only(
      fix,
      "`#{new}` is the one name it can be that is one slip from `#{old}`"
    )
  else
    fix
  end
end

@doc """
nodes: a tree and every tree inside it.

    count(nodes({"of" => [{"v" => "a"}]})) #=> 2
"""
def nodes(tree)
  if tree["of"].nil?
    [tree]
  else
    cons(tree, append(*cons([], map(nodes, tree["of"]))))
  end
end

@doc """
head: the word a tree calls, or nil.

    head({"of" => [{"k" => "sym", "v" => "f"}]}) #=> "f"
"""
def head(tree)
  if tree["of"] != nil and not empty?(tree["of"])
    tree["of"][0]["v"]
  end
end

@doc """
every_node: Every node of a file, inside one another.
"""
def every_node(file)
  file["nodes"] or append(*cons([], map(nodes, file["forms"])))
end

@doc """
holds?: Whether a form reaches around the place of a finding.
"""
def holds?(tree, d)
  tree["from"] <= d["from"] and d["to"] <= tree["to"]
end

@doc """
form_of: the top-level form a finding is in, or nil.

    form_of({"forms" => []}, {"from" => 0, "to" => 1}) #=> nil
"""
def form_of(file, d)
  if d["in"].nil?
    first(filter((f) -> holds?(f, d), file["forms"]))
  else
    file["forms"][d["in"]]
  end
end

@doc """
near: every tree of the top-level form a finding is in.

    near({"forms" => []}, {"from" => 0, "to" => 1}) #=> []
"""
def near(file, d)
  form = form_of(file, d)
  if form.nil?
    []
  else
    nodes(form)
  end
end

@doc """
node_at: the outermost tree that stands exactly where a finding does, or nil.

    node_at({"forms" => []}, {"from" => 0, "to" => 1}) #=> nil
"""
def node_at(file, d)
  first(
    filter((n) -> n["from"] == d["from"] and n["to"] == d["to"], near(file, d))
  )
end

@doc """
source: The text of one node.
"""
def source(file, tree)
  cut(file["cs"], tree["from"], tree["to"])
end

@doc """
said: The text a finding points at.
"""
def said(file, d)
  cut(file["cs"], d["from"], d["to"])
end

@doc """
line_start: where the line of a place starts.

    line_start({"text" => "a\nbc", "cs" => ["a", "\n", "b", "c"]}, 3) #=> 2
"""
def line_start(file, at)
  if at <= 0
    0
  else
    text_last_index(file["text"], line_break, at - 1) + 1
  end
end

@doc """
line_end: where the line of a place ends, its newline included.

    line_end({"text" => "a\nbc", "cs" => ["a", "\n", "b", "c"]}, 0) #=> 2
"""
def line_end(file, at)
  next_line = text_index(file["text"], line_break, at)
  if next_line < 0
    count(file["cs"])
  else
    next_line + 1
  end
end

@doc """
indent: The spaces before the line that holds a place.
"""
def indent(file, at)
  from = line_start(file, at)
  line = cut(file["cs"], from, at)
  if trim(line) == ""
    line
  else
    cut(
      file["cs"],
      from,
      from +
        count(chars(line)) -
        count(chars(join(drop(count(spaces(line)), chars(line)), "")))
    )
  end
end

@doc """
spaces: the blanks a line starts with.

    spaces("  a b") #=> [" ", " "]
"""
def spaces(line)
  cs = chars(line)
  seen = filter((i) -> cs[i] != " ", range(count(cs)))
  if empty?(seen)
    cs
  else
    take(first(seen), cs)
  end
end

@doc """
end_of_text: where the last thing a file says ends.

    end_of_text({"text" => "a\n\n", "cs" => ["a", "\n", "\n"]}) #=> 1
"""
def end_of_text(file)
  file["end"] or count(chars(trim("x#{file["text"]}"))) - 1
end

@doc """
drop_lines: The edit that takes out the lines of a form.
"""
def drop_lines(file, d)
  edit(line_start(file, d["from"]), line_end(file, d["to"] - 1), "")
end

@doc """
fresh: a name no other of the taken ones holds: itself, or itself and a number.

    fresh("a", ["a", "a 2"], " ") #=> "a 3"
"""
def fresh(name, taken, mark)
  if member?(name, taken)
    tried = map((n) -> "#{name}#{mark}#{n}", range(2, count(taken) + 3))
    first(filter((n) -> not member?(n, taken), tried))
  else
    name
  end
end

@doc """
titles: The names of the tests in a file.
"""
def titles(file)
  file["titles"] or
    map(
      (n) -> n["of"][1]["v"],
      filter((n) -> head(n) == "deftest", every_node(file))
    )
end

@doc """
unwritten: a value that stops the test it stands in, saying what is to be written there.

    unwritten("x") #=> "raise(:unwritten, \"x\")"
"""
def unwritten(what)
  "raise(#{UNWRITTEN}, \"#{what}\")"
end

@doc """
stands_alone: whether the example line at a place needs nothing said on a line above it.

    stands_alone(["    x = 1", "    f(x) #=> 2"], 1) #=> false
    stands_alone(["", "    f(1) #=> 2"], 1)          #=> true
"""
def stands_alone(lines, i)
  if i == 0 or trim(lines[i - 1]) == ""
    true
  else
    contains?(lines[i - 1], " #=> ") and stands_alone(lines, i - 1)
  end
end

@doc """
shown_in: The examples that one description shows.
"""
def shown_in(file, span, above)
  lines = split(cut(file["cs"], span[0], span[1]), line_break)
  told = filter(
    fn(i)
      starts_with?(lines[i], " ") and
        contains?(lines[i], " #=> ") and
        stands_alone(lines, i)
    end,
    range(count(lines))
  )
  map(
    fn(i)
      halves = split(trim(lines[i]), " #=> ")
      {
        "expr" => trim(join(take(count(halves) - 1, halves), " #=> ")),
        "value" => trim(last(halves)),
        "place" => "the example on line #{above + i}"
      }
    end,
    told
  )
end

@doc """
shown: every example of the docs of a file that one line says whole: the call, what it answers, and where that is written.
"""
def shown(file)
  file["shown"] or
    append(
      *cons(
        [],
        map(
          (p) -> shown_in(file, p[0], p[1]),
          with_lines(file, doc_spans(file))
        )
      )
    )
end

@doc """
with_lines: each span with the number of the line it starts on. The text between a span and the one before it is read once, so a file of many docs costs its length.

    with_lines({"cs" => chars("a\nb\nc")}, [[2, 3], [4, 5], [0, 1]]) #=> [[[2, 3], 2], [[4, 5], 3], [[0, 1], 1]]
"""
def with_lines(file, spans)
  reverse(
    reduce(
      fn(done, span)
        [at, line] = if empty?(done) or done[0][0][0] > span[0]
          [0, 1]
        else
          [done[0][0][0], done[0][1]]
        end
        breaks = count(split(cut(file["cs"], at, span[0]), line_break)) - 1
        cons([span, line + breaks], done)
      end,
      [],
      spans
    )
  )
end

@doc """
calls_it: whether an expression is a call of a name and nothing more around its head.

    calls_it("f(1)", "f")  #=> true
    calls_it("f", "f")     #=> true
    calls_it("fg(1)", "f") #=> false
"""
def calls_it(expr, name)
  expr == name or starts_with?(expr, "#{name}(")
end

@doc """
given_count: how many arguments the text of one call passes, or nil when it says more than one call.

    given_count("f(1, [2, 3])") #=> 2
    given_count("f")            #=> 0
    given_count("f(1).x")       #=> nil
"""
def given_count(expr)
  cs = chars(expr)
  read = reduce(
    fn(s, i)
      c = cs[i]
      quoted_text = s["quoted"]
      depth = s["depth"]
      if quoted_text
        assoc(s, "quoted", c != "\"" or cs[i - 1] == "\\")
      elsif c == "\""
        assoc(s, "quoted", true)
      elsif member?(c, ["(", "[", "{"])
        assoc(s, "depth", depth + 1)
      elsif member?(c, [")", "]", "}"])
        closed = assoc(s, "depth", depth - 1)
        if depth == 1
          assoc(closed, "ends", append(s["ends"], [i]))
        else
          closed
        end
      elsif c == "," and depth == 1
        assoc(s, "commas", s["commas"] + 1)
      else
        s
      end
    end,
    {"depth" => 0, "commas" => 0, "ends" => [], "quoted" => false},
    range(count(cs))
  )
  opens = text_index(expr, "(", 0)
  if opens < 0
    0
  elsif read["ends"] != [count(cs) - 1]
    nil
  elsif trim(cut(cs, opens + 1, count(cs) - 1)) == ""
    0
  else
    read["commas"] + 1
  end
end

@doc """
from_example: the test an example gives: what it calls answers what it says.

    from_example({"expr" => "f(1)", "value" => "2", "place" => "line 3"}) #=> "assert f(1) == 2"
"""
def from_example(e)
  "assert #{e["expr"]} == #{e["value"]}"
end

@doc """
tested_by: A test made from the examples a description shows, when it shows some.
"""
def tested_by(file, title, examples)
  if empty?(examples)
    []
  else
    [
      taken(
        assoc(
          scaffold(file, title, "", map(from_example, examples)),
          "say",
          "add the test `#{title}` from its example"
        ),
        join(map((e) -> e["place"], examples), " and ")
      )
    ]
  end
end

@doc """
scaffold: a test at the end of a file, red until a person writes what the code answers.
"""
def scaffold(file, title, options, lines)
  named = fresh(title, titles(file), " ")
  body = join(map((l) -> join_lines(["", "  #{l}"]), lines), "")
  at = end_of_text(file)
  suggest(
    "add the test `#{named}`, red until you write what the code answers",
    [
      edit(
        at,
        at,
        join_lines(["", "", "test \"#{named}\"#{options}#{body}", "end"])
      )
    ]
  )
end

@doc """
answers: A line of a test that waits for the author to say what a call answers.
"""
def answers(name, call)
  "assert #{unwritten("say what #{name} answers")} == #{call}"
end

@doc """
listed: the names of a `use`, or nil when it brings the whole.

    listed({"of" => [{"v" => "use"}, {"v" => "a"}]}) #=> nil
"""
def listed(tree)
  if count(tree["of"]) > 2
    map((k) -> k["v"], rest(tree["of"][2]["of"] or [{}]))
  end
end

@doc """
uses: The imports of a file that list names.
"""
def uses(file)
  file["uses"] or
    filter((f) -> head(f) == "use" and count(f["of"]) > 1, file["forms"])
end

@doc """
keywords: a list of names as a `use` writes it.

    keywords(["a"]) #=> "[:a]"
    keywords(["a", "b"]) #=> "%i[a b]"
"""
def keywords(names)
  if count(names) == 1
    "[:#{first(names)}]"
  else
    "%i[#{join(names, " ")}]"
  end
end

@doc """
unlist: The edit that takes one name out of an import.
"""
def unlist(file, tree, name)
  left = filter((n) -> n != name, listed(tree))
  if empty?(left)
    drop_lines(file, tree)
  else
    names = tree["of"][2]
    edit(names["from"], names["to"], keywords(left))
  end
end

@doc """
use_line: the edit that puts one `use` line where its package sorts among the others.
"""
def use_line(file, among, name, line)
  after = first(filter((u) -> compare(name, path_text(u)) < 0, among))
  if after != nil
    edit(after["from"], after["from"], line)
  elsif not empty?(among)
    at = line_end(file, last(among)["to"] - 1)
    edit(at, at, line)
  else
    at = file["head"] or 0
    edit(
      at,
      at,
      if at == 0
        unlines([line])
      else
        join_lines(["", "", trim(line)])
      end
    )
  end
end

@doc """
path_text: the path a `use` names, or "" when it is not written as one text.

    path_text({"of" => [{"v" => "use"}, {"v" => "a"}]}) #=> "a"
"""
def path_text(tree)
  tree["of"][1]["v"] or ""
end

@doc """
add_use: where a file brings in one more bidama, and the line that does it.
"""
def add_use(file, name)
  use_line(file, uses(file), name, unlines(["use(\"#{name}\")"]))
end

@doc """
one_of_each: the fix of a `use` that is there twice, out of its place, or lists what it should not.
"""
def one_of_each(file, d)
  message = d["message"]
  tree = first(
    filter((u) -> holds?(u, d) or u["from"] == d["from"], uses(file))
  )
  others = filter((u) -> u["from"] != tree["from"], uses(file))
  name = first(quoted(message))
  if contains?(message, "is used twice")
    same = first(filter((u) -> path_text(u) == name, others))
    more = listed(tree) or []
    if same.nil? or empty?(more)
      [suggest("say it once", [drop_lines(file, tree)])]
    else
      names = distinct(append(listed(same) or [], more))
      [
        settle(
          "list the names of both in the first",
          [
            edit(
              same["from"],
              same["to"],
              "use(\"#{name}\", #{keywords(names)})"
            ),
            drop_lines(file, tree)
          ]
        )
      ]
    end
  elsif contains?(message, "names both")
    key = first(
      filter(
        fn(n)
          n["k"] == "key" and
            n["v"] == name and
            n["from"] >= tree["from"] and
            n["to"] <= tree["to"]
        end,
        every_node(file)
      )
    )
    held = map((n) -> n["v"], every_node(file))
    own = fresh(name, held, "_")
    [
      suggest(
        "name the second `#{own}`, and write `#{own}::` where it is meant",
        [
          edit(
            key["from"],
            key["to"],
            replace(cut(file["cs"], key["from"], key["to"]), name, own)
          )
        ]
      )
    ]
  elsif contains?(message, "lists nothing")
    path = tree["of"][1]
    [settle("leave the empty list out", [edit(path["to"], tree["to"], ")")])]
  elsif contains?(message, "are not sorted")
    list = tree["of"][2]
    names = distinct(sort_keyed((n) -> n, listed(tree)))
    [
      settle(
        "sort the list, each name once",
        [edit(list["from"], list["to"], keywords(names))]
      )
    ]
  else
    start = first(filter((f) -> head(f) != "use", file["forms"]))
    ahead = filter(
      fn(u)
        start.nil? or
          u["from"] < start["from"] or
          start["from"] < (file["head"] or 0)
      end,
      others
    )
    line = unlines([source(file, tree)])
    [
      settle(
        "put it among the `use` lines at the top, in order",
        [drop_lines(file, tree), use_line(file, ahead, path_text(tree), line)]
      )
    ]
  end
end

@doc """
return_type: Ways to settle a function that answers another type than it says.
"""
def return_type(file, d)
  declared = between(d["message"], "returns ", ",")
  found = last(split(d["message"], "produces "))
  at = text_last_index(file["text"], "-> #{declared}", d["from"])
  if at < 0
    [
      suggest(
        "answer #{declared}",
        [edit(d["from"], d["to"], converted(declared, found, said(file, d)))]
      )
    ]
  else
    from = at + 3
    turned = converted(declared, found, said(file, d))
    append(
      [
        suggest(
          "declare that it returns #{found}",
          [edit(from, from + count(chars(declared)), found)]
        )
      ],
      if contains?(turned, ":unwritten") or contains?(turned, line_break)
        []
      else
        [suggest("answer #{declared}", [edit(d["from"], d["to"], turned)])]
      end
    )
  end
end

@doc """
operand_type: Ways to type a parameter so that an operator can take it.
"""
def operand_type(file, d)
  name = said(file, d)
  wanted = first(split(between(d["message"], "expects ", ",") or "", " or "))
  form = form_of(file, d)
  params = filter(
    fn(n)
      count(n["of"] or []) == 2 and head(n) == name and n["to"] < d["from"]
    end,
    if form.nil?
      []
    else
      nodes(form)
    end
  )
  if empty?(params) or wanted == ""
    []
  else
    typed = first(params)["of"][1]
    [
      suggest(
        "declare that `#{name}` is #{wanted}",
        [edit(typed["from"], typed["to"], wanted)]
      )
    ]
  end
end

@doc """
OPENERS: The words that open a block.
"""
OPENERS = %w[def defmacro fn if unless case begin test quote]

@doc """
CLOSERS: The mark that closes each opening mark.
"""
CLOSERS = {"(" => ")", "[" => "]", "{" => "}"}

@doc """
opened: what a text opens and does not close, the last one first, as the words that close them.

    opened("def f(") #=> [")", "end"]
    opened("f(1)") #=> []
"""
def opened(text)
  spaced = reduce(
    (t, c) -> replace(t, c, " #{c} "),
    text,
    ["(", ")", "[", "]", "{", "}", line_break]
  )
  words = filter((w) -> w != "", split(spaced, " "))
  reduce(
    fn(open, w)
      if get(CLOSERS, w) != nil
        cons(get(CLOSERS, w), open)
      elsif member?(w, OPENERS)
        cons("end", open)
      elsif w == first(open)
        rest(open)
      else
        open
      end
    end,
    [],
    words
  )
end

@doc """
ambiguous: One repair for each package that a name could come from.
"""
def ambiguous(file, d)
  names = quoted(d["message"])
  name = first(names)
  owners = rest(names)
  listing = filter((u) -> member?(name, listed(u) or []), uses(file))
  whole = contains?(d["message"], " could be ")
  map(
    fn(owner)
      others = filter((u) -> u["of"][1]["v"] != owner, listing)
      if whole
        swapped(d, owner)
      elsif empty?(others)
        written = "#{replace(owner, "/", "::")}::#{name}"
        suggest("write `#{written}`", [edit(d["from"], d["to"], written)])
      else
        suggest(
          "take `#{name}` from `#{owner}` alone",
          map((u) -> unlist(file, u, name), others)
        )
      end
    end,
    owners
  )
end

@doc """
not_imported: Brings a word into reach that its file calls but does not import.
"""
def not_imported(file, d)
  parts = split(said(file, d), "::")
  level = join(butlast(parts), "/")
  if member?(last(parts), get(file["levels"], level) or [])
    kind = if file["package"]
      suggest
    else
      settle
    end
    [kind("add `use(\"#{level}\")`", [add_use(file, level)])]
  else
    []
  end
end

@doc """
never_read: Takes a name out of an import that nothing uses.
"""
def never_read(file, d)
  tree = first(filter((u) -> holds?(u, d), uses(file)))
  name = first(
    filter((n) -> member?(n, listed(tree) or []), quoted(d["message"]))
  )
  if tree.nil? or name.nil?
    []
  else
    [settle("leave `#{name}` out", [unlist(file, tree, name)])]
  end
end

@doc """
defines?: whether a top-level form defines a name.

    defines?({"of" => [{"v" => "define"}, {"of" => [{"v" => "f"}]}]}, "f") #=> true
"""
def defines?(form, name)
  any?(
    fn(n)
      member?(head(n), %w[define define-typed defmacro]) and
        (n["of"][1]["v"] == name or head(n["of"][1]) == name)
    end,
    cons(form, form["of"] or [])
  )
end

@doc """
twice: Settles a name that is defined twice.
"""
def twice(file, d)
  name = said(file, d)
  second_one = form_of(file, d)
  one = first(filter((f) -> defines?(f, name), file["forms"]))
  if second_one.nil? or one.nil? or one["from"] == second_one["from"]
    []
  else
    kind = if source(file, one) == source(file, second_one)
      settle
    else
      suggest
    end
    [
      kind(
        "remove the first `#{name}`, which the second replaced",
        [edit(line_start(file, one["from"]), blank_after(file, one["to"]), "")]
      )
    ]
  end
end

@doc """
blank_after: where the next line that says something starts.

    blank_after({"text" => "a\n\nb", "cs" => ["a", "\n", "\n", "b"]}, 1) #=> 3
"""
def blank_after(file, at)
  cs = file["cs"]
  next_said = filter((i) -> trim(cs[i]) != "", range(at, count(cs)))
  if empty?(next_said)
    count(cs)
  else
    line_start(file, first(next_said))
  end
end

@doc """
as_value: Names a value inside a package where the package itself was written.
"""
def as_value(file, d)
  name = said(file, d)
  written = replace(name, "/", "::")
  map(
    fn(n)
      suggest(
        "write `#{written}::#{n}`",
        [edit(d["from"], d["to"], "#{written}::#{n}")]
      )
    end,
    take(3, get(file["levels"], name) or [])
  )
end

@doc """
swallowed: Drops the name of an error that nobody reads.
"""
def swallowed(_file, d)
  [settle("write `rescue _`", [edit(d["from"], d["to"], "_")])]
end

@doc """
same_title: Gives a test a name that no other test has.
"""
def same_title(file, d)
  old = replace(said(file, d), "\"", "")
  new = "\"#{fresh(old, titles(file), " ")}\""
  [suggest("name it #{new}", [edit(d["from"], d["to"], new)])]
end

@doc """
renamed: Writes a name the way the rule asks, everywhere it stands.
"""
def renamed(file, d)
  old = said(file, d)
  new = first(quoted(d["help"]))
  every = every_node(file)
  uses_of = filter((n) -> n["k"] == "sym" and n["v"] == old, every)
  plain = not any?((n) -> source(file, n) != old, uses_of)
  taken = any?((n) -> n["v"] == new, every)
  if new.nil? or
      taken or
      not plain or
      not member?(old, map((n) -> n["v"], uses_of))
    []
  else
    kind = if any?((f) -> defines?(f, old), file["forms"])
      suggest
    else
      settle
    end
    [
      kind(
        "rename it `#{new}` here and at every use",
        map((n) -> edit(n["from"], n["to"], new), distinct(uses_of))
      )
    ]
  end
end

@doc """
near_field: Writes the field that was most likely meant.
"""
def near_field(file, d)
  meant = between(d["help"] or "", "did you mean `", "`")
  if meant.nil?
    []
  else
    old = said(file, d)
    new = replace(old, first(quoted(d["message"])), meant)
    [suggest("write `#{meant}`", [edit(d["from"], d["to"], new)])]
  end
end

@doc """
discarded: Keeps the value of a call that changes nothing by itself.
"""
def discarded(file, d)
  call = node_at(file, d)
  subject = if call != nil and count(call["of"] or []) > 1
    if member?(head(call), %w[drop take])
      last(call["of"])
    else
      call["of"][1]
    end
  end
  if subject.nil? or subject["k"] != "sym"
    []
  else
    [
      suggest(
        "keep it: `#{subject["v"]} = …`",
        [edit(d["from"], d["from"], "#{subject["v"]} = ")]
      )
    ]
  end
end

@doc """
likeness: how many characters two names share at their start.

    likeness("vars", "variables") #=> 3
"""
def likeness(a, b)
  pairs = zip(chars(a), chars(b))
  apart = filter((i) -> pairs[i][0] != pairs[i][1], range(count(pairs)))
  if empty?(apart)
    count(pairs)
  else
    first(apart)
  end
end

@doc """
evaluator_name: Renames a definition that takes the name of a builtin.
"""
def evaluator_name(file, d)
  name = said(file, d)
  new = "own_#{name}"
  [
    suggest(
      "name it `#{new}`: a bare `#{name}` stays the builtin",
      [edit(d["from"], d["to"], new)]
    )
  ]
end

@doc """
number_in: The number a text holds, or nil.
"""
def number_in(text)
  to_int(trim(text or ""))
end

@doc """
literal_use: Writes the name of a package where a use was given a value.
"""
def literal_use(file, d)
  form = form_of(file, d)
  arg = if form != nil and count(form["of"] or []) > 1
    form["of"][1]
  else
    {}
  end
  bound = first(
    filter(
      fn(f)
        head(f) == "define" and
          f["of"][1]["v"] == arg["v"] and
          f["of"][2]["k"] == "str"
      end,
      file["forms"]
    )
  )
  if bound.nil?
    []
  else
    path = "\"#{bound["of"][2]["v"]}\""
    above = bound["to"] < form["from"]
    said_whole = "#{cut(file["cs"], form["from"], arg["from"])}#{path}#{cut(file["cs"], arg["to"], form["to"])}"
    others = filter(
      (u) -> u["from"] != form["from"] and u["of"][1]["k"] == "str",
      uses(file)
    )
    fix = suggest(
      "write `use(#{path})`",
      if above
        [
          use_line(file, others, bound["of"][2]["v"], unlines([said_whole])),
          drop_lines(file, form)
        ]
      else
        [edit(arg["from"], arg["to"], path)]
      end
    )
    bindings = filter(
      (n) -> head(n) == "define" and n["of"][1]["v"] == arg["v"],
      every_node(file)
    )
    [
      if count(bindings) == 1 and above
        only(fix, "`#{arg["v"]}` is bound once, above, to this text")
      else
        fix
      end
    ]
  end
end

@doc """
missing_arms: Adds the arms that a case leaves out, each red until it is written.
"""
def missing_arms(file, d)
  arms = rest(quoted(d["message"]))
  at = d["to"] - 3
  pad = indent(file, at)
  new = join(
    map(
      fn(a)
        join_lines(
          ["when #{a}?", "#{pad}  #{unwritten("say what #{a} answers")}", pad]
        )
      end,
      arms
    ),
    ""
  )
  if empty?(arms) or cut(file["cs"], at, d["to"]) != "end"
    []
  else
    [
      suggest(
        "add an arm for each, red until you write it",
        [edit(at, at, new)]
      )
    ]
  end
end

@doc """
FIXED_KIND: the words whose answer has one type once the types of what they are given are known.
"""
FIXED_KIND = %w[+ - * < > <= >= = equal? not if begin and or count length to_s]

@doc """
all_typed: whether a definition takes only typed arguments, and its body reads only those, literals and words of one fixed type: then the checker's own type for it is what it answers, whatever it is called with.
"""
def all_typed(form)
  signature = form["of"][1]
  params = rest(signature["of"] or [])
  typed = filter(
    (p) -> count(p["of"] or []) == 2 and p["of"][1]["v"] != "dyn",
    params
  )
  known = append(map(head, typed), FIXED_KIND)
  body = append(*cons([], map(nodes, drop(2, form["of"]))))
  count(typed) == count(params) and
    not any?((n) -> n["k"] == "sym" and not member?(n["v"], known), body)
end

@doc """
untyped: Gives a function the type that the checker can hold it to.
"""
def untyped(file, d)
  after = cut(file["cs"], d["to"], d["to"] + 1)
  at = if after == "("
    text_index(file["text"], ")", d["to"]) + 1
  else
    d["to"]
  end
  why = "of the types a body can be held to, the checker lets this one alone answer"
  form = form_of(file, d)
  held = form != nil and
    head(form) == "define" and
    form["of"][1]["of"] != nil and
    all_typed(form)
  map(
    fn(t)
      say = if t == "dyn"
        "say it returns any value: `-> dyn`"
      else
        "say it returns #{t}: `-> #{t}`"
      end
      fix = suggest(say, [edit(at, at, " -> #{t}")])
      if held
        only(fix, why)
      else
        fix
      end
    end,
    if held
      %w[dyn Int Float Str Bool]
    else
      ["dyn"]
    end
  )
end

@doc """
untested_point: Adds a test for a definition that reaches the host.
"""
def untested_point(file, d)
  name = first(quoted(d["message"]))
  allow = between(d["help"], "allow: [", "]") or ""
  [
    scaffold(
      file,
      "#{name} reaches the host",
      ", {kind: :integration, allow: [#{allow}]}",
      [answers(name, name)]
    )
  ]
end

@doc """
untested_program: Adds a test of the kind that a program must have.
"""
def untested_program(file, d)
  kind = last(split(last(quoted(d["message"])), ":"))
  [
    scaffold(
      file,
      "the #{kind} holds",
      ", {kind: :#{kind}}",
      [
        "assert #{unwritten("feed what this file declares to its consumer, and say what comes out")}"
      ]
    )
  ]
end

@doc """
test_body: The lines inside a test.
"""
def test_body(file, d)
  form = form_of(file, d)
  body = if form != nil and head(form) == "deftest"
    last(form["of"])
  end
  if body != nil and head(body) == "begin"
    rest(body["of"])
  elsif body != nil
    [body]
  else
    []
  end
end

@doc """
asserts_nothing: Turns the last call of a test into an assertion.
"""
def asserts_nothing(file, d)
  end_of_test = last(test_body(file, d))
  if end_of_test.nil? or head(end_of_test) == "define"
    []
  else
    call = source(file, end_of_test)
    from = end_of_test["from"]
    to = end_of_test["to"]
    append(
      map(
        fn(e)
          taken(
            suggest(
              "assert what its example says",
              [edit(from, to, from_example(e))]
            ),
            e["place"]
          )
        end,
        take(1, filter((e) -> e["expr"] == call, shown(file)))
      ),
      [
        suggest(
          "assert what it answers, red until you write it",
          [edit(from, to, answers("it", call))]
        )
      ]
    )
  end
end

@doc """
tautology: Makes an assertion compare the code with an answer, not with itself.
"""
def tautology(file, d)
  checks = filter(
    (n) -> head(n) == "blue-assert",
    append(*cons([], map(nodes, test_body(file, d))))
  )
  same = filter(
    fn(e)
      count(e["of"] or []) == 3 and
        source(file, e["of"][1]) == source(file, e["of"][2])
    end,
    map((n) -> last(n["of"]), checks)
  )
  if empty?(same)
    []
  else
    side = first(same)["of"][1]
    other = first(same)["of"][2]
    written = source(file, side)
    bound = filter(
      (n) -> head(n) == "define" and n["of"][1]["v"] == written,
      test_body(file, d)
    )
    call = if count(bound) == 1
      source(file, last(bound[0]["of"]))
    else
      written
    end
    append(
      map(
        fn(e)
          taken(
            suggest(
              "write what its example says in place of itself",
              [edit(other["from"], other["to"], e["value"])]
            ),
            e["place"]
          )
        end,
        take(1, filter((e) -> e["expr"] == call, shown(file)))
      ),
      [
        suggest(
          "write what it answers in place of itself",
          [edit(side["from"], side["to"], unwritten("say what it answers"))]
        )
      ]
    )
  end
end

@doc """
params_of: The parameters of a definition.
"""
def params_of(file, d)
  form = form_of(file, d)
  signature = first(
    filter(
      (n) -> count(n["of"] or []) > 0 and n["of"][0]["from"] == d["from"],
      if form.nil?
        []
      else
        nodes(form)
      end
    )
  )
  if signature.nil?
    []
  else
    filter((p) -> p["v"] != "&optional", rest(signature["of"]))
  end
end

@doc """
untargeted: Adds a test for a definition that no test names.
"""
def untargeted(file, d)
  name = said(file, d)
  form = form_of(file, d)
  gap = if form != nil and defines?(form, name)
    scaffold(file, name, "", [answers(name, name)])
  else
    scaffold(
      file,
      name,
      ", {target: #{name}}",
      ["assert #{unwritten("say what #{name} answers")}"]
    )
  end
  own = filter((e) -> calls_it(e["expr"], name), shown(file))
  append(tested_by(file, name, take(1, own)), [gap])
end

@doc """
unexpected: Adds a test for an error that no test expects.
"""
def unexpected(file, d)
  names = quoted(d["message"])
  tag = names[1]
  title = "#{first(names)} refuses with #{replace(tag, ":", "")}"
  told = filter(
    (e) -> e["value"] == tag and contains?(e["expr"], first(names)),
    shown(file)
  )
  append(
    tested_by(file, title, take(1, told)),
    [
      scaffold(
        file,
        title,
        "",
        [
          "assert #{unwritten("the kind of the error #{first(names)} raises")} == #{tag}"
        ]
      )
    ]
  )
end

@doc """
reads_no_code: Makes an assertion call the code it is about.
"""
def reads_no_code(file, d)
  e = node_at(file, d)
  if e.nil? or count(e["of"] or []) != 3
    []
  else
    side = find(drop(1, e["of"]), (s) -> s["k"] != "sym") or e["of"][1]
    [
      suggest(
        "assert on what the code answers, red until you write it",
        [edit(side["from"], side["to"], unwritten("call the code under test"))]
      )
    ]
  end
end

@doc """
unbuilt: Adds a test that builds a record nobody builds.
"""
def unbuilt(file, d)
  name = said(file, d)
  after = cut(file["cs"], d["to"], count(file["cs"]))
  fields = if starts_with?(after, "(")
    count(split(between(after, "(", ")"), ","))
  else
    0
  end
  call = if fields == 0
    name
  else
    "#{name}(#{join(repeatedly(() -> "nil", fields), ", ")})"
  end
  built = filter((e) -> calls_it(e["expr"], name), shown(file))
  shown_so = map(
    (f) -> dissoc(f, "from"),
    tested_by(file, "a #{name}", take(1, built))
  )
  append(
    shown_so,
    [scaffold(file, "a #{name}", "", [answers("a #{name}", call)])]
  )
end

@doc """
optional_shapes: Adds a test that calls a definition with and without its optional parts.
"""
def optional_shapes(file, d)
  name = said(file, d)
  params = params_of(file, d)
  needed = count(filter((p) -> not ends_with?(source(file, p), "?"), params))
  given = if ends_with?(d["message"], "given")
    count(params)
  else
    needed
  end
  call = if given == 0
    name
  else
    "#{name}(#{join(repeatedly(() -> "nil", given), ", ")})"
  end
  if empty?(params)
    []
  else
    title = "#{name}, #{given} given"
    told = filter(
      (e) -> calls_it(e["expr"], name) and given_count(e["expr"]) == given,
      shown(file)
    )
    append(
      tested_by(file, title, take(1, told)),
      [scaffold(file, title, "", [answers(name, call)])]
    )
  end
end

@doc """
one_state: Adds a test for the state of a switch that no test sets.
"""
def one_state(file, d)
  name = said(file, d)
  form = form_of(file, d)
  flag = if form != nil and any?((n) -> n["v"] == "enabled", nodes(form))
    "enabled"
  else
    "enable"
  end
  if count(params_of(file, d)) != 1
    []
  else
    [
      scaffold(
        file,
        "#{name} on and off",
        "",
        map(
          fn(state)
            answers("#{name} #{flag}: #{state}", "#{name}({#{flag}: #{state}})")
          end,
          %w[true false]
        )
      )
    ]
  end
end

@doc """
fake_unmet: Settles a test that fakes something its code never reaches.
"""
def fake_unmet(file, d)
  form = form_of(file, d)
  written = source(file, form)
  fakes = "fakes: [#{between(written, "fakes: [", "]") or ""}]"
  shapes = filter(
    (s) -> contains?(written, s),
    [", {#{fakes}}", ", #{fakes}", "#{fakes}, "]
  )
  if empty?(shapes)
    []
  else
    at = form["from"] + text_index(written, first(shapes), 0)
    [
      only(
        suggest(
          "leave `fakes:` out",
          [edit(at, at + count(chars(first(shapes))), "")]
        ),
        "the test reaches no point a fake stands in for"
      )
    ]
  end
end

@doc """
comment_form: Turns a call that only says something into a comment.
"""
def comment_form(file, d)
  call = node_at(file, d)
  alone = trim(cut(file["cs"], line_start(file, d["from"]), d["from"])) ==
    "" and trim(cut(file["cs"], d["to"], line_end(file, d["to"]))) == ""
  arg = if call != nil and count(call["of"] or []) == 2
    call["of"][1]
  end
  if not alone or
      arg.nil? or
      arg["k"] != "str" or
      contains?(arg["v"], line_break)
    []
  else
    note = "# #{arg["v"]}"
    top = any?(
      (f) -> f["from"] == d["from"] and f["to"] == d["to"],
      file["forms"]
    )
    if top
      [settle("write `#{note}`", [edit(d["from"], d["to"], note)])]
    else
      [
        settle(
          "write `#{note}`, and `nil` for its value",
          [
            edit(
              d["from"],
              d["to"],
              join_lines([note, "#{indent(file, d["from"])}nil"])
            )
          ]
        )
      ]
    end
  end
end

@doc """
nearest: the option most like a name: the longest shared start, then the most shared letters.

    nearest("netwrk", %w[clock network]) #=> "network"
"""
def nearest(name, options)
  shared = (o) -> count(filter((c) -> member?(c, chars(o)), chars(name)))
  first(sort_keyed((o) -> -(likeness(o, name) * 100) - shared(o), options))
end

@doc """
control_near: the control keyword of the catalogs a mistyped one is nearest to, its number kept, or 1 when it has none.

    control_near("nist_zz_4", {"nist" => %w[ac au]}) #=> "nist_ac_4"
"""
def control_near(word, catalogs)
  parts = split(word, "_")
  catalog = nearest(first(parts), map(first, map_entries(catalogs)))
  families = get(catalogs, catalog)
  named = filter((x) -> member?(x, families), parts)
  letters = filter((x) -> to_int(x).nil?, rest(parts))
  family = if not empty?(named)
    first(named)
  elsif empty?(letters)
    first(families)
  else
    nearest(first(letters), families)
  end
  read = map(to_int, filter((x) -> to_int(x) != nil, parts))
  numbers = take(2, filter((n) -> n > 0 and n < 1000, read))
  numbered = if empty?(numbers)
    [1]
  else
    numbers
  end
  join(append([catalog, family], map(to_s, numbered)), "_")
end

@doc """
test_declaration: Writes what a test declares as the rule asks.
"""
def test_declaration(file, d)
  written = said(file, d)
  if contains?(d["message"], "is not a host capability")
    known = map(
      (w) -> replace(trim(w), ":", ""),
      split(last(split(d["help"], "case: ")), ", ")
    )
    word = nearest(replace(written, ":", ""), known)
    [swapped(d, replace(written, replace(written, ":", ""), word))]
  elsif contains?(d["message"], "a test targets a definition")
    form = form_of(file, d)
    title = form["of"][1]["v"] or ""
    names = filter((n) -> n != nil, map(defined_by, file["forms"]))
    if empty?(names)
      wanted = fresh("subject", map((n) -> n["v"], every_node(file)), "_")
      at = line_start(file, form["from"])
      body = join_lines(
        [
          "def #{wanted}()",
          "  #{unwritten("write the code this test targets")}",
          "end"
        ]
      )
      [
        suggest(
          "write the definition it targets, red until you fill it in",
          [edit(d["from"], d["to"], wanted), edit(at, at, unlines([body, ""]))]
        )
      ]
    else
      inside = filter((n) -> contains?(title, n), names)
      [
        swapped(
          d,
          if empty?(inside)
            nearest(written, names)
          else
            first(inside)
          end
        )
      ]
    end
  else
    word = replace(written, ":", "")
    [swapped(d, replace(written, word, control_near(word, file["controls"])))]
  end
end

@doc """
swapped: Writes another text in the place of a finding.
"""
def swapped(d, new)
  suggest("write `#{new}`", [edit(d["from"], d["to"], new)])
end

@doc """
defined_by: the name a top-level form defines, or nil.

    defined_by({"of" => [{"v" => "define"}, {"of" => [{"v" => "f"}]}]}) #=> "f"
"""
def defined_by(form)
  if member?(head(form), %w[define define-typed defmacro])
    form["of"][1]["v"] or head(form["of"][1])
  end
end

@doc """
argument_kind: Writes an argument as the kind of value that the call takes.
"""
def argument_kind(file, d)
  written = said(file, d)
  wants = between(d["message"], " takes ", ", and this is ")
  kind = last(split(d["message"], ", and this is "))
  inner = replace(written, "\"", "")
  number = to_int(inner)
  [
    if contains?(wants, "a string") and
        member?(kind, ["a number", "a boolean", "a keyword"])
      swapped(d, "to_s(#{written})")
    elsif contains?(wants, "a number") and kind == "a string" and number != nil
      swapped(d, to_s(number))
    else
      suggest(
        "pass #{wants}, red until you write it",
        [edit(d["from"], d["to"], unwritten("pass #{wants}"))]
      )
    end
  ]
end

@doc """
rows: the calls of a word in a Bluefile that write a row of one name, or, when none names it, those whose name is computed.
"""
def rows(manifest, word, name)
  calls = filter(
    (n) -> head(n) == word and count(n["of"]) > 2,
    every_node(manifest)
  )
  named = filter((n) -> n["of"][1]["v"] == name, calls)
  if empty?(named)
    filter((n) -> n["of"][1]["k"] != "str", calls)
  else
    named
  end
end

@doc """
need_now: the edits that write a Bluefile's `needs` row of a bidama that moved for the bidama it is in now, or drop the row when that one has its own or the bidama did not move.
"""
def need_now(file, old)
  manifest = manifest_of(file, "bluefile")
  needed = filter((f) -> head(f) == "needs", manifest["forms"])
  moved = get(file["moved"] or {}, old)
  held = moved.nil? or any?((f) -> f["of"][1]["v"] == moved["now"], needed)
  map(
    fn(f)
      in_file(
        "package",
        if held
          drop_lines(manifest, f)
        else
          edit(
            f["of"][1]["from"],
            last(f["of"])["to"],
            "\"#{moved["now"]}\", \"#{moved["range"]}\""
          )
        end
      )
    end,
    filter((f) -> f["of"][1]["v"] == old, needed)
  )
end

@doc """
moved_need: the Bluefile's `needs` row of a bidama that moved, written for the bidama it is in now.
"""
def moved_need(file, d)
  if contains?(d["message"], "'s Bluefile needs `")
    names = quoted(d["message"])
    said = settle("need `#{names[2]}`, and lock it", need_now(file, names[1]))
    [assoc(said, "relock", true)]
  else
    []
  end
end

@doc """
option: the edit that writes one more option on a row, in the map it ends with or in a new one.
"""
def option(manifest, row, written)
  args = last(row["of"])
  if ends_with?(source(manifest, args), "}")
    inside = trim(cut(manifest["cs"], args["from"] + 1, args["to"] - 1))
    at = last(
      filter(
        (i) -> trim(manifest["cs"][i]) != "",
        range(args["from"], args["to"] - 1)
      )
    ) + 1
    edit(
      at,
      at,
      if inside == ""
        written
      else
        ", #{written}"
      end
    )
  else
    edit(args["to"], args["to"], ", {#{written}}")
  end
end

@doc """
in_file: The same edit, made in another file.
"""
def in_file(home, e)
  assoc(e, "in", home)
end

@doc """
manifest_of: The Bluefile above a file, or an error that says there is none.
"""
def manifest_of(file, home)
  text = get(file, home)
  if text.nil?
    raise(:no_bluefile, "no Bluefile blue can read stands above this file")
  end
  assoc(text, "cs", chars(text["text"]))
end

@doc """
unstaged: Says in the Bluefile at which stage a check runs.
"""
def unstaged(file, d)
  manifest = manifest_of(file, "project")
  name = between(d["message"], "check(\"", "\"")
  [
    settle(
      "write `stage: :ci` on its row, the gate it already runs at",
      row_or_new(
        manifest,
        "check",
        name,
        "stage: :ci",
        "check(\"#{name}\", \"#{file["program"]}\", {stage: :ci})"
      )
    )
  ]
end

@doc """
undeclared: Declares a service in the Bluefile with what it reaches.
"""
def undeclared(file, d)
  manifest = manifest_of(file, "project")
  name = between(d["message"], "service(\"", "\"")
  reached = file["effects"]
  if reached.nil?
    raise(:unmeasured, "what service(\"#{name}\", …) reaches is not known")
  end
  effects = cons("network", filter((e) -> e != "network", reached))
  access = "access: {effects: #{keywords(effects)}}"
  [
    suggest(
      "declare the effects it reaches; add each peer it calls as `egress:`",
      row_or_new(
        manifest,
        "service",
        name,
        access,
        "service(\"#{name}\", {program: \"#{file["program"]}\", repository: \"#{file["repository"]}\", #{access}})"
      )
    )
  ]
end

@doc """
relocked: Brings the lock and the Bluefile back together.
"""
def relocked(file, d)
  names = quoted(d["message"])
  if contains?(d["message"], "does not record it")
    [assoc(settle("record `#{names[1]}` in Bluefile.lock", []), "relock", true)]
  else
    unused = between(d["message"], "Bluefile.lock needs `", "`")
    said = if get(file["moved"] or {}, unused)
      "need the bidama `#{unused}` moved into, and lock it"
    else
      "drop `#{unused}` from the Bluefile and its lock"
    end
    [assoc(settle(said, need_now(file, unused)), "relock", true)]
  end
end

@doc """
name_char?: whether a character can stand inside a name.

    map(name_char?, ["a", "_", " "]) #=> [true, true, false]
"""
def name_char?(c)
  contains?("abcdefghijklmnopqrstuvwxyz0123456789_?!", downcase(c))
end

@doc """
places: where a text holds a name as a whole word, from one place to another.

    places({"text" => "ab a_b a", "cs" => chars("ab a_b a")}, "a", 0, 8) #=> [7]
"""
def places(file, name, from, to)
  size = count(chars(name))
  cs = file["cs"]
  filter(
    fn(i)
      before = i == 0 or not name_char?(cs[i - 1])
      after = i + size >= count(cs) or not name_char?(cs[i + size])
      before and
        after and
        cs[i] == first(chars(name)) and
        cut(cs, i, i + size) == name
    end,
    range(from, to - size + 1)
  )
end

@doc """
doc_spans: where each `@doc` and `@moduledoc` text of a file stands, its quotes left out.

    doc_spans({"text" => "@doc \"\"\"a\"\"\"", "cs" => chars("@doc \"\"\"a\"\"\"")}) #=> [[8, 9]]
"""
def doc_spans(file)
  file["spans"] or
    filter(
      (s) -> s != nil,
      map(
        (at) -> quoted_span(file, at),
        append(marks_from(file, "@doc ", 0), marks_from(file, "@moduledoc ", 0))
      )
    )
end

@doc """
marks_from: Every place after a mark in the text.
"""
def marks_from(file, mark, at)
  i = text_index(file["text"], mark, at)
  if i < 0
    []
  else
    cons(i + count(chars(mark)), marks_from(file, mark, i + 1))
  end
end

@doc """
quoted_span: Where the quoted text at a place begins and ends.
"""
def quoted_span(file, at)
  mark = if cut(file["cs"], at, at + 3) == "\"\"\""
    "\"\"\""
  else
    "\""
  end
  from = at + count(chars(mark))
  to = text_index(file["text"], mark, from)
  if cut(file["cs"], at, from) == mark and to >= 0
    [from, to]
  end
end

@doc """
top_names: The names that a file defines.
"""
def top_names(file)
  file["tops"] or
    distinct(filter((n) -> n != nil, map(defined_by, file["forms"])))
end

@doc """
prefixed: each definition whose prefix a finding says to strip, as its name, the name without it, and the prefix.
"""
def prefixed(file)
  tops = top_names(file)
  own = map(
    fn(d)
      names = quoted(d["message"])
      prefix = if contains?(d["message"], "legacy prefix")
        names[2]
      else
        "#{file["package"]}_"
      end
      [names[0], prefix]
    end,
    filter((d) -> d["code"] == "B0013", file["found"])
  )
  mangled = append(
    *cons(
      [],
      map(
        fn(d)
          prefix = quoted(d["message"])[1]
          map(
            (n) -> [n, prefix],
            filter((n) -> starts_with?(n, prefix) and n != prefix, tops)
          )
        end,
        filter((d) -> d["code"] == "B0014", file["found"])
      )
    )
  )
  seen = map(first, own)
  map(
    (p) -> [p[0], join(drop(count(chars(p[1])), chars(p[0])), ""), p[1]],
    append(own, filter((p) -> not member?(p[0], seen), mangled))
  )
end

@doc """
free?: whether a definition can take a name: no word of blue, no other definition, no builtin the file calls, and no local where the definition is used.
"""
def free?(file, old, new)
  symbols = fn(tree)
    map((n) -> n["v"], filter((n) -> n["k"] == "sym", nodes(tree)))
  end
  clash = any?(
    fn(f)
      here = symbols(f)
      member?(new, here) and
        (member?(old, here) or member?(new, file["builtins"] or []))
    end,
    file["forms"]
  )
  letter = contains?("abcdefghijklmnopqrstuvwxyz", first(chars(new)))
  letter and
    not (
      clash or member?(new, file["kept"] or []) or member?(new, top_names(file))
    )
end

@doc """
unprefixed: strip the prefix a bidama's names carry, here and in its docs, and keep each old name working or saying where it went.
"""
def unprefixed(file, _d)
  taken = top_names(file)
  given = map(
    fn(p)
      new = if free?(file, p[0], p[1])
        p[1]
      else
        fresh("own_#{p[1]}", taken, "_")
      end
      [p[0], new, p[2], new == p[1]]
    end,
    prefixed(file)
  )
  renames = append(
    *cons([], map((g) -> rename_everywhere(file, g[0], g[1]), given))
  )
  [
    suggest(
      "strip the prefix here, and declare the old names so callers are moved",
      append(renames, old_names(file, given))
    )
  ]
end

@doc """
rename_everywhere: The edits that rename a word in code and in descriptions.
"""
def rename_everywhere(file, old, new)
  code = filter(
    (n) -> n["k"] == "sym" and n["v"] == old and source(file, n) == old,
    every_node(file)
  )
  words = append(
    *cons([], map((s) -> places(file, old, s[0], s[1]), doc_spans(file)))
  )
  size = count(chars(old))
  append(
    map((n) -> edit(n["from"], n["to"], new), distinct(code)),
    map((i) -> edit(i, i + size, new), words)
  )
end

@doc """
old_names: the declaration that keeps stripped names: the prefix when one says them all, a row for each other.
"""
def old_names(file, given)
  prefix = replace(given[0][2], "_", "")
  held = declared(file, :prefix)
  bridged = fn(g)
    g[3] and
      g[2] == "#{prefix}_" and
      not any?(
        (n) -> starts_with?(n, g[2]) and not member?(n, map(first, given)),
        top_names(file)
      )
  end
  by_prefix = filter(bridged, given)
  same = held != nil and held["of"][2]["v"] == prefix
  usable = not empty?(by_prefix) and (held.nil? or same)
  lines = if usable and not same
    [declaration(file, "\"#{prefix}\"")]
  else
    []
  end
  left = if usable
    filter((g) -> not bridged(g), given)
  else
    given
  end
  append(lines, add_rows(file, map((g) -> row(file, g[0], g[1]), left), nil))
end

@doc """
row: One line that says where an old name went.
"""
def row(file, old, new)
  "[\"#{old}\", \"#{replace(file["package"], "/", "::")}::#{new}\", \"\"]"
end

@doc """
version_of: The version of the package, or an error that says it states none.
"""
def version_of(file)
  file["version"] or
    raise(:no_version, "the bidama's Bluefile states no version")
end

@doc """
declaration: The edit that declares the old names of a package.
"""
def declaration(file, names)
  line = "legacy_names(\"#{version_of(file)}\", #{names})"
  if empty?(uses(file))
    at = file["head"] or 0
    if at == 0
      edit(0, 0, unlines([line, ""]))
    else
      edit(at, at, join_lines(["", "", line]))
    end
  else
    at = last(uses(file))["to"]
    edit(at, at, join_lines(["", "", line]))
  end
end

@doc """
kind_of_names: what a `legacy_names` declares: `:prefix`, `:flat` or `:moved`.

    kind_of_names({"of" => [{"v" => "legacy_names"}, {"v" => "0.1.0"}, {"k" => "str", "v" => "a"}]}) #=> :prefix
"""
def kind_of_names(form)
  what = form["of"][2]
  if what["k"] == "str"
    :prefix
  elsif any?((n) -> n["k"] == "key", what["of"])
    :flat
  else
    :moved
  end
end

@doc """
declarations: The declarations of old names of one kind.
"""
def declarations(file, kind)
  filter(
    (f) -> head(f) == "legacy_names" and kind_of_names(f) == kind,
    file["forms"]
  )
end

@doc """
declared: The first declaration of old names of one kind.
"""
def declared(file, kind)
  first(declarations(file, kind))
end

@doc """
add_rows: put rows of moved names where the file declares them, in place of the declaration they replace when there is one.
"""
def add_rows(file, written, replaced)
  others = filter(
    (f) -> replaced.nil? or f["from"] != replaced["from"],
    declarations(file, :moved)
  )
  listing = "[#{join(written, ", ")}]"
  if empty?(written)
    if replaced.nil?
      []
    else
      [drop_lines(file, replaced)]
    end
  elsif not empty?(others)
    at = last(first(others)["of"][2]["of"])["to"]
    kept = edit(at, at, ", #{join(written, ", ")}")
    if replaced.nil?
      [kept]
    else
      [kept, drop_lines(file, replaced)]
    end
  elsif replaced.nil?
    [declaration(file, listing)]
  else
    what = replaced["of"][2]
    [edit(what["from"], what["to"], listing)]
  end
end

@doc """
items: The names that a declaration lists.
"""
def items(form)
  rest(form["of"][2]["of"])
end

@doc """
keep_items: The edit that leaves only some names in a declaration.
"""
def keep_items(file, form, kept)
  what = form["of"][2]
  if empty?(kept)
    drop_lines(file, form)
  elsif kind_of_names(form) == :flat
    edit(what["from"], what["to"], keywords(map((k) -> k["v"], kept)))
  else
    sources = map((k) -> source(file, k), kept)
    edit(what["from"], what["to"], "[#{join(sources, ", ")}]")
  end
end

@doc """
prefix_rows: a prefix declaration as rows, one for each name it bridged that no definition holds.
"""
def prefix_rows(file, prefix)
  tops = top_names(file)
  mark = "#{prefix}_"
  named = map(
    fn(n)
      old = if starts_with?(n, mark) and n != mark
        join(drop(count(chars(mark)), chars(n)), "")
      else
        "#{mark}#{n}"
      end
      [old, n]
    end,
    tops
  )
  map(
    (p) -> row(file, p[0], p[1]),
    filter((p) -> not member?(p[0], tops), named)
  )
end

@doc """
misdeclared: Settles a declaration of old names that cannot stand as it is.
"""
def misdeclared(file, d)
  form = form_of(file, d)
  message = d["message"]
  if contains?(message, "this file is not in a bidama")
    [
      suggest(
        "delete it: a file outside a bidama has no callers",
        [drop_lines(file, form)]
      )
    ]
  elsif contains?(message, "`since` must be") or
      contains?(message, "dates the rename from")
    since = form["of"][1]
    now = version_of(file)
    [
      suggest(
        "date it #{now}, the version the bidama is at",
        [edit(since["from"], since["to"], "\"#{now}\"")]
      )
    ]
  elsif kind_of_names(form) == :flat
    flat_names(file, d, form)
  elsif kind_of_names(form) == :moved
    moved_names(file, d, form)
  else
    prefix_names(file, d, form)
  end
end

@doc """
merged_into_first: Puts the names of a second declaration into the first.
"""
def merged_into_first(file, form, kind)
  one = declared(file, kind)
  known = map((i) -> source(file, i), items(one))
  more = filter((i) -> not member?(source(file, i), known), items(form))
  suggest(
    "say them all in the first declaration",
    [keep_items(file, one, append(items(one), more)), drop_lines(file, form)]
  )
end

@doc """
flat_names: Settles a list of names from before packages had their own.
"""
def flat_names(file, d, form)
  if contains?(d["message"], "declares its flat-era names twice")
    [merged_into_first(file, form, :flat)]
  else
    kept = filter((i) -> i["from"] != d["from"], items(form))
    gone = said(file, d)
    [suggest("leave `#{gone}` out", [keep_items(file, form, kept)])]
  end
end

@doc """
moved_names: Settles a list of names that went to another package.
"""
def moved_names(file, d, form)
  message = d["message"]
  if contains?(message, "declares its moved names twice")
    [merged_into_first(file, form, :moved)]
  else
    old = first(quoted(message))
    all = items(form)
    named = filter((i) -> i["of"][1]["v"] == old, all)
    at = if contains?(message, "is moved twice")
      last(named)
    else
      first(named)
    end
    [moved_row(file, message, form, all, at)]
  end
end

@doc """
moved_row: Settles one name whose new home is not right.
"""
def moved_row(file, message, form, all, at)
  old = at["of"][1]["v"]
  target = at["of"][2]["v"]
  parts = split(target, "::")
  home = join(butlast(parts), "/")
  name = last(parts)
  own = home == file["package"] or home == ""
  others = map((u) -> u["of"][1]["v"], uses(file))
  levels = file["levels"]
  holding = filter((u) -> member?(name, get(levels, u) or []), others)
  known = if own
    top_names(file)
  else
    get(levels, home) or []
  end
  near = nearest(name, known)
  alike = near != nil and likeness(near, name) > 2
  without = suggest(
    "leave `#{old}` out: nothing it names is there",
    [keep_items(file, form, filter((i) -> i["from"] != at["from"], all))]
  )
  write = (say, new) -> suggest(say, [edit(at["from"], at["to"], new)])
  pair = (to) -> "[\"#{old}\", \"#{replace(to, "/", "::")}\"]"
  if contains?(message, "still defined in") or
      contains?(message, "is moved twice")
    suggest(
      "leave this row out: `#{old}` is already said",
      [keep_items(file, form, filter((i) -> i["from"] != at["from"], all))]
    )
  elsif contains?(message, "is a rename")
    write(
      "retire it to `#{name}`, so its callers are told",
      row(file, old, name)
    )
  elsif contains?(message, "write the new home")
    if member?(name, top_names(file))
      write(
        "retire it to `#{name}`, so its callers are told",
        row(file, old, name)
      )
    elsif empty?(holding)
      without
    else
      write(
        "name its home `#{first(holding)}`",
        pair("#{first(holding)}::#{name}")
      )
    end
  elsif contains?(message, "which is not loaded") and not empty?(known)
    suggest("add `use(\"#{home}\")`", [add_use(file, home)])
  elsif not alike
    without
  elsif own
    write("retire it to `#{near}`", row(file, old, near))
  else
    write("move it to `#{near}`", pair("#{home}::#{near}"))
  end
end

@doc """
prefix_names: Settles the prefix that the names of a package once had.
"""
def prefix_names(file, d, form)
  what = form["of"][2]
  prefix = what["v"]
  bare = last(split(file["package"], "/"))
  trimmed = join(filter((p) -> p != "", split(prefix, "_")), "_")
  if contains?(d["message"], "declares `legacy_names` twice")
    if declared(file, :prefix)["of"][2]["v"] == prefix
      [suggest("delete the second", [drop_lines(file, form)])]
    else
      [
        suggest(
          "say what the second prefix named, one row each",
          add_rows(file, prefix_rows(file, prefix), form)
        )
      ]
    end
  elsif contains?(d["message"], "the letters before the `_`")
    letters = if trimmed == ""
      bare
    else
      trimmed
    end
    if contains?(letters, "_")
      [
        suggest(
          "say each name it carried, one row each",
          add_rows(file, prefix_rows(file, letters), form)
        )
      ]
    else
      [
        suggest(
          "write the prefix `#{letters}`",
          [edit(what["from"], what["to"], "\"#{letters}\"")]
        )
      ]
    end
  else
    [
      suggest(
        "say each old name no definition holds, one row each",
        add_rows(file, prefix_rows(file, prefix), form)
      )
    ]
  end
end

@doc """
label_text: a backend value as a person reads it.

    label_text("SIGNED_IN") #=> "Signed in"
"""
def label_text(value)
  words = downcase(replace(value, "_", " "))
  "#{upcase(first(chars(words)))}#{join(rest(chars(words)), "")}"
end

@doc """
mirrored: Takes the labels of a choice from one place instead of writing them again.
"""
def mirrored(file, d)
  node = node_at(file, d)
  enum = first(quoted(d["message"]))
  values = rest(node["of"])
  pairs = map((v) -> "#{v["v"]}: \"#{label_text(v["v"])}\"", values)
  labels = "gamen::labels(:#{enum}, {#{join(pairs, ", ")}})"
  form = form_of(file, d)
  name = defined_by(form)
  whole = name != nil and last(form["of"])["from"] == d["from"]
  reads = filter((n) -> n["k"] == "sym" and n["v"] == name, every_node(file))
  keys_of = "map(first, map_entries(#{labels}[:entries]))"
  new = if whole and count(reads) == 1
    labels
  elsif first(values)["k"] == "key"
    "map((k) -> first(read_forms(join([\":\", k], \"\"))), #{keys_of})"
  else
    keys_of
  end
  [
    suggest(
      "label the values of `#{enum}`; the schema holds the list",
      append(
        [edit(d["from"], d["to"], new)],
        if member?("gamen", map((u) -> u["of"][1]["v"], uses(file)))
          []
        else
          [add_use(file, "gamen")]
        end
      )
    )
  ]
end

@doc """
graph_words: the tokens of GraphQL text, a quoted string one token.

    graph_words("query Me { me(id: 1) { ...f } }") #=> ["query", "Me", "{", "me", "(", "id", ":", "1", ")", "{", "...", "f", "}", "}"]
"""
def graph_words(text)
  lines = map((l) -> first(split(l, "#")), split(text, line_break))
  pieces = split(join(lines, " "), "\"")
  append(
    *cons(
      [],
      map(
        fn(i)
          if i % 2 == 1
            ["'#{pieces[i]}'"]
          else
            spaced = reduce(
              (t, c) -> replace(t, c, " #{c} "),
              replace(pieces[i], ",", " "),
              ["(", ")", "[", "]", "{", "}", ":", "@", "=", "..."]
            )
            filter((w) -> w != "", split(spaced, " "))
          end
        end,
        range(count(pieces))
      )
    )
  )
end

@doc """
group_end: the place after the bracket that closes the one a list of words starts with.

    group_end(["(", "a", "(", "b", ")", ")", "c"], 0, 0) #=> 6
"""
def group_end(words, at, depth)
  w = words[at]
  now = if member?(w, ["(", "{", "["])
    depth + 1
  elsif member?(w, [")", "}", "]"])
    depth - 1
  else
    depth
  end
  if at + 1 >= count(words) or now == 0
    at + 1
  else
    group_end(words, at + 1, now)
  end
end

@doc """
field_items: a selection as a fragment's `fields:` writes it; what a fragment cannot spell is left red.

    field_items(["id", "me", "{", "name", "}"]) #=> [":id", "{me: [:name]}"]
"""
def field_items(words)
  if empty?(words)
    []
  else
    body = selection_open(words, 0)
    ends = if body.nil?
      item_end(words)
    else
      group_end(words, body, 0)
    end
    item = take(ends, words)
    cons(field_item(item, body), field_items(drop(ends, words)))
  end
end

@doc """
selection_open: where the braces of the first field of a selection open, or nil when it has none.

    selection_open(["a", "(", "b", ")", "{", "c", "}"], 0) #=> 4
    selection_open(["a", "b", "{", "c", "}"], 0) #=> nil
"""
def selection_open(words, _at)
  at = item_end(words)
  if at < count(words) and words[at] == "{"
    at
  end
end

@doc """
item_end: Where the name of one item in a query ends.
"""
def item_end(words)
  start = if words[0] == "..." and count(words) > 1 and words[1] == "on"
    3
  elsif words[0] == "..." and count(words) > 1 and words[1] != "{"
    2
  elsif count(words) > 2 and words[1] == ":"
    3
  else
    1
  end
  past_marks(words, start)
end

@doc """
past_marks: The place after the arguments and the marks of an item.
"""
def past_marks(words, at)
  if at >= count(words)
    count(words)
  elsif words[at] == "("
    past_marks(words, group_end(words, at, 0))
  elsif words[at] == "@"
    past_marks(words, at + 2)
  else
    at
  end
end

@doc """
field_item: One item of a query as blue writes it.
"""
def field_item(item, body)
  name = item[0]
  plain = if body.nil?
    count(item) == 1
  else
    body == 1
  end
  if name == "..." and count(item) == 2 and item[1] != "on"
    "\"...#{item[1]}\""
  elsif not plain or name == "..."
    unwritten(
      "write the field #{join(item, " ")}, which a fragment does not spell"
    )
  elsif body.nil?
    ":#{name}"
  else
    inside = drop(2, take(count(item) - 1, item))
    "{#{name}: [#{join(field_items(inside), ", ")}]}"
  end
end

@doc """
ROOTS: The type that each kind of operation starts from.
"""
ROOTS = {
  "query" => "Query",
  "mutation" => "Mutation",
  "subscription" => "Subscription"
}

@doc """
snake: a type's name as a definition's.

    snake("UserCard") #=> "user_card"
"""
def snake(name)
  spelled = map(
    fn(c)
      if c != downcase(c)
        "_#{downcase(c)}"
      else
        c
      end
    end,
    chars(name)
  )
  join(filter((p) -> p != "", split(join(spelled, ""), "_")), "_")
end

@doc """
graph_parts: each definition of GraphQL text, as its words.

    graph_parts(["query", "{", "a", "}", "fragment", "f", "on", "T", "{", "b", "}"]) #=> [["query", "{", "a", "}"], ["fragment", "f", "on", "T", "{", "b", "}"]]
"""
def graph_parts(words)
  opens = first(filter((i) -> words[i] == "{", opens_outside(words, 0)))
  if opens.nil?
    []
  else
    ends = group_end(words, opens, 0)
    cons(take(ends, words), graph_parts(drop(ends, words)))
  end
end

@doc """
opens_outside: The places that stand outside any round brackets.
"""
def opens_outside(words, at)
  if at >= count(words)
    []
  elsif words[at] == "("
    opens_outside(words, group_end(words, at, 0))
  else
    cons(at, opens_outside(words, at + 1))
  end
end

@doc """
operation_text: Writes a query that was text as a query that is checked.
"""
def operation_text(file, d)
  node = node_at(file, d)
  parts = graph_parts(graph_words(node["v"]))
  names = map((n) -> n["v"], every_node(file))
  made = map(
    fn(p)
      opens = first(filter((i) -> p[i] == "{", opens_outside(p, 0)))
      titled = opens > 1 and not member?(p[1], %w[( @])
      title = if titled
        snake(p[1])
      else
        "view"
      end
      on = get(ROOTS, p[0]) or p[3]
      fields = field_items(drop(opens + 1, take(count(p) - 1, p)))
      name = if titled and p[0] == "fragment"
        p[1]
      else
        title
      end
      [
        fresh("#{title}_fragment", names, "_"),
        "toriyose::danpen::fragment(:#{name}, {on: \"#{on}\", fields: [#{join(fields, ", ")}]})"
      ]
    end,
    parts
  )
  form = form_of(file, d)
  at = line_start(file, form["from"])
  lines = append(map((m) -> "#{m[0]} = #{m[1]}", made), [""])
  others = join(map(first, rest(made)), ", ")
  composed = "toriyose::danpen::compose(#{first(made)[0]}, [#{others}])"
  brought = member?("toriyose/danpen", map((u) -> u["of"][1]["v"], uses(file)))
  [
    suggest(
      "compose it from a fragment on the root type; `toriyose::danpen::hash` is its id",
      append(
        if brought
          []
        else
          [add_use(file, "toriyose/danpen")]
        end,
        [edit(at, at, unlines(lines)), edit(d["from"], d["to"], composed)]
      )
    )
  ]
end

@doc """
NOT_WRITTEN: What a description says until its author writes it.
"""
NOT_WRITTEN = "not written yet"

@doc """
red_example: an example that calls a definition and stays red until a person writes the text and the answer.
"""
def red_example(file, name)
  form = first(filter((f) -> defined_by(f) == name, file["forms"]))
  "    #{sample_call(form, name)} #=> #{unwritten("say what #{name} is for and what this answers")}"
end

@doc """
sample_call: A call of a definition with a value for each parameter it needs.
"""
def sample_call(form, name)
  signature = if form != nil and form["of"][1]["of"] != nil
    rest(form["of"][1]["of"])
  else
    []
  end
  marks = filter(
    (i) -> starts_with?(signature[i]["v"] or "", "&"),
    range(count(signature))
  )
  needed = if empty?(marks)
    count(signature)
  else
    first(marks)
  end
  if needed == 0
    name
  else
    "#{name}(#{join(repeatedly(() -> "nil", needed), ", ")})"
  end
end

@doc """
scaffold_doc: A description with an example, both still to be written.
"""
def scaffold_doc(word, name, example)
  join_lines(
    ["#{word} \"\"\"", "#{name}: #{NOT_WRITTEN}.", "", example, "\"\"\"", ""]
  )
end

@doc """
module_example: An example for a whole package, still to be written.
"""
def module_example(file)
  names = top_names(file)
  if empty?(names)
    "    #{unwritten("write one whole example")} #=> nil"
  else
    red_example(file, first(names))
  end
end

@doc """
doc_at: the span of the doc text that a place holds or that stands last before it.
"""
def doc_at(file, from, to)
  last(
    sort_keyed(
      first,
      filter((s) -> s[0] >= from and s[0] <= to, doc_spans(file))
    )
  )
end

@doc """
rewrite_doc: a doc text with its lines given, as a block whatever quotes it had.
"""
def rewrite_doc(file, span, lines)
  wide = cut(file["cs"], span[0] - 3, span[0]) == "\"\"\""
  quotes = if wide
    3
  else
    1
  end
  edit(
    span[0] - quotes,
    span[1] + quotes,
    join_lines(append(cons("\"\"\"", lines), ["\"\"\""]))
  )
end

@doc """
doc_lines: The lines of a description, without the empty ones around them.
"""
def doc_lines(file, span)
  lines = split(cut(file["cs"], span[0], span[1]), line_break)
  said_at = filter((i) -> trim(lines[i]) != "", range(count(lines)))
  if empty?(said_at)
    []
  else
    drop(first(said_at), take(last(said_at) + 1, lines))
  end
end

@doc """
with_example: Adds an example to a description.
"""
def with_example(file, span, example)
  suggest(
    "add an example, red until you write what it answers",
    [rewrite_doc(file, span, append(doc_lines(file, span), ["", example]))]
  )
end

@doc """
undocumented: Adds a description to a definition that has none.
"""
def undocumented(file, d)
  name = first(quoted(d["message"]))
  if contains?(d["message"], "does not start with its name")
    span = doc_at(file, d["from"], d["to"])
    at = first(
      filter((i) -> trim(file["cs"][i]) != "", range(span[0], span[1]))
    )
    [settle("start it with `#{name}`", [edit(at, at, "#{name}: ")])]
  else
    at = line_start(file, form_of(file, d)["from"])
    [
      suggest(
        "write its `@doc`, red until you say what it is for",
        [edit(at, at, scaffold_doc("@doc", name, red_example(file, name)))]
      )
    ]
  end
end

@doc """
no_example: Adds an example to a description that shows none.
"""
def no_example(file, d)
  name = first(quoted(d["message"]))
  span = doc_at(file, form_of(file, d)["from"], d["from"])
  [with_example(file, span, red_example(file, name))]
end

@doc """
undocumented_bidama: Adds a description to a package that has none.
"""
def undocumented_bidama(file, d)
  if contains?(d["message"], "no whole example")
    [with_example(file, doc_at(file, d["from"], d["to"]), module_example(file))]
  else
    at = file["head"] or 0
    text = scaffold_doc("@moduledoc", file["package"], module_example(file))
    [
      suggest(
        "write its `@moduledoc`, red until you say what the bidama is for",
        [
          edit(
            at,
            at,
            if at == 0
              unlines([text])
            else
              join_lines(["", "", trim(text)])
            end
          )
        ]
      )
    ]
  end
end

@doc """
placeholder: Replaces a description that was never written with one that stops the build.
"""
def placeholder(file, d)
  own = contains?(d["message"], "`@moduledoc`")
  name = if own
    file["package"]
  else
    first(quoted(d["message"]))
  end
  example = if own
    module_example(file)
  else
    red_example(file, name)
  end
  span = doc_at(file, d["from"], d["to"])
  lines = doc_lines(file, span)
  after = filter(
    (i) -> trim(lines[i]) == "" or starts_with?(lines[i], " "),
    range(count(lines))
  )
  kept = if empty?(after)
    []
  else
    drop(first(after), lines)
  end
  [
    suggest(
      "mark it unwritten, with an example that is red until you say what it is for",
      [
        rewrite_doc(
          file,
          span,
          append(cons("#{name}: #{NOT_WRITTEN}.", kept), ["", example])
        )
      ]
    )
  ]
end

@doc """
LOCATORS: The settings that say where other settings are.
"""
LOCATORS = %w[config config_format defaults]

@doc """
setting_of: the app and the knob an environment name says, and whether settei reads that very name.

    setting_of("KAGI_PORT", "kagi") #=> ["kagi", "port", true]
    setting_of("DATABASE_URL", "kagi") #=> ["database", "url", true]
    setting_of("HOME", "kagi") #=> ["kagi", "home", false]
"""
def setting_of(name, package)
  low = downcase(name)
  own = last(split(package, "/"))
  parts = split(low, "_")
  tail = join(rest(parts), "_")
  same = low == name or upcase(low) != name
  if starts_with?(low, "#{own}_") and not same
    knob = join(drop(count(chars(own)) + 1, chars(low)), "")
    if member?(knob, LOCATORS) or knob == ""
      [own, "own_#{knob}", false]
    else
      [own, knob, true]
    end
  elsif count(parts) > 1 and
      first(parts) != "" and
      not same and
      not member?(tail, LOCATORS)
    [first(parts), tail, true]
  else
    [own, low, false]
  end
end

@doc """
environment_read: Turns a read of the environment into a declared setting.
"""
def environment_read(file, d)
  call = first(
    filter(
      fn(n)
        member?(head(n), %w[getenv env_required]) and
          n["of"][1]["from"] == d["from"]
      end,
      every_node(file)
    )
  )
  said_as = setting_of(call["of"][1]["v"], file["package"])
  given = if count(call["of"]) > 2
    call["of"][2]
  end
  {
    "call" => call,
    "env" => call["of"][1]["v"],
    "app" => said_as[0],
    "key" => said_as[1],
    "same" => said_as[2],
    "given" => given,
    "text" => given != nil and given["k"] == "str" and given["v"] != "",
    "needed" => head(call) == "env_required"
  }
end

@doc """
knob_text: One setting as it is declared.
"""
def knob_text(file, r)
  about = "read from #{r["env"]}"
  if r["text"]
    "#{r["key"]}: settei::knob(#{source(file, r["given"])}, {doc: \"#{about}\"})"
  elsif r["needed"]
    "#{r["key"]}: settei::knob(nil, {type: :text, required: true, doc: \"#{about}\"})"
  else
    "#{r["key"]}: settei::knob(nil, {type: :text, doc: \"#{about}\"})"
  end
end

@doc """
reading: The code that reads the settings of one app.
"""
def reading(file, r, model)
  app = r["app"]
  config = if not r["same"]
    named = "#{upcase(app)}_#{upcase(r["key"])}"
    "settei::settle(\"#{app}\", #{model}, nil, settei::aliased((n) -> getenv(n), {\"#{named}\" => \"#{r["env"]}\"}))[:config]"
  elsif r["needed"]
    "settei::settled(\"#{app}\", #{model}, {mode: :enforce})"
  else
    "settei::settled(\"#{app}\", #{model})"
  end
  read = "#{config}[:#{r["key"]}]"
  if r["given"] != nil and not r["text"]
    "(#{read} or #{source(file, r["given"])})"
  else
    read
  end
end

@doc """
model_name: The name under which a package declares its settings.
"""
def model_name(file, app)
  if app == last(split(file["package"], "/"))
    "settings"
  else
    "#{app}_settings"
  end
end

@doc """
modelled: every raw read of the environment as a knob of the program's settei model, read through it.
"""
def modelled(file, _d)
  reads = map(
    (d) -> environment_read(file, d),
    filter((d) -> d["code"] == "B0098", file["found"])
  )
  apps = distinct(map((r) -> r["app"], reads))
  used = map((u) -> u["of"][1]["v"], uses(file))
  edits = append(
    *cons(
      map(
        fn(r)
          c = r["call"]
          edit(c["from"], c["to"], reading(file, r, model_name(file, r["app"])))
        end,
        reads
      ),
      map(
        (a) -> model_edits(file, a, filter((r) -> r["app"] == a, reads)),
        apps
      )
    )
  )
  [
    suggest(
      "declare each as a knob of a settei model and read it there",
      if member?("settei", used)
        edits
      else
        cons(add_use(file, "settei"), edits)
      end
    )
  ]
end

@doc """
model_edits: The edits that declare the settings a file reads.
"""
def model_edits(file, app, reads)
  name = model_name(file, app)
  held = first(filter((f) -> defined_by(f) == name, file["forms"]))
  one_each = filter(
    (i) -> not member?(reads[i]["key"], map((r) -> r["key"], take(i, reads))),
    range(count(reads))
  )
  mine = map((i) -> reads[i], one_each)
  written = join(map((r) -> knob_text(file, r), mine), ", ")
  if held != nil
    what = last(held["of"])
    if not ends_with?(source(file, what), "}")
      raise(:not_a_model, "`#{name}` is no map of knobs to add a setting to")
    end
    [option(file, {"of" => [what]}, written)]
  else
    defaults = map(
      fn(r)
        shown = if r["text"]
          source(file, r["given"])
        else
          "nil"
        end
        "#{r["key"]}: #{shown}"
      end,
      sort_keyed((r) -> r["key"], mine)
    )
    shown = "settei::defaults_of(#{name})"
    first_read = first(sort_keyed((r) -> r["call"]["from"], reads))
    at = line_start(file, form_of(file, first_read["call"])["from"])
    [
      edit(
        at,
        at,
        unlines(
          [
            "@doc \"\"\"",
            "#{name}: the settings read from the environment of #{app}.",
            "",
            "    #{shown} #=> {#{join(defaults, ", ")}}",
            "\"\"\"",
            "#{name} = {#{written}}",
            "",
            "test \"#{name} keeps its defaults\"",
            "  assert #{shown} == {#{join(defaults, ", ")}}",
            "end",
            ""
          ]
        )
      )
    ]
  end
end

@doc """
converted: a value written as the type a place wants, or left red with what to pass when no one word converts it.

    converted("Str", "Int", "n") #=> "to_s(n)"
    converted("u8", "Str", "n") #=> "raise(:unwritten, \"pass u8\")"
"""
def converted(wants, got, text)
  want = split(wants, " or ")
  if member?("Str", want)
    "to_s(#{text})"
  elsif member?("Int", want) and member?(got, %w[Str Float])
    "to_int!(#{text})"
  elsif member?("Float", want) and member?(got, %w[Str Int])
    "to_float(#{text})"
  else
    unwritten("pass #{join(want, " or ")}")
  end
end

@doc """
in_place: Writes another text in the place of a finding.
"""
def in_place(_file, d, new)
  suggest("write `#{new}`", [edit(d["from"], d["to"], new)])
end

@doc """
retyped: each parameter of a form declared one type and declared another instead.
"""
def retyped(form, old, new)
  typed = filter(
    fn(n)
      count(n["of"] or []) == 2 and
        n["of"][1]["v"] == old and
        n["of"][0]["k"] == "sym"
    end,
    nodes(form)
  )
  map((n) -> edit(n["of"][1]["from"], n["of"][1]["to"], new), typed)
end

@doc """
operand_width: Makes an operand fit the size of number it is used with.
"""
def operand_width(file, d)
  message = d["message"]
  if contains?(message, " mixes ")
    new = "to_int(#{said(file, d)})"
    [suggest("work in Int: `#{new}`", [edit(d["from"], d["to"], new)])]
  else
    width = first(split(last(split(message, "does not fit ")), " "))
    [in_place(file, d, unwritten("a #{width} the operand fits"))]
  end
end

@doc """
operand: Makes an operand the type that its operator takes.
"""
def operand(file, d)
  if not contains?(d["message"], " expects ")
    operand_width(file, d)
  else
    typed = operand_type(file, d)
    wants = between(d["message"], "expects ", ", got ")
    got = last(split(d["message"], ", got "))
    turned = converted(wants, got, said(file, d))
    if empty?(typed)
      [in_place(file, d, turned)]
    elsif contains?(turned, ":unwritten")
      typed
    else
      append(typed, [in_place(file, d, turned)])
    end
  end
end

@doc """
argument: Makes an argument the type that its call takes.
"""
def argument(file, d)
  if contains?(d["message"], "does not fit ")
    fits = last(split(d["message"], "does not fit "))
    [in_place(file, d, unwritten("pass #{fits}"))]
  else
    wants = between(d["message"], "expects ", ", got ")
    got = last(split(d["message"], ", got "))
    append(
      [in_place(file, d, converted(wants, got, said(file, d)))],
      changed_places(file, d)
    )
  end
end

@doc """
changed_places: the argument a finding is at, changed with each other argument of its call.
"""
def changed_places(file, d)
  call = last(
    filter(
      fn(n)
        any?(
          (a) -> a["from"] == d["from"] and a["to"] == d["to"],
          drop(1, n["of"] or [])
        )
      end,
      every_node(file)
    )
  )
  others = if call.nil?
    []
  else
    filter((a) -> a["from"] != d["from"], rest(call["of"]))
  end
  map(
    fn(a)
      suggest(
        "change places with `#{source(file, a)}`",
        [
          edit(d["from"], d["to"], source(file, a)),
          edit(a["from"], a["to"], said(file, d))
        ]
      )
    end,
    take(3, others)
  )
end

@doc """
returned: Makes what a function answers and what it says it answers the same.
"""
def returned(file, d)
  if contains?(d["message"], "does not fit ")
    width = first(split(last(split(d["message"], "does not fit ")), " "))
    at = text_last_index(file["text"], "-> #{width}", d["from"])
    if at < 0
      [in_place(file, d, unwritten("answer a value that fits #{width}"))]
    else
      [
        suggest(
          "declare that it returns Int, which holds it",
          [edit(at + 3, at + 3 + count(chars(width)), "Int")]
        )
      ]
    end
  else
    return_type(file, d)
  end
end

@doc """
call_of: the call whose word stands where a finding does, or nil.
"""
def call_of(file, d)
  first(
    filter(
      fn(n)
        count(n["of"] or []) > 0 and
          n["of"][0]["from"] == d["from"] and
          n["of"][0]["to"] == d["to"]
      end,
      near(file, d)
    )
  )
end

@doc """
missing: the lines that define a name a program uses and nothing defines: a value when it is written as a constant, a definition of as many parameters as its call passes otherwise.

    missing("LIMIT", 0, false) #=> ["LIMIT = raise(:unwritten, \"say what LIMIT is\")", "", ""]
"""
def missing(name, given, documented)
  if upcase(first(chars(name))) == first(chars(name)) and downcase(name) != name
    ["#{name} = #{unwritten("say what #{name} is")}", "", ""]
  else
    params = map((i) -> "a#{i + 1}", range(given))
    call = if given == 0
      name
    else
      "#{name}(#{join(repeatedly(() -> "nil", given), ", ")})"
    end
    doc = if documented
      [
        scaffold_doc(
          "@doc",
          name,
          "    #{call} #=> #{unwritten("say what this answers")}"
        )
      ]
    else
      []
    end
    [
      "#{join(doc, "")}def #{name}(#{join(params, ", ")})",
      "  #{unwritten("say what #{name} answers")}",
      "end",
      "",
      ""
    ]
  end
end

@doc """
defined_here: the fix that writes a missing definition above the form that uses it.
"""
def defined_here(file, d, name, edits)
  if member?(name, top_names(file))
    suggest("use the `#{name}` of this file", edits)
  else
    form = form_of(file, d)
    at = if form.nil?
      0
    else
      line_start(file, form["from"])
    end
    call = call_of(file, d)
    given = if call.nil?
      0
    else
      count(call["of"]) - 1
    end
    lines = missing(
      name,
      given,
      file["package"] != nil and file["package"] != false
    )
    suggest(
      "define `#{name}`, red until you write it",
      append(edits, [edit(at, at, join_lines(lines))])
    )
  end
end

@doc """
unbound: Defines a name that nothing defines.
"""
def unbound(file, d)
  name = quoted(d["message"])[0]
  [defined_here(file, d, name, [])]
end

@doc """
unlisted_name: Settles a name that an import asks for and nobody has.
"""
def unlisted_name(file, d, name)
  own = replace(name, "/", "_")
  tree = first(filter((u) -> holds?(u, d), uses(file)))
  if tree.nil?
    defined_here(file, d, own, [edit(d["from"], d["to"], own)])
  else
    suggest("leave `#{name}` out of the list", [unlist(file, tree, name)])
  end
end

@doc """
not_a_definition: Settles a name that reaches nothing that can be called.
"""
def not_a_definition(file, d)
  message = d["message"]
  names = quoted(message)
  if contains?(message, "names no builtin")
    [unlisted_name(file, d, last(split(names[0], "::")))]
  elsif contains?(message, "is a level, not a definition")
    inside = filter(
      (n) -> n != "" and n != names[0] and not contains?(n, " "),
      quoted(d["help"])
    )
    if empty?(inside)
      [unlisted_name(file, d, last(split(names[0], "::")))]
    else
      map(
        fn(n)
          path = if starts_with?(n, names[0])
            n
          else
            "#{names[0]}::#{n}"
          end
          in_place(file, d, path)
        end,
        take(3, inside)
      )
    end
  else
    level = last(split(names[0], "::"))
    listed_in = first(filter((u) -> holds?(u, d), uses(file)))
    if listed_in.nil?
      own = fresh("#{level}_#{names[1]}", top_names(file), "_")
      [defined_here(file, d, own, [edit(d["from"], d["to"], own)])]
    else
      [unlisted_name(file, d, names[1])]
    end
  end
end

@doc """
imported: Brings a name into reach, or names the nearest one that exists.
"""
def imported(file, d)
  done = not_imported(file, d)
  parts = split(said(file, d), "::")
  level = join(butlast(parts), "/")
  known = get(file["levels"], level) or []
  if not empty?(done)
    done
  elsif empty?(known)
    own = join(parts, "_")
    [defined_here(file, d, own, [edit(d["from"], d["to"], own)])]
  else
    meant = nearest(last(parts), known)
    new = "#{join(butlast(parts), "::")}::#{meant}"
    [
      suggest(
        "write `#{new}` and add `use(\"#{level}\")`",
        [edit(d["from"], d["to"], new), add_use(file, level)]
      )
    ]
  end
end

@doc """
level_as_value: Names a value where a package was written, or leaves that to the author.
"""
def level_as_value(file, d)
  done = as_value(file, d)
  if empty?(done)
    [in_place(file, d, unwritten("name the value meant here"))]
  else
    done
  end
end

@doc """
respelled: Writes a name as the rule asks, or only where it is safe.
"""
def respelled(file, d)
  done = renamed(file, d)
  old = said(file, d)
  meant = first(quoted(d["help"]))
  if not empty?(done) or meant.nil?
    done
  else
    every = filter((n) -> n["v"] != nil, every_node(file))
    new = fresh(meant, map((n) -> n["v"], every), "_")
    [
      suggest(
        "rename it `#{new}` here and at every use, as `#{meant}` is taken",
        rename_everywhere(file, old, new)
      )
    ]
  end
end

@doc """
main_guard: Moves what a file runs into its main.
"""
def main_guard(file, d)
  guard = form_of(file, d)
  body = guard["of"][2]
  run = source(file, body)
  inside = (e) -> e["from"] >= guard["from"] and e["to"] <= guard["to"]
  moved = if member?("main", top_names(file))
    filter(
      (e) -> not inside(e),
      rename_everywhere(file, "main", fresh("own_main", top_names(file), "_"))
    )
  else
    []
  end
  new = join_lines(["def main()", "  #{run}", "end"])
  [
    suggest(
      "name what the guard runs `main`; the `main` it had, if any, is `own_main`",
      cons(edit(guard["from"], guard["to"], new), moved)
    )
  ]
end

@doc """
script_prefix: Takes a repeated prefix off the names of a file.
"""
def script_prefix(file, d)
  prefix = first(quoted(d["message"]))
  held = filter((n) -> starts_with?(n, prefix) and n != prefix, top_names(file))
  given = reduce(
    fn(done, old)
      bare = join(drop(count(chars(prefix)), chars(old)), "")
      taken = append(top_names(file), map(last, done))
      new = if free?(file, old, bare) and not member?(bare, taken)
        bare
      else
        fresh("own_#{bare}", taken, "_")
      end
      append(done, [[old, new]])
    end,
    [],
    held
  )
  [
    suggest(
      "strip `#{prefix}`; a name that is taken becomes `own_…`",
      append(*cons([], map((g) -> rename_everywhere(file, g[0], g[1]), given)))
    )
  ]
end

@doc """
fragment_word: the word this file writes a fragment with, or its full path.
"""
def fragment_word(file)
  seen = filter(
    (n) -> head(n) != nil and ends_with?(to_s(head(n)), "fragment"),
    every_node(file)
  )
  if empty?(seen)
    "danpen::fragment"
  else
    source(file, first(seen)["of"][0])
  end
end

@doc """
titled: A word that starts with a capital.
"""
def titled(word)
  letters = chars(word)
  "#{upcase(first(letters))}#{join(rest(letters), "")}"
end

@doc """
unread: a read of a field no edit can declare, left red until its fragment declares it.
"""
def unread(file, d)
  around = filter(
    (n) -> n["of"] != nil and holds?(n, d) and n["to"] > n["from"],
    every_node(file)
  )
  read = last(sort_keyed((n) -> n["from"] - n["to"], around)) or d
  name = first(quoted(d["message"]))
  [
    in_place(
      file,
      read,
      unwritten("declare #{name} in its fragment, then read it")
    )
  ]
end

@doc """
unspread: Settles a fragment that a query names or leaves unused.
"""
def unspread(file, d)
  if contains?(d["message"], "no fragment")
    spread_of_none(file, d)
  else
    [
      in_place(
        file,
        d,
        unwritten("pass a value whose fragment spreads what the component reads")
      )
    ]
  end
end

@doc """
spread_of_none: Adds the fragment that a query names and nobody wrote.
"""
def spread_of_none(file, d)
  name = replace(last(quoted(d["message"])), "...", "")
  types = map(first, map_entries((file["schema"] or {})["types"] or {}))
  meant = titled(first(split(name, "_")))
  on = if empty?(types)
    meant
  else
    nearest(meant, types)
  end
  form = form_of(file, d)
  at = line_start(file, form["from"])
  at_end = end_of_text(file)
  own = fresh("#{name}_fragment", top_names(file), "_")
  title = fresh("#{name} selects what its component reads", titles(file), " ")
  [
    suggest(
      "declare the fragment `#{name}`, with a test red until you say its fields",
      [
        edit(
          at,
          at,
          join_lines(
            [
              "#{own} = #{fragment_word(file)}(:#{name}, {on: \"#{on}\", fields: [:id]})",
              "",
              ""
            ]
          )
        ),
        edit(
          at_end,
          at_end,
          join_lines(
            [
              "",
              "",
              "test \"#{title}\"",
              "  assert #{unwritten("say the type and the fields of #{name}")} == #{own}",
              "end"
            ]
          )
        )
      ]
    )
  ]
end

@doc """
entry_at: the map or list a key stands in and the key's place in it, or nil.
"""
def entry_at(file, d)
  first(
    filter(
      (p) -> p != nil,
      map(
        fn(n)
          at = first(
            filter(
              fn(i)
                n["of"][i]["from"] == d["from"] and n["of"][i]["to"] == d["to"]
              end,
              range(1, count(n["of"] or []))
            )
          )
          if at != nil
            [n, at]
          end
        end,
        filter((n) -> count(n["of"] or []) > 1, every_node(file))
      )
    )
  )
end

@doc """
drop_entry: the edit that takes one key and its value out of a map, with the comma beside them.
"""
def drop_entry(tree, at)
  kids = tree["of"]
  if at + 2 < count(kids)
    edit(kids[at]["from"], kids[at + 2]["from"], "")
  elsif at > 2
    edit(kids[at - 1]["to"], kids[at + 1]["to"], "")
  else
    edit(kids[at]["from"], kids[at + 1]["to"], "")
  end
end

@doc """
keys_in: The keys of a map.
"""
def keys_in(tree)
  kids = tree["of"]
  map((i) -> kids[i]["v"], filter((i) -> i % 2 == 1, range(count(kids))))
end

@doc """
key_meant: a key no one takes becomes the nearest one still free, or goes when none is.
"""
def key_meant(file, d, old, known)
  held = entry_at(file, d)
  given = if held.nil?
    []
  else
    keys_in(held[0])
  end
  open = filter((k) -> not member?(k, given), known)
  if not empty?(open)
    new = slipped(old, open) or nearest(old, open)
    [
      among(
        old,
        new,
        open,
        suggest(
          "write `#{new}`",
          [edit(d["from"], d["to"], replace(said(file, d), old, new))]
        )
      )
    ]
  elsif held.nil?
    [in_place(file, d, unwritten("name what is read here"))]
  else
    [suggest("leave `#{old}` out", [drop_entry(held[0], held[1])])]
  end
end

@doc """
in_schema: Writes the name that the schema has for a field, a type or an argument.
"""
def in_schema(file, d)
  message = d["message"]
  schema = file["schema"] or {}
  types = schema["types"] or {}
  old = first(quoted(message))
  if contains?(message, "is not a field of")
    held = get(types, between(message, "is not a field of `", "`") or "") or {}
    known = map(first, map_entries(held))
    if empty?(known)
      near_field(file, d)
    else
      key_near(file, d, old, known)
    end
  elsif contains?(message, "is not a value of enum")
    known = split(last(split(d["help"], " has: ")), ", ")
    key_meant(file, d, old, known)
  elsif contains?(message, "is not an enum of the schema")
    key_near(file, d, old, map(first, map_entries(schema["enums"] or {})))
  elsif contains?(message, "does not read")
    command = between(d["help"], "`", "`")
    [
      assoc(
        suggest("run `#{command}`: it writes the table again", []),
        "run",
        command
      )
    ]
  elsif contains?(message, "which the schema does not define")
    key_near(file, d, quoted(message)[1], map(first, map_entries(types)))
  else
    []
  end
end

@doc """
key_near: Writes the known name that is nearest to the one written.
"""
def key_near(file, d, old, known)
  if empty?(known)
    raise(:no_schema, "the schema table defines nothing to choose from")
  end
  new = slipped(old, known) or nearest(old, known)
  [
    among(
      old,
      new,
      known,
      suggest(
        "write `#{new}`",
        [edit(d["from"], d["to"], replace(said(file, d), old, new))]
      )
    )
  ]
end

@doc """
kept_value: Keeps a value that was thrown away.
"""
def kept_value(file, d)
  done = discarded(file, d)
  if empty?(done)
    held = map((n) -> n["v"], every_node(file))
    name = fresh("kept", held, "_")
    [
      suggest(
        "keep it: `#{name} = …`, then use it or delete the call",
        [edit(d["from"], d["from"], "#{name} = ")]
      )
    ]
  else
    done
  end
end

@doc """
option_read: Settles an option that is read and not declared, or declared and not read.
"""
def option_read(file, d)
  message = d["message"]
  if contains?(message, "does not declare")
    key = quoted(message)[1]
    form = form_of(file, d)
    lists = map(
      (n) -> last(n["of"]),
      filter(
        fn(n)
          ends_with?(to_s(head(n) or ""), "checked") and count(n["of"]) > 2
        end,
        nodes(form)
      )
    )
    [
      suggest(
        "declare `:#{key}` in the list",
        map((l) -> longer_list(file, l, key), take(1, lists))
      )
    ]
  else
    known = rest(quoted(d["help"]))
    old = quoted(message)[1]
    key_meant(file, d, old, known)
  end
end

@doc """
longer_list: one more keyword in a list, in the shape the list is written in.
"""
def longer_list(file, tree, key)
  written = source(file, tree)
  at = tree["to"] - 1
  inside = trim(between(written, "[", "]") or "")
  new = if starts_with?(written, "%")
    " #{key}"
  elsif inside == ""
    ":#{key}"
  else
    ", :#{key}"
  end
  edit(at, at, new)
end

@doc """
wanted_counts: the fewest and the most arguments a message says a definition takes.

    wanted_counts("2 to 3") #=> [2, 3]
    wanted_counts("at least 1") #=> [1, nil]
"""
def wanted_counts(text)
  numbers = filter((n) -> n != nil, map(to_int, split(text, " ")))
  if contains?(text, "at least")
    [first(numbers), nil]
  else
    [first(numbers), last(numbers)]
  end
end

@doc """
argument_count: Gives a call the number of arguments it takes.
"""
def argument_count(file, d)
  call = node_at(file, d)
  takes = between(d["message"], "takes ", " argument") or
    between(d["message"], "takes ", " field")
  wanted = wanted_counts(takes)
  written = said(file, d)
  args = if call.nil? or call["of"].nil?
    []
  else
    rest(call["of"])
  end
  given = count(args)
  if wanted[1] != nil and given > wanted[1]
    from = if wanted[1] == 0
      args[0]["from"]
    else
      args[wanted[1] - 1]["to"]
    end
    to = if ends_with?(written, ")")
      d["to"] - 1
    else
      last(args)["to"]
    end
    [suggest("pass the first #{wanted[1]}", [edit(from, to, "")])]
  else
    more = join(repeatedly(() -> "nil", wanted[0] - given), ", ")
    new = if given == 0
      more
    else
      ", #{more}"
    end
    [
      stand_in(
        suggest(
          "pass `nil` for what is missing, then say what it is",
          [
            if ends_with?(written, ")")
              edit(d["to"] - 1, d["to"] - 1, new)
            else
              edit(d["to"], d["to"], "(#{new})")
            end
          ]
        )
      )
    ]
  end
end

@doc """
fields_given: Gives a record the fields it has, each of the right type.
"""
def fields_given(file, d)
  message = d["message"]
  if contains?(message, " has no field ")
    known = quoted(d["help"])
    key_meant(file, d, quoted(message)[1], known)
  elsif contains?(message, ", and it is given ")
    wants = between(message, "` is ", ", and it is given ")
    got = last(split(message, ", and it is given "))
    [in_place(file, d, converted(wants, got, said(file, d)))]
  elsif contains?(message, " is missing ")
    call = node_at(file, d)
    lacking = rest(quoted(message))
    [
      suggest(
        "give each missing field, red until you say what it holds",
        [
          option(
            file,
            call,
            join(
              map((f) -> "#{f}: #{unwritten("say what #{f} is")}", lacking),
              ", "
            )
          )
        ]
      )
    ]
  else
    argument_count(file, d)
  end
end

@doc """
path_in_code: Moves a package named in the middle of the code to the top of the file.
"""
def path_in_code(file, d)
  done = literal_use(file, d)
  if empty?(done)
    call = call_of(file, d) or node_at(file, d)
    [
      suggest(
        "name the bidama in a `use` at the top of the file; this call is red until you do",
        [
          edit(
            call["from"],
            call["to"],
            unwritten("write a use of a literal path at the top of the file")
          )
        ]
      )
    ]
  else
    done
  end
end

@doc """
stray_return: Takes out a return where a value already answers.
"""
def stray_return(file, d)
  after = cut(file["cs"], d["to"], d["to"] + 1)
  [
    if after == " "
      suggest(
        "leave `return` out: the value stands where it is, and what follows still runs",
        [edit(d["from"], d["to"] + 1, "")]
      )
    else
      suggest(
        "write `nil`, the value it answers",
        [edit(d["from"], d["to"], "nil")]
      )
    end
  ]
end

@doc """
last_line: a line written as the last of a test.
"""
def last_line(file, d, line)
  at = form_of(file, d)["to"] - 3
  edit(at, at, unlines(["  #{line}"]))
end

@doc """
asserted: Gives a test something to assert.
"""
def asserted(file, d)
  done = asserts_nothing(file, d)
  if empty?(done) or done[0]["edits"][0]["from"] == done[0]["edits"][0]["to"]
    [
      suggest(
        "assert what the code answers, red until you write it",
        [last_line(file, d, "assert #{unwritten("say what the code answers")}")]
      )
    ]
  else
    done
  end
end

@doc """
always_true: Settles an assertion that cannot fail.
"""
def always_true(file, d)
  done = tautology(file, d)
  checks = filter(
    (n) -> head(n) == "blue-assert",
    append(*cons([], map(nodes, test_body(file, d))))
  )
  if not empty?(done)
    done
  elsif empty?(checks)
    asserted(file, assoc(d, "code", "B0088"))
  else
    e = last(first(checks)["of"])
    [
      suggest(
        "assert what the code answers, red until you write it",
        [
          edit(
            e["from"],
            e["to"],
            unwritten("call the code and say what it answers")
          )
        ]
      )
    ]
  end
end

@doc """
sets_state?: whether a text sets a flag to a state.

    sets_state?("f({enabled: true})", "true")  #=> true
    sets_state?("f({enabled: true})", "false") #=> false
"""
def sets_state?(text, state)
  contains?(text, "enabled: #{state}") or contains?(text, "enable: #{state}")
end

@doc """
states_shown: the test of a flag's states that the examples of a definition give, one line for each state an example shows. None when a state is in no example and in no test, for that test would leave the finding.
"""
def states_shown(file, d)
  name = said(file, d)
  own = filter((e) -> calls_it(e["expr"], name), shown(file))
  tests = map(
    (n) -> source(file, n),
    filter((n) -> head(n) == "deftest", every_node(file))
  )
  tested = filter((t) -> contains?(t, name), tests)
  states = %w[true false]
  told = map((s) -> find(own, (e) -> sets_state?(e["expr"], s)), states)
  unknown = any?(
    (i) -> told[i].nil? and not any?((t) -> sets_state?(t, states[i]), tested),
    range(2)
  )
  if unknown
    []
  else
    tested_by(file, "#{name} on and off", filter((e) -> e != nil, told))
  end
end

@doc """
both_states: Adds tests for a switch that is on and a switch that is off.
"""
def both_states(file, d)
  append(states_shown(file, d), states_unwritten(file, d))
end

@doc """
states_unwritten: Adds those tests where the author must still say what to call.
"""
def states_unwritten(file, d)
  params = params_of(file, d)
  if count(params) == 1
    one_state(file, d)
  else
    name = said(file, d)
    form = form_of(file, d)
    flags = filter((n) -> member?(n["v"], %w[enabled enable]), nodes(form))
    flag = if empty?(flags)
      "enabled"
    else
      first(flags)["v"]
    end
    names = map((p) -> p["v"] or head(p), params)
    readers = filter(
      fn(n)
        count(n["of"] or []) > 2 and
          member?(n["of"][1]["v"], names) and
          n["of"][2]["v"] == flag
      end,
      nodes(form)
    )
    holder = if empty?(readers)
      last(names)
    else
      first(readers)["of"][1]["v"]
    end
    call = fn(state)
      given = map(
        fn(n)
          if n == holder
            "{#{flag}: #{state}}"
          else
            "nil"
          end
        end,
        names
      )
      if empty?(names)
        name
      else
        "#{name}(#{join(given, ", ")})"
      end
    end
    [
      scaffold(
        file,
        "#{name} on and off",
        "",
        map(
          (state) -> answers("#{name} #{flag}: #{state}", call(state)),
          %w[true false]
        )
      )
    ]
  end
end

@doc """
binds?: whether a tree is a function or a definition that takes a name as its own.
"""
def binds?(tree, name)
  signature = if member?(head(tree), %w[lambda define define-typed]) and
      count(tree["of"]) > 2
    tree["of"][1]["of"]
  end
  any?((p) -> p["v"] == name or head(p) == name, signature or [])
end

@doc """
reaching: a tree and every tree inside it where a name still means what it did outside.
"""
def reaching(tree, name)
  if tree["of"].nil?
    [tree]
  elsif binds?(tree, name)
    []
  else
    cons(tree, append(*cons([], map((t) -> reaching(t, name), tree["of"]))))
  end
end

@doc """
in_a_cell: Holds a value that changes in a cell.
"""
def in_a_cell(file, d)
  name = first(quoted(d["message"]))
  form = form_of(file, d)
  frame = last(
    filter(
      fn(n)
        member?(head(n), %w[define define-typed lambda deftest]) and
          count(n["of"]) > 2 and
          n["of"][1]["v"] != name and
          holds?(n, d)
      end,
      nodes(form)
    )
  )
  body = last(frame["of"])
  steps = if head(body) == "begin"
    rest(body["of"])
  else
    [body]
  end
  start = first(steps)["from"]
  inside = append(*cons([], map((s) -> reaching(s, name), steps)))
  puts = filter(
    fn(n)
      member?(head(n), %w[define set!]) and
        count(n["of"]) == 3 and
        n["of"][1]["v"] == name
    end,
    inside
  )
  targets = map((n) -> n["of"][1]["from"], puts)
  gets = filter(
    fn(n)
      n["k"] == "sym" and
        n["v"] == name and
        source(file, n) == name and
        not member?(n["from"], targets)
    end,
    inside
  )
  held = if binds?(frame, name)
    name
  else
    "nil"
  end
  writes = append(
    *cons(
      [],
      map(
        fn(n)
          value = n["of"][2]
          [
            edit(n["from"], value["from"], "cell_put(#{name}, "),
            edit(value["to"], value["to"], ")")
          ]
        end,
        puts
      )
    )
  )
  opening = edit(
    start,
    start,
    join_lines(["#{name} = cell(#{held})", indent(file, start)])
  )
  reads = map(
    (n) -> edit(n["from"], n["to"], "cell_get(#{name})"),
    distinct(gets)
  )
  [
    suggest(
      "hold `#{name}` in a cell: read with `cell_get`, change with `cell_put`",
      cons(opening, append(writes, reads))
    )
  ]
end

@doc """
note: Turns a call that does nothing into a comment or a value.
"""
def note(file, d)
  done = comment_form(file, d)
  call = node_at(file, d)
  if not empty?(done)
    done
  else
    args = rest(call["of"] or [])
    text = if count(args) == 1 and args[0]["k"] == "str"
      args[0]["v"]
    elsif empty?(args)
      ""
    else
      cut(file["cs"], first(args)["from"], last(args)["to"])
    end
    pad = indent(file, d["from"])
    lines = map((l) -> trim("# #{trim(l)}"), split(text, line_break))
    at = line_start(file, d["from"])
    alone = trim(cut(file["cs"], at, d["from"])) == "" and
      trim(cut(file["cs"], d["to"], line_end(file, d["to"]))) == ""
    top = any?(
      (f) -> f["from"] == d["from"] and f["to"] == d["to"],
      file["forms"]
    )
    if alone and top
      [
        suggest(
          "write it as a comment",
          [edit(d["from"], d["to"], join_lines(lines))]
        )
      ]
    else
      above = join(map((l) -> unlines(["#{pad}#{l}"]), lines), "")
      [
        suggest(
          "write it as a comment above, and `nil` for its value",
          [edit(at, at, above), edit(d["from"], d["to"], "nil")]
        )
      ]
    end
  end
end

@doc """
row_or_new: the edits that put one more option on a Bluefile's row, or write the row when only the lock still holds it.
"""
def row_or_new(manifest, word, name, written, call)
  held = rows(manifest, word, name)
  if empty?(held) and contains?(call, "\"\"")
    raise(
      :no_row,
      "neither the Bluefile nor its lock says what this program is"
    )
  elsif empty?(held)
    at = end_of_text(manifest)
    [in_file("project", edit(at, at, join_lines(["", "", call])))]
  else
    map((r) -> in_file("project", option(manifest, r, written)), held)
  end
end

@doc """
next_at: where a mark next stands in a file's text, or nil.

    next_at({"text" => "a.b"}, ".", 0) #=> 1
"""
def next_at(file, mark, at)
  i = text_index(file["text"], mark, at)
  if i >= 0
    i
  end
end

@doc """
last_at: The last place of a mark before another place, or nil.
"""
def last_at(file, mark, at)
  i = text_last_index(file["text"], mark, at)
  if i >= 0
    i
  end
end

@doc """
later: the greater of two places.

    later(1, 2) #=> 2
"""
def later(a, b)
  if a > b
    a
  else
    b
  end
end

@doc """
sooner: the lesser of two places.

    sooner(1, 2) #=> 1
"""
def sooner(a, b)
  if a > b
    b
  else
    a
  end
end

@doc """
line_stop: where the last thing a line says ends.

    line_stop({"text" => "a  ", "cs" => ["a", " ", " "]}, 0) #=> 1
"""
def line_stop(file, at)
  from = line_start(file, at)
  line = cut(file["cs"], from, line_end(file, at))
  said_at = filter((i) -> trim(chars(line)[i]) != "", range(count(chars(line))))
  if empty?(said_at)
    from
  else
    from + last(said_at) + 1
  end
end

@doc """
line_text: The text of the line that holds a place.
"""
def line_text(file, at)
  trim(cut(file["cs"], line_start(file, at), line_stop(file, at)))
end

@doc """
quiet: A text without the marks that would end or change a string.
"""
def quiet(text)
  replace(replace(text, "\\", " "), "\"", "'")
end

@doc """
bare: a text with every string and comment blanked, each character in its place, so what is left is code.

    bare("f(\"(\") # (") #=> "f(   )    "
"""
def bare(text)
  done = reduce(
    fn(acc, c)
      mode = acc[1]
      if mode == "string"
        if acc[2] or c != "\"" and c != "\\"
          [cons(blank(c), acc[0]), mode, false]
        elsif c == "\\"
          [cons(" ", acc[0]), mode, true]
        else
          [cons(" ", acc[0]), "code", false]
        end
      elsif mode == "note" and c != line_break
        [cons(" ", acc[0]), mode, false]
      elsif c == "\""
        [cons(" ", acc[0]), "string", false]
      elsif c == "#"
        [cons(" ", acc[0]), "note", false]
      else
        [cons(c, acc[0]), "code", false]
      end
    end,
    [[], "code", false],
    chars(text)
  )
  join(reverse(done[0]), "")
end

@doc """
blank: A space for every character but a line break.
"""
def blank(c)
  if c == line_break
    c
  else
    " "
  end
end

@doc """
name_or_mark?: Whether a character can stand in a name or before one.
"""
def name_or_mark?(c)
  name_char?(c) or member?(c, %w[: . $ %])
end

@doc """
chunk: the run of name characters, dots and colons a place is in, as its start and end.
"""
def chunk(file, at)
  cs = file["cs"]
  before = filter((i) -> not name_or_mark?(cs[i]), range(at))
  after = filter((i) -> not name_or_mark?(cs[i]), range(at, count(cs)))
  from = if empty?(before)
    0
  else
    last(before) + 1
  end
  to = if empty?(after)
    count(cs)
  else
    first(after)
  end
  [from, to]
end

@doc """
partner: where the bracket that closes the one at a place stands, or nil.

    partner({"text" => "f(a(1), b)"}, 1) #=> 9
"""
def partner(file, at)
  cs = chars(bare(file["text"]))
  done = reduce(
    fn(acc, i)
      if acc[1] != nil
        acc
      elsif member?(cs[i], ["(", "[", "{"])
        [acc[0] + 1, nil]
      elsif member?(cs[i], [")", "]", "}"])
        if acc[0] == 1
          [0, i]
        else
          [acc[0] - 1, nil]
        end
      else
        acc
      end
    end,
    [0, nil],
    range(at, count(cs))
  )
  done[1]
end

@doc """
holder: where the bracket a place is directly inside opens, or nil.

    holder({"text" => "f(a(1), b)"}, 8) #=> 1
"""
def holder(file, at)
  cs = chars(bare(file["text"]))
  done = reduce(
    fn(acc, i)
      if acc[1] != nil
        acc
      elsif member?(cs[i], [")", "]", "}"])
        [acc[0] + 1, nil]
      elsif member?(cs[i], ["(", "[", "{"])
        if acc[0] == 0
          [0, i]
        else
          [acc[0] - 1, nil]
        end
      else
        acc
      end
    end,
    [0, nil],
    reverse(range(at))
  )
  done[1]
end

@doc """
piece: the comma-separated part a place is in, inside its bracket, as its start and end.

    piece({"text" => "f(a, b, c)"}, 5) #=> [4, 6]
"""
def piece(file, at)
  open = holder(file, at)
  close = partner(file, open)
  cs = chars(bare(file["text"]))
  commas = filter(
    (i) -> cs[i] == "," and holder(file, i) == open,
    range(open, close)
  )
  before = filter((i) -> i < at, commas)
  after = filter((i) -> i >= at, commas)
  from = if empty?(before)
    open + 1
  else
    last(before) + 1
  end
  to = if empty?(after)
    close
  else
    first(after)
  end
  [from, to]
end

@doc """
drop_piece: the edit that takes one part out of its bracket, with the comma beside it, or the bracket and the comma before it when nothing else is inside.
"""
def drop_piece(file, at)
  open = holder(file, at)
  close = partner(file, open)
  part = piece(file, at)
  if part[0] > open + 1
    edit(part[0] - 1, part[1], "")
  elsif part[1] < close
    edit(part[0], part[1] + 1 + blanks_at(file, part[1] + 1), "")
  else
    drop_option(file, open, close)
  end
end

@doc """
drop_option: The edit that takes an empty list of options out of a call.
"""
def drop_option(file, open, close)
  comma = last_at(file, ",", open)
  if comma != nil and trim(cut(file["cs"], comma + 1, open)) == ""
    edit(comma, close + 1, "")
  else
    edit(open + 1, close, "")
  end
end

@doc """
blanks_at: How many blanks follow a place.
"""
def blanks_at(file, at)
  count(spaces(cut(file["cs"], at, line_end(file, at))))
end

@doc """
block_stop: where the line that ends the block a place's line opens starts, or nil: the next line as deep as it that begins with one of the words.
"""
def block_stop(file, at, words)
  pad = indent(
    file,
    line_start(file, at) + blanks_at(file, line_start(file, at))
  )
  starts = filter(
    fn(i)
      i > line_start(file, at) and (i == 0 or file["cs"][i - 1] == line_break)
    end,
    range(count(file["cs"]))
  )
  first(
    filter(
      fn(i)
        any?(
          fn(w)
            line = cut(file["cs"], i, line_end(file, i))
            starts_with?(line, "#{pad}#{w}") and
              not name_char?(
                first(
                  chars(
                    cut(
                      chars(line),
                      count(chars("#{pad}#{w}")),
                      count(chars(line))
                    )
                  )
                ) or " "
              )
          end,
          words
        )
      end,
      starts
    )
  )
end

@doc """
top_line: where the line of the top-level form a place is in starts.
"""
def top_line(file, at)
  cs = file["cs"]
  starts = filter(
    fn(i)
      (i == 0 or cs[i - 1] == line_break) and
        not member?(cs[i], [" ", line_break, ")", "]", "}"]) and
        not member?(
          first(split(line_text(file, i), " ")),
          %w[end else elsif when rescue ensure]
        )
    end,
    range(sooner(at + 1, count(cs)))
  )
  last(starts) or 0
end

@doc """
red_line: a line no one word puts right becomes a value that stops, saying what was written, with the name it was bound to kept.
"""
def red_line(file, d)
  from = line_start(file, d["from"]) +
    count(spaces(cut(file["cs"], line_start(file, d["from"]), d["from"])))
  to = line_stop(file, d["from"])
  line = cut(file["cs"], from, to)
  if not empty?(opened(bare(line))) or
      member?(first(split(line, " ")), OPENERS) or
      line == "end"
    raise(
      :open_block,
      "this line opens a block, and what it means is not known"
    )
  end
  bound = text_index(line, " = ", 0)
  start = if bound > 0
    from + bound + 3
  else
    from
  end
  written = quiet(cut(file["cs"], start, to))
  [
    suggest(
      "say what the line means in blue; it stops until you do",
      [edit(start, to, unwritten("write in blue: #{written}"))]
    )
  ]
end

@doc """
second_ifs: where each `else if` of the code stands: one in a text or a comment is not one.

    second_ifs({"text" => "else if a \"else if b\""}) #=> [0]
"""
def second_ifs(file)
  words = file["words"]
  text = bare(file["text"])
  if words != nil
    map(
      (i) -> words[i]["from"],
      filter(
        fn(i)
          words[i]["v"] == "else" and
            words[i + 1]["v"] == "if" and
            words[i]["line"] == words[i + 1]["line"]
        end,
        range(count(words) - 1)
      )
    )
  elsif contains?(text, "else if ")
    cs = chars(text)
    filter((i) -> cut(cs, i, i + 8) == "else if ", range(count(cs)))
  else
    []
  end
end

@doc """
ended: Closes what the file leaves open at its end.
"""
def ended(file, d)
  text = bare(file["text"])
  missing = opened(text)
  at = end_of_text(file)
  last_line = trim(last(split(trim(text), line_break)))
  words = split(replace(last_line, "(", " "), " ")
  empty = member?(first(words), OPENERS)
  wants_value = contains?(d["message"], "expected an expression")
  value = if wants_value
    " #{unwritten("write the value")}"
  else
    ""
  end
  if not empty?(second_ifs(file))
    [
      suggest(
        "write `elsif`: `else if` opens a second block",
        map((i) -> edit(i, i + 7, "elsif"), second_ifs(file))
      )
    ]
  elsif empty?(missing) and not wants_value
    raise(:closed, "nothing is open, so what is missing is not known")
  else
    new = reduce(
      fn(done, w)
        if w != "end"
          "#{done}#{w}"
        elsif empty and not contains?(done, "end") and not wants_value
          join_lines([done, "  nil", "end"])
        else
          join_lines([done, "end"])
        end
      end,
      value,
      missing
    )
    [suggest("close what is open", [edit(at, at, new)])]
  end
end

@doc """
not_a_character: Settles a character that blue does not read.
"""
def not_a_character(file, d)
  line_to = line_stop(file, d["from"])
  c = said(file, d)
  shut = text_index(file["text"], c, d["to"])
  if contains?(d["message"], "is not legal in blue source")
    [suggest("delete the character", [edit(d["from"], d["to"], "")])]
  elsif c == "'" and shut >= 0 and shut < line_to
    [
      suggest(
        "write the text between `\"`",
        [edit(d["from"], d["to"], "\""), edit(shut, shut + 1, "\"")]
      )
    ]
  elsif cut(file["cs"], d["to"], d["to"] + 1) == " "
    red_line(file, d)
  else
    [suggest("leave `#{c}` out", [edit(d["from"], d["to"], "")])]
  end
end

@doc """
on_its_own_line: Starts a new line where two things stand on one.
"""
def on_its_own_line(file, d)
  pad = indent(file, d["from"])
  back = count(
    filter(
      (i) -> trim(cut(file["cs"], i, d["from"])) == "",
      range(line_start(file, d["from"]), d["from"])
    )
  )
  after = blanks_at(file, d["to"])
  semi = said(file, d) == ";"
  to = if semi
    d["to"] + after
  else
    d["from"]
  end
  [
    suggest(
      "put it on a line of its own",
      [edit(d["from"] - back, to, join_lines(["", pad]))]
    )
  ]
end

@doc """
text_unclosed: Closes a text that was left open.
"""
def text_unclosed(file, d)
  message = d["message"]
  stop = line_stop(file, d["from"])
  line_quote = last_at(file, "\"", stop)
  if contains?(message, "interpolation")
    at = if line_quote != nil and line_quote > d["from"]
      line_quote
    else
      stop
    end
    [suggest("close it: `}`", [edit(at, at, "}")])]
  elsif contains?(message, "escape")
    [
      suggest(
        "write the backslash itself, and close the text",
        [edit(stop, stop, "\\\"")]
      )
    ]
  else
    [suggest("close the text at the end of its line", [edit(stop, stop, "\"")])]
  end
end

@doc """
hex_stop: where the run of hexadecimal digits at a place ends.

    hex_stop({"cs" => ["4", "1", "z"]}, 0) #=> 2
"""
def hex_stop(file, at)
  cs = file["cs"]
  over = filter(
    (i) -> not contains?("0123456789abcdefABCDEF", cs[i]),
    range(at, count(cs))
  )
  if empty?(over)
    count(cs)
  else
    first(over)
  end
end

@doc """
code_point: Writes a character by its number the way blue reads it.
"""
def code_point(file, d)
  at = text_index(file["text"], "\\u", d["from"]) + 2
  braced = cut(file["cs"], at, at + 1) == "{"
  if not braced
    to = hex_stop(file, at)
    digits = if to == at
      "fffd"
    else
      cut(file["cs"], at, to)
    end
    [suggest("write `\\u{#{digits}}`", [edit(at, to, "{#{digits}}")])]
  elsif contains?(d["message"], "unterminated")
    to = hex_stop(file, at + 1)
    [suggest("close it: `}`", [edit(to, to, "}")])]
  else
    to = text_index(file["text"], "}", at)
    [
      suggest(
        "write `\\u{fffd}`, the mark of an unknown character, until you say which it is",
        [edit(at + 1, to, "fffd")]
      )
    ]
  end
end

@doc """
unknown_escape: Writes a backslash as itself where it escapes nothing.
"""
def unknown_escape(file, d)
  mark = last(split(d["message"], " "))
  at = text_index(file["text"], mark, d["from"])
  [suggest("write the backslash itself", [edit(at, at, "\\")])]
end

@doc """
unknown_mark: Settles a mark with an at sign that blue does not know.
"""
def unknown_mark(file, d)
  name = replace(first(quoted(d["message"])), "@", "")
  if starts_with?(
    trim(cut(file["cs"], d["to"], line_stop(file, d["from"]))),
    "="
  )
    [
      suggest(
        "write `#{name}`: blue has no `@` variables",
        [edit(d["from"], d["to"], name)]
      )
    ]
  else
    new = "@#{nearest(name, %w[doc moduledoc proof waive])}"
    [suggest("write `#{new}`", [edit(d["from"], d["to"], new)])]
  end
end

@doc """
block_text: Puts the text of a description on lines of its own.
"""
def block_text(file, d)
  word = first(quoted(d["message"]))
  from = d["from"] + count(chars(word))
  to = line_stop(file, d["from"])
  text = trim(replace(cut(file["cs"], from, to), "\"", ""))
  [
    suggest(
      "write the text on lines of its own",
      [edit(from, to, join_lines([" \"\"\"", text, "\"\"\""]))]
    )
  ]
end

@doc """
block_text_open: Closes a description before the next definition starts.
"""
def block_text_open(file, d)
  starts = filter(
    fn(i)
      i > d["from"] and
        file["cs"][i - 1] == line_break and
        any?(
          (w) -> starts_with?(line_text(file, i), w),
          ["def ", "defmacro ", "record ", "union ", "test ", "@"]
        )
    end,
    range(count(file["cs"]))
  )
  if empty?(starts)
    at = end_of_text(file)
    [suggest("close the text", [edit(at, at, join_lines(["", "\"\"\""]))])]
  else
    at = first(starts)
    [
      suggest(
        "close the text above the definition",
        [edit(at, at, unlines(["\"\"\""]))]
      )
    ]
  end
end

@doc """
block_text_indent: Moves the lines of a description in to where its end stands.
"""
def block_text_indent(file, d)
  opening = text_index(file["text"], "\"\"\"", d["from"])
  closing = text_index(file["text"], "\"\"\"", opening + 3)
  pad = indent(file, closing)
  starts = filter(
    (i) -> file["cs"][i - 1] == line_break and line_text(file, i) != "",
    range(opening, closing)
  )
  short = filter(
    fn(i)
      blanks_at(file, i) < count(chars(pad)) and i < line_start(file, closing)
    end,
    starts
  )
  [
    suggest(
      "indent the text as its closing mark is",
      map((i) -> edit(i, i + blanks_at(file, i), pad), short)
    )
  ]
end

@doc """
block_text_marks: Gives the closing marks of a description a line of their own.
"""
def block_text_marks(file, d)
  at = first(
    filter(
      fn(i)
        cut(file["cs"], i, i + 3) == "\"\"\"" and
          trim(cut(file["cs"], line_start(file, i), i)) != "" and
          not starts_with?(line_text(file, i), "@")
      end,
      range(d["from"], count(file["cs"]))
    )
  )
  [suggest("write `'''` in the text", [edit(at, at + 3, "'''")])]
end

@doc """
words_unclosed: Closes a list of words that was left open.
"""
def words_unclosed(file, d)
  at = line_stop(file, d["from"])
  [suggest("close the list: `]`", [edit(at, at, "]")])]
end

@doc """
words_commas: Takes the commas out of a list of words.
"""
def words_commas(file, d)
  close = text_index(file["text"], "]", d["from"])
  commas = filter((i) -> file["cs"][i] == ",", range(d["from"], close))
  [settle("leave the commas out", map((i) -> edit(i, i + 1, ""), commas))]
end

@doc """
number_too_big: Writes a number that is too large as one with a point.
"""
def number_too_big(_file, d)
  [
    suggest(
      "write it as a Float, which holds it to about 16 digits",
      [edit(d["to"], d["to"], ".0")]
    )
  ]
end

@doc """
after_mark: where what a `@` word says ends: its block of text, or its line.
"""
def after_mark(file, d)
  opening = next_at(file, "\"\"\"", d["from"])
  if opening != nil and opening < line_stop(file, d["from"])
    text_index(file["text"], "\"\"\"", opening + 3) + 3
  else
    line_stop(file, d["from"])
  end
end

@doc """
nothing_below: Adds the definition that a mark was written for.
"""
def nothing_below(file, d)
  at = after_mark(file, d)
  [
    suggest(
      "write the definition it is for, red until you do",
      [
        edit(
          at,
          at,
          join_lines(
            [
              "",
              "def unnamed()",
              "  #{unwritten("name this definition and write it")}",
              "end",
              ""
            ]
          )
        )
      ]
    )
  ]
end

@doc """
bad_posture: Writes what a proof mark may say.
"""
def bad_posture(file, d)
  message = d["message"]
  line = line_start(file, d["from"])
  at = text_index(file["text"], "@", line)
  stop = line_stop(file, d["from"])
  if contains?(message, "a proof posture")
    [
      suggest(
        "write a posture, `:tested`, and what you wrote as its reason",
        [
          edit(
            at,
            stop,
            "@proof :tested, \"#{trim(quiet(replace(replace(cut(file["cs"], at, stop), "@proof", ""), "\"", "")))}\""
          )
        ]
      )
    ]
  else
    _code = quoted(message)
    [
      suggest(
        "write why, in words",
        [edit(at, stop, waiver_line(cut(file["cs"], at, stop)))]
      )
    ]
  end
end

@doc """
waiver_line: a `@waive` line in its one shape, its code and its reason kept.

    waiver_line("@waive B0001 \"x\"") #=> "@waive B0001, \"x\""
"""
def waiver_line(written)
  words = filter(
    (w) -> w != "",
    split(replace(replace(written, "\"", " "), ",", " "), " ")
  )
  codes = filter(
    (w) -> starts_with?(w, "B") or starts_with?(w, "K"),
    rest(words)
  )
  code = first(codes) or "B0001"
  why = join(filter((w) -> w != code, rest(words)), " ")
  said_why = if why == ""
    "say why"
  else
    why
  end
  "@waive #{code}, \"#{said_why}\""
end

@doc """
moved_first: Moves a mark to the top of the file.
"""
def moved_first(file, d)
  to = line_end(file, after_mark(file, d) - 1)
  text = cut(file["cs"], line_start(file, d["from"]), to)
  [
    settle(
      "move it to the top of the file",
      [
        edit(0, 0, unlines([trim(text), ""])),
        edit(line_start(file, d["from"]), to, "")
      ]
    )
  ]
end

@doc """
moved_above: Moves a mark above its definition.
"""
def moved_above(file, d)
  to = line_end(file, after_mark(file, d) - 1)
  text = trim(cut(file["cs"], line_start(file, d["from"]), to))
  at = top_line(file, d["from"])
  [
    suggest(
      "move it above the definition",
      [edit(at, at, unlines([text])), edit(line_start(file, d["from"]), to, "")]
    )
  ]
end

@doc """
LOOPS: The word blue has for each loop of other languages.
"""
LOOPS = {"for" => "map", "foreach" => "map"}

@doc """
called: Writes a call, or a word of another language, as blue has it.
"""
def called(file, d)
  word = chunk(file, line_stop_before(file, d["from"]) - 1)
  callee = cut(file["cs"], word[0], word[1])
  stop = line_stop(file, d["from"])
  given = cut(file["cs"], d["from"], stop)
  if callee == "elif" or callee == "elseif"
    [settle("write `elsif`", [edit(word[0], word[1], "elsif")])]
  elsif member?(callee, %w[import require include])
    path = replace(replace(given, "\"", ""), ".", "/")
    [
      suggest(
        "write `use(\"#{path}\")`",
        [edit(word[0], stop, "use(\"#{path}\")")]
      )
    ]
  elsif member?(callee, %w[func function fun])
    [settle("write `def`", [edit(word[0], word[1], "def")])]
  elsif get(LOOPS, callee) != nil and contains?(given, " in ")
    parts = split(given, " in ")
    close = block_stop(file, d["from"], ["end"])
    ending = if close.nil?
      []
    else
      [edit(close + blanks_at(file, close), line_stop(file, close), "end)")]
    end
    [
      suggest(
        "map over it: `map(fn(#{parts[0]}) … end, #{parts[1]})`",
        if empty?(ending)
          [
            edit(
              word[0],
              stop,
              "map((#{parts[0]}) -> #{parts[0]}, #{parts[1]})"
            )
          ]
        else
          [
            edit(word[0], stop, "map(fn(#{parts[0]})"),
            edit(ending[0]["from"], ending[0]["to"], "end, #{parts[1]})")
          ]
        end
      )
    ]
  elsif member?(callee, %w[while until])
    again(file, d, callee, given)
  else
    new = "#{callee}(#{given})"
    [suggest("write `#{quiet(new)}`", [edit(word[1], stop, "(#{given})")])]
  end
end

@doc """
line_stop_before: where the last thing said before a place ends.

    line_stop_before({"cs" => ["f", " ", "x"]}, 2) #=> 1
"""
def line_stop_before(file, at)
  said_at = filter((i) -> trim(file["cs"][i]) != "", range(at))
  if empty?(said_at)
    0
  else
    last(said_at) + 1
  end
end

@doc """
again: a loop written as a function that calls itself while its test holds.
"""
def again(file, d, word, held)
  start = line_start(file, d["from"])
  pad = indent(file, d["from"])
  close = block_stop(file, d["from"], ["end"])
  if close.nil?
    raise(:open_block, "no `end` closes this loop")
  end
  asked = if word == "until"
    "not (#{held})"
  else
    held
  end
  body = map(
    fn(l)
      if trim(l) == ""
        l
      else
        "  #{l}"
      end
    end,
    split(cut(file["cs"], line_end(file, d["from"]), close - 1), line_break)
  )
  [
    suggest(
      "write it as a function that calls itself; pass it what changes",
      [
        edit(
          start,
          line_stop(file, close),
          join_lines(
            append(
              ["#{pad}def again()", "#{pad}  if #{asked}"],
              body,
              ["#{pad}    again", "#{pad}  end", "#{pad}end", "", "#{pad}again"]
            )
          )
        )
      ]
    )
  ]
end

@doc """
branch_words: Puts each part of a branch on lines of its own.
"""
def branch_words(file, d)
  pad = indent(file, d["from"])
  at = last_at(file, " then", d["from"])
  stop = line_stop(file, d["from"])
  tail = cut(file["cs"], d["from"], stop)
  body = reduce(
    (t, w) -> replace(t, " #{w} ", join_lines(["", "#{pad}#{w}", "#{pad}  "])),
    tail,
    ["else"]
  )
  closed_body = if ends_with?(body, " end")
    join_lines([cut(chars(body), 0, count(chars(body)) - 4), "#{pad}end"])
  else
    body
  end
  [
    settle(
      "put the branch on the next line",
      [edit(at, stop, join_lines(["", "#{pad}  #{closed_body}"]))]
    )
  ]
end

@doc """
block_params: the names a `|a, b|` at the start of a text gives, and the text after them.

    block_params("|x| x + 1") #=> ["x", "x + 1"]
    block_params("x") #=> ["", "x"]
"""
def block_params(text)
  if starts_with?(text, "|")
    parts = split(text, "|")
    [trim(parts[1]), trim(join(drop(2, parts), "|"))]
  else
    ["", trim(text)]
  end
end

@doc """
FUNCTION_FIRST: The words that take their function before the list.
"""
FUNCTION_FIRST = %w[map filter flat_map reduce sort_keyed]

@doc """
first_when_asked: a call's text with the function it was given moved before its list, for the words of blue that take it first.

    first_when_asked("map", "xs", "f") #=> "map(f, xs)"
    first_when_asked("each", "xs", "f") #=> "each(xs, f)"
"""
def first_when_asked(callee, given, written)
  if given == ""
    "#{callee}(#{written})"
  elsif member?(callee, FUNCTION_FIRST)
    "#{callee}(#{written}, #{given})"
  else
    "#{callee}(#{given}, #{written})"
  end
end

@doc """
as_argument: Moves a block after a call into the call as a function.
"""
def as_argument(file, d)
  before = line_stop_before(file, d["from"])
  open = if cut(file["cs"], before - 1, before) == ")"
    holder(file, before - 1)
  else
    before
  end
  word = chunk(file, open - 1)
  callee = cut(file["cs"], word[0], open)
  given = if open == before
    ""
  else
    trim(cut(file["cs"], open + 1, before - 1))
  end
  stop = line_stop(file, d["from"])
  brace = said(file, d) == "{"
  inside = if brace
    block_params(trim(cut(file["cs"], d["to"], partner(file, d["from"]))))
  else
    block_params(trim(cut(file["cs"], d["to"], stop)))
  end
  one_line = brace or ends_with?(inside[1], "end")
  if one_line
    body = if brace
      inside[1]
    else
      trim(cut(chars(inside[1]), 0, count(chars(inside[1])) - 3))
    end
    to = if brace
      partner(file, d["from"]) + 1
    else
      stop
    end
    new = first_when_asked(callee, given, "(#{inside[0]}) -> #{body}")
    [suggest("pass a function", [edit(word[0], to, new)])]
  else
    close = block_stop(file, d["from"], ["end"])
    if close.nil?
      raise(:open_block, "no `end` closes this block")
    end
    ends = line_stop(file, close)
    shape = first_when_asked(callee, given, "%")
    parts = split(shape, "%")
    [
      suggest(
        "pass a function",
        [
          edit(word[0], stop, "#{parts[0]}fn(#{inside[0]})"),
          edit(ends, ends, parts[1])
        ]
      )
    ]
  end
end

@doc """
touching_index: Takes out the space between a list and its index.
"""
def touching_index(file, d)
  before = line_stop_before(file, d["from"])
  [settle("write the index touching its list", [edit(before, d["from"], "")])]
end

@doc """
ASSIGNERS: The marks that change a name in other languages.
"""
ASSIGNERS = %w[+= -= *= /=]

@doc """
next_statement: Settles text that stands where a new line should start.
"""
def next_statement(file, d)
  found = said(file, d)
  stop = line_stop(file, d["from"])
  start = line_start(file, d["from"]) +
    blanks_at(file, line_start(file, d["from"]))
  before = trim(cut(file["cs"], start, d["from"]))
  after = trim(cut(file["cs"], d["to"], stop))
  if member?(found, ASSIGNERS)
    op = replace(found, "=", "")
    [
      settle(
        "write `#{before} = #{before} #{op} …`",
        [edit(d["from"], d["to"], "= #{before} #{op}")]
      )
    ]
  elsif found == "?" and contains?(after, " : ")
    bound = split(before, " = ")
    test_part = last(bound)
    lead = if count(bound) > 1
      "#{first(bound)} = "
    else
      ""
    end
    arms = split(after, " : ")
    pad = indent(file, d["from"])
    [
      settle(
        "write the choice as an `if`",
        [
          edit(
            start,
            stop,
            join_lines(
              [
                "#{lead}if #{test_part}",
                "#{pad}  #{arms[0]}",
                "#{pad}else",
                "#{pad}  #{join(rest(arms), " : ")}",
                "#{pad}end"
              ]
            )
          )
        ]
      )
    ]
  elsif found == "=" and all_name?(before)
    [
      suggest(
        "name it `own_#{before}`: `#{before}` is a word of blue",
        [edit(start, start, "own_")]
      )
    ]
  elsif found == "=" and not all_name?(after)
    [
      suggest(
        "say what the line means in blue; it stops until you do",
        [
          edit(
            start,
            stop,
            unwritten("write in blue: #{quiet(cut(file["cs"], start, stop))}")
          )
        ]
      )
    ]
  elsif found == "="
    [
      suggest(
        "the name comes first: `#{after} = #{quiet(before)}`",
        [edit(start, stop, "#{after} = #{before}")]
      )
    ]
  elsif found == "//" and to_int(first(split(after, " "))).nil?
    [settle("write the comment with `#`", [edit(d["from"], d["to"], "#")])]
  elsif not any?((c) -> name_or_mark?(c) or c == "\"" or c == "[", chars(found))
    red_line(file, d)
  else
    on_its_own_line(file, d)
  end
end

@doc """
all_name?: whether a text is one name.

    map(all_name?, ["a_b", "a b", "1", ""]) #=> [true, false, false, false]
"""
def all_name?(text)
  cs = chars(text)
  not empty?(cs) and
    empty?(filter((c) -> not name_char?(c), cs)) and
    to_int(first(cs)).nil?
end

@doc """
too_deep: Moves the innermost part of deep code into a definition of its own.
"""
def too_deep(file, d)
  blocks = blocks_around(file, d["from"])
  top = top_line(file, last(blocks) or d["from"])
  brackets = brackets_around(file, d["from"])
  around = if count(brackets) > count(blocks)
    brackets
  else
    blocks
  end
  from = around[floor(count(around) / 2)]
  to = if get(CLOSERS, file["cs"][from]).nil?
    block_from(file, from)
  else
    partner(file, from) + 1
  end
  held = map(first, words_from(file, 0, count(file["cs"])))
  name = fresh("inner_part", held, "_")
  [
    suggest(
      "give the inner part a name of its own; pass it the locals it reads",
      [
        edit(
          top,
          top,
          unlines(["def #{name}()", cut(file["cs"], from, to), "end", ""])
        ),
        edit(from, to, name)
      ]
    )
  ]
end

@doc """
words_from: each word of the code between two places, with the place it ends.

    words_from({"text" => "if a"}, 0, 4) #=> [["if", 2], ["a", 4]]
"""
def words_from(file, from, to)
  cs = append(chars(bare(file["text"])), [" "])
  found = reduce(
    fn(acc, i)
      c = cs[i]
      if name_char?(c) and i < to
        [acc[0], "#{acc[1]}#{c}"]
      elsif acc[1] != ""
        [cons([acc[1], i], acc[0]), ""]
      else
        acc
      end
    end,
    [[], ""],
    range(from, to + 1)
  )
  reverse(found[0])
end

@doc """
block_from: where the block a word at a place opens ends, its `end` included.

    block_from({"text" => "if a if b end end x", "cs" => chars("if a if b end end x")}, 0) #=> 17
"""
def block_from(file, at)
  done = reduce(
    fn(acc, w)
      if acc[1] != nil
        acc
      elsif member?(w[0], OPENERS)
        [acc[0] + 1, nil]
      elsif w[0] == "end" and acc[0] == 1
        [0, w[1]]
      elsif w[0] == "end"
        [acc[0] - 1, nil]
      else
        acc
      end
    end,
    [0, nil],
    words_from(file, at, count(file["cs"]))
  )
  done[1]
end

@doc """
brackets_around: where each bracket a place is inside opens, the nearest first.

    brackets_around({"text" => "f(a(1), [b"}, 10) #=> [8, 1]
"""
def brackets_around(file, at)
  cs = chars(bare(file["text"]))
  reduce(
    fn(acc, i)
      if member?(cs[i], ["(", "[", "{"])
        cons(i, acc)
      elsif member?(cs[i], [")", "]", "}"])
        drop(1, acc)
      else
        acc
      end
    end,
    [],
    range(at)
  )
end

@doc """
blocks_around: where each word that opens a block a place is inside starts, the nearest first.

    blocks_around({"text" => "if a if b end if c"}, 18) #=> [14, 0]
"""
def blocks_around(file, at)
  reduce(
    fn(acc, w)
      if member?(w[0], OPENERS)
        cons(w[1] - count(chars(w[0])), acc)
      elsif w[0] == "end"
        drop(1, acc)
      else
        acc
      end
    end,
    [],
    words_from(file, 0, at)
  )
end

@doc """
as_record: Writes a class or a struct as a record.
"""
def as_record(file, d)
  stop = line_stop(file, d["from"])
  words = split(cut(file["cs"], d["to"] + 1, stop), " ")
  name = snake(first(split(first(words), "(")))
  close = block_stop(file, d["from"], ["end"])
  body = if close.nil?
    []
  else
    filter(
      (l) -> trim(l) != "",
      split(cut(file["cs"], stop, close), line_break)
    )
  end
  fields = filter(
    all_name?,
    map(
      (l) -> replace(replace(first(split(trim(l), " ")), ":", ""), ",", ""),
      body
    )
  )
  held = if empty?(fields)
    ["value"]
  else
    distinct(fields)
  end
  to = if close.nil?
    stop
  else
    line_stop(file, close)
  end
  new = "record #{name}(#{join(held, ", ")})"
  [suggest("write `#{new}`", [edit(line_start(file, d["from"]), to, new)])]
end

@doc """
declared_above: Moves a declaration out of the form that holds it.
"""
def declared_above(file, d)
  from = line_start(file, d["from"])
  to = line_end(file, d["from"])
  at = top_line(file, d["from"])
  [
    settle(
      "declare it at the top level",
      [
        edit(at, at, unlines([line_text(file, d["from"]), ""])),
        edit(from, to, "")
      ]
    )
  ]
end

@doc """
unmarked: Takes the question or exclamation mark off a name.
"""
def unmarked(file, d)
  name = said(file, d)
  new = replace(replace(name, "?", ""), "!", "")
  [suggest("write `#{new}`", [edit(d["from"], d["to"], new)])]
end

@doc """
arm_expected: Writes an arm where a union has none.
"""
def arm_expected(file, d)
  to = chunk(file, d["from"])[1]
  [
    suggest(
      "name the arm and its field",
      [edit(d["from"], later(to, d["to"]), "unnamed_arm(value: dyn)")]
    )
  ]
end

@doc """
second_name: Gives a name that is used twice another one.
"""
def second_name(file, d)
  old = said(file, d)
  words = split(
    reduce(
      (s, c) -> replace(s, c, " "),
      bare(file["text"]),
      ["(", ")", "[", "]", "{", "}", ",", ":", line_break]
    ),
    " "
  )
  new = fresh(old, words, "_")
  [suggest("name it `#{new}`", [edit(d["from"], d["to"], new)])]
end

@doc """
no_field: Gives a record the field it must have.
"""
def no_field(file, d)
  after = cut(file["cs"], d["to"], d["to"] + 2)
  to = if after == "()"
    d["to"] + 2
  else
    d["to"]
  end
  [suggest("give it a field", [edit(d["to"], to, "(value)")])]
end

@doc """
name_here: The repair that writes a given name where one is missing.
"""
def name_here(name)
  fn(file, d)
    whole = chunk(file, d["from"])
    to = later(whole[1], d["to"])
    [suggest("write `#{name}`", [edit(d["from"], to, name)])]
  end
end

@doc """
in_text: the fix of what an interpolation holds: its text goes, and what stands there stops until it is written.
"""
def in_text(file, d)
  raw = between(d["message"], "`", "`: ")
  at = text_index(file["text"], raw, d["from"])
  [
    suggest(
      "write the value; it stops until you do",
      [
        edit(
          at + 2,
          at + count(chars(raw)) - 1,
          unwritten(
            "write in blue: #{quiet(cut(chars(raw), 2, count(chars(raw)) - 1))}"
          )
        )
      ]
    )
  ]
end

@doc """
as_fn: Writes fn where another word for a function stands.
"""
def as_fn(_file, d)
  [settle("write `fn`", [edit(d["from"], d["to"], "fn")])]
end

@doc """
joins_nothing: Leaves out a word that joins nothing.
"""
def joins_nothing(file, d)
  word = first(quoted(d["message"]))
  to = d["to"] + blanks_at(file, d["to"])
  [suggest("leave `#{word}` out", [edit(d["from"], to, "")])]
end

@doc """
no_package: Leaves out the marks of a package where none is named.
"""
def no_package(_file, d)
  [suggest("leave `::` out", [edit(d["from"], d["to"], "")])]
end

@doc """
protected: Writes a value that is missing before a word.
"""
def protected(file, d)
  start = line_start(file, d["from"])
  at = start + blanks_at(file, start)
  if at != d["from"]
    [
      suggest(
        "say the value; it stops until you do",
        [
          edit(
            d["from"],
            line_stop(file, d["from"]),
            unwritten("write the value")
          )
        ]
      )
    ]
  else
    pad = indent(file, at)
    close = block_stop(file, d["from"], ["end"])
    opening = edit(
      start,
      start,
      unlines(
        ["#{pad}begin", "#{pad}  #{unwritten("write what this protects")}"]
      )
    )
    stop = line_stop(file, d["from"])
    [
      suggest(
        "write the block it protects, red until you do",
        if close.nil?
          [
            opening,
            edit(stop, stop, join_lines(["", "#{pad}  nil", "#{pad}end"]))
          ]
        else
          [opening]
        end
      )
    ]
  end
end

@doc """
loose_do: Takes out a block that belongs to no call.
"""
def loose_do(file, d)
  close = block_stop(file, d["from"], ["end"])
  if line_text(file, d["from"]) == "do"
    [
      suggest(
        "leave the block out; its lines stand by themselves",
        append(
          [drop_lines(file, d)],
          if close.nil?
            []
          else
            [edit(close, line_end(file, close), "")]
          end
        )
      )
    ]
  else
    red_line(file, d)
  end
end

@doc """
loose_end: Closes what is open before an end, or takes the end out.
"""
def loose_end(file, d)
  open = holder(file, d["from"])
  if open != nil
    mark = get(CLOSERS, file["cs"][open])
    at = line_stop_before(file, d["from"])
    if file["cs"][at - 1] == ","
      [suggest("close it with `#{mark}`", [edit(at - 1, at, mark)])]
    else
      [suggest("close it with `#{mark}`", [edit(at, at, mark)])]
    end
  elsif line_text(file, d["from"]) == "end"
    [suggest("delete it", [drop_lines(file, d)])]
  else
    [suggest("delete it", [edit(d["from"], d["to"], "")])]
  end
end

@doc """
value_expected: Writes a value where one is missing.
"""
def value_expected(file, d)
  c = said(file, d)
  before = line_stop_before(file, d["from"])
  if member?(c, [")", "]", "}"])
    if holder(file, d["from"]).nil?
      [
        suggest(
          "say the value; it stops until you do",
          [edit(d["from"], d["to"], unwritten("write the value"))]
        )
      ]
    elsif cut(file["cs"], before - 1, before) == ","
      [settle("leave the last comma out", [edit(before - 1, before, "")])]
    else
      [
        suggest(
          "say the value; it stops until you do",
          [edit(d["from"], d["from"], unwritten("write the value"))]
        )
      ]
    end
  elsif c == line_break or contains?(d["message"], "the end of the line")
    [
      suggest(
        "say the value; it stops until you do",
        [edit(before, before, " #{unwritten("write the value")}")]
      )
    ]
  elsif contains?(d["message"], "found the label") and
      before > 0 and
      file["cs"][before - 1] == ":"
    [suggest("write a comma between them", [edit(before, before, ",")])]
  else
    red_line(file, d)
  end
end

@doc """
red_name: Asks for a name, with one that stops the build until it is given.
"""
def red_name(file, d)
  whole = chunk(file, d["from"])
  written = cut(file["cs"], whole[0], whole[1])
  [
    suggest(
      "say which name is meant; it stops until you do",
      [
        edit(
          whole[0],
          whole[1],
          unwritten("name what is meant by #{quiet(written)}")
        )
      ]
    )
  ]
end

@doc """
reserved_key: Reads a field by its key where its name is a word of the language.
"""
def reserved_key(file, d)
  word = first(quoted(d["message"]))
  dot = text_last_index(file["text"], ".#{word}", d["from"])
  [
    suggest(
      "read the key: `[:#{word}]`",
      [edit(dot, dot + 1 + count(chars(word)), "[:#{word}]")]
    )
  ]
end

@doc """
number_key: Reads an item by its place where a field was written.
"""
def number_key(file, d)
  whole = chunk(file, d["from"])
  digits = cut(file["cs"], d["from"], whole[1])
  if to_int(digits).nil? or
      to_int(cut(file["cs"], d["from"] - 2, d["from"] - 1)) != nil
    red_name(file, d)
  else
    [
      suggest(
        "read the item: `[#{digits}]`",
        [edit(d["from"] - 1, whole[1], "[#{digits}]")]
      )
    ]
  end
end

@doc """
splat_last: Moves a spread list to the end of the call.
"""
def splat_last(file, d)
  open = holder(file, d["from"])
  close = partner(file, open)
  at = text_last_index(file["text"], "*", d["from"])
  part = piece(file, at + 1)
  after = trim(cut(file["cs"], part[1] + 1, close))
  name = trim(cut(file["cs"], at + 1, part[1]))
  [
    settle(
      "join what follows onto the list",
      [edit(at + 1, close, "append(#{name}, [#{after}])")]
    )
  ]
end

@doc """
as_map: Puts the named values of a call into a map.
"""
def as_map(file, d)
  close = partner(file, holder(file, d["from"]))
  [
    settle(
      "pass a map",
      [edit(d["from"], d["from"], "{"), edit(close, close, "}")]
    )
  ]
end

@doc """
stray_in_case: Makes a loose line of a case into an arm.
"""
def stray_in_case(file, d)
  line = line_text(file, d["from"])
  start = line_start(file, d["from"])
  pad = indent(file, d["from"])
  top_pad = indent(file, text_last_index(file["text"], "case ", d["from"]))
  [
    suggest(
      "make it an arm, red until you say what it answers",
      [
        edit(
          start,
          line_stop(file, d["from"]),
          join_lines(
            [
              "#{top_pad}when #{line}",
              "#{pad}  #{unwritten("say what this arm answers")}"
            ]
          )
        )
      ]
    )
  ]
end

@doc """
no_arm: Adds an arm to a case that has none.
"""
def no_arm(file, d)
  at = text_last_index(file["text"], "end", d["to"])
  pad = indent(file, at)
  [
    suggest(
      "write what it answers, red until you do",
      [
        edit(
          at,
          at,
          join_lines(
            ["else", "#{pad}  #{unwritten("write the arms of this case")}", pad]
          )
        )
      ]
    )
  ]
end

@doc """
made_optional: Makes a parameter optional when the one before it is.
"""
def made_optional(file, d)
  name = quoted(d["message"])[0]
  at = text_last_index(file["text"], name, d["to"])
  to = at + count(chars(name))
  [suggest("make `#{name}` optional too", [edit(to, to, "?")])]
end

@doc """
rest_last: Moves the parameter that takes the rest to the end.
"""
def rest_last(file, d)
  star = text_last_index(file["text"], "*", d["from"])
  close = partner(file, holder(file, star))
  part = piece(file, star)
  taken = trim(cut(file["cs"], part[0], part[1]))
  after = trim(cut(file["cs"], part[1] + 1, close))
  from = part[0] + blanks_at(file, part[0])
  [suggest("put `#{taken}` last", [edit(from, close, "#{after}, #{taken}")])]
end

@doc """
none_optional: Makes the parameters before the rest required.
"""
def none_optional(file, d)
  open = holder(file, d["from"])
  marks = filter((i) -> file["cs"][i] == "?", range(open, d["from"]))
  [
    suggest(
      "make each parameter before the rest required",
      map((i) -> edit(i, i + 1, ""), marks)
    )
  ]
end

@doc """
test_named: Gives a test its name as text, or as a key inside a call.
"""
def test_named(file, d)
  word = said(file, d)
  before = line_stop_before(file, d["from"])
  if holder(file, d["from"]) != nil
    [suggest("write `test:`", [edit(before, before, ":")])]
  else
    test_unnamed(word, d)
  end
end

@doc """
test_unnamed: Gives a test a name.
"""
def test_unnamed(word, d)
  new = if all_name?(word)
    "\"#{word}\""
  else
    "\"unnamed\""
  end
  [suggest("name the test #{new}", [edit(d["from"], d["to"], new)])]
end

@doc """
no_declaration: Settles what follows the name of a test when it declares nothing.
"""
def no_declaration(file, d)
  word = text_last_index(file["text"], "test \"", d["from"])
  if word != nil and word >= 0 and holder(file, word) != nil
    [suggest("write `test:`", [edit(word + 4, word + 4, ":")])]
  else
    without_declaration(file, d)
  end
end

@doc """
without_declaration: Takes an empty declaration off a test.
"""
def without_declaration(file, d)
  comma = last_at(file, ",", d["from"])
  to = if said(file, d) == "{}"
    d["to"]
  else
    line_stop(file, d["from"])
  end
  [settle("leave the declaration out", [edit(comma, to, "")])]
end

@doc """
drop_key: Leaves a key out.
"""
def drop_key(file, d)
  [suggest("leave it out", [drop_piece(file, d["from"])])]
end

@doc """
as_target: Names the definition that a test is for.
"""
def as_target(file, d)
  name = replace(said(file, d), "\"", "")
  if all_name?(name)
    [suggest("write `#{name}`", [edit(d["from"], d["to"], name)])]
  else
    drop_key(file, d)
  end
end

@doc """
kind_meant: Writes the kind of test that was most likely meant.
"""
def kind_meant(file, d)
  known = map(
    (w) -> replace(trim(w), ":", ""),
    split(last(split(d["message"], " one of ")), ",")
  )
  new = ":#{nearest(replace(said(file, d), ":", ""), known)}"
  [suggest("write `#{new}`", [edit(d["from"], d["to"], new)])]
end

@doc """
owed_to: Asks for the unit that a test is owed to.
"""
def owed_to(_file, d)
  [
    suggest(
      "name the ledger unit: the census refuses `UNNAMED.0` until you do",
      [edit(d["from"], d["to"], "\"UNNAMED.0\"")]
    )
  ]
end

@doc """
key_known: Writes the key that was most likely meant, or leaves it out.
"""
def key_known(file, d)
  known = map(
    (w) -> replace(w, ":", ""),
    filter((w) -> ends_with?(w, ":"), quoted(d["message"]))
  )
  old = replace(said(file, d), ":", "")
  meant = nearest(old, butlast(known))
  if likeness(meant, old) < 2
    drop_key(file, d)
  else
    [
      suggest(
        "write `#{meant}:`",
        [edit(d["from"], d["to"], replace(said(file, d), old, meant))]
      )
    ]
  end
end

@doc """
as_list: Puts a single word into a list, where a list is asked for.
"""
def as_list(file, d)
  written = said(file, d)
  if starts_with?(written, ":")
    [settle("write `[#{written}]`", [edit(d["from"], d["to"], "[#{written}]")])]
  else
    drop_key(file, d)
  end
end

@doc """
as_keyword: Writes a text as a keyword.
"""
def as_keyword(file, d)
  word = replace(said(file, d), "\"", "")
  if all_name?(word)
    [suggest("write `:#{word}`", [edit(d["from"], d["to"], ":#{word}")])]
  else
    [suggest("leave it out", [drop_piece(file, d["from"])])]
  end
end

@doc """
listed_once: Takes out a word that a list already has.
"""
def listed_once(file, d)
  word = said(file, d)
  bare_word = replace(word, ":", "")
  whole = if starts_with?(
    trim(cut(file["cs"], holder(file, d["from"]) - 2, d["from"])),
    "%i"
  )
    d["from"]
  end
  if whole.nil?
    [settle("say it once", [drop_piece(file, d["from"])])]
  else
    before = line_stop_before(file, d["from"])
    _to = d["from"] + count(chars(bare_word))
    from = if cut(file["cs"], before - 1, before) == "["
      d["from"]
    else
      before
    end
    [settle("say `#{bare_word}` once", [edit(from, d["to"], "")])]
  end
end

@doc """
words_twice: Says each word of a list once.
"""
def words_twice(file, d)
  written = said(file, d)
  if starts_with?(written, "%i[")
    names = filter((w) -> w != "", split(between(written, "[", "]"), " "))
    [
      settle(
        "say each once",
        [edit(d["from"], d["to"], keywords(distinct(names)))]
      )
    ]
  else
    listed_once(file, d)
  end
end

@doc """
untyped_macro: Takes the type off a parameter of a macro.
"""
def untyped_macro(file, d)
  part = piece(file, d["from"])
  colon = text_index(file["text"], ":", part[0])
  [settle("leave the type out", [edit(colon, part[1], "")])]
end

@doc """
no_return_type: Takes the type off what a macro answers.
"""
def no_return_type(file, d)
  [
    settle(
      "leave the type out",
      [edit(line_stop_before(file, d["from"]), line_stop(file, d["from"]), "")]
    )
  ]
end

@doc """
protects_nothing: Adds the part that says nothing runs after a block.
"""
def protects_nothing(file, d)
  at = text_last_index(file["text"], "end", d["to"])
  pad = indent(file, at)
  if line_text(file, at) == "end"
    [
      settle(
        "say that nothing runs after it: an empty `ensure`",
        [edit(at, at, join_lines(["ensure", "#{pad}  nil", pad]))]
      )
    ]
  else
    raise(:one_line, "a block on one line is written on several first")
  end
end

@doc """
clause_before: Moves a part of a block in front of another.
"""
def clause_before(file, d, word)
  from = line_start(file, d["from"])
  to = block_stop(file, d["from"], %w[rescue ensure end])
  pad = indent(file, d["from"])
  held = filter(
    fn(i)
      i < from and
        (i == 0 or file["cs"][i - 1] == line_break) and
        indent(file, i + blanks_at(file, i)) == pad and
        starts_with?(line_text(file, i), word)
    end,
    range(from)
  )
  at = last(held)
  [
    suggest(
      "put it above the `#{word}` it follows",
      [edit(at, at, cut(file["cs"], from, to)), edit(from, to, "")]
    )
  ]
end

@doc """
catches: Makes a rescue say that it catches every error.
"""
def catches(_file, d)
  [
    settle(
      "write `rescue _`, which catches every error",
      [edit(d["to"], d["to"], " _")]
    )
  ]
end

@doc """
own_name: Gives a definition a name that the language does not use.
"""
def own_name(_file, d)
  word = first(quoted(d["message"]))
  [suggest("name it `own_#{word}`", [edit(d["from"], d["to"], "own_#{word}")])]
end

@doc """
one_item: Matches a single item where a pattern takes the rest.
"""
def one_item(file, d)
  star = text_index(file["text"], "*", d["from"])
  [suggest("match one item there", [edit(star, star + 1, "")])]
end

@doc """
bound_by_pattern: Binds a value to a name before it is taken apart.
"""
def bound_by_pattern(file, d)
  start = line_start(file, d["from"]) +
    blanks_at(file, line_start(file, d["from"]))
  eq = text_index(file["text"], " = ", start)
  if eq < 0
    red_line(file, d)
  else
    name = "bound"
    [suggest("bind it to one name, then compare", [edit(start, eq, name)])]
  end
end

@doc """
joined_list: Joins lists where one was spread into another.
"""
def joined_list(file, d)
  open = holder(file, d["from"])
  close = partner(file, open)
  part = piece(file, d["from"])
  name = trim(replace(cut(file["cs"], part[0], part[1]), "*", ""))
  before = trim(cut(file["cs"], open + 1, later(open + 1, part[0] - 1)))
  after = trim(cut(file["cs"], sooner(close, part[1] + 1), close))
  parts = filter((p) -> p != "[]", ["[#{before}]", name, "[#{after}]"])
  new = if count(parts) == 1
    name
  else
    "append(#{join(parts, ", ")})"
  end
  [settle("write `#{quiet(new)}`", [edit(open, close + 1, new)])]
end

@doc """
no_refusal: Leaves out the mark that passes a refusal on.
"""
def no_refusal(_file, d)
  at = d["to"] - 1
  [
    suggest(
      "leave `?` out: the refusal is then the value, for the call around it to read",
      [edit(at, at + 1, "")]
    )
  ]
end

@doc """
runs_after: Leaves out a return that stops what follows it.
"""
def runs_after(file, d)
  at = text_last_index(file["text"], "return", d["from"])
  [
    suggest(
      "leave the `return` out, so what follows runs",
      [edit(at, at + 6 + blanks_at(file, at + 6), "")]
    )
  ]
end

@doc """
pattern_equals: Writes the sign between a pattern and its value.
"""
def pattern_equals(file, d)
  before = line_stop_before(file, d["from"])
  eq = text_index(file["text"], "=", before)
  if eq < 0
    red_line(file, d)
  else
    [suggest("write `=` after the pattern", [edit(before, eq, " ")])]
  end
end

@doc """
types_a_name?: Whether a text stands where a type was written the way other languages do.
"""
def types_a_name?(file, before, found)
  letter = first(chars(found))
  line = line_text(file, before)
  opens = first(split(line, " "))
  letter != nil and
    (
      opens == "record" and contains?(line, ":") and all_name?(found) or
      opens == "def" and upcase(letter) == letter and downcase(letter) != letter
    ) and
    before > 0 and
    name_char?(file["cs"][before - 1])
end

@doc """
expected_mark: the fix of a mark the parser wanted: a comma between two parts, a key's mark, or the bracket that closes.
"""
def expected_mark(file, d)
  wanted = between(d["message"], "expected ", ", found ")
  before = line_stop_before(file, d["from"])
  found = said(file, d)
  if found == "->"
    params = holder(file, before - 1)
    ahead = line_stop_before(file, params)
    mark = if contains?(wanted, "in a map literal")
      ":"
    else
      ","
    end
    [suggest("write `#{mark}` before it", [edit(ahead, ahead, mark)])]
  elsif wanted == "`)`" and
      name_char?(first(chars(found))) and
      before > 0 and
      name_char?(file["cs"][before - 1]) and
      line_start(file, before) == line_start(file, d["from"])
    [suggest("write a comma between them", [edit(before, before, ",")])]
  elsif contains?(wanted, "in a map literal")
    if found == ":"
      [settle("write `=>`", [edit(before, d["to"], " =>")])]
    elsif found == "="
      [settle("write `=>`", [edit(d["from"], d["to"], "=>")])]
    else
      [suggest("name the key", [edit(before, before, ":")])]
    end
  elsif contains?(wanted, "`,` or")
    if ends_with?(d["message"], "found `=`")
      [settle("write `:`", [edit(before, d["to"], ":")])]
    elsif member?(found, [")", "]", "}"])
      open = holder(file, d["from"])
      right = get(CLOSERS, file["cs"][open])
      [suggest("close it with `#{right}`", [edit(d["from"], d["to"], right)])]
    elsif types_a_name?(file, before, found)
      [suggest("write `:` before its type", [edit(before, before, ":")])]
    else
      [suggest("write a comma between them", [edit(before, before, ",")])]
    end
  elsif contains?(wanted, "after the rest parameter")
    rest_last(file, d)
  elsif contains?(wanted, "the fields after")
    [suggest("give it a field", [edit(before, before, "(value)")])]
  elsif wanted == "`(`" or contains?(wanted, "`(` after")
    stop = line_stop(file, d["from"])
    [
      suggest(
        "write its parentheses",
        [edit(before, stop, "(#{cut(file["cs"], d["from"], stop)})")]
      )
    ]
  elsif contains?(wanted, "`end`")
    on_its_own_line(file, d)
  else
    mark = first(quoted(wanted))
    [suggest("write `#{mark}`", [edit(before, before, mark)])]
  end
end

@doc """
example_unread: an example that does not parse becomes one that stops, saying what was written, so its test is red until it is blue.
"""
def example_unread(file, d)
  [
    suggest(
      "write the example in blue; it is red until you do",
      [
        edit(
          d["from"],
          d["to"],
          unwritten("write in blue: #{quiet(said(file, d))}")
        )
      ]
    )
  ]
end

@doc """
SYNTAX: What to do about each thing the reader says, the first that fits.
"""
SYNTAX = [
  ["does not parse", example_unread],
  ["end of the file", ended],
  ["is not legal in blue source", not_a_character],
  ["unexpected `;`", on_its_own_line],
  ["unexpected character", not_a_character],
  ["interpolation", text_unclosed],
  ["unterminated string", text_unclosed],
  ["unterminated escape", text_unclosed],
  ["after \\u", code_point],
  ["unterminated \\u", code_point],
  ["is not hexadecimal", code_point],
  ["Unicode scalar", code_point],
  ["unknown escape", unknown_escape],
  ["unexpected `@", unknown_mark],
  ["takes a heredoc", block_text],
  ["line closes it", block_text_open],
  ["is indented less", block_text_indent],
  ["text cannot hold", block_text_marks],
  ["word list", words_unclosed],
  ["not commas", words_commas],
  ["literal out of range", number_too_big],
  ["invalid float", red_line],
  ["waives the form below it", nothing_below],
  ["and none follows", nothing_below],
  ["documents the definition below it", nothing_below],
  ["`@proof` holds a definition", nothing_below],
  ["a proof posture is", bad_posture],
  ["a waiver is `@waive", bad_posture],
  ["is the first form of a file", moved_first],
  ["never inside a form", moved_above],
  ["has no `then`", branch_words],
  [
    "blue has no `do` blocks: pass a function as an argument, `f(xs, fn(x) … end)`",
    as_argument
  ],
  ["no brace blocks", as_argument],
  ["an index touches", touching_index],
  ["a call needs parentheses", called],
  ["put each statement on its own line", next_statement],
  ["nests deeper", too_deep],
  ["after the pattern of a destructuring", pattern_equals],
  ["a destructuring binding takes", bound_by_pattern],
  ["a named structure is", as_record],
  ["declaration of the top level", declared_above],
  ["name ends in neither", unmarked],
  ["expected an arm", arm_expected],
  ["has its union's name", second_name],
  ["is named twice", second_name],
  ["names no field", no_field],
  ["expected a field name", name_here("field")],
  ["in interpolation", in_text],
  ["never `lambda(", as_fn],
  ["joins two expressions", joins_nothing],
  ["with the package written before", no_package],
  ["belongs to a `begin", protected],
  ["unexpected `end`", loose_end],
  ["expected an expression", value_expected],
  ["cannot name a package", red_name],
  ["cannot name a level", red_name],
  ["cannot be a method name", reserved_key],
  ["expected a method name", number_key],
  ["expected a name after `*`", name_here("rest")],
  ["expected a name after `defmacro`", name_here("unnamed")],
  ["expected a name after `def`", name_here("unnamed")],
  ["expected a name after", red_name],
  ["passes a list as the LAST", splat_last],
  ["needs a `**` spread", as_map],
  ["or `end` in a case", stray_in_case],
  ["a case needs at least one", no_arm],
  ["expected a parameter name", name_here("a1")],
  ["cannot follow an optional one", made_optional],
  ["comes last", rest_last],
  ["expected a string name", test_named],
  ["an empty declaration", no_declaration],
  ["a test's declaration is a map", no_declaration],
  ["is written twice", drop_key],
  ["names the definition the test verifies", as_target],
  ["`kind:` is one of", kind_meant],
  ["`owes:` names", owed_to],
  ["is not one", key_known],
  ["takes a list of", as_list],
  ["leave the key out", drop_key],
  ["is a keyword such as", as_keyword],
  ["is listed twice", words_twice],
  ["cannot be typed", untyped_macro],
  ["a macro has no return type", no_return_type],
  ["a `begin` block protects", protects_nothing],
  ["so it is the last `rescue`", (file, d) -> clause_before(file, d, "rescue")],
  ["`ensure` comes after every", (file, d) -> clause_before(file, d, "ensure")],
  ["expected an error kind", name_here(":error_kind")],
  ["expected the name the error is bound to", name_here("e")],
  ["names what it catches", catches],
  ["is a reserved word and cannot be", own_name],
  ["cannot name anything else", own_name],
  ["expected a type name", name_here("dyn")],
  ["what is left of the list", one_item],
  ["this pattern binds", second_name],
  ["a list only in a pattern", joined_list],
  ["returns a refusal from", no_refusal],
  ["follows a `return`", runs_after],
  ["expected ", expected_mark]
]

@doc """
syntax: the fix of a file that does not parse, read from the text and the place alone: the first shape of message that holds answers.
"""
def syntax(file, d)
  message = replace(d["message"], "found the word list", "found")
  known = if starts_with?(message, "in interpolation")
    [["", in_text]]
  elsif contains?(message, "a rest parameter cannot follow an optional one")
    [["", none_optional]]
  elsif message ==
      "blue has no `do` blocks: pass a function as an argument, `f(xs, fn(x) … end)`"
    [["", loose_do]]
  else
    filter((s) -> contains?(message, s[0]), SYNTAX)
  end
  if empty?(known)
    red_line(file, d)
  else
    fixer = known[0][1]
    fixer(file, d)
  end
end

@doc """
value_start: where the value that ends at a place starts: a name, a text, or a call or an index with what is before it.

    value_start({"text" => "x = g(1)[0].f(2)", "cs" => chars("x = g(1)[0].f(2)")}, 11) #=> 4
"""
def value_start(file, at)
  c = cut(file["cs"], at - 1, at)
  if member?(c, [")", "]", "}"])
    open = holder(file, at - 1)
    if open > 0 and
        (
          name_or_mark?(file["cs"][open - 1]) or
          member?(file["cs"][open - 1], [")", "]"])
        )
      value_start(file, open)
    else
      open
    end
  elsif c == "\""
    text_last_index(file["text"], "\"", at - 1)
  elsif at > 0 and name_or_mark?(c)
    word = chunk(file, at - 1)[0]
    if word > 0 and
        file["cs"][word] == "." and
        member?(file["cs"][word - 1], [")", "]", "}"])
      value_start(file, word)
    else
      word
    end
  else
    at
  end
end

@doc """
sent: `x.f(y)` written as the call `f(x, y)`.
"""
def sent(file, d)
  dot = text_index(file["text"], ".", d["from"])
  open = text_index(file["text"], "(", dot)
  from = value_start(file, dot)
  receiver = cut(file["cs"], from, dot)
  name = cut(file["cs"], dot + 1, open)
  close = partner(file, open)
  rest_of = trim(cut(file["cs"], open + 1, close))
  new = "#{name}(#{join(filter((s) -> s != "", [receiver, rest_of]), ", ")})"
  [suggest("write `#{quiet(new)}`", [edit(from, close + 1, new)])]
end

@doc """
CLAUSES: The words that start the next part of a block.
"""
CLAUSES = %w[else elsif when rescue ensure]

@doc """
SHUTTERS: The marks and the word that close something.
"""
SHUTTERS = [")", "]", "}", "end"]

@doc """
shutter: the word that closes what a word opens, or nil.

    map(shutter, ["(", "if", "x"]) #=> [")", "end", nil]
"""
def shutter(word)
  if member?(word, OPENERS)
    "end"
  else
    get(CLOSERS, word)
  end
end

@doc """
left_open: whether a word shows that the innermost open one was never closed: it starts a line no deeper than the one that opened, and neither closes that block nor is a clause of it.
"""
def left_open?(top, w)
  if not w["first"] or w["line"] == top["line"] or w["pad"] > top["pad"]
    false
  elsif w["pad"] < top["pad"]
    true
  elsif w["v"] == shutter(top["v"]) or w["v"] == "|>"
    false
  else
    not (member?(w["v"], CLAUSES) and shutter(top["v"]) == "end")
  end
end

@doc """
unclosed: the word a file opens and does not close, and the word that shows it, or nil for each: the layout says so first, then a word that closes another, then the end of the file.
"""
def unclosed(words)
  done = reduce(
    fn(acc, w)
      open = acc[0]
      top = first(open)
      if acc[1] != nil
        acc
      elsif top != nil and left_open?(top, w)
        [open, [top, w]]
      elsif shutter(w["v"]) != nil
        [cons(w, open), nil]
      elsif not member?(w["v"], SHUTTERS)
        acc
      elsif top.nil?
        [open, [nil, w]]
      elsif shutter(top["v"]) == w["v"]
        [rest(open), nil]
      else
        [open, [top, w]]
      end
    end,
    [[], nil],
    words
  )
  if done[1] != nil
    done[1]
  else
    [first(done[0]), nil]
  end
end

@doc """
put: The repair that writes a closing mark at a place.
"""
def put(at, new, word)
  suggest("close it with `#{word}`", [edit(at, at, new)])
end

@doc """
closed_block: the ways to write the `end` a block lost: before a mark its `end` stood against, on a line of its own under what it holds, or on its line.
"""
def closed_block(file, top, w, held)
  behind = last(held) or top
  own = join_lines(["", "#{join(map((_i) -> " ", range(top["pad"])), "")}end"])
  below = put(line_stop(file, behind["from"]), own, "end")
  inline = map((h) -> put(h["to"], " end", "end"), reverse(held))
  led = filter((h) -> h["first"] and member?(h["v"], COMPARING), held)
  if not empty?(led)
    cons(put(first(led)["from"], "end ", "end"), cons(below, inline))
  elsif w.nil?
    cons(below, inline)
  elsif w["line"] == behind["line"]
    append(inline, [below])
  elsif w["pad"] == top["pad"] and member?(w["v"], [",", ")", "]", "}", "."])
    cons(put(w["from"], "end", "end"), cons(below, inline))
  else
    cons(below, inline)
  end
end

@doc """
closed_bracket: the ways to write the bracket a call, a list or a map lost, the likeliest first: after the last thing it holds, at the end of the line it opens on, then after each thing on that line.
"""
def closed_bracket(top, w, held, words)
  mark = shutter(top["v"])
  parts = reverse(filter((h) -> h["v"] != ",", held))
  own = filter((h) -> h["line"] == top["line"], parts)
  empty = [{"to" => top["to"]}]
  touched = filter((w) -> w["to"] == top["from"], words)
  likely = if named_by?(top, words, own) or none_meant?(top, words, own)
    empty
  elsif top["v"] == "[" and
      not empty?(touched) and
      not member?(touched[0]["v"], ["(", "[", "{"])
    indexed(held)
  else
    append(stopped(held), compared(top, held))
  end
  led = filter(
    fn(h)
      h["first"] and
        h["line"] != top["line"] and
        member?(h["v"], LEADING) and
        h["pad"] <= top["pad"] + 1
    end,
    if w.nil?
      held
    else
      append(held, [w])
    end
  )
  append(
    map((h) -> put(h["from"], mark, mark), take(1, led)),
    map(
      (h) -> put(h["to"], mark, mark),
      distinct(
        map(
          (h) -> {"to" => h["to"]},
          append(likely, take(1, parts), own, take(12, parts), empty)
        )
      )
    )
  )
end

@doc """
named_by?: whether a bracket opens the parameters of a `def` that has none on its line, so what stands below it is the body.
"""
def named_by?(top, words, own)
  line = filter(
    (w) -> w["line"] == top["line"] and w["from"] < top["from"],
    words
  )
  empty?(own) and count(line) == 2 and line[0]["v"] == "def"
end

@doc """
LEADING: The words and marks that need a value before them.
"""
LEADING = %w[== != < > <= >= . and or rescue]

@doc """
COMPARING: The marks that compare two values.
"""
COMPARING = %w[== != < > <= >=]

@doc """
outermost: the words a bracket holds itself, not the ones inside a bracket it holds; a bracket it holds is its closing mark.
"""
def outermost(held)
  done = reduce(
    fn(acc, h)
      if get(CLOSERS, h["v"]) != nil
        [acc[0] + 1, acc[1]]
      elsif member?(h["v"], [")", "]", "}"])
        [
          acc[0] - 1,
          if acc[0] == 1
            cons(h, acc[1])
          else
            acc[1]
          end
        ]
      elsif acc[0] == 0
        [0, cons(h, acc[1])]
      else
        acc
      end
    end,
    [0, []],
    held
  )
  reverse(done[1])
end

@doc """
none_meant?: whether a list opens at the end of a line that asks `if` something of it, so it is the empty list and the lines below are the answer.
"""
def none_meant?(top, words, own)
  line = filter(
    (w) -> w["line"] == top["line"] and w["from"] < top["from"],
    words
  )
  empty?(own) and
    count(line) > 1 and
    member?(last(line)["v"], COMPARING) and
    any?((w) -> member?(w["v"], %w[if elsif unless]), line)
end

@doc """
indexed: where an index closes: after the key it starts with, or before the first word no index holds.
"""
def indexed(held)
  own = outermost(held)
  if empty?(own)
    []
  else
    key = first(chars(own[0]["v"]))
    counted = count(own) > 1 and member?(own[1]["v"], %w[+ - * /])
    at = filter(
      fn(i)
        i > 0 and
          (
            member?(own[i]["v"], COMPARING) or
            member?(own[i]["v"], [",", "and", "or", "rescue"])
          )
      end,
      range(count(own))
    )
    if not counted and (key == "\"" or key == ":" or to_int(key) != nil)
      [own[0]]
    elsif empty?(at)
      []
    else
      [own[first(at) - 1]]
    end
  end
end

@doc """
compared: where a call or an index closes when a comparison stands on its line: after what stands before the comparison, for a comparison is seldom an argument.
"""
def compared(top, held)
  own = filter((h) -> h["line"] == top["line"], outermost(held))
  at = filter(
    (i) -> i > 0 and member?(own[i]["v"], COMPARING),
    range(count(own))
  )
  arrow = filter((h) -> h["v"] == "->", own)
  if empty?(at) or not empty?(arrow)
    []
  else
    [own[first(at) - 1]]
  end
end

@doc """
stopped: where a list stops: the end of the first line with no comma and no joining word after it, when another line follows.
"""
def stopped(held)
  own = outermost(held)
  at = filter(
    fn(i)
      a = own[i]
      b = own[i + 1]
      a["line"] != b["line"] and
        b["first"] and
        name_char?(first(chars(b["v"]))) and
        not member?(b["v"], FOLLOWING) and
        not ends_with?(a["v"], ":") and
        (
          name_char?(last(chars(a["v"]))) or
          member?(last(chars(a["v"])), [")", "]", "}", "\""])
        ) and
        not member?(a["v"], JOINING)
    end,
    range(count(own) - 1)
  )
  if empty?(at)
    []
  else
    [own[first(at)]]
  end
end

@doc """
JOINING: The words that join two questions.
"""
JOINING = %w[and or not]

@doc """
FOLLOWING: The words that come after a value.
"""
FOLLOWING = %w[and or rescue else elsif when end]

@doc """
quotes_in: where each quote of a line stands that is not written with a backslash.

    quotes_in(chars("f(\"a\")")) #=> [2, 4]
"""
def quotes_in(line)
  done = reduce(
    fn(acc, i)
      c = line[i]
      if acc[1] == "skip"
        [acc[0], acc[2], acc[2]]
      elsif acc[1] != "note" and c == "\\"
        [acc[0], "skip", acc[1]]
      elsif acc[1] == "note"
        acc
      elsif c == "\"" and acc[1] == "text"
        [cons(i, acc[0]), "code", nil]
      elsif c == "\""
        [cons(i, acc[0]), "text", nil]
      elsif c == "#" and
          acc[1] == "code" and
          count(filter((q) -> q == "\"", drop(i, line))) % 2 == 0
        [acc[0], "note", nil]
      else
        acc
      end
    end,
    [[], "code", nil],
    range(count(line))
  )
  reverse(done[0])
end

@doc """
opens_well?: Whether a quote stands where a text can begin.
"""
def opens_well?(line, i)
  after = i + 1 < count(line) and
    line[i + 1] != " " and
    (line[i + 1] != "," or i + 2 < count(line) and line[i + 2] != " ")
  after and (i == 0 or member?(line[i - 1], [" ", "(", "[", "{"]))
end

@doc """
closes_well?: Whether a quote stands where a text can end.
"""
def closes_well?(line, i)
  after = i + 1 >= count(line) or
    member?(line[i + 1], [" ", ",", ")", "]", "}", ".", ":"])
  before = i > 0 and member?(line[i - 1], [",", "(", "["])
  after and (not before or i > 1 and line[i - 2] == "\"")
end

@doc """
BESIDE: The words that another word can stand beside.
"""
BESIDE = %w[
  and
  or
  not
  if
  elsif
  unless
  case
  when
  rescue
  return
  def
  fn
  test
  assert
]

@doc """
word_at: the word of a line that starts at a place, or that ends there when read backward.

    word_at(chars("a or b"), 2, 1) #=> "or"
    word_at(chars("a or b"), 3, -1) #=> "or"
"""
def word_at(line, i, way)
  if way > 0
    join(take_names(drop(i, line)), "")
  else
    join(reverse(take_names(reverse(take(i + 1, line)))), "")
  end
end

@doc """
take_names: The characters of the name at the start of a text.
"""
def take_names(cs)
  end_at = filter((i) -> not name_char?(cs[i]), range(count(cs)))
  take(first(end_at) or count(cs), cs)
end

@doc """
bare_words: one when a word at a place of code follows another with only a blank between, or a mark no code holds stands there; else none.
"""
def bare_words(line, i)
  c = line[i]
  second = i > 1 and
    name_char?(c) and
    line[i - 1] == " " and
    name_char?(line[i - 2]) and
    not member?(word_at(line, i, 1), BESIDE) and
    not member?(word_at(line, i - 2, -1), BESIDE)
  if second or member?(c, ["'", ";", "$", "`", "~"])
    1
  else
    0
  end
end

@doc """
ill_quoted: how badly the quotes of a line stand: a text that starts or ends against a name, one never closed, and one that holds what separates two. What a text holds in `#{` is code, with texts of its own.

    ill_quoted(chars("f(\"a\", \"b\")")) #=> 0
"""
def ill_quoted(line)
  done = reduce(
    fn(acc, i)
      c = line[i]
      open = acc[0]
      top = first(open)
      if acc[2]
        [open, acc[1], false]
      elsif c == "\\"
        [open, acc[1], true]
      elsif top == "text" or top == "marked"
        if c == "\""
          [rest(open), acc[1] + ill_when(closes_well?(line, i)), false]
        elsif c == "{" and i > 0 and line[i - 1] == "#"
          [cons("code", open), acc[1], false]
        elsif top == "text" and
            (
              c == ")" or
              c == "," and i + 1 < count(line) and line[i + 1] == " " or
              c == " " and i > 0 and line[i - 1] == "\""
            )
          [cons("marked", rest(open)), acc[1] + 1, false]
        else
          acc
        end
      elsif top == "words" and c != "]"
        acc
      elsif c == "\""
        [cons("text", open), acc[1] + ill_when(opens_well?(line, i)), false]
      elsif c == "[" and i > 1 and line[i - 2] == "%"
        [cons("words", open), acc[1], false]
      elsif c == "]" and top == "words"
        [rest(open), acc[1], false]
      elsif c == "{"
        [cons("brace", open), acc[1], false]
      elsif c == "}"
        [rest(open), acc[1], false]
      else
        [open, acc[1] + bare_words(line, i), false]
      end
    end,
    [[], 0, false],
    range(count(line))
  )
  if member?("text", done[0]) or member?("marked", done[0])
    done[1] + 6
  else
    done[1]
  end
end

@doc """
ill_when: What it costs when a quote stands in an unlikely place.
"""
def ill_when(well)
  if well
    0
  else
    2
  end
end

@doc """
cut_of: Some characters of a line.
"""
def cut_of(line, from, to)
  take(to - from, drop(from, line))
end

@doc """
odd_lines: each line whose quotes do not pair, outside a block of text, as where it starts and its characters.
"""
def odd_lines(file)
  done = reduce(
    fn(acc, text)
      line = chars(text)
      block = count(split(text, "\"\"\"")) % 2 == 0
      held = if acc[1] or block or count(quotes_in(line)) % 2 == 0
        acc[2]
      else
        cons([acc[0], line], acc[2])
      end
      [acc[0] + count(line) + 1, acc[1] != block, held]
    end,
    [0, false, []],
    split(file["text"], line_break)
  )
  reverse(done[2])
end

@doc """
requoted: the ways to write the quote a line lost, the ones that leave every text well placed first.
"""
def requoted(one)
  start = one[0]
  line = one[1]
  places = filter(
    fn(i)
      before = i > 0 and line[i - 1] != " "
      after = i < count(line) and line[i] != " "
      before != after or
        before and
          after and
          (not name_char?(line[i]) or not name_char?(line[i - 1]))
    end,
    range(count(line) + 1)
  )
  scored = map(
    (i) -> [ill_quoted(append(cut_of(line, 0, i), ["\""], drop(i, line))), i],
    places
  )
  best = sort_keyed((s) -> s[0] * 1000 - s[1], scored)
  map(
    fn(s)
      at = start + s[1]
      suggest("close the text: `\"`", [edit(at, at, "\"")])
    end,
    take(24, best)
  )
end

@doc """
mends: the ways to close what a file leaves open, the likeliest first: a text, then a bracket or a block. The bridge reads each, and the first that gives a whole file is the fix.
"""
def mends(file)
  words = file["words"] or []
  odd = if any?((w) -> w["unread"], words)
    odd_lines(file)
  else
    []
  end
  if not empty?(second_ifs(file))
    []
  elsif not empty?(odd)
    append(*cons([], map(requoted, take(5, odd))))
  else
    found = unclosed(words)
    top = found[0]
    if top.nil?
      []
    else
      stop = if found[1].nil?
        count(file["cs"])
      else
        found[1]["from"]
      end
      held = filter((w) -> w["from"] > top["from"] and w["from"] < stop, words)
      if shutter(top["v"]) == "end"
        closed_block(file, top, found[1], held)
      else
        closed_bracket(top, found[1], held, words)
      end
    end
  end
end

@doc """
OF_THE_FILE: What the reader says about a whole file and not about one place.
"""
OF_THE_FILE = [
  "nests deeper",
  "is the first form of a file",
  "never inside a form",
  "declaration of the top level"
]

@doc """
unparsed: every fix of text that does not parse: the ways to close what a form leaves open, when its words are given, then what its message asks for.
"""
def unparsed(file, d)
  of_file = any?((s) -> contains?(d["message"], s), OF_THE_FILE)
  if file["words"].nil?
    syntax(file, d)
  elsif of_file
    []
  elsif at_a_line?(file, d) and not contains?(d["message"], "expected `=>`")
    append(
      spare_ends(file),
      mends(file),
      finished(file, d),
      or_nothing(file, d)
    )
  else
    append(
      spare_ends(file),
      mends(file),
      or_nothing(file, d),
      finished(file, d)
    )
  end
end

@doc """
spare_ends: deletes an `end` that is alone on its line and closes nothing: the line above it is an `end` no deeper than it, or a form starts with it.
"""
def spare_ends(file)
  words = file["words"] or []
  alone = filter(
    fn(i)
      words[i]["first"] and (i + 1 == count(words) or words[i + 1]["first"])
    end,
    range(count(words))
  )
  spare = filter(
    fn(i)
      words[i]["v"] == "end" and
        (
          i == 0 or
          member?(i - 1, alone) and
            words[i - 1]["v"] == "end" and
            words[i - 1]["pad"] <= words[i]["pad"]
        )
    end,
    alone
  )
  map((i) -> suggest("delete it", [drop_lines(file, words[i])]), take(3, spare))
end

@doc """
at_a_line?: whether what the parser stopped at starts a line or is the end of the text, so the line above it is the one not finished.
"""
def at_a_line?(file, d)
  here = first(filter((w) -> w["to"] > d["from"], file["words"]))
  here.nil? or here["first"]
end

@doc """
left: the words a run of words opens and does not close, the last one first, and the marks that close what opened before it, in their order.
"""
def left(words)
  done = reduce(
    fn(acc, w)
      mark = shutter(w["v"])
      if mark != nil
        [cons(mark, acc[0]), acc[1]]
      elsif not member?(w["v"], SHUTTERS)
        acc
      elsif empty?(acc[0])
        [[], cons(w["v"], acc[1])]
      else
        [rest(acc[0]), acc[1]]
      end
    end,
    [[], []],
    words
  )
  [done[0], reverse(done[1])]
end

@doc """
agree: how many of the outermost marks of two lists are the same, the outermost being the last.

    agree([")", "end"], ["end"]) #=> 1
"""
def agree(a, b)
  x = reverse(a)
  y = reverse(b)
  shorter = sooner(count(x), count(y))
  first(filter((i) -> x[i] != y[i], range(shorter))) or shorter
end

@doc """
finished: the ways to finish a line half written: what it needs to say, then the marks that close what it opened and the lines below do not, or that open what they close. No other line is touched.
"""
def finished(file, d)
  words = file["words"]
  shown = unclosed(words)
  stops = append(
    take(1, reverse(filter((w) -> w["to"] <= d["from"], words))),
    if shown[1].nil?
      take(1, reverse(words))
    else
      take(1, reverse(filter((w) -> w["to"] <= shown[1]["from"], words)))
    end,
    filter((w) -> shown[0] != nil and w["from"] == shown[0]["from"], words),
    filter((w) -> w["from"] <= d["from"] and d["from"] < w["to"], words)
  )
  lasts = distinct(
    map((s) -> last(filter((w) -> w["line"] == s["line"], words)), stops)
  )
  around = stepped_in(words, d["from"])
  above = take(1, around)
  under = drop(1, around)
  map(
    (f) -> assoc(f, "whole", true),
    append(
      *cons(
        [],
        map((w) -> endings(words, w), distinct(append(under, lasts, above)))
      )
    )
  )
end

@doc """
stepped_in: the last word of the line right above the line of a place, then of each line around it that opens nothing though the lines below it are deeper, the nearest first.
"""
def stepped_in(words, place)
  above = filter((w) -> w["from"] <= place, words)
  heads = drop(1, reverse(filter((w) -> w["first"], above)))
  around = reduce(
    fn(acc, w)
      if empty?(acc) or w["pad"] < first(acc)["pad"]
        cons(w, acc)
      else
        acc
      end
    end,
    [],
    heads
  )
  lines = map(
    (h) -> filter((w) -> w["line"] == h["line"], words),
    reverse(around)
  )
  open = filter((line) -> empty?(left(line)[0]), drop(1, lines))
  map((line) -> last(line), append(take(1, lines), take(4, open)))
end

@doc """
endings: The repair that gives every open block its end.
"""
def endings(words, at)
  above = filter((w) -> w["to"] <= at["to"], words)
  open = left(above)[0]
  owed = left(filter((w) -> w["from"] >= at["to"], words))[1]
  same = agree(open, owed)
  closers = join(
    map(
      fn(m)
        if m == "end"
          " end"
        else
          m
        end
      end,
      take(count(open) - same, open)
    ),
    ""
  )
  lacking = reverse(take(count(owed) - same, owed))
  behind = above[count(above) - 2]
  dropped = if at["v"] == "," or at["v"] == "."
    [edit(at["from"], at["to"], closers)]
  else
    []
  end
  arrow = if starts_with?(closers, ")")
    lambda = ") -> #{unwritten("write the value")}"
    [
      "#{lambda}#{join(drop(1, chars(closers)), "")}",
      "#{lambda}#{join(drop(1, chars(closers)), "")},"
    ]
  else
    []
  end
  texts = if empty?(lacking)
    append(
      *cons(
        arrow,
        map(
          (lead) -> ["#{lead}#{closers}", "#{lead}#{closers},"],
          leads(at, behind)
        )
      )
    )
  else
    append(
      *cons(
        [],
        map(
          (o) -> map((s) -> "#{closers}#{s}#{o}", joints(at, closers, o)),
          openings(at, lacking)
        )
      )
    )
  end
  append(
    map((e) -> suggest(ending_said(at, closers), [e]), dropped),
    map(
      fn(new)
        suggest(finishing(new, closers), [edit(at["to"], at["to"], new)])
      end,
      filter((new) -> new != "", texts)
    )
  )
end

@doc """
ending_said: What that repair does, in words.
"""
def ending_said(at, closers)
  if closers == ""
    "leave the last `#{at["v"]}` out"
  else
    "close it with `#{trim(closers)}`"
  end
end

@doc """
JOINTS: What may be missing between two pieces of code, the likeliest first.
"""
JOINTS = ["", " ", ", ", " => ", " = ", " #{unwritten("write the value")}, "]

@doc """
joints: what may stand between a line and what it opens; two names never touch.
"""
def joints(at, closers, opener)
  if starts_with?(opener, "(")
    [""]
  elsif name_char?(last(chars("#{at["v"]}#{closers}"))) and
      name_char?(first(chars(opener)))
    drop(1, JOINTS)
  else
    JOINTS
  end
end

@doc """
finishing: what a person reads of an ending: the marks alone, or that the line stops until it is written.
"""
def finishing(new, closers)
  if new == closers
    "close it with `#{trim(closers)}`"
  elsif new == ","
    "write a comma between them"
  elsif starts_with?(new, "(")
    "open the call the lines below close: `(`"
  elsif starts_with?(new, " Unwritten")
    "name its type in place of `Unwritten`"
  else
    "finish the line; it is red until you write what it says"
  end
end

@doc """
leads: what a line may still need to say after its last word, before anything closes.
"""
def leads(at, behind)
  value = unwritten("write the value")
  if member?(at["v"], %w[def defmacro])
    [" unnamed()"]
  elsif at["v"] == "."
    ["unwritten()"]
  elsif at["v"] == "test"
    [" \"unnamed\""]
  elsif at["v"] == "fn"
    ["()", "() #{value} end"]
  elsif behind != nil and member?(behind["v"], %w[def defmacro])
    ["()", ""]
  else
    [
      "",
      " #{value}",
      value,
      " Unwritten",
      " => #{value}",
      ": #{value}",
      " -> #{value}",
      "()",
      " = #{value}"
    ]
  end
end

@doc """
openings: what may open the marks the lines below close, the outermost first. A name the line ends in is called.
"""
def openings(at, marks)
  mark = last(chars(at["v"]))
  named = name_char?(mark) or mark == "?" or mark == "!"
  blocks = if member?("end", marks)
    [
      "if #{unwritten("write what it asks")}",
      "fn()",
      "case #{unwritten("write the value")}",
      "begin"
    ]
  else
    [""]
  end
  written_as = fn(called)
    map(
      fn(block)
        join(
          map(
            (i) -> opening(marks[i], block, called and i == 0),
            range(count(marks))
          ),
          ""
        )
      end,
      blocks
    )
  end
  if named and first(marks) == ")"
    append(written_as(true), written_as(false))
  else
    written_as(false)
  end
end

@doc """
opening: The mark that opens what another mark closes.
"""
def opening(mark, block, called)
  if mark == "end"
    block
  elsif mark == "]"
    "["
  elsif mark == "}"
    "{"
  elsif called
    "("
  else
    "unwritten("
  end
end

@doc """
or_nothing: The repairs of a reading error, or none when they cannot be worked out.
"""
def or_nothing(file, d)
  syntax(file, d) rescue []
end

@doc """
FIXERS: The word that repairs each rule.
"""
FIXERS = {
  "B0028" => sent,
  "B0074" => moved_need,
  "B0015" => one_of_each,
  "B0013" => unprefixed,
  "B0014" => unprefixed,
  "B0022" => misdeclared,
  "B0051" => mirrored,
  "B0052" => operation_text,
  "B0056" => undocumented,
  "B0057" => no_example,
  "B0058" => undocumented_bidama,
  "B0059" => placeholder,
  "B0098" => modelled,
  "B0001" => unbound,
  "B0003" => returned,
  "B0004" => operand,
  "B0005" => argument,
  "B0006" => unparsed,
  "B0007" => fn(file, d)
    [suggest("delete it; it waives nothing", [drop_lines(file, d)])]
  end,
  "B0008" => (file, d) -> [settle("delete it", [drop_lines(file, d)])],
  "B0009" => ambiguous,
  "B0010" => imported,
  "B0011" => not_a_definition,
  "B0016" => never_read,
  "B0017" => twice,
  "B0019" => relocked,
  "B0020" => level_as_value,
  "B0038" => swallowed,
  "B0039" => same_title,
  "B0040" => respelled,
  "B0041" => main_guard,
  "B0043" => script_prefix,
  "B0048" => unread,
  "B0049" => unspread,
  "B0050" => in_schema,
  "B0053" => kept_value,
  "B0061" => option_read,
  "B0062" => argument_kind,
  "B0069" => test_declaration,
  "B0071" => evaluator_name,
  "B0072" => argument_count,
  "B0073" => path_in_code,
  "B0079" => fields_given,
  "B0080" => stray_return,
  "B0081" => missing_arms,
  "B0082" => untyped,
  "B0083" => untested_point,
  "B0084" => untested_point,
  "B0085" => untested_program,
  "B0086" => untested_program,
  "B0087" => untested_program,
  "B0088" => asserted,
  "B0089" => always_true,
  "B0090" => untargeted,
  "B0091" => unexpected,
  "B0092" => unstaged,
  "B0093" => reads_no_code,
  "B0094" => unbuilt,
  "B0095" => optional_shapes,
  "B0096" => both_states,
  "B0097" => fake_unmet,
  "B0099" => undeclared,
  "B0100" => fn(file, d)
    [suggest("delete this waiver", [drop_lines(file, d)])]
  end,
  "B0102" => in_a_cell,
  "B0103" => note,
  "B0104" => undocumented
}

@doc """
written: what a rule's fixer answers for one finding, or what it raised, so a fixer that fails is named and never silent.

    written((_f, _d) -> [], {}, {}) #=> []
    written((_f, _d) -> raise(:lost, "no place"), {}, {}) #=> [{"raised" => "no place"}]
"""
def written(fixer, file, d)
  fixer(file, d)
rescue e
  [{"raised" => to_s(e.message)}]
end

@doc """
one_place: a fix whose insertions at one place are one edit, in the order they are written, so every applier writes the same text.

    one_place({"edits" => [edit(0, 0, "a"), edit(0, 0, "b"), edit(0, 0, "a")]})["edits"] #=> [{"from" => 0, "to" => 0, "new" => "ab"}]
"""
def one_place(fix)
  if fix["edits"].nil?
    fix
  else
    assoc(
      fix,
      "edits",
      reduce(
        fn(done, e)
          same = first(
            filter(
              fn(i)
                k = done[i]
                e["from"] == e["to"] and
                  k["from"] == e["from"] and
                  k["to"] == e["to"] and
                  k["in"] == e["in"]
              end,
              range(count(done))
            )
          )
          if same.nil?
            append(done, [e])
          else
            map(
              fn(i)
                if i == same
                  assoc(done[i], "new", "#{done[i]["new"]}#{e["new"]}")
                else
                  done[i]
                end
              end,
              range(count(done))
            )
          end
        end,
        [],
        distinct(fix["edits"])
      )
    )
  end
end

test "a qualifier two levels fit is written as either full path"
  text = unlines(["w::n"])
  message = "`w::n` could be `a::w::n` or `b::w::n`"
  facts = {
    **program(text, [sym_at("w::n")]),
    "found" => [finding(text, "B0009", message, "w::n")]
  }
  assert map((f) -> f["edits"][0]["new"], repairs(facts)) == %w[a::w::n b::w::n]
end

test "a use is added in its place among the others"
  text = unlines(["use(\"moji\")"])
  facts = program(
    text,
    [list_at("use(\"moji\")", [sym_at("use"), str_at("moji")])]
  )
  file = assoc(facts, "cs", chars(text))
  before = add_use(file, "jisho")
  after = add_use(file, "retsu")
  assert [before["from"], before["new"]] == [0, unlines(["use(\"jisho\")"])]
  assert [after["from"], after["new"]] == [12, unlines(["use(\"retsu\")"])]
end

@doc """
read_once: a file with what the fixers of many findings each ask of all of it, so a second finding costs nothing of the length of the file.

    read_once({"text" => "a\n", "cs" => ["a", "\n"], "forms" => []})["end"] #=> 1
"""
def read_once(file)
  reduce(
    (known, fact) -> assoc(known, fact[0], fact[1](known)),
    file,
    [
      ["nodes", every_node],
      ["titles", titles],
      ["end", end_of_text],
      ["spans", doc_spans],
      ["shown", shown]
    ]
  )
end

@doc """
repairs: the fixes of each finding, each naming the finding it answers by its place in the list.

    repairs({"text" => "a", "forms" => [], "found" => [{"code" => "B9999"}], "levels" => {}, "package" => false}) #=> []
"""
def repairs(facts)
  read = assoc(facts, "cs", chars(facts["text"]))
  found = facts["found"]
  named = {**read, "uses" => uses(read), "tops" => top_names(read)}
  file = if count(found) > 1
    read_once(named)
  else
    named
  end
  append(
    *cons(
      [],
      map(
        fn(i)
          fixer = get(FIXERS, found[i]["code"])
          if fixer.nil?
            []
          else
            map(
              (f) -> assoc(one_place(f), "n", i),
              written(fixer, file, found[i])
            )
          end
        end,
        range(count(found))
      )
    )
  )
end

@doc """
fixed_once: The text after the first repair of one finding, for the tests.
"""
def fixed_once(text, code, message, from, to)
  fixes = repairs(
    {
      "text" => text,
      "forms" => [],
      "levels" => {},
      "package" => nil,
      "found" => [
        {
          "code" => code,
          "message" => message,
          "help" => nil,
          "from" => from,
          "to" => to
        }
      ]
    }
  )
  edits = reverse(sort_keyed((e) -> e["from"], fixes[0]["edits"]))
  reduce(
    fn(s, e)
      "#{cut(chars(s), 0, e["from"])}#{e["new"]}#{cut(chars(s), e["to"], count(chars(s)))}"
    end,
    text,
    edits
  )
end

test "x.f(y) is the call f(x, y)"
  assert fixed_once("x.f(2)", "B0028", "`x.f(…)` reads two ways", 1, 4) ==
    "f(x, 2)"
  assert fixed_once("g(1)[0].f()", "B0028", "`x.f(…)` reads two ways", 7, 10) ==
    "f(g(1)[0])"
end

test "a file that does not parse is written so that it does"
  assert fixed_once("x = 'a'", "B0006", "unexpected character `'`", 4, 5) ==
    "x = \"a\""
  assert fixed_once(
    "x = {\"a\": 1}",
    "B0006",
    "expected `=>` in a map literal, found `:`",
    8,
    9
  ) == "x = {\"a\" => 1}"
  assert fixed_once(
    "f(a: 1)",
    "B0006",
    "a keyword entry in a call needs a `**` spread: pass a map, f({a: 1})",
    2,
    3
  ) == "f({a: 1})"
end

test "a line that means nothing in blue stops, and says what was written"
  assert fixed_once("x = 1 ~ 2", "B0006", "unexpected character `~`", 6, 7) ==
    "x = raise(:unwritten, \"write in blue: 1 ~ 2\")"
end

test "a finding with no fixer is answered with no fix"
  found = [
    {"code" => "B9999", "message" => "", "help" => nil, "from" => 0, "to" => 1}
  ]
  assert repairs(
    {
      "text" => unlines(["x"]),
      "forms" => [],
      "found" => found,
      "levels" => {},
      "package" => false
    }
  ) == []
end

@doc """
read_as: The repairs for one thing the reader says, for the tests.
"""
def read_as(text, code, message, help, at, more)
  facts = {
    "text" => text,
    "forms" => [],
    "levels" => {},
    "found" => [
      {
        "code" => code,
        "message" => message,
        "help" => help,
        "from" => at[0],
        "to" => at[1]
      }
    ]
  }
  first(repairs({**facts, **more}))
end

@doc """
said_in: The new texts that a repair writes.
"""
def said_in(fix)
  map((e) -> e["new"], fix["edits"])
end

test "a wrong kind of argument is converted, or left red with what to pass"
  message = (wants, is) -> "argument 1 of `f` takes #{wants}, and this is #{is}"
  got = fn(text, wants, is)
    said_in(
      read_as(
        text,
        "B0062",
        message(wants, is),
        nil,
        [0, count(chars(text))],
        {}
      )
    )
  end
  assert got("12", "a string", "a number") == ["to_s(12)"]
  assert got("\"12\"", "a number", "a string") == ["12"]
  assert got("\"x\"", "a map", "a string") ==
    ["raise(:unwritten, \"pass a map\")"]
end

test "a control no catalog names becomes the nearest one it does"
  catalogs = {"nist" => %w[ac au cm]}
  assert control_near("soc_cm_6", catalogs) == "nist_cm_6"
  assert control_near("nist", catalogs) == "nist_ac_1"
  assert control_near("nist_ac_6_1_2", catalogs) == "nist_ac_6_1"
end

test "a check row with no stage gets the one it runs at, in its own options or in new ones"
  call = fn(args)
    {
      "of" => append([{"k" => "sym", "v" => "check"}], args),
      "from" => 0,
      "to" => 0
    }
  end
  name = {"k" => "str", "v" => "g", "from" => 6, "to" => 9}
  message = "this file is the program of check(\"g\", …), whose row declares no `stage:`"
  staged = fn(text, tail)
    first(
      get(
        read_as(
          "x",
          "B0092",
          message,
          nil,
          [0, 1],
          {
            "project" => {
              "text" => text,
              "forms" => [call([name, {"k" => "str", **tail}])]
            }
          }
        ),
        "edits"
      )
    )
  end
  plain = staged("check(\"g\", \"g.b\")", {"from" => 11, "to" => 16})
  assert [plain["from"], plain["new"]] == [16, ", {stage: :ci}"]
  mapped = staged("check(\"g\", {kind: :unit})", {"from" => 11, "to" => 24})
  assert [mapped["from"], mapped["new"]] == [23, ", stage: :ci"]
  assert mapped["in"] == "project"
end

test "a fixer with no Bluefile to edit says so"
  fix = read_as(
    "x",
    "B0092",
    "this file is the program of check(\"g\", …)",
    nil,
    [0, 1],
    {}
  )
  assert contains?(fix["raised"], "no Bluefile")
end

@doc """
leaf_at: A single word of a made-up tree.
"""
def leaf_at(kind, word)
  {"src" => word, "k" => kind, "v" => word}
end

@doc """
sym_at: A name in a made-up tree.
"""
def sym_at(word)
  leaf_at("sym", word)
end

@doc """
str_at: A text in a made-up tree.
"""
def str_at(word)
  {"src" => "\"#{word}\"", "k" => "str", "v" => word}
end

@doc """
key_at: A keyword in a made-up tree.
"""
def key_at(word)
  leaf_at("key", word)
end

@doc """
made: A name in a made-up tree that the source does not show.
"""
def made(word)
  {"src" => nil, "k" => "sym", "v" => word}
end

@doc """
list_at: A form in a made-up tree.
"""
def list_at(src, kids)
  {"src" => src, "kids" => kids}
end

@doc """
placed: a shape of a program with each part's place in the text, found in order, as the check stage hands trees over.
"""
def placed(text, shape, at)
  from = if shape["src"].nil?
    at
  else
    text_index(text, shape["src"], at)
  end
  assert_found(from, shape)
  to = if shape["src"].nil?
    from
  else
    from + count(chars(shape["src"]))
  end
  if shape["kids"].nil?
    {"from" => from, "to" => to, "k" => shape["k"], "v" => shape["v"]}
  else
    done = reduce(
      fn(acc, kid)
        tree = placed(text, kid, acc[1])
        [append(acc[0], [tree]), tree["to"]]
      end,
      [[], from],
      shape["kids"]
    )
    {"from" => from, "to" => to, "of" => done[0]}
  end
end

@doc """
assert_found: Refuses a made-up tree that does not match its text.
"""
def assert_found(from, shape)
  if from < 0
    raise(:bad_shape, "`#{shape["src"]}` is not in the text")
  end
end

@doc """
program: A made-up file with each form at its place in the text.
"""
def program(text, shapes)
  done = reduce(
    fn(acc, shape)
      tree = placed(text, shape, acc[1])
      [append(acc[0], [tree]), tree["to"]]
    end,
    [[], 0],
    shapes
  )
  {"text" => text, "forms" => done[0], "levels" => {}, "version" => "0.3.0"}
end

@doc """
finding: A made-up finding for the tests.
"""
def finding(text, code, message, src)
  from = text_index(text, src, 0)
  {
    "code" => code,
    "message" => message,
    "help" => nil,
    "from" => from,
    "to" => from + count(chars(src))
  }
end

@doc """
applied: a text after the edits of a fix, each edit once, the last place first.
"""
def applied(text, edits)
  cs = chars(text)
  kept = distinct(filter((e) -> e["in"].nil?, edits))
  order = sort_keyed((i) -> kept[i]["from"] * 1000 + i, range(count(kept)))
  parts = reduce(
    fn(acc, i)
      e = kept[i]
      if e["from"] < acc[1]
        raise(:overlap, "two edits meet at #{e["from"]}")
      end
      ["#{acc[0]}#{cut(cs, acc[1], e["from"])}#{e["new"]}", e["to"]]
    end,
    ["", 0],
    order
  )
  "#{parts[0]}#{cut(cs, parts[1], count(cs))}"
end

@doc """
fixed: The text after the first repair of some findings, or an error when there is none.
"""
def fixed(facts, found)
  fixes = repairs({**facts, "found" => found})
  if empty?(fixes) or fixes[0]["raised"] != nil
    raise(:no_fix, "no fix: #{to_s(fixes)}")
  end
  applied(facts["text"], fixes[0]["edits"])
end

@doc """
value_def: A made-up definition of one value.
"""
def value_def(src, name)
  list_at(
    src,
    [made("define"), list_at("#{name}()", [sym_at(name)]), leaf_at("lit", "1")]
  )
end

@doc """
legacy_of: A made-up declaration of old names.
"""
def legacy_of(src, since, what)
  list_at(src, [sym_at("legacy_names"), str_at(since), what])
end

@doc """
pair_of: A made-up row with an old and a new name.
"""
def pair_of(old, new)
  list_at("[\"#{old}\", \"#{new}\"]", [made("list"), str_at(old), str_at(new)])
end

test "a prefixed definition loses its prefix in code and docs, and its old name stays a bridge"
  text = unlines(
    [
      "@doc \"\"\"",
      "kagi_x: one.",
      "",
      "    kagi_x #=> 1",
      "\"\"\"",
      "def kagi_x()",
      "  1",
      "end"
    ]
  )
  whole = trim(text)
  facts = {
    **program(
      text,
      [
        list_at(
          whole,
          [
            made("define"),
            list_at("kagi_x()", [sym_at("kagi_x")]),
            leaf_at("lit", "1")
          ]
        )
      ]
    ),
    "package" => "kagi"
  }
  message = "`kagi_x` spells its own bidama's name; the namespace already says it"
  after = fixed(facts, [finding(text, "B0013", message, "kagi_x()")])
  assert contains?(after, "def x()")
  assert contains?(after, "    x #=> 1")
  assert starts_with?(after, "legacy_names(\"0.3.0\", \"kagi\")")
  assert not contains?(after, "kagi_x")
end

test "a stripped name that is taken becomes own_, and its old name says where it went"
  text = unlines(["def kagi_x()", "  1", "end", "", "def x()", "  1", "end"])
  facts = {
    **program(
      text,
      [
        value_def(join_lines(["def kagi_x()", "  1", "end"]), "kagi_x"),
        value_def(join_lines(["def x()", "  1", "end"]), "x")
      ]
    ),
    "package" => "kagi"
  }
  message = "`kagi_x` spells its own bidama's name; the namespace already says it"
  after = fixed(facts, [finding(text, "B0013", message, "kagi_x")])
  assert contains?(after, "def own_x()")
  assert contains?(after, "[[\"kagi_x\", \"kagi::own_x\", \"\"]]")
end

test "a hand-made namespace loses its prefix on every definition, a builtin's name kept free"
  text = unlines(["def mg_a()", "  1", "end", "", "def mg_end()", "  1", "end"])
  facts = {
    **program(
      text,
      [
        value_def(join_lines(["def mg_a()", "  1", "end"]), "mg_a"),
        value_def(join_lines(["def mg_end()", "  1", "end"]), "mg_end")
      ]
    ),
    "package" => "mangled",
    "kept" => ["end"]
  }
  message = "bidama `mangled` prefixes its definitions with `mg_` (`mg_a`, …): a hand-made namespace"
  after = fixed(facts, [finding(text, "B0014", message, "mg_a")])
  assert contains?(after, "def a()") and contains?(after, "def own_end()")
  assert contains?(after, "legacy_names(\"0.3.0\", \"mg\")")
  assert contains?(after, "[\"mg_end\", \"mangled::own_end\", \"\"]")
end

test "each misuse of a prefix declaration has its repair"
  message = (m) -> [m]
  run = fn(line, prefix, since, said_of)
    text = unlines([line, "", "def hours()", "  1", "end"])
    facts = {
      **program(
        text,
        [
          legacy_of(line, since, str_at(prefix)),
          value_def(join_lines(["def hours()", "  1", "end"]), "hours")
        ]
      ),
      "package" => "lg"
    }
    fixed(facts, [finding(text, "B0022", first(message(said_of)), line)])
  end
  dated = "legacy_names(\"9.0.0\", \"lg\")"
  assert starts_with?(
    run(
      dated,
      "lg",
      "9.0.0",
      "`legacy_names` dates the rename from 9.0.0, and bidama `lg` is at 0.3.0"
    ),
    "legacy_names(\"0.3.0\", \"lg\")"
  )
  letters = "the legacy prefix is the letters before the `_`: `legacy_names(\"0.1.1\", \"lc\")`"
  assert starts_with?(
    run("legacy_names(\"0.1.0\", \"l_\")", "l_", "0.1.0", letters),
    "legacy_names(\"0.1.0\", \"l\")"
  )
  assert starts_with?(
    run("legacy_names(\"0.1.0\", \"a_b\")", "a_b", "0.1.0", letters),
    "legacy_names(\"0.1.0\", [[\"a_b_hours\", \"lg::hours\", \"\"]])"
  )
  assert starts_with?(
    run(
      "legacy_names(\"0.1.0\", \"lg\")",
      "lg",
      "0.1.0",
      "`legacy_names` declares a bidama's old names, and this file is not in a bidama"
    ),
    join_lines(["", "def hours"])
  )
end

test "a prefix that clashes with a definition becomes rows without the clash"
  line = "legacy_names(\"0.1.0\", \"p\")"
  text = unlines(
    [
      line,
      "",
      "def x()",
      "  1",
      "end",
      "",
      "def p_x()",
      "  1",
      "end",
      "",
      "def y()",
      "  1",
      "end"
    ]
  )
  facts = {
    **program(
      text,
      [
        legacy_of(line, "0.1.0", str_at("p")),
        value_def(join_lines(["def x()", "  1", "end"]), "x"),
        value_def(join_lines(["def p_x()", "  1", "end"]), "p_x"),
        value_def(join_lines(["def y()", "  1", "end"]), "y")
      ]
    ),
    "package" => "lg"
  }
  after = fixed(
    facts,
    [
      finding(
        text,
        "B0022",
        "`p_x` and `x` are both defined in `lg`, so `p_x` cannot also be a second name of `x`",
        line
      )
    ]
  )
  assert starts_with?(
    after,
    "legacy_names(\"0.1.0\", [[\"p_y\", \"lg::y\", \"\"]])"
  )
end

test "a second declaration joins the first"
  one = "legacy_names(\"0.1.0\", [[\"a\", \"retsu::b\"]])"
  two = "legacy_names(\"0.2.0\", [[\"c\", \"retsu::d\"]])"
  text = unlines([one, two])
  rows_at = fn(old, new)
    list_at("[[\"#{old}\", \"#{new}\"]]", [made("list"), pair_of(old, new)])
  end
  facts = {
    **program(
      text,
      [
        legacy_of(one, "0.1.0", rows_at("a", "retsu::b")),
        legacy_of(two, "0.2.0", rows_at("c", "retsu::d"))
      ]
    ),
    "package" => "lg"
  }
  after = fixed(
    facts,
    [finding(text, "B0022", "bidama `lg` declares its moved names twice", two)]
  )
  assert after ==
    unlines(
      ["legacy_names(\"0.1.0\", [[\"a\", \"retsu::b\"], [\"c\", \"retsu::d\"]])"]
    )
end

test "each moved name that means nothing has its repair"
  run = fn(old, new, levels, said_of)
    line = "legacy_names(\"0.1.0\", [[\"#{old}\", \"#{new}\"]])"
    text = unlines(
      ["use(\"retsu\")", "", line, "", "def hours()", "  1", "end"]
    )
    facts = {
      **program(
        text,
        [
          list_at("use(\"retsu\")", [sym_at("use"), str_at("retsu")]),
          legacy_of(
            line,
            "0.1.0",
            list_at(
              "[[\"#{old}\", \"#{new}\"]]",
              [made("list"), pair_of(old, new)]
            )
          ),
          value_def(join_lines(["def hours()", "  1", "end"]), "hours")
        ]
      ),
      "package" => "lg",
      "levels" => levels
    }
    fixed(facts, [finding(text, "B0022", said_of, line)])
  end
  retired = "[[\"h\", \"lg::hours\", \"\"]]"
  assert contains?(
    run(
      "h",
      "hours",
      {},
      "`h` moved to `hours`: write the new home `bidama::name`"
    ),
    retired
  )
  assert contains?(
    run(
      "h",
      "lg::hours",
      {},
      "`h` moved within `lg` is a rename: declare the prefix, or rename its callers"
    ),
    retired
  )
  assert contains?(
    run(
      "h",
      "retsu::firs",
      {"retsu" => %w[first rest]},
      "`h` moved to `retsu::firs`, and bidama `retsu` defines no `firs`"
    ),
    "[[\"h\", \"retsu::first\"]]"
  )
  assert contains?(
    run(
      "h",
      "jisho::merge",
      {"jisho" => ["merge"]},
      "`h` moved to bidama `jisho`, which is not loaded: `lg`'s Bluefile must need it"
    ),
    "use(\"jisho\")"
  )
  assert not contains?(
    run(
      "hours",
      "retsu::first",
      {},
      "`hours` is still defined in `lg`, so it cannot also have moved to `retsu::first`"
    ),
    "legacy_names"
  )
end

test "a flat-era name that means nothing is left out"
  line = "legacy_names(\"0.1.0\", %i[a zz])"
  text = unlines([line])
  facts = {
    **program(
      text,
      [
        legacy_of(
          line,
          "0.1.0",
          list_at("%i[a zz]", [made("list"), key_at("a"), key_at("zz")])
        )
      ]
    ),
    "package" => "lg"
  }
  after = fixed(
    facts,
    [
      finding(
        text,
        "B0022",
        "bidama `lg` defines no `zz`, so no caller ever reached it bare",
        "zz"
      )
    ]
  )
  assert after == unlines(["legacy_names(\"0.1.0\", [:a])"])
end

test "a list that mirrors an enum becomes its labels, and stays a list where it is read as one"
  mirror = fn(more, reads)
    text = unlines(append(["TONES = %i[WARM COOL]"], more))
    items_at = [made("list"), key_at("WARM"), key_at("COOL")]
    facts = program(
      text,
      append(
        [
          list_at(
            "TONES = %i[WARM COOL]",
            [
              made("define"),
              sym_at("TONES"),
              list_at("%i[WARM COOL]", items_at)
            ]
          )
        ],
        reads
      )
    )
    fixed(
      facts,
      [
        finding(
          text,
          "B0051",
          "this list mirrors enum `Tone` of the schema",
          "%i[WARM COOL]"
        )
      ]
    )
  end
  labels = "gamen::labels(:Tone, {WARM: \"Warm\", COOL: \"Cool\"})"
  alone = mirror([], [])
  assert contains?(alone, unlines(["TONES = #{labels}"]))
  assert starts_with?(alone, "use(\"gamen\")")
  read = mirror(
    ["count(TONES)"],
    [list_at("count(TONES)", [sym_at("count"), sym_at("TONES")])]
  )
  assert contains?(read, "map_entries(#{labels}[:entries])")
end

test "operation text becomes a fragment and a composition, and what a fragment cannot spell is red"
  assert field_items(graph_words("id me { name } ...card")) ==
    [":id", "{me: [:name]}", "\"...card\""]
  red = field_items(graph_words("user(id: $id) { id } a: b on"))
  assert count(red) == 3
  assert starts_with?(red[0], "raise(:unwritten") and
    contains?(red[0], "$id") and
    starts_with?(red[1], "raise(:unwritten")
  written = "\"query MyCards { me { id } }\""
  text = unlines(["me = #{written}"])
  facts = program(
    text,
    [
      list_at(
        "me = #{written}",
        [made("define"), sym_at("me"), str_at("query MyCards { me { id } }")]
      )
    ]
  )
  after = fixed(
    facts,
    [
      finding(
        text,
        "B0052",
        "a view writes GraphQL `query` text; its operation is composed from fragments",
        written
      )
    ]
  )
  assert after ==
    unlines(
      [
        "use(\"toriyose/danpen\")",
        "",
        "my_cards_fragment = toriyose::danpen::fragment(:my_cards, {on: \"Query\", fields: [{me: [:id]}]})",
        "",
        "me = toriyose::danpen::compose(my_cards_fragment, [])"
      ]
    )
end

test "a definition and a bidama with no doc get one that is red until it is written"
  text = unlines(["def kagi(n)", "  n", "end"])
  shape = list_at(
    trim(text),
    [
      made("define"),
      list_at("kagi(n)", [sym_at("kagi"), sym_at("n")]),
      sym_at("n")
    ]
  )
  facts = {**program(text, [shape]), "package" => "kagi"}
  own = fixed(
    facts,
    [finding(text, "B0056", "`kagi` is public and has no `@doc`", "kagi")]
  )
  assert starts_with?(
    own,
    join_lines(
      [
        "@doc \"\"\"",
        "kagi: not written yet.",
        "",
        "    kagi(nil) #=> raise(:unwritten, "
      ]
    )
  )
  whole = fixed(
    facts,
    [
      {
        **finding(text, "B0058", "the bidama has no `@moduledoc`", "def"),
        "to" => 0
      }
    ]
  )
  assert starts_with?(
    whole,
    join_lines(["@moduledoc \"\"\"", "kagi: not written yet."])
  )
  assert contains?(whole, "raise(:unwritten")
end

test "a doc is given its name, an example or an honest mark, and keeps the example it has"
  run = fn(lines, code, message, src)
    text = unlines(
      append(cons("@doc \"\"\"", lines), ["\"\"\"", "def kagi()", "  1", "end"])
    )
    facts = {
      **program(text, [value_def(trim(text), "kagi")]),
      "package" => "kagi"
    }
    d = finding(text, code, message, src)
    named = if code == "B0057"
      at = text_index(text, "def kagi", 0) + 4
      {**d, "from" => at, "to" => at + 4}
    else
      d
    end
    fixed(facts, [named])
  end
  block = (lines) -> trim(unlines(append(cons("\"\"\"", lines), ["\"\"\""])))
  assert starts_with?(
    run(
      ["It is one."],
      "B0056",
      "`kagi`'s `@doc` does not start with its name",
      block(["It is one."])
    ),
    unlines(["@doc \"\"\"", "kagi: It is one."])
  )
  example = run(
    ["kagi is one."],
    "B0057",
    "`kagi`'s `@doc` has no example",
    "kagi"
  )
  assert starts_with?(
    example,
    join_lines(
      ["@doc \"\"\"", "kagi is one.", "", "    kagi #=> raise(:unwritten, "]
    )
  )
  todo = ["kagi: TODO", "", "    kagi #=> 1"]
  marked = run(
    todo,
    "B0059",
    "`kagi`'s `@doc` is empty or a placeholder",
    block(todo)
  )
  assert starts_with?(
    marked,
    unlines(["@doc \"\"\"", "kagi: not written yet.", "", "    kagi #=> 1"])
  )
  assert contains?(marked, "    kagi #=> raise(:unwritten")
end

test "a raw read of the environment becomes a knob read through settei, its name kept"
  run = fn(call, kids)
    text = unlines(["def kagi()", "  #{call}", "end"])
    facts = {
      **program(
        text,
        [
          list_at(
            trim(text),
            [
              made("define"),
              list_at("kagi()", [sym_at("kagi")]),
              list_at(call, kids)
            ]
          )
        ]
      ),
      "package" => "kagi"
    }
    name = kids[1]["src"]
    fixed(
      facts,
      [
        finding(
          text,
          "B0098",
          "`kagi` reads #{name} with `getenv`, outside a settei core model",
          name
        )
      ]
    )
  end
  port = run(
    "getenv(\"KAGI_PORT\", \"80\")",
    [sym_at("getenv"), str_at("KAGI_PORT"), str_at("80")]
  )
  assert starts_with?(port, "use(\"settei\")")
  assert contains?(port, "settings = {port: settei::knob(\"80\", ")
  assert contains?(port, "settei::defaults_of(settings) #=> {port: \"80\"}")
  assert contains?(port, "  settei::settled(\"kagi\", settings)[:port]")
  home = run("getenv(\"HOME\")", [sym_at("getenv"), str_at("HOME")])
  assert contains?(home, "{\"KAGI_HOME\" => \"HOME\"}")
  assert contains?(home, "settei::knob(nil, {type: :text, ")
  key = run(
    "env_required(\"KAGI_KEY\")",
    [sym_at("env_required"), str_at("KAGI_KEY")]
  )
  assert contains?(key, "required: true") and contains?(key, "{mode: :enforce}")
end

test "a lock that lags is relocked, and a need nothing uses leaves the Bluefile"
  late = read_as(
    "x",
    "B0019",
    "bidama `kagi` uses `retsu`, and its Bluefile.lock does not record it",
    nil,
    [0, 1],
    {}
  )
  assert late["sure"] and late["relock"] and late["edits"] == []
  row_text = "needs(\"retsu\", \"^0.1\")"
  manifest = unlines(["package(\"kagi\", \"0.1.0\")", row_text])
  unused = read_as(
    "x",
    "B0019",
    "bidama `kagi`'s Bluefile.lock needs `retsu`, and no file of it uses `retsu`",
    nil,
    [0, 1],
    {
      "bluefile" => program(
        manifest,
        [list_at(row_text, [sym_at("needs"), str_at("retsu"), str_at("^0.1")])]
      )
    }
  )
  e = unused["edits"][0]
  assert unused["relock"] and e["in"] == "package" and e["new"] == ""
  assert trim(cut(chars(manifest), e["from"], e["to"])) == row_text
end

test "a need of a bidama that moved takes the name and the range of the one it is in now"
  row_text = "needs(\"kb\", \"^0.1\")"
  manifest = program(
    row_text,
    [list_at(row_text, [sym_at("needs"), str_at("kb"), str_at("^0.1")])]
  )
  moved = read_as(
    "x",
    "B0074",
    "bidama `user`'s Bluefile needs `kb`, which moved into bidama `kroot` as `kroot::kb` in 0.2.0",
    nil,
    [0, 1],
    {
      "bluefile" => manifest,
      "moved" => {"kb" => {"now" => "kroot", "range" => "^0.2.0"}}
    }
  )
  e = moved["edits"][0]
  assert moved["relock"] and e["in"] == "package"
  assert e["new"] == "\"kroot\", \"^0.2.0\""
end

test "a service with no access declares the network and what its code reaches"
  row_text = "service(\"web\", {port: 80})"
  message = "this file is the program of service(\"web\", …), whose row declares no `access`"
  manifest = program(
    row_text,
    [
      list_at(
        row_text,
        [
          sym_at("service"),
          str_at("web"),
          list_at(
            "{port: 80}",
            [made("hash-map"), key_at("port"), leaf_at("lit", "80")]
          )
        ]
      )
    ]
  )
  fix = fn(more)
    read_as("x", "B0099", message, nil, [0, 1], {"project" => manifest, **more})
  end
  done = fix({"effects" => ["clock"]})
  assert not done["sure"]
  assert done["edits"][0]["new"] == ", access: {effects: %i[network clock]}"
  assert contains?(fix({})["raised"], "is not known")
end
