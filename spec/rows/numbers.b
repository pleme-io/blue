# Numbers: literals, the arithmetic operators, the numeric built-ins, and the
# okite decisions about them. Integer overflow is an error on every evaluator
# and in every build profile (G5, tatara-lisp-eval 0.3.64); it used to wrap in
# a release build and panic in a debug one.

row("numbers.int.literal", "42", value("42"), covers("form:42"))
row("numbers.int.underscores", "1_000_000", value("1000000"))
row("numbers.int.negative", "-7", value("-7"), covers("form:-x"))
row("numbers.float.literal", "3.5", value("3.5"), covers("form:3.5"))
row("numbers.float.keeps_point", "2.0", value("2.0"))
row("numbers.float.exponent", "1e3", value("1000.0"))
row("numbers.float.exponent.signed", "2.5e-3", value("0.0025"))
row("numbers.add", "1 + 2", value("3"), covers("op:+"))
row("numbers.add.mixed", "1 + 0.5", value("1.5"))
row("numbers.sub", "10 - 4", value("6"), covers("op:-"))
row("numbers.sub.left_assoc", "1 - 2 - 3", value("-4"))
row("numbers.mul", "6 * 7", value("42"), covers("op:*"))
row("numbers.precedence", "2 + 3 * 4", value("14"))
row("numbers.parens", "(2 + 3) * 4", value("20"))
row("numbers.div.float", "7 / 2", value("3.5"), covers("op:/", "okite:D0008"))
row("numbers.div.exact_stays_int", "6 / 2", value("3"))
row("numbers.div.quarter", "1 / 4", value("0.25"))
row("numbers.div.by_zero", "1 / 0", fails(:eval, "division by zero"))
row("numbers.mod", "7 % 3", value("1"), covers("op:%"))
row("numbers.mod.euclidean", "-7 % 3", value("2"))

row("numbers.overflow.mul", "9223372036854775807 * 2", fails(:eval, "overflow"))

row("numbers.to_int.out_of_range", "to_int(1e300)", value("nil"))

row(
  "numbers.to_int_bang.out_of_range",
  "to_int!(1e300)",
  fails(:eval, "overflow")
)

row(
  "numbers.overflow.catchable",
  "try(9223372036854775807 * 2, catch(_e(), :caught))",
  value(":caught")
)

row("numbers.overflow.add", "9223372036854775807 + 1", fails(:eval, "overflow"))
row("numbers.overflow.floor", "floor(9.9e300)", fails(:eval, "overflow"))

row(
  "numbers.overflow.sub",
  "0 - 9223372036854775807 - 2",
  fails(:eval, "overflow")
)

row(
  "numbers.overflow.abs",
  "abs(0 - 9223372036854775807 - 1)",
  fails(:eval, "overflow"),
  covers("builtin:abs")
)

row("numbers.lt", "1 < 2", value("true"), covers("op:<"))
row("numbers.le", "2 <= 2", value("true"), covers("op:<="))
row("numbers.gt", "3 > 2", value("true"), covers("op:>"))
row("numbers.ge", "3 >= 4", value("false"), covers("op:>="))

row(
  "numbers.lt.string_refused",
  "\"a\" < \"b\"",
  fails(:eval, "expected number")
)

row("numbers.abs", "abs(-3)", value("3"), covers("builtin:abs"))
row("numbers.abs.float", "abs(-2.5)", value("2.5"))
row("numbers.acos", "acos(1)", value("0.0"), covers("builtin:acos"))
row("numbers.asin", "asin(0)", value("0.0"), covers("builtin:asin"))
row("numbers.atan", "atan(0)", value("0.0"), covers("builtin:atan"))
row("numbers.atan2", "atan2(0, 1)", value("0.0"), covers("builtin:atan2"))
row("numbers.ceiling", "ceiling(2.1)", value("3"), covers("builtin:ceiling"))

row(
  "numbers.compare",
  "[compare(1, 2), compare(2, 2), compare(\"b\", \"a\")]",
  value("[-1, 0, 1]"),
  covers("builtin:compare")
)

row("numbers.cos", "cos(0)", value("1.0"), covers("builtin:cos"))
row("numbers.dec", "dec(5)", value("4"), covers("builtin:dec"))
row("numbers.exp", "exp(0)", value("1.0"), covers("builtin:exp"))
row("numbers.expt", "expt(2, 10)", value("1024"), covers("builtin:expt"))
row("numbers.floor", "floor(7 / 2)", value("3"), covers("builtin:floor"))
row("numbers.gcd", "gcd(12, 18)", value("6"), covers("builtin:gcd"))
row("numbers.hypot", "hypot(3, 4)", value("5.0"), covers("builtin:hypot"))
row("numbers.inc", "inc(5)", value("6"), covers("builtin:inc"))
row("numbers.lcm", "lcm(4, 6)", value("12"), covers("builtin:lcm"))
row("numbers.log", "log(1)", value("0.0"), covers("builtin:log"))
row("numbers.log.base", "log(8, 2)", value("3.0"))
row("numbers.max", "max(1, 5, 3)", value("5"), covers("builtin:max"))
row("numbers.min", "min(4, 2, 8)", value("2"), covers("builtin:min"))

row(
  "numbers.min_max.past_an_int",
  "[min(10000000000000000000.0, 100000000000000000000.0) == 10000000000000000000.0, max(-10000000000000000000.0, -100000000000000000000.0) == -10000000000000000000.0]",
  value("[true, true]")
)

row(
  "numbers.add.negative_zero",
  "reduce((a, b) -> to_s(a + b), 0.0 * -1.0, [0.0 * -1.0])",
  value("\"-0.0\"")
)

row("numbers.mod.builtin", "mod(-7, 3)", value("2"), covers("builtin:mod"))

row(
  "numbers.modulo",
  join_lines(
    ["# waive B0036: the row covers this name itself", "modulo(-7, 3)"]
  ),
  value("2"),
  covers("builtin:modulo")
)

row(
  "numbers.rem",
  join_lines(["# waive B0036: the row covers this name itself", "rem(-7, 3)"]),
  value("2"),
  covers("builtin:rem")
)

row("numbers.round", "round(2.5)", value("3"), covers("builtin:round"))
row("numbers.round.negative_half", "round(-2.5)", value("-3"))
row("numbers.sin", "sin(0)", value("0.0"), covers("builtin:sin"))
row("numbers.sqrt", "sqrt(16)", value("4.0"), covers("builtin:sqrt"))
row("numbers.tan", "tan(0)", value("0.0"), covers("builtin:tan"))
row("numbers.to_float", "to_float(3)", value("3.0"), covers("builtin:to_float"))
row("numbers.to_int", "to_int(3.9)", value("3"), covers("builtin:to_int"))
row("numbers.to_int.string", "to_int(\"42\")", value("42"))
row("numbers.to_int.not_a_number", "to_int(\"12x\")", value("nil"))

row(
  "numbers.to_int_bang",
  "to_int!(\"12\")",
  value("12"),
  covers("builtin:to_int!")
)

row(
  "numbers.truncate",
  "truncate(-3.7)",
  value("-3"),
  covers("builtin:truncate")
)

row("numbers.bit_and", "bit_and(12, 10)", value("8"), covers("builtin:bit_and"))
row("numbers.bit_or", "bit_or(12, 10)", value("14"), covers("builtin:bit_or"))
row("numbers.bit_xor", "bit_xor(12, 10)", value("6"), covers("builtin:bit_xor"))
row("numbers.bit_not", "bit_not(0)", value("-1"), covers("builtin:bit_not"))

row(
  "numbers.shift_left",
  "[shift_left(1, 4), shift_left(1, 63)]",
  value("[16, -9223372036854775808]"),
  covers("builtin:shift_left")
)

row(
  "numbers.shift_right",
  "shift_right(-8, 1)",
  value("-4"),
  covers("builtin:shift_right")
)

row(
  "numbers.shift_right_logical",
  "shift_right_logical(-1, 60)",
  value("15"),
  covers("builtin:shift_right_logical")
)

row(
  "numbers.float_to_bits",
  "map(float_to_bits, [1.0, 0.0 * -1.0, 0.1])",
  value("[4607182418800017408, -9223372036854775808, 4591870180066957722]"),
  covers("builtin:float_to_bits")
)

row(
  "numbers.float_to_bits.one",
  "float_to_bits(1.0)",
  value("4607182418800017408"),
  covers("builtin:float_to_bits")
)

row(
  "numbers.a_minus_before_a_zero_keeps_its_sign",
  "to_s(-0.0)",
  value("\"-0.0\"")
)

row(
  "numbers.float_from_bits.a_nan_keeps_its_bits",
  join_lines(
    [
      "bits = [4607182418800017408, 9221120237041095220, -1, 1]",
      "[float_from_bits(bits[0]), map((n) -> float_to_bits(float_from_bits(n)), bits) == bits]"
    ]
  ),
  value("[1.0, true]"),
  covers("builtin:float_from_bits")
)

row("numbers.shift.distance", "shift_left(1, 64)", fails(:eval, "0..=63"))

row(
  "numbers.wrapping_add",
  "wrapping_add(9223372036854775807, 1)",
  value("-9223372036854775808"),
  covers("builtin:wrapping_add")
)

row(
  "numbers.wrapping_sub",
  "wrapping_sub(shift_left(1, 63), 1)",
  value("9223372036854775807"),
  covers("builtin:wrapping_sub")
)

row(
  "numbers.wrapping_mul",
  "wrapping_mul(4294967296, 4294967296)",
  value("0"),
  covers("builtin:wrapping_mul")
)

row(
  "numbers.unsigned_less",
  "[unsigned_less?(1, -1), unsigned_less?(-1, 1)]",
  value("[true, false]"),
  covers("builtin:unsigned_less?")
)

row("numbers.unsigned_less.minus_one", "unsigned_less?(1, -1)", value("true"))

row(
  "numbers.unsigned_div",
  "unsigned_div(-1, 2)",
  value("9223372036854775807"),
  covers("builtin:unsigned_div")
)

row(
  "numbers.unsigned_mod",
  "unsigned_mod(-1, 16)",
  value("15"),
  covers("builtin:unsigned_mod")
)

row(
  "numbers.unsigned_div.zero",
  "unsigned_div(1, 0)",
  fails(:eval, "division by zero")
)
