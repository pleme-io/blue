use("bunsho", %i[extract inlines law_failures parse plain_text walk])
use("hon", %i[doc_pages path_in])
use("moji", %i[after_first before_first drop_chars made_of text_of])
use("retsu", %i[find_first first flat_map last push])
use("shuugou", [:frequencies])

@doc """
LETTERS: The letters a word may have.
"""
LETTERS = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_"

@doc """
DIGITS: The ten digits.
"""
DIGITS = "0123456789"

@doc """
BOUND_WORDS: The words that blue itself binds.
"""
BOUND_WORDS = %w[
  and
  begin
  case
  do
  else
  elsif
  end
  ensure
  false
  fn
  if
  nil
  not
  or
  rescue
  true
  when
]

@doc """
root: The repository.
"""
def root()
  getenv("GEN_ROOT", ".")
end

@doc """
name_start?: Whether a character can begin a blue name: a letter or `_`.

    name_start?("a") #=> true
"""
def name_start?(c)
  c != nil and contains?(LETTERS, c)
end

@doc """
digit?: Whether a character is a decimal digit.

    digit?("7") #=> true
"""
def digit?(c)
  c != nil and contains?(DIGITS, c)
end

@doc """
string_end: The index just past the closing quote of the string literal whose body starts at `i` of `cs`.

    string_end(chars("\"ab\" x"), 1) #=> 4
"""
def string_end(cs, i)
  c = cs[i]
  if c.nil?
    i
  elsif c == "\\"
    string_end(cs, i + 2)
  elsif c == "\""
    i + 1
  else
    string_end(cs, i + 1)
  end
end

@doc """
number_end: The index just past the number that starts at `i` of `cs`; a `.` belongs to it only before a digit, so a sentence's full stop does not.

    number_end(chars("3.5, 2."), 0) #=> 3
"""
def number_end(cs, i)
  c = cs[i]
  if name_start?(c) or digit?(c) or c == "." and digit?(cs[i + 1])
    number_end(cs, i + 1)
  else
    i
  end
end

@doc """
name_end: The index just past the name that starts at `i` of `cs`: its letters and digits, a `::` joining the next level, and a last `?` or `!`.

    name_end(chars("retsu::is_empty(xs)"), 0) #=> 15
"""
def name_end(cs, i)
  c = cs[i]
  if name_start?(c) or digit?(c)
    name_end(cs, i + 1)
  elsif c == ":" and cs[i + 1] == ":" and name_start?(cs[i + 2])
    name_end(cs, i + 2)
  elsif c == "?" or c == "!"
    i + 1
  else
    i
  end
end

@doc """
bracket_end: The index just past the `]` that closes the `[` at `i` of `cs`, strings skipped whole; the length of `cs` when none does.

    bracket_end(chars("[1, [\"]\"]] is"), 0, 0) #=> 10
"""
def bracket_end(cs, i, depth)
  c = cs[i]
  if c.nil?
    i
  elsif c == "\""
    bracket_end(cs, string_end(cs, i + 1), depth)
  elsif c == "["
    bracket_end(cs, i + 1, depth + 1)
  elsif c == "]" and depth == 1
    i + 1
  elsif c == "]"
    bracket_end(cs, i + 1, depth - 1)
  else
    bracket_end(cs, i + 1, depth)
  end
end

@doc """
free_names: The names a blue expression reads that the language does not give it: a name not a keyword, a map key, a field after `.` or a word of the language, and not a call of one of the `known` builtins. Text in a string literal names nothing.

    free_names("list?(nil) == [\"x\"] and f(1)", ["list?"]) #=> ["f"]
"""
def free_names(code, known)
  names_from(chars(code), 0, [], known)
end

@doc """
names_from: free_names over the characters of `cs` from `i`, each free name pushed onto `out`; a string that interpolates reads what its `#{…}` reads, so it counts as one free name.

    names_from(chars("get(m, {a: \"#\u{7b}n}\"})"), 0, [], ["get"]) #=> ["m", "#\u{7b}…}"]
"""
def names_from(cs, i, out, known)
  c = cs[i]
  if c.nil?
    out
  elsif c == "\""
    e = string_end(cs, i + 1)
    names_from(
      cs,
      e,
      if contains?(text_of(cs, i, e), "#\u{7b}")
        push(out, "#\u{7b}…}")
      else
        out
      end,
      known
    )
  elsif digit?(c)
    names_from(cs, number_end(cs, i), out, known)
  elsif name_start?(c)
    e = name_end(cs, i)
    word = text_of(cs, i, e)
    before = cs[i - 1]
    bound = member?(word, BOUND_WORDS) or
      before == ":" or
      before == "." or
      cs[e] == "(" and member?(word, known) or
      cs[e] == ":" and cs[e + 1] != ":"
    names_from(
      cs,
      e,
      if bound
        out
      else
        push(out, word)
      end,
      known
    )
  else
    names_from(cs, i + 1, out, known)
  end
end

@doc """
literal_prefix: The blue literal a text starts with, as written: a string, a list, a keyword, a number, true, false or nil; nil when it starts with none.

    literal_prefix("3.5, while") #=> "3.5"
"""
def literal_prefix(text)
  cs = chars(text)
  c = cs[0]
  e = if c == "\""
    string_end(cs, 1)
  elsif c == "["
    bracket_end(cs, 0, 0)
  elsif c == ":" and name_start?(cs[1])
    name_end(cs, 1)
  elsif c == "-" and digit?(cs[1])
    number_end(cs, 1)
  elsif digit?(c)
    number_end(cs, 0)
  elsif name_start?(c)
    name_end(cs, 0)
  else
    0
  end
  word = text_of(cs, 0, e)
  if e == 0 or name_start?(c) and not member?(word, %w[false nil true])
    nil
  else
    word
  end
end

@doc """
call_before: The call that ends just before index `p` of `cs`, `name(arguments)` with a bare or qualified name, or nil when the text there is not one.

    call_before(chars("so f(g(1), 2) is 3"), 13) #=> "f(g(1), 2)"
"""
def call_before(cs, p)
  if cs[p - 1] != ")"
    nil
  else
    open = paren_open(cs, p - 1, 0)
    at = name_start_before(cs, open)
    if open < 1 or at.nil?
      nil
    else
      text_of(cs, at, p)
    end
  end
end

@doc """
paren_open: The index of the `(` that the `)` at `i` of `cs` closes, scanning back; -1 when none does.

    paren_open(chars("f(g(1))"), 6, 0) #=> 1
"""
def paren_open(cs, i, depth)
  c = cs[i]
  if c.nil? or i < 0
    -1
  elsif c == ")"
    paren_open(cs, i - 1, depth + 1)
  elsif c == "(" and depth == 1
    i
  elsif c == "("
    paren_open(cs, i - 1, depth - 1)
  else
    paren_open(cs, i - 1, depth)
  end
end

@doc """
name_start_before: The index where the name that ends just before index `open` of `cs` starts, or nil when no whole name ends there.

    name_start_before(chars("x list?(nil)"), 7) #=> 2
"""
def name_start_before(cs, open)
  at = name_back(cs, open)
  before = cs[at - 1]
  if at >= open or
      not name_start?(cs[at]) or
      before == "." or
      before == ":" or
      digit?(before)
    nil
  else
    at
  end
end

@doc """
name_back: The index the name characters ending before index `i` of `cs` start at, a last `?` or `!` and `::` joins included.

    name_back(chars("a kyohi::ok?("), 12) #=> 2
"""
def name_back(cs, i)
  c = cs[i - 1]
  if (c == "?" or c == "!") and name_start?(cs[i - 2])
    name_back(cs, i - 1)
  elsif i > 0 and (name_start?(c) or digit?(c))
    name_back(cs, i - 1)
  elsif c == ":" and cs[i - 2] == ":" and name_start?(cs[i - 3])
    name_back(cs, i - 2)
  else
    i
  end
end

@doc """
declared_inputs: The files this check is declared to read.
"""
def declared_inputs(at)
  get(
    get(
      get(
        json_read(read_file(path_join(at, "Bluefile.lock")))["manifest"],
        "checks"
      ),
      "markdown-laws"
    ),
    "inputs"
  )
end

@doc """
leaves_project?: Whether a link leads out of the repository.
"""
def leaves_project?(target)
  target == "" or
    starts_with?(target, "/") or
    starts_with?(target, "mailto:") or
    contains?(target, "://")
end

@doc """
anchors_in: The places in a page that a link can lead to.
"""
def anchors_in(text)
  anchors_of(parse(text))
end

@doc """
anchors_of: The anchor of each heading of a parsed page, in order.

    anchors_of(parse(join_lines(["# A b", "", "## C"]))) #=> ["a-b", "c"]
"""
def anchors_of(tree)
  map((h) -> h[:anchor], extract(tree, :heading))
end

@doc """
parsed: Each page as [path, tree], a page being [path, text]: the form every law over a page's structure reads, so a corpus is parsed once however many laws read it.

    map(first, parsed([["a.md", "# A"], ["b.md", ""]])) #=> ["a.md", "b.md"]
"""
def parsed(pages)
  map((p) -> [first(p), parse(last(p))], pages)
end

@doc """
anchor_index: The anchors of each parsed page, as a map from its path to its anchors, built once so a link's anchor is a lookup and not a parse of the page it leads to.

    get(anchor_index(parsed([["docs/a.md", "# A"]])), "docs/a.md") #=> ["a"]
"""
def anchor_index(trees)
  reduce((m, t) -> assoc(m, first(t), anchors_of(last(t))), {}, trees)
end

@doc """
reaches_in?: Whether a repository path reaches a file: under `at`, or, for a `bidamas/` path, under one of `roots`, the package roots the load path reads, where a bidama pinned as a source lives; a pinned bidama's heni mutations sit beside its package root, at `heni/mutations/`, where blue's gen/split.b extract puts them.

    reaches_in?("/nonexistent", "bidamas/kazu/kazu.b", []) #=> false
"""
def reaches_in?(at, path, roots)
  rest = drop_chars(path, 8)
  path_exists(path_join(at, path)) or
    starts_with?(path, "bidamas/") and
      any?(
        fn(r)
          path_exists(path_join(r, rest)) or
            starts_with?(rest, "heni/mutations/") and
              path_exists(path_join(path_dirname(r), rest))
        end,
        roots
      )
end

@doc """
reaches?: Whether a path leads to something.
"""
def reaches?(at, path)
  reaches_in?(
    at,
    path,
    filter((r) -> r != "", split(getenv("BLUE_PATH", ""), ":"))
  )
end

test "a bidamas path reaches a file through a package root, as the load path finds a pinned bidama"
  root = path_join(getenv("TMPDIR", "/tmp"), "markdown-laws-pinned")
  mkdir_p(path_join(root, "kazu"))
  write_file(path_join(root, "kazu/notes.txt"), "")
  assert reaches_in?("/nonexistent", "bidamas/kazu/notes.txt", [root])
  assert not reaches_in?("/nonexistent", "bidamas/kazu/gone.txt", [root])
  assert not reaches_in?("/nonexistent", "gen/kazu/notes.txt", [root])
  repo = path_join(getenv("TMPDIR", "/tmp"), "markdown-laws-pinned-repo")
  mkdir_p(path_join(repo, "bidamas"))
  mkdir_p(path_join(repo, "heni/mutations"))
  write_file(path_join(repo, "heni/mutations/kazu.json"), "{}")
  assert reaches_in?(
    "/nonexistent",
    "bidamas/heni/mutations/kazu.json",
    [path_join(repo, "bidamas")]
  )
end

@doc """
link_failure: What is wrong with a link, or nil.
"""
def link_failure(at, inputs, page, link, anchors)
  target = link[:target]
  file = before_first(target, "#")
  anchor = after_first(target, "#")
  rel = if file == ""
    first(page)
  else
    path_in(path_dirname(first(page)), file)
  end
  top = first(split(rel, "/"))
  path = path_join(at, rel)
  where = "#{first(page)}:#{to_s(link[:line])}"
  if leaves_project?(target) or top == ".."
    nil
  elsif not member?(top, inputs)
    "#{where}: `#{target}` leads into `#{top}`, which this check does not read; list `#{top}` in the inputs of check(\"markdown-laws\", …)"
  elsif not reaches?(at, rel)
    "#{where}: `#{target}` reaches no file"
  elsif anchor != "" and
      ends_with?(path, ".md") and
      not member?(anchor, get(anchors, rel) or anchors_in(read_file(path)))
    "#{where}: `#{target}` names no heading `#{anchor}`"
  end
end

@doc """
link_failures: Why each relative link or image of the parsed pages fails, a page being [path, tree]: it leads where the check does not read (`inputs`), reaches no file under `at`, or names a heading its page lacks. A page's anchors are read from the trees given, and only a page outside them is read and parsed.

    link_failures("/nonexistent", ["docs"], parsed([["docs/a.md", "[web](https://example.org) [gone](b.md)"]])) #=> ["docs/a.md:1: `b.md` reaches no file"]
"""
def link_failures(at, inputs, trees)
  anchors = anchor_index(trees)
  flat_map(
    trees,
    fn(page)
      filter(
        (f) -> f != nil,
        map(
          (l) -> link_failure(at, inputs, page, l, anchors),
          extract(last(page), %i[link image])
        )
      )
    end
  )
end

@doc """
VERBS: The words between an example and its value.
"""
VERBS = [" is ", " gives ", " answers ", " returns "]

@doc """
claim_after: The result the text after an expression states: [:raises] when it reads `raises`, [:is, v] when it reads `is`, `gives`, `answers` or `returns` and a literal v, or the verb and then `code`, a code span holding one; nil when it states none.

    claim_after(" gives false, and", nil) #=> [:is, "false"]
"""
def claim_after(text, code)
  t = replace(text, line_break, " ")
  verb = find_first((w) -> starts_with?(t, w), VERBS)
  if starts_with?(t, " raises")
    [:raises]
  elsif verb != nil
    rest = drop_chars(t, length(verb))
    v = if trim(rest) == "" and code != nil
      code
    else
      literal_prefix(rest)
    end
    if v != nil and literal_prefix(v) == v
      [:is, v]
    end
  end
end

@doc """
spots_of: Every index of `word` in `text` at or after `from`, in order, pushed onto `out`.

    spots_of("a is b is c", " is ", 0, []) #=> [1, 6]
"""
def spots_of(text, word, from, out)
  p = text_index(text, word, from)
  if p < 0
    out
  else
    spots_of(text, word, p + 1, push(out, p))
  end
end

@doc """
call_claims: The results plain text states about the calls it names, as [call, claim]: each `name(arguments)` followed by `is` and a literal, or by `raises`.

    call_claims("so round(2.5) is 3, and f(x) raises.") #=> [["round(2.5)", [:is, "3"]], ["f(x)", [:raises]]]
"""
def call_claims(text)
  t = replace(text, line_break, " ")
  cs = chars(t)
  spots = sort_keyed(
    (p) -> p,
    flat_map(push(VERBS, " raises"), (w) -> spots_of(t, w, 0, []))
  )
  flat_map(
    spots,
    fn(p)
      call = call_before(cs, p)
      claim = claim_after(drop_chars(t, p), nil)
      if call.nil? or claim.nil?
        []
      else
        [[call, claim]]
      end
    end
  )
end

@doc """
claims_in: The results a run of inline nodes states, as [expression, claim]: a code span followed by `is` and a literal or by `raises`, and in plain text a call followed by the same.

    claims_in(inlines("`list?(nil)` is false", 1)) #=> [["list?(nil)", [:is, "false"]]]
"""
def claims_in(nodes)
  flat_map(
    range(length(nodes)),
    fn(i)
      n = nodes[i]
      after = nodes[i + 1]
      later = nodes[i + 2]
      if n[:kind] == :text
        call_claims(n[:text])
      elsif n[:kind] == :inline_code and after != nil and after[:kind] == :text
        code = if later != nil and later[:kind] == :inline_code
          later[:text]
        end
        claim = claim_after(after[:text], code)
        if claim.nil?
          []
        else
          [[n[:text], claim]]
        end
      else
        []
      end
    end
  )
end

@doc """
inline_runs: Every run of inline nodes a Markdown page holds, as [line, nodes]: each paragraph's and heading's, and each table cell's under its row's line; a code block holds none.

    length(inline_runs(join_lines(["# A", "", "b", "", "| c | d |", "|---|---|"]))) #=> 4
    map(first, inline_runs(join_lines(["| a | b |", "|---|---|", "| c | d |", "| e | f |"]))) #=> [1, 1, 3, 3, 4, 4]
"""
def inline_runs(text)
  inline_runs_of(parse(text))
end

@doc """
table_rows: The rows of a parsed table, as [line, row]: the header on the table's first line and each row under the delimiter row on its own line, as a table's rows are written.

    map(first, table_rows(first(extract(parse(join_lines(["x", "", "| a |", "|---|", "| b |", "| c |"])), :table)))) #=> [3, 5, 6]
"""
def table_rows(table)
  start = if table[:at].nil?
    0
  else
    table[:at][0]
  end
  rows = filter((n) -> n[:kind] == :table_row, walk(table))
  map(
    fn(i)
      line = if i == 0
        start
      else
        start + i + 1
      end
      [line, rows[i]]
    end,
    range(length(rows))
  )
end

@doc """
inline_runs_of: inline_runs over a page already parsed.

    length(inline_runs_of(parse("a `b` c"))) #=> 1
"""
def inline_runs_of(tree)
  flat_map(
    filter((n) -> member?(n[:kind], %i[heading paragraph table]), walk(tree)),
    fn(block)
      if block[:kind] == :table
        flat_map(
          table_rows(block),
          fn(r)
            map(
              (c) -> [first(r), walk(c)],
              filter((n) -> n[:kind] == :table_cell, walk(last(r)))
            )
          end
        )
      elsif block[:at].nil?
        [[0, walk(block)]]
      else
        [[block[:at][0], walk(block)]]
      end
    end
  )
end

@doc """
page_claims: The results a parsed Markdown page states, as [line, expression, claim], read from every run of inline nodes it holds.

    page_claims(parse(join_lines(["# A", "", "`7 / 2` is 3.5."]))) #=> [[3, "7 / 2", [:is, "3.5"]]]
"""
def page_claims(tree)
  flat_map(
    inline_runs_of(tree),
    (r) -> map((c) -> [first(r), first(c), last(c)], claims_in(last(r)))
  )
end

@doc """
REPO_TOPS: The names that stand at the top of the repository.
"""
REPO_TOPS = %w[
  .cargo
  .githooks
  .github
  bench
  bidamas
  crates
  docs
  eval
  examples
  gen
  kernel
  native
  nix
  rules
  spec
  tree-sitter-blue
]

@doc """
row_state: The state a status table's row claims: :not when its text holds ❌, since a row not built may name the file that will make it, :claimed when it holds ✅ or ⏳, and nil when it holds none.

    row_state("tls ⏳ in progress crates/x.rs") #=> :claimed
"""
def row_state(text)
  if contains?(text, "❌")
    :not
  elsif contains?(text, "✅") or contains?(text, "⏳")
    :claimed
  end
end

@doc """
cited_path: The repository path a code span cites, its `:line` and `#anchor` dropped, when its first segment is a top-level directory of the repository; nil for any other span.

    cited_path("crates/blue-lang-check/src/form_rules.rs:212") #=> "crates/blue-lang-check/src/form_rules.rs"
"""
def cited_path(code)
  bare = before_first(before_first(code, "#"), ":")
  if contains?(bare, "/") and
      member?(before_first(bare, "/"), REPO_TOPS) and
      not any?((c) -> contains?(bare, c), [" ", "*", "{", "<", "…", "$", "("])
    bare
  end
end

@doc """
status_rows: The rows of every table of a parsed Markdown page, as [line, state, code spans]: the source line, the state row_state reads from the row's text, and its code spans in order.

    status_rows(parse(join_lines(["| a | b |", "|---|---|", "| `x/y` | ✅ |"]))) #=> [[1, nil, []], [3, :claimed, ["x/y"]]]
"""
def status_rows(tree)
  flat_map(
    filter((n) -> n[:kind] == :table, walk(tree)),
    fn(t)
      map(
        fn(r)
          nodes = filter(
            (n) -> member?(n[:kind], %i[text inline_code]),
            walk(last(r))
          )
          [
            first(r),
            row_state(join(map((n) -> n[:text], nodes), " ")),
            map((n) -> n[:text], built_codes(nodes))
          ]
        end,
        table_rows(t)
      )
    end
  )
end

@doc """
built_codes: The code spans of a row's text and code nodes that come before its first `not built`: what the row cites as made, not what its `Not built:` clause names as still to make.

    built_codes(inlines("`a/b`; Not built: `c/d`", 1)) #=> [{kind: :inline_code, text: "a/b"}]
"""
def built_codes(nodes)
  stop = find_first(
    fn(i)
      nodes[i][:kind] == :text and
        contains?(downcase(nodes[i][:text]), "not built")
    end,
    range(length(nodes))
  )
  filter((n) -> n[:kind] == :inline_code, take(stop or length(nodes), nodes))
end

@doc """
claimed_paths: The repository paths the ✅ and ⏳ rows of the pages' status tables cite, as [where, path], a page being [path, tree].

    claimed_paths(parsed([["d.md", join_lines(["| a | b |", "|---|---|", "| ✅ | `docs/x.md` |", "| ❌ | `docs/y.md` |"])]])) #=> [["d.md:3", "docs/x.md"]]
"""
def claimed_paths(trees)
  flat_map(
    trees,
    fn(p)
      flat_map(
        filter((r) -> r[1] == :claimed, status_rows(last(p))),
        fn(r)
          map(
            (path) -> ["#{first(p)}:#{to_s(r[0])}", path],
            filter((c) -> c != nil, map(cited_path, r[2]))
          )
        end
      )
    end
  )
end

@doc """
evidence_failures: Why each repository path a ✅ or ⏳ row cites fails: it leads into a directory this check does not read (`inputs`), or it reaches no file under `at`.

    evidence_failures(".", ["docs"], parsed([["d.md", join_lines(["| a |", "|---|", "| ⏳ `gen/x.b` |"])]])) #=> ["d.md:3: `gen/x.b` leads into `gen`, which this check does not read; list `gen` in the inputs of check(\"markdown-laws\", …)"]
"""
def evidence_failures(at, inputs, trees)
  flat_map(
    claimed_paths(trees),
    fn(c)
      where = first(c)
      path = last(c)
      top = before_first(path, "/")
      if not member?(top, inputs)
        [
          "#{where}: `#{path}` leads into `#{top}`, which this check does not read; list `#{top}` in the inputs of check(\"markdown-laws\", …)"
        ]
      elsif not reaches?(at, path)
        ["#{where}: `#{path}` is cited by a ✅ or ⏳ row and reaches no file"]
      else
        []
      end
    end
  )
end

@doc """
row_id?: Whether a code span has a spec row id's shape: lower-case words joined by dots.

    row_id?("fn.deep_recursion.catchable") #=> true
"""
def row_id?(text)
  contains?(text, ".") and
    made_of(text, "abcdefghijklmnopqrstuvwxyz0123456789_.?!") and
    not starts_with?(text, ".") and
    not ends_with?(text, ".")
end

@doc """
citation?: Whether the code span at `i` of a run of inline nodes cites a spec row: a row id after `row ` or `rows `, or one that continues such a list after `, `, ` and ` or `, and `.

    citation?(inlines("spec rows `a.b` and `c.d`", 1), 3) #=> true
"""
def citation?(nodes, i)
  n = nodes[i]
  before = nodes[i - 1]
  if n.nil? or
      before.nil? or
      n[:kind] != :inline_code or
      before[:kind] != :text or
      not row_id?(n[:text])
    false
  else
    t = downcase(replace(before[:text], line_break, " "))
    ends_with?(" #{t}", " row ") or
      ends_with?(" #{t}", " rows ") or
      member?(t, [", ", " and ", ", and "]) and citation?(nodes, i - 2)
  end
end

@doc """
citation_failures: Each spec row a page cites that spec/rows/ does not hold, a page being [path, tree] and `ids` every row id.

    citation_failures(parsed([["d.md", "Rows `a.b` and `c.d`."]]), ["a.b"]) #=> ["d.md:1: spec row `c.d` is cited, and spec/rows/ holds no row with that id"]
"""
def citation_failures(trees, ids)
  flat_map(
    trees,
    fn(p)
      flat_map(
        inline_runs_of(last(p)),
        fn(r)
          nodes = last(r)
          map(
            fn(i)
              "#{first(p)}:#{to_s(first(r))}: spec row `#{nodes[i][:text]}` is cited, and spec/rows/ holds no row with that id"
            end,
            filter(
              (i) -> citation?(nodes, i) and not member?(nodes[i][:text], ids),
              range(length(nodes))
            )
          )
        end
      )
    end
  )
end

@doc """
stated_facts: The results pages and reference lines state about expressions of the language, as [where, expression, claim]: the runtime facts a spec row must hold. Its words are literals and the `known` builtins: an expression with a free variable states a rule, not a fact; a bare literal states nothing; one that calls a definition of its own example, or a bidama's word (`a::b`), is held by that code's tests, since a one-line row has no `use`. A page is [path, tree] and a reference line [where, text].

    stated_facts(parsed([["a.md", "`f(x)` is 1, `f(1)` is 2 and `g(1)` is 3"]]), [], ["f"]) #=> [["a.md:1", "f(1)", [:is, "2"]]]
"""
def stated_facts(trees, lines, known)
  stated = append(
    flat_map(
      trees,
      fn(p)
        map((c) -> ["#{first(p)}:#{c[0]}", c[1], c[2]], page_claims(last(p)))
      end
    ),
    flat_map(
      lines,
      fn(l)
        map(
          (c) -> [first(l), first(c), last(c)],
          claims_in(inlines(last(l), 1))
        )
      end
    )
  )
  filter(
    (s) -> free_names(s[1], known) == [] and literal_prefix(s[1]) != s[1],
    stated
  )
end

@doc """
row_value: The value a spec row's expectation states, as its text, when it is `value("…")`; nil for any other expectation.

    row_value("value(\"[1, 2]\")") #=> "[1, 2]"
"""
def row_value(expect)
  if starts_with?(expect, "value(\"") and ends_with?(expect, "\")")
    json_parse(text_of(chars(expect), 6, length(expect) - 1))
  end
end

@doc """
fact_failure: Why a stated result fails the spec rows, or nil when a row agrees: no row runs the expression, only a row that waits on a gap runs it (a pending or flaky mark that holds on the walker, so its expectation is a destination main does not hold yet), or each row main holds expects another result.

    fact_failure("a.md:3", "7 / 2", [:is, "3.5"], [{id: "d", src: "7 / 2", expect: "value(\"3.5\")"}]) #=> nil
    fact_failure("a.md:1", "f(1)", [:is, "2"], [{id: "p", src: "f(1)", expect: "value(\"2\")", waits_on: {mark: "pending", gap: "G17"}}]) #=> "a.md:1: `f(1)` is 2 states the destination of spec row p, which is pending on gap G17 (spec/gaps/gaps.b): main does not hold it yet"
"""
def fact_failure(where, code, claim, rows)
  mine = filter((r) -> r[:src] == code, rows)
  held = filter((r) -> r[:waits_on].nil?, mine)
  raises = first(claim) == :raises
  stated = if raises
    "raises"
  else
    "is #{last(claim)}"
  end
  agrees = any?(
    fn(r)
      if raises
        starts_with?(r[:expect], "fails(")
      else
        row_value(r[:expect]) == last(claim)
      end
    end,
    held
  )
  if mine == []
    "#{where}: `#{code}` #{stated} states a runtime fact no spec row runs; add a row whose program is `#{code}` (spec/README.md)"
  elsif held == []
    waits = first(mine)[:waits_on]
    "#{where}: `#{code}` #{stated} states the destination of spec row #{first(mine)[:id]}, which is #{waits[:mark]} on gap #{waits[:gap]} (spec/gaps/gaps.b): main does not hold it yet"
  elsif not agrees
    "#{where}: `#{code}` #{stated}, but spec row #{first(held)[:id]} expects #{first(held)[:expect]}"
  end
end

@doc """
fact_failures: Why each runtime fact the pages and reference lines state over the `known` builtins fails the spec rows, a row being {id:, src:, expect:, waits_on:}.

    fact_failures(parsed([["a.md", "`list?(nil)` is true"]]), [], [{id: "l", src: "list?(nil)", expect: "value(\"false\")"}], ["list?"]) #=> ["a.md:1: `list?(nil)` is true, but spec row l expects value(\"false\")"]
"""
def fact_failures(trees, lines, rows, known)
  filter(
    (f) -> f != nil,
    map(
      (s) -> fact_failure(s[0], s[1], s[2], rows),
      stated_facts(trees, lines, known)
    )
  )
end

@doc """
blue_says: The text the blue running this check prints for `args`; raises when no blue runs it or the command fails, since a gate that cannot read its evidence must not pass.

    length(blue_says(["doc", "--rows"])) > 1000 #=> true
"""
def blue_says(args)
  if self_exe.nil?
    raise(
      :blind,
      "markdown-laws reads `blue #{join(args, " ")}`, and no blue runs this check"
    )
  end
  cap = exec_capture(self_exe, *args)
  if cap.status != 0
    raise(:blind, "`blue #{join(args, " ")}` failed: #{cap.stderr}")
  end
  cap.stdout
end

@doc """
spec_rows: Every conformance row, as {id:, src:, expect:, waits_on:}, from `blue doc --rows`, which reads spec/rows/ and each row's program as the conformance runner does; `waits_on` is {mark:, gap:}, the `pending` or `flaky` mark that holds on the walker, or nil when main holds what the row states.

    length(spec_rows) > 400 #=> true
"""
def spec_rows()
  map(
    fn(r)
      if r["marks"].nil?
        raise(
          :blind,
          "`blue doc --rows` gives row #{r["id"]} no marks, and a row whose marks are unread would pass as one main holds"
        )
      end
      waits = if r["waits_on"] != nil
        {mark: r["waits_on"]["mark"], gap: r["waits_on"]["gap"]}
      end
      {id: r["id"], src: r["src"], expect: r["expect"], waits_on: waits}
    end,
    json_read(blue_says(%w[doc --rows]))
  )
end

@doc """
reference: What `blue reference` prints, read: the names, forms, keywords and operators the running blue holds, each with its line.

    length(reference["names"]) > 400 #=> true
"""
def reference()
  json_read(blue_says(["reference"]))
end

@doc """
builtin_names: The names a reference binds in every program, with no `use`.

    builtin_names({"names" => [{"name" => "abs"}]}) #=> ["abs"]
"""
def builtin_names(ref)
  map((n) -> n["name"], ref["names"])
end

@doc """
reference_lines: Every line a reference holds about a name, a form, a keyword or an operator, as [where, text]: the lines docs/REFERENCE.md, `blue doc` and the language server show.

    reference_lines({"names" => [{"name" => "abs", "doc" => "a"}], "forms" => [], "keywords" => [], "operators" => []}) #=> [["blue reference `abs`", "a"]]
"""
def reference_lines(ref)
  append(
    map((n) -> ["blue reference `#{n["name"]}`", n["doc"]], ref["names"]),
    map(
      (f) -> ["blue reference form `#{f["example"]}`", f["doc"]],
      ref["forms"]
    ),
    map(
      (k) -> ["blue reference keyword `#{k["word"]}`", k["doc"]],
      ref["keywords"]
    ),
    map(
      (o) -> ["blue reference operator `#{o["op"]}`", o["doc"]],
      ref["operators"]
    )
  )
end

@doc """
fact_pages: The pages whose results the runtime-fact law reads: every page under docs/ and bidamas/AUTHORING.md, the verified idiom.

    length(fact_pages(root)) > 30 #=> true
"""
def fact_pages(at)
  push(doc_pages(at), authoring_page(at))
end

@doc """
authoring_page: bidamas/AUTHORING.md as a page, [path, text].

    first(authoring_page(root)) #=> "bidamas/AUTHORING.md"
"""
def authoring_page(at)
  ["bidamas/AUTHORING.md", read_file(path_join(at, "bidamas/AUTHORING.md"))]
end

@doc """
DOC_PAGES: Every page of the documentation.
"""
DOC_PAGES = doc_pages(root)

@doc """
DOC_TREES: Those pages, read.
"""
DOC_TREES = parsed(DOC_PAGES)

@doc """
FACT_TREES: Those pages with the one on writing packages.
"""
FACT_TREES = push(DOC_TREES, first(parsed([authoring_page(root)])))

@doc """
ROWS: What the spec says, row by row.
"""
ROWS = spec_rows

@doc """
REFERENCE: What blue says of itself.
"""
REFERENCE = reference

test "every runtime fact a page or a reference line states is a spec row that agrees"
  lines = reference_lines(REFERENCE)
  known = builtin_names(REFERENCE)
  found = fact_failures(FACT_TREES, lines, ROWS, known)
  if found != []
    write_stderr(unlines(found))
  end
  assert length(stated_facts(FACT_TREES, lines, known)) >= 20
  assert found == []
end

test "a fact no row runs, a fact its row contradicts and a fact only a row pending on the walker states are each refused, and agreeing facts pass"
  rows = [
    {id: "lists.nil.list_p", src: "list?(nil)", expect: "value(\"false\")"},
    {id: "numbers.div.float", src: "7 / 2", expect: "value(\"3.5\")"},
    {
      id: "lists.nil.length_raises",
      src: "length(nil)",
      expect: "fails(:eval, \"got nil\")"
    },
    {id: "numbers.round", src: "round(2.5)", expect: "value(\"3\")"},
    {
      id: "lazy.take",
      src: "take(2, cycle([1, 2]))",
      expect: "value(\"[1, 2]\")",
      waits_on: {mark: "pending", gap: "G17"}
    },
    {id: "numbers.abs", src: "abs(-3)", expect: "value(\"3\")", waits_on: nil}
  ]
  page = join_lines(
    [
      "# Traps",
      "",
      "- `list?(nil)` is",
      "  true, `7 / 2` is 3.5 and `length(nil)` raises.",
      "- `1 + 1` is 2, and `get(m, :k)` is nil.",
      "- `7 / 2` is `3.5`, and `nil` is not `[]`.",
      "- `take(2, cycle([1, 2]))` is [1, 2], and `abs(-3)` is 3."
    ]
  )
  lines = [
    [
      "blue reference `round`",
      "Halves away: round(2.5) is 3, round(x) is 4, and round(2.5) is 2."
    ]
  ]
  known = %w[abs cycle get length list? round take]
  trees = parsed([["docs/a.md", page]])
  found = fact_failures(trees, lines, rows, known)
  assert length(stated_facts(trees, lines, known)) == 9
  assert found ==
    [
      "docs/a.md:3: `list?(nil)` is true, but spec row lists.nil.list_p expects value(\"false\")",
      "docs/a.md:5: `1 + 1` is 2 states a runtime fact no spec row runs; add a row whose program is `1 + 1` (spec/README.md)",
      "docs/a.md:7: `take(2, cycle([1, 2]))` is [1, 2] states the destination of spec row lazy.take, which is pending on gap G17 (spec/gaps/gaps.b): main does not hold it yet",
      "blue reference `round`: `round(2.5)` is 2, but spec row numbers.round expects value(\"3\")"
    ]
end

test "a name the expression reads is free unless it is a builtin's call, a keyword, a key, a field or a word of the language"
  assert free_names(
    "[nil == [], nil.nil?, :k, {a: 1}, abs(1), not true]",
    ["abs"]
  ) == []
  assert free_names("get(m, \"m\") rescue fallback", ["get"]) == %w[m fallback]
  assert free_names("kyohi::ok(1) and grade(50)", ["abs"]) ==
    %w[kyohi::ok grade]
  assert literal_prefix("[\"a\", \"b\", \"\"]. An empty") ==
    "[\"a\", \"b\", \"\"]"
  assert literal_prefix("-3, round") == "-3"
  assert literal_prefix("the value").nil?
  assert call_claims("throw(error(k, m)) is written raise(k, m)") == []
  assert claim_after(" is ", "\"000fff\"") == [:is, "\"000fff\""]
  assert row_value("fails(:eval, \"got nil\")").nil?
end

test "every path a ✅ or ⏳ row cites reaches a file, and every spec row a page cites exists"
  ids = map((r) -> r[:id], ROWS)
  found = append(
    evidence_failures(root, declared_inputs(root), FACT_TREES),
    citation_failures(FACT_TREES, ids)
  )
  if found != []
    write_stderr(unlines(found))
  end
  assert length(claimed_paths(FACT_TREES)) >= 150
  assert member?("fn.deep_recursion", ids)
  assert found == []
end

test "a cited path that reaches nothing or leads where the check does not read, in a dot directory too, and a cited row that does not exist, are refused at their row's line; a ❌ row and good citations pass"
  dir = path_join(temp_dir("evidence"), "evidence")
  mkdir_p(path_join(dir, "docs"))
  mkdir_p(path_join(dir, ".githooks"))
  write_file(path_join(dir, "docs/b.md"), "# B")
  write_file(path_join(dir, ".githooks/pre-push"), "glue")
  text = join_lines(
    [
      "| Item | State | What makes it true |",
      "|---|---|---|",
      "| a | ✅ built | `docs/b.md` and `docs/gone.md:12` |",
      "| c | ⏳ in progress | `gen/x.b` |",
      "| d | ❌ not built | `docs/later.md` |",
      "| e | ✅ built | `.github/workflows/gone.yml` and `.githooks/pre-push` |",
      "| f | ✅ built | spec row `m.n` |",
      "",
      "Spec rows `x.y` and `p.q` hold it; `r.s` is a field."
    ]
  )
  trees = parsed([["docs/a.md", text]])
  found = append(
    evidence_failures(dir, %w[docs .github .githooks], trees),
    citation_failures(trees, ["x.y"])
  )
  rm_rf(dir)
  assert found ==
    [
      "docs/a.md:3: `docs/gone.md` is cited by a ✅ or ⏳ row and reaches no file",
      "docs/a.md:4: `gen/x.b` leads into `gen`, which this check does not read; list `gen` in the inputs of check(\"markdown-laws\", …)",
      "docs/a.md:6: `.github/workflows/gone.yml` is cited by a ✅ or ⏳ row and reaches no file",
      "docs/a.md:7: spec row `m.n` is cited, and spec/rows/ holds no row with that id",
      "docs/a.md:9: spec row `p.q` is cited, and spec/rows/ holds no row with that id"
    ]
end

@doc """
digits_end: The index just past the run of decimal digits that starts at `i` of `cs`.

    digits_end(chars("R14 (U9)"), 1) #=> 3
"""
def digits_end(cs, i)
  if digit?(cs[i])
    digits_end(cs, i + 1)
  else
    i
  end
end

@doc """
r_id_at: The R id a text starts with: `R`, one to three digits and at most one lower-case letter, when no letter or digit follows; nil otherwise. `R` and four digits is a project rule's code (`rule("R0003", …)`), written bare as a B code is, and names no row.

    r_id_at("R6b folds into R7") #=> "R6b"
    r_id_at("R0003 refuses one spelling") #=> nil
"""
def r_id_at(text)
  cs = chars(text)
  if cs[0] != "R" or not digit?(cs[1])
    nil
  else
    d = digits_end(cs, 1)
    e = if cs[d] != nil and contains?("abcdefghijklmnopqrstuvwxyz", cs[d])
      d + 1
    else
      d
    end
    if d < 5 and not name_start?(cs[e]) and not digit?(cs[e])
      text_of(cs, 0, e)
    end
  end
end

@doc """
r_id_of: The R id a heading starts with, or a table row's first cell; nil for any other node, and for one that starts with none.

    r_id_of(first(parse("### R0 — a")[:children])) #=> "R0"
"""
def r_id_of(n)
  head = if n[:kind] == :heading
    n
  elsif n[:kind] == :table_row
    first(n[:children] or [])
  end
  if head != nil
    r_id_at(trim(plain_text(head[:children] or [])))
  end
end

@doc """
r_ids_defined: The R ids a parsed page defines: each heading, and each table row whose first cell, that starts with one.

    r_ids_defined(parse(join_lines(["### R0 — a", "", "| # | x |", "|---|---|", "| R1 | a |", "| R2: b | c |"]))) #=> ["R0", "R1", "R2"]
"""
def r_ids_defined(tree)
  filter((id) -> id != nil, map(r_id_of, walk(tree)))
end

@doc """
r_ids_repeated: Each R id that two rows of one table of R ids start with, as [line, id], the line the table opens on. A table of R ids allocates them, every row below its header starting with one, so there one id names one row. A ledger that mixes series (`S0`, `L1`, `R6a (first slice)`) gives an item a row per slice, and a heading and a row that start with one id are its section and its row: neither allocates an id twice.

    r_ids_repeated(parse(join_lines(["### R1 — a", "", "| # | x |", "|---|---|", "| R1 | a |", "| R2 (b) | c |", "| R2 (d) | e |"]))) #=> [[3, "R2"]]
"""
def r_ids_repeated(tree)
  flat_map(
    extract(tree, :table),
    fn(t)
      rows = drop(1, t[:children])
      ids = filter((id) -> id != nil, map(r_id_of, rows))
      if length(ids) < length(rows)
        []
      else
        map(
          (f) -> [t[:at][0], first(f)],
          filter((f) -> last(f) > 1, frequencies(ids))
        )
      end
    end
  )
end

@doc """
doc_name: The name a page goes by in an R id's qualifier: its file name without `.md`.

    doc_name("docs/PURE-BLUE.md") #=> "PURE-BLUE"
"""
def doc_name(path)
  before_first(last(split(path, "/")), ".md")
end

@doc """
qualifier_word: The page name a word of prose holds, with a bracket, `docs/`, `.md` and a possessive taken off, or nil when it holds none of `names`.

    qualifier_word("(docs/PERFORMANCE.md", ["PERFORMANCE"]) #=> "PERFORMANCE"
"""
def qualifier_word(word, names)
  bare = before_first(
    before_first(
      replace(replace(replace(word, "(", ""), "[", ""), "docs/", ""),
      ".md"
    ),
    "'"
  )
  if member?(bare, names)
    bare
  end
end

@doc """
r_tokens: Each R id a run of prose names, as [index, id, page]: the page is the one a word before the id names (past `ruling` or `rule`), or one after it as `of PAGE`, or the one the list it continues carries (after `, `, ` and `, ` to ` or `-`); nil when the id is bare.

    r_tokens("PERFORMANCE R5 and R11, then R2 of ROADMAP", ["PERFORMANCE", "ROADMAP"]) #=> [[12, "R5", "PERFORMANCE"], [19, "R11", "PERFORMANCE"], [29, "R2", "ROADMAP"]]
"""
def r_tokens(text, names)
  cs = chars(text)
  found = filter(
    (x) -> x != nil,
    map(
      fn(i)
        if cs[i] == "R" and not name_start?(cs[i - 1]) and not digit?(cs[i - 1])
          id = r_id_at(text_of(cs, i, length(cs)))
          if id != nil
            [i, id]
          end
        end
      end,
      range(length(cs))
    )
  )
  reduce(
    fn(acc, x)
      i = first(x)
      id = last(x)
      prior = last(acc)
      gap = if prior != nil
        text_of(cs, prior[0] + length(prior[1]), i)
      end
      words = filter((w) -> w != "", split(text_of(cs, 0, i), " "))
      said = if member?(last(words), %w[ruling rule rulings rules])
        words[length(words) - 2]
      else
        last(words)
      end
      after = filter(
        (w) -> w != "",
        split(text_of(cs, i + length(id), length(cs)), " ")
      )
      of = if first(after) == "of"
        qualifier_word(after[1] or "", names)
      end
      page = if gap != nil and
          member?(gap, [", ", " and ", ", and ", " to ", "-", " or "])
        prior[2]
      else
        qualifier_word(said or "", names) or of
      end
      push(acc, [i, id, page])
    end,
    [],
    found
  )
end

@doc """
r_tables: Each page's path and the R ids it defines, as [path, ids], pages being [path, parsed tree].

    r_tables([["docs/A.md", parse(join_lines(["| R1 | x |", "|---|---|"]))]]) #=> [["docs/A.md", ["R1"]]]
"""
def r_tables(trees)
  map((t) -> [first(t), r_ids_defined(last(t))], trees)
end

@doc """
defines?: Whether a page's R ids hold `id`, an id naming the family its lettered rows split it into (R6 for R6a, R6b and R6c).

    defines?(["R5", "R6a", "R6b"], "R6") #=> true
"""
def defines?(ids, id)
  member?(id, ids) or
    any?(
      fn(d)
        starts_with?(d, id) and
          length(d) == length(id) + 1 and
          contains?("abcdefghijklmnopqrstuvwxyz", last(chars(d)))
      end,
      ids
    )
end

@doc """
ids_of: The R ids the page at `path` defines, [] for a page that defines none or does not exist.

    ids_of([["docs/A.md", ["R1"]]], "docs/B.md") #=> []
"""
def ids_of(tables, path)
  last(find_first((t) -> first(t) == path, tables) or [path, []])
end

@doc """
ids_named: The R ids the pages a qualifier names define, a page's name being its file name without `.md`; [] when no such page defines any.

    ids_named([["docs/A.md", ["R1"]], ["docs/x/A.md", ["R2"]], ["docs/B.md", ["R3"]]], "A") #=> ["R1", "R2"]
"""
def ids_named(tables, name)
  flat_map(filter((t) -> doc_name(first(t)) == name, tables), last)
end

@doc """
front_value: The value of a front matter key of a parsed page, or nil.

    front_value(parse(join_lines(["---", "r_ids: PERFORMANCE.md", "---", "# A"])), "r_ids") #=> "PERFORMANCE.md"
"""
def front_value(tree, key)
  last(find_first((kv) -> first(kv) == key, tree[:front] or []) or [key, nil])
end

@doc """
definers: The names of the pages whose ids hold `id`, in the order of `tables`.

    definers([["docs/A.md", ["R1"]], ["docs/B.md", ["R6a"]], ["docs/C.md", ["R6"]]], "R6") #=> ["B", "C"]
"""
def definers(tables, id)
  map((t) -> doc_name(first(t)), filter((t) -> defines?(last(t), id), tables))
end

@doc """
r_id_hint: What to write for an R id a page cannot name as it does: the id after each page that defines it, or that no page does.

    r_id_hint(["ROADMAP", "PERFORMANCE"], "R14") #=> "write the page it comes from: ROADMAP R14 or PERFORMANCE R14"
    r_id_hint([], "R9") #=> "no page defines R9"
"""
def r_id_hint(pages, id)
  if pages == []
    "no page defines #{id}"
  else
    "write the page it comes from: #{join(map((p) -> "#{p} #{id}", pages), " or ")}"
  end
end

@doc """
r_id_failure: Why one R id of a page fails, or [] when it names a row: an id qualified by a page that defines no such row; a bare id on a page whose own ids, or the ids its front matter's `r_ids:` names, do not hold it; a bare id where the page has neither. Each refusal names the pages that define the id, or says no page does.

    r_id_failure("a.md:3", [0, "R2", nil], ["a.md", ["R1"]], []) #=> ["a.md:3: R2 is not an R id of a.md (R1); no page defines R2"]
    r_id_failure("a.md:3", [0, "R2", nil], ["a.md", ["R1"]], [["docs/B.md", ["R2"]]]) #=> ["a.md:3: R2 is not an R id of a.md (R1); write the page it comes from: B R2"]
"""
def r_id_failure(where, token, table, tables)
  id = token[1]
  page = token[2]
  if page != nil and defines?(ids_named(tables, page), id)
    []
  elsif page != nil
    [
      "#{where}: #{page} #{id} names no row: #{page} defines no #{id}; #{r_id_hint(definers(tables, id), id)}"
    ]
  elsif table.nil?
    from = definers(tables, id)
    front = if from == []
      ""
    else
      ", or name its page in the front matter (r_ids: #{first(from)}.md)"
    end
    [
      "#{where}: a bare #{id} on a page with no R ids of its own; #{r_id_hint(from, id)}#{front}"
    ]
  elsif not defines?(last(table), id)
    [
      "#{where}: #{id} is not an R id of #{first(table)} (#{join(last(table), ", ")}); #{r_id_hint(definers(tables, id), id)}"
    ]
  else
    []
  end
end

@doc """
r_id_failures: Why each R id the pages define or their prose names fails, a page being [path, tree]: two rows of one table of R ids that start with one id are refused, and a page names bare its own ids and those of the page its front matter names in `r_ids:` (a sub-page and its parent), and any other page's ids after that page's name (`PERFORMANCE R7`), so one id never means two rows. A page's own ids are its path's, so two pages of one file name keep their own. Code spans and code blocks name nothing.

    r_id_failures(parsed([["docs/D.md", "D names R3, and `R5` is code."]])) #=> ["docs/D.md:1: a bare R3 on a page with no R ids of its own; no page defines R3"]
"""
def r_id_failures(trees)
  tables = r_tables(trees)
  names = map((t) -> doc_name(first(t)), filter((t) -> last(t) != [], tables))
  flat_map(
    trees,
    fn(t)
      path = first(t)
      tree = last(t)
      own = ids_of(tables, path)
      declared = front_value(tree, "r_ids")
      table = if declared != nil
        [declared, append(own, ids_named(tables, doc_name(declared)))]
      elsif own != []
        [path, own]
      end
      repeated = map(
        fn(r)
          "#{path}:#{to_s(first(r))}: two rows of this table start with #{last(r)}; one id names one row, so give the later one the next free id"
        end,
        r_ids_repeated(tree)
      )
      named = flat_map(
        inline_runs_of(tree),
        fn(run)
          where = "#{path}:#{to_s(first(run))}"
          flat_map(
            filter((n) -> n[:kind] == :text, last(run)),
            fn(n)
              flat_map(
                r_tokens(replace(n[:text], line_break, " "), names),
                (token) -> r_id_failure(where, token, table, tables)
              )
            end
          )
        end
      )
      append(repeated, named)
    end
  )
end

test "every R id a page names is one row of one page"
  found = r_id_failures(DOC_TREES)
  if found != []
    write_stderr(unlines(found))
  end
  tables = r_tables(DOC_TREES)
  assert length(filter((t) -> last(t) != [], tables)) >= 8
  assert member?("R19", ids_of(tables, "docs/PERFORMANCE.md"))
  assert member?("R6", ids_named(tables, "PERFORMANCE"))
  assert found == []
end

test "an id a page does not define, a qualified id its page lacks and a bare id with no table are refused, each naming the pages that define it; a declared table, code and a project rule's code pass"
  pages = [
    [
      "docs/A.md",
      join_lines(
        [
          "| # | x |",
          "|---|---|",
          "| R1 | a |",
          "",
          "See R1, R2 and B R1, and B R9."
        ]
      )
    ],
    [
      "docs/B.md",
      join_lines(["| # | y |", "|---|---|", "| R1 | b |", "| R2 | c |"])
    ],
    [
      "docs/C.md",
      join_lines(["---", "r_ids: B.md", "---", "", "C cites R1 and R4."])
    ],
    [
      "docs/D.md",
      "D names R3 and R1, and `R5` is code, and R0003 a project rule."
    ]
  ]
  assert r_id_failures(parsed(pages)) ==
    [
      "docs/A.md:5: R2 is not an R id of docs/A.md (R1); write the page it comes from: B R2",
      "docs/A.md:5: B R9 names no row: B defines no R9; no page defines R9",
      "docs/C.md:5: R4 is not an R id of B.md (R1, R2); no page defines R4",
      "docs/D.md:1: a bare R3 on a page with no R ids of its own; no page defines R3",
      "docs/D.md:1: a bare R1 on a page with no R ids of its own; write the page it comes from: A R1 or B R1, or name its page in the front matter (r_ids: A.md)"
    ]
end

test "an id two rows of a table of R ids start with is refused; a heading and a row share one, a ledger's slices share one, and pages of one file name keep their own ids"
  pages = [
    [
      "docs/A.md",
      join_lines(
        [
          "### R1 — a",
          "",
          "| # | x |",
          "|---|---|",
          "| R1 | a |",
          "| R2 (U9) | b |",
          "| R2 (U10) | c |",
          "",
          "A cites R1 and R2.",
          "",
          "| Rung | built |",
          "|---|---|",
          "| S0 | f |",
          "| R1 (first slice) | g |",
          "| R1 (second slice) | h |"
        ]
      )
    ],
    [
      "docs/x/E.md",
      join_lines(
        ["| # | x |", "|---|---|", "| R3 | d |", "", "E cites R3 and R4."]
      )
    ],
    [
      "docs/y/E.md",
      join_lines(["| # | y |", "|---|---|", "| R4 | e |", "", "E cites R4."])
    ]
  ]
  assert r_id_failures(parsed(pages)) ==
    [
      "docs/A.md:3: two rows of this table start with R2; one id names one row, so give the later one the next free id",
      "docs/x/E.md:5: R4 is not an R id of docs/x/E.md (R3); write the page it comes from: E R4"
    ]
end

test "both Markdown laws hold on every page under docs/"
  pages = DOC_PAGES
  found = law_failures(pages)
  if found != []
    write_stderr(unlines(map((f) -> "#{first(f)}: #{to_s(last(f))}", found)))
  end
  assert length(pages) > 30
  assert found == []
end

test "every relative link under docs/ reaches a file, and every anchor a heading"
  found = link_failures(root, declared_inputs(root), DOC_TREES)
  if found != []
    write_stderr(unlines(found))
  end
  inside = filter(
    (l) -> not leaves_project?(l[:target]),
    flat_map(DOC_TREES, (p) -> extract(last(p), %i[link image]))
  )
  assert length(DOC_TREES) > 30
  assert length(inside) > 200
  assert found == []
end

test "a link to nowhere, an anchor to no heading and a path this check does not read are each refused, and a good one passes"
  dir = path_join(temp_dir("links"), "links")
  mkdir_p(path_join(dir, "docs"))
  mkdir_p(path_join(dir, "unread"))
  write_file(path_join(dir, "docs/b.md"), "# Real heading")
  write_file(path_join(dir, "unread/c.md"), "# C")
  text = join_lines(
    [
      "# A",
      "[good](b.md#real-heading) [web](https://example.org) [self](#a)",
      "[gone](missing.md) [lost](b.md#no-such-heading) [unseen](../unread/c.md)"
    ]
  )
  write_file(path_join(dir, "docs/a.md"), text)
  found = link_failures(dir, ["docs"], parsed([["docs/a.md", text]]))
  rm_rf(dir)
  assert length(found) == 3
  assert contains?(found[0], "`missing.md` reaches no file")
  assert contains?(found[1], "names no heading `no-such-heading`")
  assert contains?(
    found[2],
    "leads into `unread`, which this check does not read"
  )
end
