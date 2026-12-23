row(
  "seam.emit_then_take_is_the_value",
  "seam_take(seam_emit([1, \"two\", 3.5, nil, true, {k: [:a]}]))",
  value("[1, \"two\", 3.5, nil, true, {k: [:a]}]"),
  covers("builtin:seam_emit"),
  covers("builtin:seam_take")
)

row(
  "seam.emit_is_canonical",
  "seam_emit({b: 2, a: 1}) == seam_emit({a: 1, b: 2})",
  value("true")
)

row(
  "seam.emit_of_a_function",
  "seam_emit((x) -> x)",
  fails(:eval, "found a function or host object")
)

row(
  "seam.take_of_text_that_is_not_hex",
  "seam_take(\"zz\")",
  fails(:eval, "not hex")
)

row(
  "seam.take_of_a_truncated_buffer",
  "seam_take(\"0a\")",
  fails(:eval, "seam_take")
)
