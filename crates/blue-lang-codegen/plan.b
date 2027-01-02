@moduledoc """
plan: the codegen's SYMBOL layer, in tatara-lisp where symbols belong
(operator, 2026-12-19: "the codegen layer would probably be simplified
if it had a tatara-lisp layer to handle symbols and macros and
metaprogramming"). The IR is already an s-expression; this program
walks it and answers a RESOLVED PLAN — offsets computed, operators
named as plan keywords, nil and the record tag decided HERE. The Rust
side only EMITS the plan through cranelift: no string matching, no
layout maps, no symbol knowledge.

    plan_inst("iadd", ["a", "b"]) == [:op, :iadd, "a", "b"]
"""

use("kyohi", [:raised])

@doc """
nil_word: the reserved word — nil IS this i64; a literal naming it is
refused. The decision lives HERE, in lisp, not in the emitter.

    nil_word() == -9223372036854775808
"""
def nil_word()
  -9_223_372_036_854_775_807 - 1
end

@doc """
record_tag: the low-bits tag that marks a record pointer — decided
here, emitted verbatim.

    record_tag() == 1
"""
def record_tag()
  1
end

@doc """
binops: the builtin names that lower to plain integer ops — the symbol
table the emitter consumes. Adding a builtin is a ROW HERE, not a Rust
match arm.

    get(binops(), "+") == :iadd
"""
def binops()
  {"+" => :iadd, "-" => :isub, "*" => :imul}
end

@doc """
cmpops: the comparison names — widened to 0/1 words at birth (the
register invariant: one word, one i64).

    get(cmpops(), ">") == :icmp_sgt
"""
def cmpops()
  {
    ">" => :icmp_sgt,
    "<" => :icmp_slt,
    ">=" => :icmp_sge,
    "<=" => :icmp_sle,
    "==" => :icmp_eq
  }
end

@doc """
logicals: the boolean words over truthy words.

    get(logicals(), "and") == :band01
"""
def logicals()
  {"and" => :band01, "or" => :bor01, "not" => :bnot01}
end

@doc """
plan_inst: one instruction's resolved plan row — the symbol decision
made here (which op, which words), the emitter's whole knowledge of
the instruction.

    plan_inst("+", [1, 2]) == [:op, :iadd, 1, 2]
"""
def plan_inst(name, words)
  row = get(binops, name)
  if row.nil?
    row = get(cmpops, name)
    if row.nil?
      row = get(logicals, name)
      if row.nil?
        raise(
          :unknown_word,
          join(["the word ", name, " is not in the codegen's symbol table"], "")
        )
      end
    end
  end
  append([:op, row], words)
end

@doc """
plan_field: a field read's resolved plan — the index computed here
against the record's declared field order; the emitter loads at
`8 * index` and never sees a name.

    plan_field("y", ["x", "y"]) == [:load_field, 1]
"""
def plan_field(field, order)
  idx = index_of(field, order, 0)
  if idx.nil?
    raise(:no_such_field, join(["the record has no field ", field], ""))
  else
    [:load_field, idx]
  end
end

@doc """
index_of: The place of a name, or nil.
"""
def index_of(name, names, i)
  if i >= count(names)
    nil
  elsif names[i] == name
    i
  else
    index_of(name, names, i + 1)
  end
end

@doc """
plan_record: a record construction's resolved plan — n words placed at
8*i, the answer tagged. The layout knowledge (field order) rides the
plan, not a Rust side table.

    plan_record(["x", "y"]) == [:make_record, 2, [:layout, "x", "y"]]
"""
def plan_record(order)
  row = append([:layout], order)
  append([:make_record, count(order)], [row])
end

@doc """
main: Prints how small operations are turned into code.
"""
def main()
  write_stdout(
    json_write(
      [plan_inst("+", [1, 2]), plan_field("y", %w[x y]), plan_record(%w[x y])]
    )
  )
end

test "the symbol tables are the codegen's vocabulary"
  assert binops["+"] == :iadd
  assert cmpops[">"] == :icmp_sgt
  assert logicals["not"] == :bnot01
  assert nil_word == -9_223_372_036_854_775_807 - 1
  assert record_tag == 1
end

test "an instruction plans as an op row"
  assert plan_inst("+", [1, 2]) == [:op, :iadd, 1, 2]
  assert plan_inst("<=", [3, 4]) == [:op, :icmp_sle, 3, 4]
end

test "a field read resolves to its index here"
  assert plan_field("y", %w[x y]) == [:load_field, 1]
  assert plan_field("x", %w[x y]) == [:load_field, 0]
end

test "a record plans with its layout riding the plan"
  assert plan_record(%w[x y]) == [:make_record, 2, [:layout, "x", "y"]]
end

test "an unknown word is refused by name"
  e = raised(() -> plan_inst("xor", [1, 2]))
  assert e == :unknown_word
end

test "a field outside the order is refused by name"
  e = raised(() -> plan_field("z", %w[x y]))
  assert e == :no_such_field
end
