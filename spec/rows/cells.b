# Typed cells (docs/PURE-BLUE.md L1): the one place a value changes. A cell is
# read with cell_get and replaced with cell_put; a name is never rebound.

row(
  "cells.get_what_was_put_in",
  join_lines(["c = cell(1)", "cell_get(c)"]),
  value("1"),
  covers("builtin:cell", "builtin:cell_get")
)

row(
  "cells.put_replaces_and_answers_the_new_value",
  join_lines(["c = cell(1)", "r = cell_put(c, 2)", "[r, cell_get(c)]"]),
  value("[2, 2]"),
  covers("builtin:cell_put")
)

row(
  "cells.a_closure_shares_the_cell_it_holds",
  join_lines(
    [
      "c = cell(0)",
      "bump = () -> cell_put(c, cell_get(c) + 1)",
      "bump()",
      "bump()",
      "cell_get(c)"
    ]
  ),
  value("2")
)

row(
  "cells.a_cell_holds_any_value",
  join_lines(["c = cell([1, 2])", "cell_put(c, {a: 1})", "cell_get(c)"]),
  value("{a: 1}")
)

row(
  "cells.predicate",
  join_lines(["[cell?(cell(1)), cell?(1), cell?(nil)]"]),
  value("[true, false, false]"),
  covers("builtin:cell?")
)

row(
  "cells.a_number_belongs_to_one_cell",
  join_lines(
    [
      "a = cell(1)",
      "b = cell(1)",
      "n = cell_number(a)",
      "cell_put(a, 2)",
      "[n == cell_number(a), n == cell_number(b), integer?(n)]"
    ]
  ),
  value("[true, false, true]"),
  covers("builtin:cell_number")
)

row(
  "cells.reading_a_non_cell_raises_a_type_error",
  join_lines(
    ["caught = begin", "  cell_get(1)", "rescue e", "  e.kind", "end", "caught"]
  ),
  value(":type_error")
)

row(
  "cells.captured_rebind.refused",
  join_lines(
    [
      "def probe()",
      "  x = 1",
      "  f = () -> x",
      "  x = 2",
      "  [f(), x]",
      "end",
      "",
      "probe"
    ]
  ),
  diagnoses(["B0102"]),
  covers("rule:B0102")
)

row(
  "cells.captured_rebind.fixed_into_a_cell",
  join_lines(
    [
      "def probe()",
      "  x = 1",
      "  f = () -> x",
      "  x = 2",
      "  [f(), x]",
      "end",
      "",
      "probe"
    ]
  ),
  fixes(
    join_lines(
      [
        "def probe()",
        "  x = cell(1)",
        "  f = () -> cell_get(x)",
        "  cell_put(x, 2)",
        "  [f(), cell_get(x)]",
        "end",
        "",
        "probe"
      ]
    )
  )
)

row(
  "cells.captured_rebind.the_cell_keeps_its_meaning",
  join_lines(
    [
      "def probe()",
      "  x = cell(1)",
      "  f = () -> cell_get(x)",
      "  cell_put(x, 2)",
      "  [f(), cell_get(x)]",
      "end",
      "",
      "probe"
    ]
  ),
  value("[2, 2]")
)

row(
  "cells.captured_rebind.after_the_last_closure_is_not_refused",
  join_lines(
    [
      "def probe()",
      "  x = 1",
      "  x = 2",
      "  f = () -> x",
      "  [f(), x]",
      "end",
      "",
      "probe"
    ]
  ),
  value("[2, 2]")
)

row(
  "cells.captured_rebind.of_a_parameter_is_refused",
  join_lines(
    [
      "def probe(x)",
      "  f = () -> x",
      "  x = 2",
      "  [f(), x]",
      "end",
      "",
      "probe(1)"
    ]
  ),
  diagnoses(["B0102"])
)

row(
  "cells.captured_rebind.a_read_before_a_blocks_own_definition_moves_into_the_cell",
  join_lines(
    [
      "def probe(v)",
      "  tries = 1",
      "  report = () -> tries",
      "  out = case v",
      "  when :again",
      "    tries = tries + 1",
      "    tries",
      "  else",
      "    0",
      "  end",
      "  tries = 10",
      "  [report(), out]",
      "end",
      "",
      "probe(:again)"
    ]
  ),
  fixes(
    join_lines(
      [
        "def probe(v)",
        "  tries = cell(1)",
        "  report = () -> cell_get(tries)",
        "  out = case v",
        "  when :again",
        "    tries = cell_get(tries) + 1",
        "    tries",
        "  else",
        "    0",
        "  end",
        "  cell_put(tries, 10)",
        "  [report(), out]",
        "end",
        "",
        "probe(:again)"
      ]
    )
  )
)

row(
  "cells.captured_rebind.a_read_before_a_blocks_own_definition_keeps_its_meaning",
  join_lines(
    [
      "def probe(v)",
      "  tries = cell(1)",
      "  report = () -> cell_get(tries)",
      "  out = case v",
      "  when :again",
      "    tries = cell_get(tries) + 1",
      "    tries",
      "  else",
      "    0",
      "  end",
      "  cell_put(tries, 10)",
      "  [report(), out]",
      "end",
      "",
      "probe(:again)"
    ]
  ),
  value("[10, 2]")
)

row(
  "cells.captured_rebind.a_read_in_an_arm_that_defines_nothing_moves_into_the_cell",
  join_lines(
    [
      "def probe(v)",
      "  base = 1",
      "  show = () -> base",
      "  out = case v",
      "  when :a",
      "    base = 5",
      "    () -> base",
      "  else",
      "    () -> base * 100",
      "  end",
      "  base = 2",
      "  [show(), out()]",
      "end",
      "",
      "probe(:b)"
    ]
  ),
  fixes(
    join_lines(
      [
        "def probe(v)",
        "  base = cell(1)",
        "  show = () -> cell_get(base)",
        "  out = case v",
        "  when :a",
        "    base = 5",
        "    () -> base",
        "  else",
        "    () -> cell_get(base) * 100",
        "  end",
        "  cell_put(base, 2)",
        "  [show(), out()]",
        "end",
        "",
        "probe(:b)"
      ]
    )
  )
)

row(
  "cells.captured_rebind.a_counter_reads_the_outer_name_before_its_own",
  join_lines(
    [
      "def probe()",
      "  n = 0",
      "  bump = fn()",
      "    n = n + 1",
      "    n",
      "  end",
      "  peek = () -> n",
      "  n = 5",
      "  [peek(), bump()]",
      "end",
      "",
      "probe"
    ]
  ),
  fixes(
    join_lines(
      [
        "def probe()",
        "  n = cell(0)",
        "  bump = fn()",
        "    n = cell_get(n) + 1",
        "    n",
        "  end",
        "  peek = () -> cell_get(n)",
        "  cell_put(n, 5)",
        "  [peek(), bump()]",
        "end",
        "",
        "probe"
      ]
    )
  )
)

row(
  "cells.captured_rebind.a_counter_in_a_cell_keeps_its_meaning",
  join_lines(
    [
      "def probe()",
      "  n = cell(0)",
      "  bump = fn()",
      "    n = cell_get(n) + 1",
      "    n",
      "  end",
      "  peek = () -> cell_get(n)",
      "  cell_put(n, 5)",
      "  [peek(), bump()]",
      "end",
      "",
      "probe"
    ]
  ),
  value("[5, 6]")
)

row(
  "cells.captured_rebind.a_closure_that_reads_before_defining_is_refused",
  join_lines(
    [
      "def probe()",
      "  n = 0",
      "  bump = fn()",
      "    n = n + 1",
      "    n",
      "  end",
      "  a = bump()",
      "  n = 5",
      "  [a, bump(), n]",
      "end",
      "",
      "probe"
    ]
  ),
  diagnoses(["B0102"])
)

row(
  "cells.captured_rebind.a_read_that_may_be_either_name_is_refused",
  join_lines(
    [
      "def probe(c)",
      "  n = 0",
      "  seen = n",
      "  f = fn()",
      "    if c",
      "      n = 5",
      "    end",
      "    n",
      "  end",
      "  n = 1",
      "  [seen, f()]",
      "end",
      "",
      "probe(false)"
    ]
  ),
  diagnoses(["B0102"])
)

row(
  "cells.captured_rebind.a_read_that_may_be_either_name_is_moved_by_hand",
  join_lines(
    [
      "def probe(c)",
      "  n = 0",
      "  seen = n",
      "  f = fn()",
      "    if c",
      "      n = 5",
      "    end",
      "    n",
      "  end",
      "  n = 1",
      "  [seen, f()]",
      "end",
      "",
      "probe(false)"
    ]
  ),
  fixes(
    join_lines(
      [
        "def probe(c)",
        "  n = 0",
        "  seen = n",
        "  f = fn()",
        "    if c",
        "      n = 5",
        "    end",
        "    n",
        "  end",
        "  n = 1",
        "  [seen, f()]",
        "end",
        "",
        "probe(false)"
      ]
    )
  )
)

row(
  "cells.captured_rebind.a_nested_def_is_its_own_name",
  join_lines(
    [
      "def probe()",
      "  step = 1",
      "  g = fn()",
      "    def step()",
      "      5",
      "    end",
      "    step()",
      "  end",
      "  step = 2",
      "  [g(), step]",
      "end",
      "",
      "probe"
    ]
  ),
  value("[5, 2]")
)

row(
  "cells.captured_rebind.a_later_def_is_a_rebind",
  join_lines(
    [
      "def probe()",
      "  step = 1",
      "  g = () -> step",
      "  def step()",
      "    5",
      "  end",
      "  procedure?(g())",
      "end",
      "",
      "probe"
    ]
  ),
  diagnoses(["B0102"])
)

row(
  "cells.captured_rebind.a_set_in_a_closure_is_moved_by_hand",
  join_lines(
    [
      "def probe()",
      "  x = 1",
      "  get = () -> x",
      "  put = () -> set!(x, 5)",
      "  x = 2",
      "  put()",
      "  get()",
      "end",
      "",
      "probe"
    ]
  ),
  fixes(
    join_lines(
      [
        "def probe()",
        "  x = 1",
        "  get = () -> x",
        "  put = () -> set!(x, 5)",
        "  x = 2",
        "  put()",
        "  get()",
        "end",
        "",
        "probe"
      ]
    )
  )
)

row(
  "cells.captured_rebind.a_set_of_a_closures_own_name_keeps_the_fix",
  join_lines(
    [
      "def probe()",
      "  x = 1",
      "  f = () -> x",
      "  g = fn()",
      "    x = 0",
      "    set!(x, 3)",
      "    x",
      "  end",
      "  x = 2",
      "  [f(), g(), x]",
      "end",
      "",
      "probe"
    ]
  ),
  fixes(
    join_lines(
      [
        "def probe()",
        "  x = cell(1)",
        "  f = () -> cell_get(x)",
        "  g = fn()",
        "    x = 0",
        "    set!(x, 3)",
        "    x",
        "  end",
        "  cell_put(x, 2)",
        "  [f(), g(), cell_get(x)]",
        "end",
        "",
        "probe"
      ]
    )
  )
)

row(
  "cells.captured_rebind.a_set_in_a_case_arm_is_moved_by_hand",
  join_lines(
    [
      "def probe(v)",
      "  x = 1",
      "  get = () -> x",
      "  case v",
      "  when :a",
      "    set!(x, 5)",
      "  end",
      "  x = 2",
      "  get()",
      "end",
      "",
      "probe(:a)"
    ]
  ),
  fixes(
    join_lines(
      [
        "def probe(v)",
        "  x = 1",
        "  get = () -> x",
        "  case v",
        "  when :a",
        "    set!(x, 5)",
        "  end",
        "  x = 2",
        "  get()",
        "end",
        "",
        "probe(:a)"
      ]
    )
  )
)

row(
  "cells.captured_rebind.a_destructured_definition_is_refused",
  join_lines(
    [
      "def probe()",
      "  [a, x] = [1, 2]",
      "  f = () -> x",
      "  x = 3",
      "  [f(), a]",
      "end",
      "",
      "probe"
    ]
  ),
  diagnoses(["B0102"])
)

row(
  "cells.captured_rebind.a_destructured_definition_is_moved_by_hand",
  join_lines(
    [
      "def probe()",
      "  [a, x] = [1, 2]",
      "  f = () -> x",
      "  x = 3",
      "  [f(), a]",
      "end",
      "",
      "probe"
    ]
  ),
  fixes(
    join_lines(
      [
        "def probe()",
        "  [a, x] = [1, 2]",
        "  f = () -> x",
        "  x = 3",
        "  [f(), a]",
        "end",
        "",
        "probe"
      ]
    )
  )
)

row(
  "cells.captured_rebind.a_keyed_destructured_definition_is_moved_by_hand",
  join_lines(
    [
      "def probe(m)",
      "  {name:} = m",
      "  f = () -> name",
      "  name = \"b\"",
      "  f()",
      "end",
      "",
      "probe({name: \"a\"})"
    ]
  ),
  fixes(
    join_lines(
      [
        "def probe(m)",
        "  {name:} = m",
        "  f = () -> name",
        "  name = \"b\"",
        "  f()",
        "end",
        "",
        "probe({name: \"a\"})"
      ]
    )
  )
)

row(
  "cells.captured_rebind.a_set_in_a_loop_after_its_closure_is_refused",
  join_lines(
    [
      "def probe()",
      "  x = 0",
      "  fs = []",
      "  i = 0",
      "  while(",
      "    i < 3,",
      "    begin(set!(x, i), set!(fs, append(fs, [() -> x])), set!(i, i + 1))",
      "  )",
      "  map((f) -> f(), fs)",
      "end",
      "",
      "probe"
    ]
  ),
  diagnoses(["B0102"])
)

row(
  "cells.captured_rebind.a_loop_that_never_sets_what_its_closure_reads_is_not_refused",
  join_lines(
    [
      "def run_now(f)",
      "  f()",
      "end",
      "",
      "def probe()",
      "  base = 1",
      "  out = []",
      "  i = 0",
      "  while(",
      "    i < 3,",
      "    begin(set!(out, append(out, [run_now(() -> base)])), set!(i, i + 1))",
      "  )",
      "  out",
      "end",
      "",
      "probe"
    ]
  ),
  value("[1, 1, 1]")
)

row(
  "cells.captured_rebind.a_closure_made_after_its_loop_is_not_refused",
  join_lines(
    [
      "def probe()",
      "  x = 0",
      "  i = 0",
      "  while(i < 3, begin(set!(x, x + i), set!(i, i + 1)))",
      "  total = () -> x",
      "  total()",
      "end",
      "",
      "probe"
    ]
  ),
  value("3")
)

row(
  "cells.a_cell_is_equal_to_itself_alone",
  join_lines(
    [
      "c = cell(1)",
      "r = {at: c}",
      "[c == c, r == {at: c}, c == cell(1), member?(c, [cell(1), c]), length(distinct([c, c]))]"
    ]
  ),
  value("[true, true, false, true, 1]")
)
