@moduledoc """
repair: the fixes of blue's own rules, written in blue. The check stage hands it one file's text, its trees with their places, and each finding that carries no fix; `repairs` answers the edits that put each right. A fix is `sure` only when the program means what it meant; any other is a suggestion that `blue check --fix` never applies. A test it writes is red until a person says what the code answers.

    repairs({"text" => "", "forms" => [], "found" => [], "levels" => {}, "package" => false}) #=> []
"""

use("moji", [:text_of])
use("retsu", %i[first last rest zip])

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

def every_node(file)
  append(*cons([], map(nodes, file["forms"])))
end

def holds?(tree, d)
  tree["from"] <= d["from"] and d["to"] <= tree["to"]
end

@doc """
form_of: the top-level form a finding is in, or nil.

    form_of({"forms" => []}, {"from" => 0, "to" => 1}) #=> nil
"""
def form_of(file, d)
  first(filter((f) -> holds?(f, d), file["forms"]))
end

@doc """
node_at: the outermost tree that stands exactly where a finding does, or nil.

    node_at({"forms" => []}, {"from" => 0, "to" => 1}) #=> nil
"""
def node_at(file, d)
  first(
    filter(
      (n) -> n["from"] == d["from"] and n["to"] == d["to"],
      every_node(file)
    )
  )
end

def source(file, tree)
  cut(file["cs"], tree["from"], tree["to"])
end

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
  cs = file["cs"]
  said_at = filter((i) -> trim(cs[i]) != "", range(count(cs)))
  if empty?(said_at)
    0
  else
    last(said_at) + 1
  end
end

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

def titles(file)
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

def uses(file)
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
add_use: where a file brings in one more bidama, and the line that does it.
"""
def add_use(file, name)
  line = unlines(["use(\"#{name}\")"])
  after = first(filter((u) -> compare(name, u["of"][1]["v"]) < 0, uses(file)))
  if after != nil
    edit(after["from"], after["from"], line)
  elsif not empty?(uses(file))
    at = line_end(file, last(uses(file))["to"] - 1)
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

def return_type(file, d)
  declared = between(d["message"], "returns ", ",")
  found = last(split(d["message"], "produces "))
  at = text_last_index(file["text"], "-> #{declared}", d["from"])
  if at < 0 or starts_with?(found, "a")
    []
  else
    from = at + 3
    [
      suggest(
        "declare that it returns #{found}",
        [edit(from, from + count(chars(declared)), found)]
      )
    ]
  end
end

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

CONVERSIONS = {"Str" => "to_s", "Int" => "to_int!"}

def argument_type(file, d)
  word = get(CONVERSIONS, between(d["message"], "expects ", ",") or "")
  if word.nil?
    []
  else
    new = "#{word}(#{said(file, d)})"
    [suggest("write `#{new}`", [edit(d["from"], d["to"], new)])]
  end
end

OPENERS = %w[def fn if unless case begin test quote]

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

def closed(file, d)
  plain = not (contains?(file["text"], "\"") or contains?(file["text"], "#"))
  if ends_with?(d["message"], "found the end of the file") and plain
    missing = opened(file["text"])
    at = end_of_text(file)
    last_line = trim(last(split(trim(file["text"]), line_break)))
    empty = member?(first(split(replace(last_line, "(", " "), " ")), OPENERS)
    new = reduce(
      fn(done, w)
        if w != "end"
          "#{done}#{w}"
        elsif empty and not contains?(done, "end")
          join_lines([done, "  nil", "end"])
        else
          join_lines([done, "end"])
        end
      end,
      "",
      missing
    )
    if empty?(missing)
      []
    else
      [suggest("close what is open", [edit(at, at, new)])]
    end
  else
    []
  end
end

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

def swallowed(_file, d)
  [settle("write `rescue _`", [edit(d["from"], d["to"], "_")])]
end

def same_title(file, d)
  old = replace(said(file, d), "\"", "")
  new = "\"#{fresh(old, titles(file), " ")}\""
  [suggest("name it #{new}", [edit(d["from"], d["to"], new)])]
end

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

def discarded(file, d)
  call = node_at(file, d)
  subject = if call != nil and count(call["of"] or []) > 1
    call["of"][1]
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

def unknown_option(file, d)
  written = said(file, d)
  old = replace(written, ":", "")
  known = rest(quoted(d["help"]))
  nearest = last(sort_keyed((o) -> likeness(o, old), known))
  if nearest.nil? or likeness(nearest, old) < 2
    []
  else
    [
      suggest(
        "write `#{nearest}`",
        [edit(d["from"], d["to"], replace(written, old, nearest))]
      )
    ]
  end
end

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

def number_in(text)
  to_int(trim(text or ""))
end

def arity(file, d)
  call = node_at(file, d)
  wanted = number_in(
    between(d["message"], "takes ", " argument") or
      between(d["message"], "takes ", " field")
  )
  written = said(file, d)
  if call.nil? or call["of"].nil? or wanted.nil? or not ends_with?(written, ")")
    []
  else
    args = rest(call["of"])
    given = count(args)
    if given > wanted and wanted > 0
      from = args[wanted - 1]["to"]
      [suggest("pass the first #{wanted}", [edit(from, d["to"] - 1, "")])]
    elsif given < wanted and not starts_with?(written, "(")
      more = join(repeatedly(() -> "nil", wanted - given), ", ")
      new = if given == 0
        more
      else
        ", #{more}"
      end
      [
        suggest(
          "pass `nil` for what is missing, then say what it is",
          [edit(d["to"] - 1, d["to"] - 1, new)]
        )
      ]
    else
      []
    end
  end
end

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
    [suggest("write `use(#{path})`", [edit(arg["from"], arg["to"], path)])]
  end
end

def early_return(file, d)
  after = cut(file["cs"], d["to"], d["to"] + 1)
  if contains?(d["message"], "inside a function value") and after == " "
    [suggest("leave `return` out", [edit(d["from"], d["to"] + 1, "")])]
  else
    []
  end
end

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

def untyped(file, d)
  after = cut(file["cs"], d["to"], d["to"] + 1)
  at = if after == "("
    text_index(file["text"], ")", d["to"]) + 1
  else
    d["to"]
  end
  [suggest("say it returns any value: `-> dyn`", [edit(at, at, " -> dyn")])]
end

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

def asserts_nothing(file, d)
  end_of_test = last(test_body(file, d))
  if end_of_test.nil? or head(end_of_test) == "define"
    []
  else
    call = source(file, end_of_test)
    [
      suggest(
        "assert what it answers, red until you write it",
        [edit(end_of_test["from"], end_of_test["to"], answers("it", call))]
      )
    ]
  end
end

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
  map(
    fn(e)
      side = e["of"][1]
      suggest(
        "write what it answers in place of itself",
        [edit(side["from"], side["to"], unwritten("say what it answers"))]
      )
    end,
    take(1, same)
  )
end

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

def untargeted(file, d)
  name = said(file, d)
  form = form_of(file, d)
  if form != nil and defines?(form, name)
    [scaffold(file, name, "", [answers(name, name)])]
  else
    [
      scaffold(
        file,
        name,
        ", {target: #{name}}",
        ["assert #{unwritten("say what #{name} answers")}"]
      )
    ]
  end
end

def unexpected(file, d)
  names = quoted(d["message"])
  tag = names[1]
  [
    scaffold(
      file,
      "#{first(names)} refuses with #{replace(tag, ":", "")}",
      "",
      [
        "assert #{unwritten("the kind of the error #{first(names)} raises")} == #{tag}"
      ]
    )
  ]
end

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
  [scaffold(file, "a #{name}", "", [answers("a #{name}", call)])]
end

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
    [scaffold(file, "#{name}, #{given} given", "", [answers(name, call)])]
  end
end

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
      suggest(
        "leave `fakes:` out",
        [edit(at, at + count(chars(first(shapes))), "")]
      )
    ]
  end
end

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

def in_file(home, e)
  assoc(e, "in", home)
end

def manifest_of(file, home)
  text = get(file, home)
  if text.nil?
    raise(:no_bluefile, "no Bluefile blue can read stands above this file")
  end
  assoc(text, "cs", chars(text["text"]))
end

def unstaged(file, d)
  manifest = manifest_of(file, "project")
  name = between(d["message"], "check(\"", "\"")
  [
    settle(
      "write `stage: :ci` on its row, the gate it already runs at",
      map(
        (r) -> in_file("project", option(manifest, r, "stage: :ci")),
        rows(manifest, "check", name)
      )
    )
  ]
end

def undeclared(file, d)
  manifest = manifest_of(file, "project")
  name = between(d["message"], "service(\"", "\"")
  reached = file["effects"]
  if reached.nil?
    raise(:unmeasured, "what service(\"#{name}\", …) reaches is not known")
  end
  effects = cons("network", filter((e) -> e != "network", reached))
  [
    suggest(
      "declare the effects it reaches; add each peer it calls as `egress:`",
      map(
        fn(r)
          in_file(
            "project",
            option(manifest, r, "access: {effects: #{keywords(effects)}}")
          )
        end,
        rows(manifest, "service", name)
      )
    )
  ]
end

def relocked(file, d)
  names = quoted(d["message"])
  if contains?(d["message"], "does not record it")
    [assoc(settle("record `#{names[1]}` in Bluefile.lock", []), "relock", true)]
  else
    unused = between(d["message"], "Bluefile.lock needs `", "`")
    manifest = manifest_of(file, "bluefile")
    dropped = filter(
      (f) -> head(f) == "needs" and f["of"][1]["v"] == unused,
      manifest["forms"]
    )
    [
      assoc(
        settle(
          "drop `#{unused}` from the Bluefile and its lock",
          map((f) -> in_file("package", drop_lines(manifest, f)), dropped)
        ),
        "relock",
        true
      )
    ]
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
  found = append(
    marks_from(file, "@doc ", 0),
    marks_from(file, "@moduledoc ", 0)
  )
  filter((s) -> s != nil, map((at) -> quoted_span(file, at), found))
end

def marks_from(file, mark, at)
  i = text_index(file["text"], mark, at)
  if i < 0
    []
  else
    cons(i + count(chars(mark)), marks_from(file, mark, i + 1))
  end
end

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

def top_names(file)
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

def row(file, old, new)
  "[\"#{old}\", \"#{replace(file["package"], "/", "::")}::#{new}\", \"\"]"
end

def version_of(file)
  file["version"] or
    raise(:no_version, "the bidama's Bluefile states no version")
end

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

def declarations(file, kind)
  filter(
    (f) -> head(f) == "legacy_names" and kind_of_names(f) == kind,
    file["forms"]
  )
end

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

def items(form)
  rest(form["of"][2]["of"])
end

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

def merged_into_first(file, form, kind)
  one = declared(file, kind)
  known = map((i) -> source(file, i), items(one))
  more = filter((i) -> not member?(source(file, i), known), items(form))
  suggest(
    "say them all in the first declaration",
    [keep_items(file, one, append(items(one), more)), drop_lines(file, form)]
  )
end

def flat_names(file, d, form)
  if contains?(d["message"], "declares its flat-era names twice")
    [merged_into_first(file, form, :flat)]
  else
    kept = filter((i) -> i["from"] != d["from"], items(form))
    gone = said(file, d)
    [suggest("leave `#{gone}` out", [keep_items(file, form, kept)])]
  end
end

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

def opens_outside(words, at)
  if at >= count(words)
    []
  elsif words[at] == "("
    opens_outside(words, group_end(words, at, 0))
  else
    cons(at, opens_outside(words, at + 1))
  end
end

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

NOT_WRITTEN = "not written yet"

@doc """
red_example: an example that calls a definition and stays red until a person writes the text and the answer.
"""
def red_example(file, name)
  form = first(filter((f) -> defined_by(f) == name, file["forms"]))
  "    #{sample_call(form, name)} #=> #{unwritten("say what #{name} is for and what this answers")}"
end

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

def scaffold_doc(word, name, example)
  join_lines(
    ["#{word} \"\"\"", "#{name}: #{NOT_WRITTEN}.", "", example, "\"\"\"", ""]
  )
end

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

def doc_lines(file, span)
  lines = split(cut(file["cs"], span[0], span[1]), line_break)
  said_at = filter((i) -> trim(lines[i]) != "", range(count(lines)))
  if empty?(said_at)
    []
  else
    drop(first(said_at), take(last(said_at) + 1, lines))
  end
end

def with_example(file, span, example)
  suggest(
    "add an example, red until you write what it answers",
    [rewrite_doc(file, span, append(doc_lines(file, span), ["", example]))]
  )
end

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

def no_example(file, d)
  name = first(quoted(d["message"]))
  span = doc_at(file, form_of(file, d)["from"], d["from"])
  [with_example(file, span, red_example(file, name))]
end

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

FIXERS = {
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
  "B0003" => return_type,
  "B0004" => operand_type,
  "B0005" => argument_type,
  "B0006" => closed,
  "B0007" => fn(file, d)
    [suggest("delete it; it waives nothing", [drop_lines(file, d)])]
  end,
  "B0008" => (file, d) -> [settle("delete it", [drop_lines(file, d)])],
  "B0009" => ambiguous,
  "B0010" => not_imported,
  "B0016" => never_read,
  "B0017" => twice,
  "B0019" => relocked,
  "B0020" => as_value,
  "B0038" => swallowed,
  "B0039" => same_title,
  "B0040" => renamed,
  "B0050" => near_field,
  "B0053" => discarded,
  "B0061" => unknown_option,
  "B0062" => argument_kind,
  "B0069" => test_declaration,
  "B0071" => evaluator_name,
  "B0072" => arity,
  "B0073" => literal_use,
  "B0079" => arity,
  "B0080" => early_return,
  "B0081" => missing_arms,
  "B0082" => untyped,
  "B0083" => untested_point,
  "B0084" => untested_point,
  "B0085" => untested_program,
  "B0086" => untested_program,
  "B0087" => untested_program,
  "B0088" => asserts_nothing,
  "B0089" => tautology,
  "B0090" => untargeted,
  "B0091" => unexpected,
  "B0092" => unstaged,
  "B0093" => reads_no_code,
  "B0094" => unbuilt,
  "B0095" => optional_shapes,
  "B0096" => one_state,
  "B0097" => fake_unmet,
  "B0099" => undeclared,
  "B0100" => fn(file, d)
    [suggest("delete this waiver", [drop_lines(file, d)])]
  end,
  "B0103" => comment_form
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
repairs: the fixes of each finding, each naming the finding it answers by its place in the list.

    repairs({"text" => "a", "forms" => [], "found" => [{"code" => "B0001"}], "levels" => {}, "package" => false}) #=> []
"""
def repairs(facts)
  file = assoc(facts, "cs", chars(facts["text"]))
  found = facts["found"]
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

test "a finding with no fixer is answered with no fix"
  found = [
    {"code" => "B0001", "message" => "", "help" => nil, "from" => 0, "to" => 1}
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

def leaf_at(kind, word)
  {"src" => word, "k" => kind, "v" => word}
end

def sym_at(word)
  leaf_at("sym", word)
end

def str_at(word)
  {"src" => "\"#{word}\"", "k" => "str", "v" => word}
end

def key_at(word)
  leaf_at("key", word)
end

def made(word)
  {"src" => nil, "k" => "sym", "v" => word}
end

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

def assert_found(from, shape)
  if from < 0
    raise(:bad_shape, "`#{shape["src"]}` is not in the text")
  end
end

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

def fixed(facts, found)
  fixes = repairs({**facts, "found" => found})
  if empty?(fixes) or fixes[0]["raised"] != nil
    raise(:no_fix, "no fix: #{to_s(fixes)}")
  end
  applied(facts["text"], fixes[0]["edits"])
end

def value_def(src, name)
  list_at(
    src,
    [made("define"), list_at("#{name}()", [sym_at(name)]), leaf_at("lit", "1")]
  )
end

def legacy_of(src, since, what)
  list_at(src, [sym_at("legacy_names"), str_at(since), what])
end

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
