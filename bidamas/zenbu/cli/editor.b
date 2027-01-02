@moduledoc """
editor: what the language server answers about a page while a person writes it, decided in blue. The server hands over the lines or the trees with their places, and turns the answer into the editor's own terms. A page here may be half written, so nothing in it has to parse unless a word says so. Lines and places count from 0.

    stepped(["def f(x)", "  x", "  end"], 2) #=> 0
"""

use("retsu", %i[drop_while enumerate first last rest take_while])

@doc """
CLOSING: The words and marks that close what was opened.
"""
CLOSING = ["end", ")", "]", "}"]

@doc """
CARRIES: The words that show a line goes on to the next one.
"""
CARRIES = %w[and or not + - * / == != < > <= >= = |> rescue]

@doc """
MIDDLE: The words that close one part of a form and open the next.
"""
MIDDLE = %w[else elsif when rescue ensure]

@doc """
FORMS: The forms an editor can offer, with what each one is for.
"""
FORMS = [
  {
    "label" => "def",
    "says" => "a function",
    "text" => join_lines(["def ${1:name}(${2:x})", "  $0", "end"])
  },
  {
    "label" => "record",
    "says" => "a shape with named fields",
    "text" => "record ${1:name}(${2:field}: ${3:Str})$0"
  },
  {
    "label" => "test",
    "says" => "a promise that is checked",
    "text" => join_lines(
      ["test \"${1:what it promises}\"", "  assert ${2:TESTED} == $0", "end"]
    )
  },
  {
    "label" => "use",
    "says" => "words from a bidama",
    "text" => "use(\"${1:bidama}\", [:${2:word}])$0"
  }
]

@doc """
depth: how many blanks a line starts with.

    depth("  x") #=> 2
"""
def depth(line)
  if starts_with?(line, " ")
    said = trim(line)
    if said == ""
      count(chars(line))
    else
      text_index(line, first(split(said, " ")), 0)
    end
  else
    0
  end
end

@doc """
leads?: whether a line starts with one of these words, as a word of its own.

    leads?("  end)", ["end"]) #=> true
    leads?("ending", ["end"]) #=> false
"""
def leads?(line, words)
  said = trim(line)
  any?((w) -> starts_with?(said, w) and stands_alone?(said, w), words)
end

@doc """
stands_alone?: Whether a text begins with this word and not with a longer one.
"""
def stands_alone?(said, word)
  size = count(chars(word))
  cs = take(size + 1, chars(said))
  not word_part?(word) or size == count(cs) or not word_part?(cs[size])
end

@doc """
word_part?: whether a text ends in what a name is made of.

    word_part?("end") #=> true
    word_part?(")") #=> false
"""
def word_part?(text)
  contains?(
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_?!",
    last(chars(text))
  )
end

@doc """
stepped: how far in the `end` on a line belongs, or nil when it is right already or the lines above do not say.

    stepped(["def f(x)", "  if x", "    1", "    end"], 3) #=> 2
    stepped(["def f(x)", "  x", "end"], 2) #=> nil
"""
def stepped(lines, at)
  above = filter((l) -> trim(l) != "", form_above(lines, at - 1, []))
  if trim(lines[at]) == "end" and not empty?(above)
    here = depth(lines[at])
    before = depth(last(above))
    wanted = if here > before
      before
    else
      opener(above)
    end
    if wanted != here
      wanted
    end
  end
end

@doc """
opener: how far in the line stands that the last of these lines is the body of, or nil.

    opener(["def f(x)", "  y = x", "  y or", "    x"]) #=> 0
    opener(["def f(x)"]) #=> nil
"""
def opener(lines)
  level = depth(last(lines))
  outer = filter((i) -> depth(lines[i]) < level, range(count(lines)))
  if not empty?(outer)
    at = last(outer)
    line = lines[at]
    if carries?(line) and depth(lines[at + 1]) == level
      opener(take(at + 1, lines))
    else
      depth(line)
    end
  end
end

@doc """
form_above: the lines from the start of the form a line is in, down to that line.

    form_above(["a = 1", "def f(x)", "  x"], 2, []) #=> ["def f(x)", "  x"]
"""
def form_above(lines, at, below)
  if at < 0
    below
  elsif trim(lines[at]) != "" and depth(lines[at]) == 0
    cons(lines[at], below)
  else
    form_above(lines, at - 1, cons(lines[at], below))
  end
end

@doc """
carries?: whether a line goes on in the next one, so that what is below it is not its body.

    carries?("  a and") #=> true
    carries?("  if a") #=> false
"""
def carries?(line)
  words = split(trim(line), " ")
  count(words) > 1 and member?(last(words), CARRIES)
end

@doc """
folds: the runs of lines a reader can close: a document text, and every form and list that ends on a line of its own. The one that ends last comes first.

    folds(["def f(x)", "  x", "end"]) #=> [{"from" => 0, "kind" => "code", "to" => 2}]
"""
def folds(lines)
  done = reduce(
    (at, e) -> folded(at, first(e), e[1]),
    {doc: nil, open: [], found: []},
    enumerate(lines)
  )
  done[:found]
end

@doc """
refolded: the folds of a page after one change, read again only in the forms the change touches. `was` is the folds before it, `lines` the page after it, `from` the first line that differs, and `gone` and `came` how many lines left and how many stand there now.

    refolded([{"from" => 0, "kind" => "code", "to" => 1}], ["", "f(", ")"], 0, 0, 1) #=> [{"from" => 1, "kind" => "code", "to" => 2}]
"""
def refolded(was, lines, from, gone, came)
  moved = came - gone
  start = quiet_above(was, lines, from - 1)
  stop = quiet_below(was, lines, from + came, moved)
  part = take(stop - start, drop(start, lines))
  if count(filter(odd_quotes?, part)) % 2 == 1
    folds(lines)
  else
    append(
      shifted(filter((f) -> f["from"] + moved >= stop, was), moved),
      shifted(folds(part), start),
      filter((f) -> f["to"] < start, was)
    )
  end
end

@doc """
shifted: folds that stand further down by a number of lines.

    shifted([{"from" => 0, "kind" => "code", "to" => 1}], 2) #=> [{"from" => 2, "kind" => "code", "to" => 3}]
"""
def shifted(found, by)
  map((f) -> {**f, "from" => f["from"] + by, "to" => f["to"] + by}, found)
end

@doc """
starts?: whether a new form starts on a line, so that nothing above it is still open.

    starts?("def f(x)") #=> true
    starts?("end") #=> false
"""
def starts?(line)
  trim(line) != "" and
    depth(line) == 0 and
    not leads?(line, append(CLOSING, MIDDLE))
end

@doc """
quiet_above: The nearest line above where a definition starts, outside any description.
"""
def quiet_above(was, lines, at)
  if at <= 0
    0
  elsif starts?(lines[at]) and not in_doc?(was, at)
    at
  else
    quiet_above(was, lines, at - 1)
  end
end

@doc """
quiet_below: The nearest line below where a definition starts, outside any description.
"""
def quiet_below(was, lines, at, moved)
  if at >= count(lines)
    count(lines)
  elsif starts?(lines[at]) and not in_doc?(was, at - moved)
    at
  else
    quiet_below(was, lines, at + 1, moved)
  end
end

@doc """
in_doc?: Whether a line lies inside a description.
"""
def in_doc?(was, at)
  any?((f) -> f["kind"] == "doc" and f["from"] < at and at <= f["to"], was)
end

@doc """
odd_quotes?: Whether a line opens or closes a description without doing both.
"""
def odd_quotes?(line)
  count(split(line, "\"\"\"")) % 2 == 0
end

@doc """
folded: What can be folded so far, after one more line.
"""
def folded(at, n, line)
  quotes = contains?(line, "\"\"\"")
  if at[:doc] != nil
    if quotes
      found(assoc(at, :doc, nil), at[:doc], n, "doc")
    else
      at
    end
  elsif odd_quotes?(line)
    here = depth(line)
    open = drop_while((o) -> o[:depth] >= here, at[:open])
    {**at, doc: n, open:}
  elsif trim(line) == "" or leads?(line, MIDDLE)
    at
  else
    here = depth(line)
    open = drop_while((o) -> o[:depth] > here, at[:open])
    top = first(open)
    level = top != nil and top[:depth] == here
    if level and leads?(line, CLOSING)
      kept = if leads?(line, ["end"])
        rest(open)
      else
        open
      end
      found(assoc(at, :open, kept), top[:line], n, "code")
    else
      under = if level
        rest(open)
      else
        open
      end
      assoc(at, :open, cons({depth: here, line: n}, under))
    end
  end
end

@doc """
found: Adds one piece that can be folded.
"""
def found(at, from, to, kind)
  assoc(
    at,
    :found,
    cons({"from" => from, "kind" => kind, "to" => to}, at[:found])
  )
end

@doc """
grown: the places around a cursor, from the smallest to the whole form, each larger than the one before.

    grown([{"from" => 0, "of" => [{"from" => 2, "to" => 4}], "to" => 9}], 3) #=> [[2, 4], [0, 9]]
"""
def grown(forms, at)
  around = narrowest(filter((f) -> f["from"] <= at and at <= f["to"], forms))
  if around.nil?
    []
  else
    here = [around["from"], around["to"]]
    inside = grown(around["of"] or [], at)
    if last(inside) == here
      inside
    else
      append(inside, [here])
    end
  end
end

@doc """
narrowest: The smallest of the forms, or nil.
"""
def narrowest(forms)
  size = (f) -> f["to"] - f["from"]
  reduce(
    fn(best, f)
      if best.nil? or size(f) < size(best)
        f
      else
        best
      end
    end,
    nil,
    forms
  )
end

@doc """
offered: the forms that can be started where a line begins, each to be filled in step by step. A test asks about the function above it. Nothing is offered inside a form.

    map((f) -> f["label"], offered(["rec"], 0)) #=> ["record"]
    offered(["def f(x)", "  tes"], 1) #=> []
"""
def offered(lines, at)
  line = lines[at]
  if depth(line) == 0 or line == ""
    map(
      (f) -> assoc(f, "text", replace(f["text"], "TESTED", tested(lines, at))),
      filter((f) -> starts_with?(f["label"], line), FORMS)
    )
  else
    []
  end
end

@doc """
tested: the call a new test starts from: the nearest function above a line, or a name to fill in.

    tested(["def twice(n: Int) -> Int", "  n * 2", "end", ""], 3) #=> "twice(n)"
"""
def tested(lines, at)
  above = filter((l) -> starts_with?(l, "def "), take(at, lines))
  if empty?(above)
    "name(x)"
  else
    parts = split(replace(last(above), "def ", ""), "(")
    names = map(
      (p) -> trim(first(split(p, ":"))),
      split(first(split(join(rest(parts), "("), ")")), ",")
    )
    "#{trim(first(parts))}(#{join(names, ", ")})"
  end
end

@doc """
filled: a call with each argument a step to fill in. An argument that can be left out is left out.

    filled("split", ["s", "sep"]) #=> "split(${1:s}, ${2:sep})"
    filled("say", ["text", "level?"]) #=> "say(${1:text})"
    filled("now", []) #=> "now()$0"
"""
def filled(name, parameters)
  asked = filter(
    (p) -> not (contains?(p, "?") or contains?(p, "=") or starts_with?(p, "*")),
    parameters
  )
  if empty?(asked)
    "#{name}()$0"
  else
    steps = map(
      (i) -> "${#{i + 1}:#{trim(first(split(asked[i], ":")))}}",
      range(count(asked))
    )
    "#{name}(#{join(steps, ", ")})"
  end
end

@doc """
menu: what a menu shows beyond the words in reach, at a column of the last of these lines. After a dot only the fields of the value before it, else nil; the forms that can start here; and for each word its call to fill in, or nil where a call would be wrong. A word is `[name, parameters]`, or nil for one that is no function; a record `[name, fields]`.

    menu({"column" => 5, "lines" => ["  now"], "words" => [["now", []]]})["calls"] #=> ["now()$0"]
"""
def menu(ask)
  lines = ask["lines"]
  line = last(lines)
  column = ask["column"]
  before = join(take(column, chars(line)), "")
  name = trailing(before)
  left = drop_last(before, count(chars(name)))
  after = join(drop(column, chars(line)), "")
  quoted = count(split(before, "\"")) % 2 == 0
  words = ask["words"] or []
  shown = if ends_with?(left, ".") and not ends_with?(left, "..")
    receiver = trailing(drop_last(left, 1))
    fields(receiver, name, lines, ask["records"] or [])
  end
  calls = if quoted or not callable?(left, after)
    map((_) -> nil, words)
  else
    map((w) -> w and filled(w[0], w[1]), words)
  end
  forms = if quoted or after != ""
    []
  else
    offered(lines, count(lines) - 1)
  end
  {"calls" => calls, "fields" => shown, "forms" => forms}
end

@doc """
drop_last: A text without its last characters.
"""
def drop_last(text, n)
  cs = chars(text)
  join(take(count(cs) - n, cs), "")
end

@doc """
trailing: the name a text ends in, empty when it ends in something else.

    trailing("f(x.wor") #=> "wor"
    trailing("f(") #=> ""
"""
def trailing(text)
  join(reverse(take_while(word_part?, reverse(chars(text)))), "")
end

@doc """
callable?: whether a name between these two texts can be a call: not one that is being defined, imported or already called.

    callable?("  x = ", "") #=> true
    callable?("def ", "") #=> false
    callable?("use(\"retsu\", [:", "") #=> false
"""
def callable?(left, after)
  not (
    starts_with?(after, "(") or
    member?(trim(left), %w[def record union]) or
    ends_with?(left, ":") and not ends_with?(left, "::") or
    starts_with?(trim(left), "use(")
  )
end

@doc """
fields: the fields of a name that begin with what is typed, when the lines above say which record it holds.

    fields("t", "co", ["def f(t: tally)"], [["tally", ["word: Str", "count: Int"]]]) #=> [{"label" => "count", "says" => "count: Int"}]
    fields("t", "", ["def f(t)"], [["tally", ["word: Str"]]]) #=> []
"""
def fields(name, typed, lines, records)
  shape = shape_of(name, form_above(lines, count(lines) - 1, []))
  held = filter((r) -> r[0] == shape, records)
  if empty?(held)
    []
  else
    rows = map(
      (f) -> {"label" => trim(first(split(f, ":"))), "says" => f},
      held[0][1]
    )
    filter((r) -> starts_with?(r["label"], typed), rows)
  end
end

@doc """
shape_of: the record a name holds, from the nearest line that writes its type or makes it, or nil.

    shape_of("t", ["def f(t: tally)", "  1"]) #=> "tally"
    shape_of("t", ["  t = kueri::tally(1)"]) #=> "tally"
    shape_of("t", ["  start: tally"]) #=> nil
"""
def shape_of(name, lines)
  last(filter((s) -> s != nil, map((l) -> shape_in(name, l), lines)))
end

@doc """
shape_in: The type that a line gives a name, or nil.
"""
def shape_in(name, line)
  typed = after_name("#{name}: ", line)
  made = after_name("#{name} = ", line)
  shape = if typed != nil
    leading(typed)
  elsif made != nil and starts_with?(made, "#{leading(made)}(")
    leading(made)
  end
  if shape != nil and shape != ""
    last(split(shape, "::"))
  end
end

@doc """
after_name: What follows a mark in a line, when the mark stands at the start of a word.
"""
def after_name(mark, line)
  parts = split(line, mark)
  left = first(parts)
  if count(parts) > 1 and (left == "" or not word_part?(left))
    join(rest(parts), mark)
  end
end

@doc """
leading: The name at the start of a text.
"""
def leading(text)
  join(
    take_while((c) -> c == ":" or c != "?" and word_part?(c), chars(text)),
    ""
  )
end

test "a menu fills a call, and leaves a name alone where a call would be wrong"
  words = [["split", %w[s sep]]]
  at = fn(line, column)
    ask = {"column" => column, "lines" => [line], "words" => words}
    first(menu(ask)["calls"])
  end
  assert at("  spli", 6) == "split(${1:s}, ${2:sep})"
  assert at("  moji::spli", 12) == "split(${1:s}, ${2:sep})"
  assert at("  spli(x)", 6).nil?
  assert at("def spli", 8).nil?
  assert at("use(\"moji\", [:spli", 18).nil?
  assert at("  say(\"spli", 11).nil?
  assert menu({"column" => 0, "lines" => [""], "words" => [nil]})["calls"] ==
    [nil]
end

test "after a dot the menu has the fields and only them, and nothing where the shape is not said"
  records = [["tally", ["word: Str", "count: Int"]]]
  at = fn(head, line)
    ask = {
      "column" => count(chars(line)),
      "lines" => [head, line],
      "records" => records
    }
    shown = menu(ask)["fields"]
    if shown != nil
      map((f) -> f["label"], shown)
    end
  end
  assert at("def f(t: tally)", "  t.") == %w[word count]
  assert at("def f(t: tally)", "  g(t.co") == ["count"]
  assert at("def f(t)", "  t.") == []
  assert at("def f(part: tally)", "  t.") == []
  assert at("def f(t: tally)", "  t").nil?
  assert at("def f(t: tally)", "  1..").nil?
end

test "an end steps back over what is already closed, and stays where nothing says better"
  page = ["def f(x)", "  if x", "    1", "  end", "  end"]
  assert stepped(page, 4) == 0
  assert stepped(["def f(x)", "  end"], 1) == 0
  assert stepped(["  append"], 0).nil?
  assert stepped(["end"], 0).nil?
  assert stepped(["def f(x)", "  append"], 1).nil?
end

test "a line that carries on to the next one opens nothing"
  page = ["def f(x)", "  x > 1 and", "    x < 5", "end"]
  assert stepped(page, 3).nil?
  assert stepped(["def f(x)", "  x > 1 and", "    x < 5", "    end"], 3) == 0
  assert stepped(["def f()", "  g() ==", "    []", "end"], 3).nil?
  after = ["def f(x)", "  y = x", "  y > 1 or", "    y < 5", "end"]
  assert stepped(after, 4).nil?
  head = ["def f(x)", "  if x > 1 and", "      x < 5", "    x", "  end"]
  assert stepped(head, 4).nil?
  saved = ["def f(x)", "  g(", "    x", "  ) rescue", "    nil", "end"]
  assert stepped(saved, 5).nil?
end

test "a head written over many lines folds with its form"
  page = ["def f(x)", "  if g(", "    x", "  )", "    1", "  end", "end"]
  assert map((f) -> [f["from"], f["to"]], folds(page)) ==
    [[0, 6], [1, 5], [1, 3]]
end

test "a document folds, a list folds, and the middle of a form does not end it"
  doc = ["@doc \"\"\"", "Twice.", "  end", "\"\"\"", "def f(x)", "  x", "end"]
  assert map((f) -> [f["from"], f["to"], f["kind"]], folds(doc)) ==
    [[4, 6, "code"], [0, 3, "doc"]]
  page = ["f = if x", "  1", "else", "  g(", "    2", "  )", "end"]
  assert map((f) -> [f["from"], f["to"]], folds(page)) == [[0, 6], [3, 5]]
  assert folds(["a = 1", "b = 2", "", "endless = 3"]) == []
  assert folds(["say(\"\"\"a\"\"\")"]) == []
end

test "a document ends the form above it, so a stray end below folds with nothing"
  page = ["def f(x)", "  x", "@doc \"\"\"", "Two.", "\"\"\"", "  y", "end"]
  assert map((f) -> [f["from"], f["to"]], folds(page)) == [[2, 4]]
end

test "a change is read again in its own form, and gives what the whole page would"
  page = [
    "@doc \"\"\"",
    "One.",
    "def in_a_text",
    "\"\"\"",
    "def a(x)",
    "  x",
    "end",
    "",
    "def b(x)",
    "  g(",
    "    x",
    "  )",
    "end",
    "c = 1"
  ]
  changed = fn(from, gone, new)
    after = append(take(from, page), new, drop(from + gone, page))
    got = refolded(folds(page), after, from, gone, count(new))
    assert got == folds(after)
    got
  end
  map(
    fn(at)
      changed(at, 0, ["  y"])
      changed(at, 0, ["def new(x)", "  x", "end"])
      changed(at, 0, ["\"\"\""])
      changed(at, 0, ["end"])
      changed(at, 1, [])
      changed(at, 1, ["  g(", "  )"])
    end,
    range(count(page))
  )
  assert changed(0, count(page), []) == []
end

test "a selection grows once for each larger thing, and is empty between forms"
  same = {"from" => 2, "to" => 4}
  forms = [{"from" => 0, "of" => [{**same, "of" => [same]}], "to" => 9}]
  assert grown(forms, 3) == [[2, 4], [0, 9]]
  assert grown(forms, 7) == [[0, 9]]
  whole = {"from" => 0, "to" => 9}
  assert grown([{**whole, "of" => [whole, same]}], 3) == [[2, 4], [0, 9]]
  assert grown(forms, 12) == []
end

test "a test starts from the function above it, and from a name where there is none"
  page = ["def twice(n)", "  n * 2", "end", "", "tes"]
  assert contains?(offered(page, 4)[0]["text"], "assert ${2:twice(n)} == $0")
  assert count(offered([""], 0)) == count(FORMS)
  assert tested([""], 0) == "name(x)"
  assert tested(["def now"], 1) == "now()"
end
