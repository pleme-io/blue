@moduledoc """
raises: the error kinds each definition can raise, worked out (BD.6 of
docs/BLOOD.md), where another language has the author write them in the
signature. It reads the resolved tree: a definition raises what its own
`raise`s name and what each definition it calls raises, less the kinds a
`rescue` around the call takes, plus what the handler raises.

An answer is never short without saying so. `open` is true when a kind could
not be read: a raise of a value, a call of a value the definition made, or a
call of a word whose source was not found. `handed` names the parameters a
definition calls, whose kinds its caller knows. A builtin's own
failures are goals (docs/RATTLE.md, RG.1), not kinds, and are not listed.

    blue explain --raises FILE [--kind KIND]
"""

use("henkan", [:head_of])
use("kazu", [:max])
use("retsu", %i[index_of last])

@doc """
NONE: The answer of code that raises nothing.
"""
NONE = {kinds: [], open: false, handed: []}

@doc """
OPEN: The answer of code that may raise anything.
"""
OPEN = {kinds: [], open: true, handed: []}

@doc """
FORMS: The forms that only run what stands inside them.
"""
FORMS = %w[and begin case else hash-map if list not or quasiquote unless when]

@doc """
BINDERS: The forms that give names to values.
"""
BINDERS = %w[let let* letrec letrec*]

@doc """
OPERATORS: The operators, which raise only for values they cannot take.
"""
OPERATORS = %w[+ - * / % < <= > >= == not= equal? mod]

@doc """
CALLERS: The words that call a function, and where that function stands.
"""
CALLERS = {
  "any?" => 0,
  "apply" => 0,
  "every?" => 0,
  "filter" => 0,
  "find" => 1,
  "flat_map" => 1,
  "foldl" => 0,
  "foldr" => 0,
  "group_by" => 1,
  "iterate" => 0,
  "map" => 0,
  "par_map" => 0,
  "partition" => 0,
  "reduce" => 0,
  "remove" => 0,
  "repeatedly" => 0,
  "some" => 0,
  "sort_keyed" => 0,
  "tap" => 0,
  "timeout" => 1,
  "update" => 2,
  "visit" => 0
}

@doc """
both: two answers as one.

    both({kinds: ["a"], open: false, handed: []}, {kinds: ["b", "a"], open: true, handed: []}) #=> {handed: [], kinds: ["a", "b"], open: true}
"""
def both(x, y)
  {
    kinds: sort_keyed((k) -> k, distinct(append(x[:kinds], y[:kinds]))),
    open: x[:open] or y[:open],
    handed: distinct(append(x[:handed], y[:handed]))
  }
end

@doc """
all_of: What several pieces of code may raise together.
"""
def all_of(answers)
  reduce(both, NONE, answers)
end

@doc """
named?: Whether a form begins with this word.
"""
def named?(form, name)
  head_of(form) == name
end

@doc """
parameters: the names a `define` head or a lambda list binds, its types and `&optional` aside.

    parameters(read_forms("(a (n Int) &optional b)")[0]) #=> ["a", "n", "b"]
"""
def parameters(list)
  names = map(
    fn(p)
      if list?(p)
        to_s(p[0])
      else
        to_s(p)
      end
    end,
    list
  )
  filter((n) -> not starts_with?(n, "&"), names)
end

@doc """
definitions: each definition of resolved forms by its key: its parameters and its body.

    definitions(read_forms("(define (%root/f x) (g x))"))["%root/f"][:params] #=> ["x"]
"""
def definitions(forms)
  reduce(
    fn(acc, form)
      inner = documented(form)
      if member?(head_of(inner), %w[define define-typed]) and list?(inner[1])
        assoc(
          acc,
          to_s(inner[1][0]),
          {params: parameters(drop(1, inner[1])), body: last(inner)}
        )
      else
        acc
      end
    end,
    {},
    forms
  )
end

@doc """
documented: The form without the description and the waivers around it.
"""
def documented(form)
  if member?(head_of(form), %w[blue-doc blue-proof blue-waive]) and
      list?(last(form))
    documented(last(form))
  else
    form
  end
end

# What one form raises. `known` is what each definition is so far known to
# raise, `names` what calling each local raises, and `caught` what each rescued
# error's name may hold.

@doc """
of_form: what running a form can raise, under the scope `at`.
"""
def of_form(form, at)
  if not list?(form) or length(form) == 0
    NONE
  else
    name = head_of(form)
    if name.nil?
      both(called(form[0]), all_of(map((f) -> of_form(f, at), form)))
    elsif get(at[:names], name) != nil
      of_call(form, name, at)
    elsif name == "quote"
      NONE
    elsif name == "raise"
      of_raise(form, at)
    elsif name == "blue-reraise"
      get(at[:caught], to_s(form[1])) or OPEN
    elsif name == "try"
      of_try(form, at)
    elsif name == "cond"
      all_of(
        retsu::flat_map(
          retsu::rest(form),
          (arm) -> map((f) -> of_form(f, at), arm)
        )
      )
    elsif name == "lambda"
      of_form(last(form), bound(at, parameters(form[1]), OPEN))
    elsif member?(name, BINDERS) and list?(form[1])
      of_let(form, at)
    elsif name == "define"
      if symbol?(form[1])
        of_form(last(form), at)
      else
        OPEN
      end
    else
      of_call(form, name, at)
    end
  end
end

@doc """
called: What calling this may raise when nothing is known about it.
"""
def called(head)
  if named?(head, "lambda")
    NONE
  else
    OPEN
  end
end

@doc """
bound: What is known, with the same answer for some more names.
"""
def bound(at, names, answer)
  assoc(
    at,
    :names,
    reduce((acc, n) -> assoc(acc, n, answer), at[:names], names)
  )
end

@doc """
of_word: what calling a name can raise by itself. A name that is no local, definition, form or builtin is open, so a word whose source was not found is never read as safe.
"""
def of_word(name, at)
  if get(at[:names], name) != nil
    get(at[:names], name)
  elsif get(at[:known], name) != nil
    get(at[:known], name)
  elsif member?(name, FORMS) or
      member?(name, OPERATORS) or
      starts_with?(name, "blue-") or
      member?(name, builtin_names)
    NONE
  else
    OPEN
  end
end

@doc """
of_call: what a call can raise: its word's kinds, its arguments', and, when the word calls a function it is handed, what each argument raises when called.
"""
def of_call(form, name, at)
  own = of_word(name, at)
  given = drop(1, form)
  local = get(at[:names], name) != nil
  run = if local
    []
  else
    run_by(name, own, given, at)
  end
  said = if local
    own
  else
    assoc(own, :handed, [])
  end
  all_of(append([said], run, map((f) -> of_form(f, at), given)))
end

@doc """
run_by: what the arguments a word calls raise: a builtin's by its place in CALLERS, a definition's by the parameters it was seen to call.
"""
def run_by(name, own, given, at)
  places = if get(CALLERS, name) != nil
    [get(CALLERS, name)]
  else
    params = get(at[:params], name) or []
    retsu::flat_map(own[:handed], (p) -> places_of(p, params, length(given)))
  end
  picked = map((i) -> given[i], filter((i) -> i < length(given), places))
  map((f) -> of_word(to_s(f), at), filter(symbol?, picked))
end

@doc """
places_of: Where the arguments of one parameter stand in a call.
"""
def places_of(param, params, count)
  at = index_of(params, param)
  if at == length(params) - 1
    range(at, max(count, at + 1))
  else
    [at]
  end
end

@doc """
of_raise: What a raise may raise.
"""
def of_raise(form, at)
  what = form[1]
  inside = all_of(map((f) -> of_form(f, at), retsu::rest(form)))
  raised = if keyword?(what)
    assoc(NONE, :kinds, [to_s(what)])
  elsif symbol?(what)
    get(at[:caught], to_s(what)) or OPEN
  else
    OPEN
  end
  both(raised, inside)
end

@doc """
of_let: What a form that gives names may raise.
"""
def of_let(form, at)
  pairs = filter(list?, form[1])
  inner = reduce(
    fn(acc, p)
      name = to_s(p[0])
      held = if symbol?(p[1])
        get(acc[:caught], to_s(p[1]))
      end
      answer = if named?(p[1], "lambda")
        NONE
      elsif symbol?(p[1])
        of_word(to_s(p[1]), acc)
      elsif list?(p[1])
        OPEN
      else
        NONE
      end
      assoc(
        bound(acc, [name], answer),
        :caught,
        assoc(acc[:caught], name, held)
      )
    end,
    at,
    pairs
  )
  both(
    all_of(map((p) -> of_form(p[1], inner), pairs)),
    all_of(map((f) -> of_form(f, inner), drop(2, form)))
  )
end

@doc """
of_try: what is left of a body's kinds after its handler: the handler is read with the caught name holding all of them, and each `rescue :kind` arm with that kind alone.
"""
def of_try(form, at)
  body = of_form(form[1], at)
  handler = form[2]
  name = to_s(handler[1][0])
  of_handler(
    last(handler),
    name,
    body,
    {**at, caught: assoc(at[:caught], name, body)}
  )
end

@doc """
of_handler: What a handler lets through of an error it holds.
"""
def of_handler(form, name, held, at)
  if named?(form, "cond")
    of_arms(retsu::rest(form), name, held, at)
  elsif named?(form, "blue-failed")
    held
  else
    of_form(form, at)
  end
end

@doc """
of_arms: What is left of an error after each arm has taken its part.
"""
def of_arms(arms, name, held, at)
  if length(arms) == 0
    NONE
  else
    asked = arms[0][0]
    if named?(asked, "blue-rescues?") and to_s(asked[1]) == name
      wanted = map(to_s, filter(keyword?, drop(2, asked)))
      taken = assoc(
        held,
        :kinds,
        filter((k) -> member?(k, wanted), held[:kinds])
      )
      some = if held[:open] or held[:handed] != []
        {kinds: wanted, open: false, handed: []}
      else
        assoc(taken, :open, false)
      end
      left = assoc(
        held,
        :kinds,
        filter((k) -> not member?(k, wanted), held[:kinds])
      )
      both(
        of_form(last(arms[0]), under(at, name, some)),
        of_arms(retsu::rest(arms), name, left, under(at, name, left))
      )
    else
      both(
        both(of_form(asked, at), of_form(last(arms[0]), at)),
        if to_s(asked) == "else"
          NONE
        else
          of_arms(retsu::rest(arms), name, held, at)
        end
      )
    end
  end
end

@doc """
under: What is known inside a handler that holds this error.
"""
def under(at, name, held)
  assoc(at, :caught, assoc(at[:caught], name, held))
end

@doc """
settled: what every definition raises, once going round changes nothing. A kind is only ever added, so it ends.

    settled(definitions(read_forms("(define (%root/f x) (raise :bad x)) (define (%root/g x) (%root/f x))")))["%root/g"][:kinds] #=> ["bad"]
"""
def settled(defs)
  go_round(
    defs,
    reduce((acc, e) -> assoc(acc, e[0], NONE), {}, map_entries(defs))
  )
end

@doc """
go_round: One more pass over every definition, with what the last one found.
"""
def go_round(defs, known)
  params = reduce(
    (acc, e) -> assoc(acc, e[0], e[1][:params]),
    {},
    map_entries(defs)
  )
  next = reduce(
    fn(acc, e)
      names = reduce(
        (held, p) -> assoc(held, p, assoc(NONE, :handed, [p])),
        {},
        e[1][:params]
      )
      scope = {known:, params:, names:, caught: {}}
      assoc(acc, e[0], of_form(e[1][:body], scope))
    end,
    {},
    map_entries(defs)
  )
  if next == known
    known
  else
    go_round(defs, next)
  end
end

@doc """
line_of: a definition's answer as a person reads it.

    line_of("%root/f", {kinds: ["bad", "empty"], open: false, handed: []}) #=> "f  raises :bad, :empty"
    line_of("a/g", {kinds: [], open: true, handed: []}) #=> "a/g  may raise kinds this could not read"
    line_of("a/h", {kinds: [], open: false, handed: []}) #=> "a/h  raises nothing of its own"
"""
def line_of(key, answer)
  said = join(map((k) -> ":#{k}", answer[:kinds]), ", ")
  extra = append(
    if answer[:handed] != []
      ["what #{join(answer[:handed], " and ")} raises"]
    else
      []
    end,
    if answer[:open]
      ["kinds this could not read"]
    else
      []
    end
  )
  text = if said == "" and extra == []
    "raises nothing of its own"
  elsif said == ""
    "may raise #{join(extra, " and ")}"
  elsif extra == []
    "raises #{said}"
  else
    "raises #{said}, and maybe #{join(extra, " and ")}"
  end
  "#{replace(key, "%root/", "")}  #{text}"
end

# Reading the source. ────────────────────────────────────────────────────

@doc """
outside: The packages that the definitions reach and that are not read yet.
"""
def outside(defs)
  reached = distinct(
    retsu::flat_map(map_entries(defs), (e) -> words_in(e[1][:body]))
  )
  keys = filter((w) -> contains?(w, "/") and length(w) > 1, reached)
  missing = filter((w) -> get(defs, w).nil?, keys)
  distinct(map((w) -> join(butlast(split(w, "/")), "/"), missing))
end

@doc """
words_in: Every word a form uses, outside quoted data.
"""
def words_in(form)
  if symbol?(form)
    [to_s(form)]
  elsif list?(form) and not named?(form, "quote")
    retsu::flat_map(form, words_in)
  else
    []
  end
end

@doc """
roots: The directories where packages can be found.
"""
def roots()
  pinned = if is_file?("Bluefile.lock")
    map(
      (s) -> path_join(s[1]["storePath"] or "", "bidamas"),
      map_entries(json_read(read_file("Bluefile.lock"))["sources"] or {})
    )
  else
    []
  end
  filter(
    (r) -> r != "" and is_dir?(r),
    append(
      split(getenv("BLUE_PATH", ""), ":"),
      ["bidamas"],
      pinned,
      split(getenv("BLUE_DIST", ""), ":")
    )
  )
end

@doc """
source_of: The file of a package, or nil.
"""
def source_of(package)
  file = "#{package}/#{last(split(package, "/"))}.b"
  find(map((r) -> path_join(r, file), roots), is_file?)
end

@doc """
forms_of: The resolved forms of a file, or an error that says why it has none.
"""
def forms_of(file)
  ran = exec_capture(self_exe, "ast", "--resolved", file)
  if ran.status == 0
    read_forms(ran.stdout)
  else
    raise(:unreadable, trim(ran.stderr))
  end
end

@doc """
gathered: the definitions of a file and of every bidama it reaches whose source is found.
"""
def gathered(defs, read)
  fresh = filter((p) -> not member?(p, read), outside(defs))
  if fresh == []
    defs
  else
    found = filter((f) -> f != nil, map(source_of, fresh))
    more = map((f) -> definitions(forms_of(f)), found)
    gathered(
      reduce(
        fn(acc, m)
          reduce((inner, e) -> assoc(inner, e[0], e[1]), acc, map_entries(m))
        end,
        defs,
        more
      ),
      append(read, fresh)
    )
  end
end

@doc """
kinds_in: What one function of a text may raise.
"""
def kinds_in(text, name)
  answer = get(settled(definitions(read_forms(text))), name)
  [answer[:kinds], answer[:open], answer[:handed]]
end

test "a kind a rescue takes is gone, and the rest go on"
  body = "(define (p x) (if x (raise :a x) (raise :b x)))"
  took = "(define (f x) (try (p x) (catch (e) (cond ((blue-rescues? e :a) ()) (else (blue-reraise e))))))"
  all = "(define (g x) (try (p x) (catch (_) 1)))"
  again = "(define (h x) (try (p x) (catch (e) (raise e))))"
  text = join([body, took, all, again], " ")
  assert kinds_in(text, "p") == [%w[a b], false, []]
  assert kinds_in(text, "f") == [["b"], false, []]
  assert kinds_in(text, "g") == [[], false, []]
  assert kinds_in(text, "h") == [%w[a b], false, []]
end

test "what a handler raises is raised, and a caught error raised by name is that kind alone"
  p = "(define (p x) (if x (raise :a x) (raise :b x)))"
  f = "(define (f x) (try (p x) (catch (e) (cond ((blue-rescues? e :a) (raise e)) (else (raise :c x))))))"
  assert kinds_in(join([p, f], " "), "f") == [%w[a c], false, []]
end

test "definitions that call each other settle"
  text = "(define (f x) (g x)) (define (g x) (if x (f x) (raise :deep x)))"
  assert kinds_in(text, "f") == [["deep"], false, []]
end

test "a definition handed to a word that calls it raises there"
  p = "(define (p x) (raise :a x))"
  assert kinds_in("#{p} (define (f xs) (map p xs))", "f") == [["a"], false, []]
  assert kinds_in("#{p} (define (f xs) (length p))", "f") == [[], false, []]
end

test "a function that was given is the caller's to answer, through any depth"
  each = "(define (each f xs) (map f xs))"
  deep = "(define (deep f xs) (each f xs))"
  use = "(define (use xs) (deep p xs)) (define (p x) (raise :a x))"
  text = join([each, deep, use], " ")
  assert kinds_in(text, "each") == [[], false, ["f"]]
  assert kinds_in(text, "deep") == [[], false, ["f"]]
  assert kinds_in(text, "use") == [["a"], false, []]
end

test "what could not be read is said, never left out"
  assert kinds_in("(define (f x) (raise x))", "f") == [[], true, []]
  assert kinds_in("(define (f x) (other/word x))", "f") == [[], true, []]
  assert kinds_in("(define (f x) (nobody x))", "f") == [[], true, []]
  assert kinds_in("(define (f x) (let ((g (list_get x 0))) (g 1)))", "f") ==
    [[], true, []]
  assert kinds_in("(define (f x) ((blue-field x run) 1))", "f") ==
    [[], true, []]
end

test "a local function's kinds count, and a local hides the word it is named for"
  assert kinds_in(
    "(define (f x) (let ((g (lambda (y) (raise :a y)))) (g x)))",
    "f"
  ) == [["a"], false, []]
  assert kinds_in("(define (f length) (length 1))", "f") ==
    [[], false, ["length"]]
end

test "data that looks like a raise is not one"
  assert kinds_in("(define (f x) (quote (raise :a x)))", "f") == [[], false, []]
end

@doc """
TRIED: The kinds of error that the made-up programs raise.
"""
TRIED = %w[a b c]

@doc """
pick: A number below a limit, drawn from a seed.
"""
def pick(seed, n)
  floor(seed / 7) % n
end

@doc """
step: The next seed.
"""
def step(seed)
  (seed * 48271 + 11) % 2_147_483_647
end

@doc """
expr: A made-up expression, drawn from a seed.
"""
def expr(seed, depth, me)
  s = step(seed)
  t = step(s)
  k = TRIED[pick(t, 3)]
  choice = if depth == 0
    pick(s, 3)
  else
    pick(s, 9)
  end
  if choice == 0
    "x"
  elsif choice == 1
    "(raise :#{k} \"m\")"
  elsif choice == 2
    if me > 0
      "(d#{pick(t, me)} (+ x 1))"
    else
      "1"
    end
  elsif choice < 5
    "(if (equal? (mod x #{2 + pick(t, 3)}) 0) #{expr(t, depth - 1, me)} #{expr(step(t), depth - 1, me)})"
  elsif choice == 5
    "(try #{expr(t, depth - 1, me)} (catch (e) (cond ((blue-rescues? e :#{k}) #{expr(step(t), depth - 1, me)}) (else (blue-reraise e)))))"
  elsif choice == 6
    "(try #{expr(t, depth - 1, me)} (catch (e) (raise e)))"
  elsif choice == 7
    if me > 0
      "(length (map d#{pick(t, me)} (list x 2)))"
    else
      "2"
    end
  else
    "(let ((g (lambda (y) #{expr(t, depth - 1, me)}))) (g x))"
  end
end

@doc """
program: Five made-up functions, drawn from a seed.
"""
def program(seed)
  bodies = map((i) -> expr(step(seed * 31 + i * 977), 3, i), range(0, 5))
  indices = range(0, 5)
  join(map((i) -> "(define (d#{i} x) #{bodies[i]})", indices), line_break)
end

@doc """
seen_all: The errors that each made-up function really raised.
"""
def seen_all(text)
  asks = map(
    fn(i)
      "(map (lambda (v) (try (begin (d#{i} v) \"\") (catch (e) (to_s (error_kind e))))) (range 0 24))"
    end,
    range(0, 5)
  )
  rows = eval(read_forms("(begin #{text} (list #{join(asks, " ")}))")[0])
  map((r) -> distinct(filter((k) -> k != "", r)), rows)
end

@doc """
missed_in: The functions that raised an error the answer did not name.
"""
def missed_in(seed)
  text = program(seed)
  said = settled(definitions(read_forms(text)))
  seen = seen_all(text)
  filter(
    fn(i)
      answer = get(said, "d#{i}")
      answer[:open] or not every?((k) -> member?(k, answer[:kinds]), seen[i])
    end,
    range(0, 5)
  )
end

test "every kind a generated program really raises was said"
  seeds = range(1, 201)
  assert filter((s) -> missed_in(s) != [], seeds) == []
  assert length(retsu::flat_map(seeds, (s) -> flatten(seen_all(program(s))))) >
    300
end

@doc """
main: Says which errors each definition of a file may raise.
"""
def main()
  if length(argv) < 1
    raise(:usage, "blue explain --raises FILE [--kind KIND]")
  end
  own = definitions(forms_of(argv[0]))
  known = settled(gathered(own, []))
  asked = argv_get(1, "")
  shown = filter(
    fn(e)
      asked == "" or
        member?(asked, get(known, e[0])[:kinds]) or
        get(known, e[0])[:open]
    end,
    map_entries(own)
  )
  write_stdout(unlines(map((e) -> line_of(e[0], get(known, e[0])), shown)))
end
