@moduledoc """
gbnf: grammar/blue.gbnf, blue's canonical grammar (`kiwari::canonical`) as
GBNF, the grammar llama.cpp holds a model's output to, and its tests:
llama.cpp reads it and accepts a sample of the formatted corpus under it,
blue reads each sampled program, and a spelling a B-code refuses is refused.

    size(sample(%w[a b c d e f g h i])) #=> 2
"""

use("kiwari", %i[blue render])
use("retsu", %i[flat_map size])
use("tesuto", [:needs_blue])

@doc """
main: Writes blue's grammar for one kind of reader.
"""
def main()
  write_file(getenv("GEN_OUT", "grammar/blue.gbnf"), render(blue, "blue.gbnf"))
end

@doc """
root: The repository.
"""
def root()
  getenv("GEN_ROOT", ".")
end

@doc """
sample: Every eighth program, from the first: a spread across the corpus's
directories that llama.cpp's validator, which follows every parse of a
prefix at once, judges in seconds.

    sample(%w[a b c d e f g h i]) #=> %w[a i]
    sample([]) #=> []
"""
def sample(files)
  map((i) -> files[i], range(0, size(files), 8))
end

@doc """
short_programs: The corpus programs of at most 40 lines, sorted: spec, the
bidamas and the examples, as `blue fmt` writes them.
"""
def short_programs()
  sort_keyed(
    (p) -> p,
    filter(
      fn(p)
        ends_with?(p, ".b") and size(split(read_file(p), line_break)) <= 41
      end,
      flat_map(
        map((d) -> path_join(root, d), %w[spec bidamas examples]),
        walk_dir
      )
    )
  )
end

@doc """
grammar_file: That grammar in a file, for the tests.
"""
def grammar_file()
  path = path_join(temp_dir("gbnf"), "blue.gbnf")
  write_file(path, render(blue, "blue.gbnf"))
  path
end

@doc """
verdict: llama.cpp's verdict on a program under the grammar: :valid, :invalid, or the
validator's own words when it could not read the grammar.
"""
def verdict(grammar, file)
  r = exec_capture("llama-gbnf-validator", grammar, file)
  if contains?(r.stdout, "Input string is valid")
    :valid
  elsif contains?(r.stdout, "Input string is invalid")
    :invalid
  else
    "#{r.stdout}#{r.stderr}"
  end
end

@doc """
program: A program in a file, for the tests.
"""
def program(name, text)
  path = path_join(temp_dir("gbnf-programs"), name)
  write_file(path, text)
  path
end

test "llama.cpp and blue both read the GBNF and accept a corpus program", {
  kind: :rendering
}
  needs_blue(self_exe)
  grammar = grammar_file
  picked = sample(short_programs)
  assert size(picked) >= 4
  assert map((p) -> [p, verdict(grammar, p)], picked) ==
    map((p) -> [p, :valid], picked)
  assert map((p) -> [p, exec_capture(self_exe, "ast", p).status], picked) ==
    map((p) -> [p, 0], picked)
end

test "llama.cpp refuses `a && b` under the GBNF and accepts `a and b`", {
  kind: :rendering
}
  grammar = grammar_file
  assert verdict(grammar, program("and.b", unlines(["a and b"]))) == :valid
  assert verdict(grammar, program("ampersands.b", unlines(["a && b"]))) ==
    :invalid
end
