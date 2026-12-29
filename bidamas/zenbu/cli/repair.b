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
  after = first(filter((u) -> name < u["of"][1]["v"], uses(file)))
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
  map(
    fn(owner)
      others = filter((u) -> u["of"][1]["v"] != owner, listing)
      if empty?(others)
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

FIXERS = {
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
            map((f) -> assoc(f, "n", i), written(fixer, file, found[i]))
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
