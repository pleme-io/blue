# Coroutines (docs/COMPILE-TIME.md L6): a function that stops in the middle,
# hands a value out, and goes on with the value it is sent.

row(
  "coroutines.a_value_goes_out_and_one_comes_in_at_each_stop",
  join_lines(
    [
      "c = coroutine(",
      "  fn(a)",
      "    b = coroutine_yield(a + 1)",
      "    a + b + coroutine_yield(b * 2)",
      "  end",
      ")",
      "first_out = coroutine_resume(c, 1)",
      "before = coroutine_done?(c)",
      "[first_out, before, coroutine_resume(c, 10), coroutine_resume(c, 100), coroutine_done?(c)]"
    ]
  ),
  value("[2, false, 20, 111, true]"),
  covers(
    "builtin:coroutine",
    "builtin:coroutine_done?",
    "builtin:coroutine_resume",
    "builtin:coroutine_yield"
  )
)

row(
  "coroutines.it_stops_under_a_call_and_inside_a_rescue",
  join_lines(
    [
      "def deep(n)",
      "  if n == 0",
      "    coroutine_yield(:stopped)",
      "  else",
      "    n + deep(n - 1)",
      "  end",
      "end",
      "",
      "c = coroutine(",
      "  fn()",
      "    begin",
      "      raise(:odd, \"got #{deep(3)}\")",
      "    rescue e",
      "      e.message",
      "    end",
      "  end",
      ")",
      "[coroutine_resume(c, nil), coroutine_resume(c, 10)]"
    ]
  ),
  value("[:stopped, \"got 16\"]")
)

row(
  "coroutines.two_take_turns",
  join_lines(
    [
      "seen = cell([])",
      "note = (x) -> cell_put(seen, append(cell_get(seen), [x]))",
      "worker = (name) -> coroutine(",
      "  fn()",
      "    note(name)",
      "    coroutine_yield(nil)",
      "    note(name)",
      "  end",
      ")",
      "a = worker(:a)",
      "b = worker(:b)",
      "map((c) -> coroutine_resume(c, nil), [a, b, a, b])",
      "cell_get(seen)"
    ]
  ),
  value("[:a, :b, :a, :b]")
)

row(
  "coroutines.a_stop_inside_a_built_ins_callback_raises",
  join_lines(
    [
      "c = coroutine(() -> map((x) -> coroutine_yield(x), [1]))",
      "coroutine_resume(c, nil) rescue :refused"
    ]
  ),
  value(":refused")
)

row(
  "coroutines.a_stop_outside_of_one_raises",
  "coroutine_yield(1) rescue :refused",
  value(":refused")
)

row(
  "coroutines.one_that_ended_raises_when_resumed",
  join_lines(
    [
      "c = coroutine(() -> 1)",
      "coroutine_resume(c, nil)",
      "coroutine_resume(c, nil) rescue :ended"
    ]
  ),
  value(":ended")
)

row(
  "coroutines.predicate",
  "[coroutine?(coroutine(() -> 1)), coroutine?(1)]",
  value("[true, false]"),
  covers("builtin:coroutine?")
)

row(
  "coroutines.a_process_that_waits_inside_a_built_ins_callback_is_told",
  join_lines(
    [
      "me = self",
      "spawn(() -> send(me, map((_x) -> receive(), [1]) rescue :refused))",
      "receive(:_, 200, :silent)"
    ]
  ),
  value(":refused")
)
