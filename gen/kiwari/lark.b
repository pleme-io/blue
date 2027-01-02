@moduledoc """
lark: grammar/blue.lark, blue's canonical grammar (`kiwari::canonical`) as
Lark reads it, and its tests: every formatted program of the corpus parses
under it, and a spelling a B-code refuses does not.

    ends_with?(corpus_roots[0], "spec") #=> true
"""

use("kiwari", %i[blue render])
use("retsu", %i[flat_map size])

@doc """
main: Writes blue's grammar for another kind of reader.
"""
def main()
  write_file(getenv("GEN_OUT", "grammar/blue.lark"), render(blue, "blue.lark"))
end

@doc """
root: Where the corpus is: $GEN_ROOT, where a nix check places its inputs, or the working
directory.
"""
def root()
  getenv("GEN_ROOT", ".")
end

@doc """
corpus_roots: Where the programs are that it must read.
"""
def corpus_roots()
  map((d) -> path_join(root, d), %w[spec bidamas examples])
end

@doc """
corpus: Every blue program under the corpus roots, sorted: each `.b` file and each
Bluefile, as `blue fmt` writes them, since every gate formats them.
"""
def corpus()
  sort_keyed(
    (p) -> p,
    filter(
      (p) -> ends_with?(p, ".b") or ends_with?(p, "/Bluefile"),
      flat_map(corpus_roots, walk_dir)
    )
  )
end

@doc """
pooled: The Python that runs its own `judge` over the files it is given, the
largest first, one process per core the build may use, and prints each answer
that is not empty. A process the machine ends fails the run; a `Pool` waits
for it for ever.
"""
def pooled()
  join_lines(
    [
      "files = sorted(sys.argv[2:], key=lambda f: -os.path.getsize(f))",
      "n = int(os.environ.get('NIX_BUILD_CORES') or 0) or os.cpu_count()",
      "with ProcessPoolExecutor(n, mp.get_context('fork')) as pool:",
      "    for r in pool.map(judge, files):",
      "        if r:",
      "            print(r, flush=True)"
    ]
  )
end

@doc """
imported: The Python libraries `pooled` reads.
"""
def imported()
  join_lines(
    [
      "import sys, os, multiprocessing as mp",
      "from concurrent.futures import ProcessPoolExecutor"
    ]
  )
end

@doc """
judge: The Python that hands each file to Lark's Earley parser under the
grammar and prints each one it refuses, with why, one per line. Lark is a
Python library, so this is its whole host. An Earley parser in Python
reads blue at about 20 lines a second, so the files go to `pooled`.
"""
def judge()
  join_lines(
    [
      imported,
      "import lark",
      "g = lark.Lark(open(sys.argv[1], encoding='utf-8').read(), parser='earley', lexer='dynamic')",
      "def judge(f):",
      "    try:",
      "        g.parse(open(f, encoding='utf-8').read())",
      "        return ''",
      "    except Exception as e:",
      "        return f + ': ' + ' '.join(str(e).split())[:300]",
      pooled
    ]
  )
end

@doc """
grammar_file: That grammar in a file, for the tests.
"""
def grammar_file()
  path = path_join(temp_dir("lark"), "blue.lark")
  write_file(path, render(blue, "blue.lark"))
  path
end

@doc """
refused_by_lark: The files Lark refuses under the canonical grammar, each with why.
"""
def refused_by_lark(files)
  r = exec_capture("python3", "-c", judge, grammar_file, *files)
  if r.status != 0
    raise(:lark, "python3 could not run Lark: #{r.stderr}")
  end
  filter((l) -> l != "", split(r.stdout, line_break))
end

@doc """
program: A program in a file, for the tests.
"""
def program(name, text)
  path = path_join(temp_dir("lark-programs"), name)
  write_file(path, text)
  path
end

test "every formatted corpus file parses under the Lark grammar", {
  kind: :rendering
}
  files = corpus
  assert size(files) >= 100
  assert refused_by_lark(files) == []
end

test "the Lark grammar refuses `a && b` and reads `a and b`", {kind: :rendering}
  words = program("and.b", unlines(["a and b"]))
  symbols = program("ampersands.b", unlines(["a && b"]))
  assert refused_by_lark([words]) == []
  assert size(refused_by_lark([symbols])) == 1
end

test "a judge the machine kills fails the run", {kind: :rendering}
  killed = join_lines(
    [imported, "def judge(f): os.kill(os.getpid(), 9)", pooled]
  )
  file = program("any.b", "1")
  r = exec_capture("python3", "-c", killed, "", file)
  assert r.status != 0
end
