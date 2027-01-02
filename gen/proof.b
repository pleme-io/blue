use("gitto", %i[as_tester ask])
use("retsu", %i[first flat_map reject])
use("shisutemu", %i[status_of stderr_of stdout_of])
use("tesuto", [:needs_blue])

@doc """
notes_ref: The git notes ref a suite proof lives under, one note per commit.

    notes_ref #=> "refs/notes/blue-suite"
"""
def notes_ref()
  "refs/notes/blue-suite"
end

@doc """
unproven: The workspace crates a local proof does not run, so CI runs them on a
proven commit: blue-lang-wasm's engine tests need the wasm32 target and lld that
CI's shell carries.

    unproven #=> ["blue-lang-wasm"]
"""
def unproven()
  ["blue-lang-wasm"]
end

@doc """
suite_words: The command a proof stands for: the whole workspace suite but the
unproven crates, the run the operator makes before every land.

    first(suite_words_for("cargo")) #=> "env"
"""
def suite_words()
  suite_words_for(rust_tests)
end

@doc """
rust_tests: How the tiers build Rust's tests (`nix/ship-tier.json`,
`rust.tests`): "nix", each member a `rust-test-<crate>` check cached in the
store, or "cargo", the workspace suite in the dev shell.
"""
def rust_tests()
  path = path_join(getenv("GEN_ROOT", "."), "nix/ship-tier.json")
  json_read(read_file(path))["rust"]["tests"]
end

@doc """
suite_words_for: The suite a proof stands for, by how the tiers build Rust's
tests: every `rust-test-<crate>` check through nix, or the workspace suite but
the unproven crates under cargo.

    suite_words_for("nix") #=> ["nix", "build", "--no-link", ".#rust-tests"]
    first(suite_words_for("cargo")) #=> "env"
"""
def suite_words_for(mode)
  if mode == "cargo"
    append(
      %w[env CARGO_BUILD_JOBS=8 nix develop -c cargo test --workspace],
      flat_map(unproven, (c) -> ["--exclude", c])
    )
  else
    ["nix", "build", "--no-link", ".#rust-tests"]
  end
end

@doc """
test_args: The arguments CI's `cargo test` takes for a commit, from whether its
proof holds: on a proven commit only the unproven crates, since the proof stands
for the rest, and "" when none is left; otherwise the whole suite.

    test_args("false") #=> "--workspace --no-fail-fast"
    test_args("true") #=> "-p blue-lang-wasm --no-fail-fast"
"""
def test_args(proven)
  if proven != "true"
    "--workspace --no-fail-fast"
  elsif unproven == []
    ""
  else
    join(append(flat_map(unproven, (c) -> ["-p", c]), ["--no-fail-fast"]), " ")
  end
end

@doc """
held_elsewhere: The Rust tests a land's `cargo test` leaves to a flake check of
the same land run, because that check runs the same test over the same tree: the
distribution gate's run of every bidama's own tests is the `bidama-test-*`
checks, one per package and level, and kiwari's reader differential is the
`reader-differential` check, the same target with the same arguments. Each row
names the test, the file that defines it, the file that declares the check that
holds it and a text of that declaration. Run 46399590502 spent 3672 s of its
cargo test in the first and 586 s in the second, while its flake-check shards
ran both again.

    map((h) -> h[:test], held_elsewhere)[0] #=> "every_bidama_passes_its_own_tests"
"""
def held_elsewhere()
  reader = {
    defined_in: "crates/blue-lang-kiwari/tests/reader_in_blue.rs",
    held_in: "flake.nix",
    holder: "\"--test\" \"reader_in_blue\""
  }
  [
    {
      test: "every_bidama_passes_its_own_tests",
      defined_in: "crates/blue-lang-pkg/tests/distribution.rs",
      held_in: "nix/project.nix",
      holder: "name = \"bidama-test-${n}\";"
    },
    {
      test: "yomi_lex_agrees_with_the_rust_lexer_over_every_blue_file",
      **reader
    },
    {
      test: "yomi_parse_agrees_with_the_rust_parser_on_every_snippet_of_the_slice",
      **reader
    },
    {test: "yomi_parse_refuses_what_the_rust_parser_refuses", **reader},
    {test: "yomi_parse_reads_a_corpus_file_identically_or_refuses_it", **reader}
  ]
end

@doc """
land_args: The `cargo test` arguments of a run on `ref`: on a land ref the
tests held_elsewhere are skipped, since the land's flake checks run them, unless
`skip` is "off"; on any other ref, main and the nightly among them, the
arguments stand as given, so every test still runs there. Empty arguments stay
empty.

    land_args("--workspace --no-fail-fast", "main", "") #=> "--workspace --no-fail-fast"
    land_args("", "land/x", "") #=> ""
    starts_with?(land_args("--workspace", "land/x", ""), "--workspace -- --skip every_bidama_passes_its_own_tests") #=> true
"""
def land_args(args, ref, skip)
  if args == "" or not starts_with?(ref, "land/") or skip == "off"
    args
  else
    join(
      append(
        [args, "--"],
        flat_map(held_elsewhere, (h) -> ["--skip", h[:test]])
      ),
      " "
    )
  end
end

@doc """
suite_command: The command a proof stands for, as one line of text.
"""
def suite_command()
  command_of(suite_words)
end

@doc """
command_of: A suite's words as one line, without the `env` that only carries
its variables.

    command_of(suite_words_for("cargo")) #=> "CARGO_BUILD_JOBS=8 nix develop -c cargo test --workspace --exclude blue-lang-wasm"
    command_of(suite_words_for("nix")) #=> "nix build --no-link .#rust-tests"
"""
def command_of(words)
  if first(words) == "env"
    join(drop(1, words), " ")
  else
    join(words, " ")
  end
end

@doc """
binaries_in: The test binaries in `cargo test --no-run` output: cargo names
each with one `Executable` line.

    binaries_in(unlines(["  Executable unittests src/lib.rs (a)", "  Executable tests/x.rs (b)"])) #=> 2
    binaries_in(unlines(["   Compiling blue v0.1.0"])) #=> 0
"""
def binaries_in(text)
  count(
    filter((l) -> starts_with?(trim(l), "Executable "), split(text, line_break))
  )
end

@doc """
note_for: The proof a green run leaves: the tree it ran on, the git blob of each
lock, the command, the passing test binaries, the toolchain and the time.

    note_for("t", "f", "c", 3, "rustc 1.0", "now")[:tree] #=> "t"
"""
def note_for(tree, flake, cargo, binaries, rustc, at)
  {
    schema: "blue-suite/1",
    tree:,
    flake_lock: flake,
    cargo_lock: cargo,
    command: suite_command,
    binaries:,
    rustc:,
    at:
  }
end

@doc """
proof_gap: Why a note proves nothing for a commit, or nil when it proves the
suite ran green on that commit's tree with its locks. A missing note, one that
is not JSON, another schema, each differing hash and a command other than the
suite this commit's CI replaces with it are each a gap.

    proof_gap(nil, "t", "f", "c") #=> "the commit carries no refs/notes/blue-suite note"
    proof_gap("{", "t", "f", "c") #=> "the note is not JSON"
"""
def proof_gap(text, tree, flake, cargo)
  note = if text.nil? or trim(text) == ""
    nil
  else
    json_parse(text) rescue :unreadable
  end
  schema = if not note.nil? and note != :unreadable
    json_get(note, :schema) rescue nil
  end
  if note.nil?
    "the commit carries no #{notes_ref} note"
  elsif note == :unreadable
    "the note is not JSON"
  elsif schema != "blue-suite/1"
    "the note is no blue-suite/1 proof"
  elsif json_get(note, :tree) != tree
    "the note proves tree #{to_s(json_get(note, :tree))}, the commit's is #{tree}"
  elsif json_get(note, :flake_lock) != flake
    "the note's flake.lock is #{to_s(json_get(note, :flake_lock))}, the commit's is #{flake}"
  elsif json_get(note, :cargo_lock) != cargo
    "the note's Cargo.lock is #{to_s(json_get(note, :cargo_lock))}, the commit's is #{cargo}"
  elsif json_get(note, :command) != suite_command
    "the note proves `#{to_s(json_get(note, :command))}`, and the suite it stands for is `#{suite_command}`"
  end
end

@doc """
say: Prints one line.
"""
def say(line)
  write_stderr(unlines(["proof: #{line}"]))
end

@doc """
fetch_notes: Fetches the proofs.
"""
def fetch_notes()
  exec_capture("git", "fetch", "-q", "origin", "+#{notes_ref}:#{notes_ref}")
end

@doc """
note_of: The proof of a revision, or nil.
"""
def note_of(rev)
  cap = exec_capture("git", "notes", "--ref=blue-suite", "show", rev)
  if status_of(cap) == 0
    stdout_of(cap)
  end
end

@doc """
gap_at: What a revision's proof does not cover, or nil.
"""
def gap_at(rev)
  proof_gap(
    note_of(rev),
    ask(["rev-parse", "#{rev}^{tree}"]),
    ask(["rev-parse", "#{rev}:flake.lock"]),
    ask(["rev-parse", "#{rev}:Cargo.lock"])
  )
end

@doc """
verify: Print `true` when the commit carries a proof of its own tree and locks,
else `false`, and the gap on stderr. It fetches the notes first; it exits 0
either way, so CI reads the answer rather than a status.
"""
def verify(rev)
  fetch_notes
  gap = gap_at(rev)
  if gap.nil?
    write_stdout("true")
  else
    say(gap)
    write_stdout("false")
  end
end

@doc """
clean?: Whether everything is committed.
"""
def clean?()
  ask(%w[status --porcelain --untracked-files=no]) == ""
end

@doc """
run_suite: Runs every test, and ends when one is red.
"""
def run_suite()
  if exec_check(*suite_words) != 0
    say("the suite is red; no proof is written")
    exit_with(1)
  end
  built = if rust_tests == "cargo"
    exec_capture(*append(suite_words, ["--no-run"]))
  else
    exec_capture("true")
  end
  rustc = trim(
    stdout_of(exec_capture("nix", "develop", "-c", "rustc", "--version"))
  )
  {binaries: binaries_in(stderr_of(built)), rustc:}
end

@doc """
push_notes: Pushes the proofs, and tries again when another was faster.
"""
def push_notes(left)
  if exec_check("git", "push", "-q", "origin", notes_ref) == 0
    0
  elsif left == 0
    1
  else
    say("the notes ref moved on origin; fetching it and adding the note again")
    note = note_of("HEAD")
    fetch_notes
    exec_check(
      "git",
      "notes",
      "--ref=blue-suite",
      "add",
      "-f",
      "-m",
      note,
      "HEAD"
    )
    push_notes(left - 1)
  end
end

@doc """
prove: Run the suite on HEAD and, when green, note the proof on HEAD under
refs/notes/blue-suite and push it. A HEAD that already carries a proof of its
tree is not run again. Tracked changes stop it: the proof names the tree it ran.
"""
def prove()
  if not clean?
    say("tracked files differ from HEAD; commit them, since the proof names HEAD's tree")
    exit_with(1)
  end
  fetch_notes
  tree = ask(%w[rev-parse HEAD^{tree}])
  if gap_at("HEAD").nil?
    say("HEAD already carries a proof of tree #{tree}")
  else
    ran = run_suite
    if not clean? or ask(%w[rev-parse HEAD^{tree}]) != tree
      say("HEAD moved while the suite ran; prove the new HEAD")
      exit_with(1)
    end
    note = json_stringify(
      note_for(
        tree,
        ask(%w[rev-parse HEAD:flake.lock]),
        ask(%w[rev-parse HEAD:Cargo.lock]),
        ran[:binaries],
        ran[:rustc],
        now_rfc3339
      )
    )
    exec_check(
      "git",
      "notes",
      "--ref=blue-suite",
      "add",
      "-f",
      "-m",
      note,
      "HEAD"
    )
    say("noted #{note}")
  end
  if push_notes(2) != 0
    say("the note could not be pushed; CI will run the suite")
    exit_with(1)
  end
end

@doc """
main: Writes a proof, checks one, or tells what must still be tested.
"""
def main()
  if count(argv) == 2 and first(argv) == "--verify"
    verify(argv_get(1))
  elsif count(argv) == 2 and first(argv) == "--test-args"
    write_stdout(test_args(argv_get(1)))
  elsif count(argv) == 3 and first(argv) == "--test-args"
    write_stdout(
      land_args(
        test_args(argv_get(1)),
        argv_get(2),
        getenv("BLUE_LAND_SKIP_HELD", "")
      )
    )
  elsif argv == ["--prove"]
    prove
  else
    say("gen/proof.b --prove | --verify <rev> | --test-args <proven> [<ref>]")
    exit_with(2)
  end
end

test "a proof holds only for the tree and the locks it names"
  note = json_stringify(note_for("t", "f", "c", 165, "rustc 1.0", "now"))
  assert proof_gap(note, "t", "f", "c").nil?
  assert contains?(proof_gap(note, "u", "f", "c"), "tree t")
  assert contains?(proof_gap(note, "t", "g", "c"), "flake.lock")
  assert contains?(proof_gap(note, "t", "f", "d"), "Cargo.lock")
  assert contains?(proof_gap("", "t", "f", "c"), "no refs/notes/blue-suite")
  assert proof_gap("{", "t", "f", "c") == "the note is not JSON"
  assert proof_gap("[1]", "t", "f", "c") == "the note is no blue-suite/1 proof"
  assert proof_gap("{\"schema\":\"x\"}", "t", "f", "c") ==
    "the note is no blue-suite/1 proof"
end

test "a note whose command is not the suite it stands for proves nothing"
  note = json_stringify(note_for("t", "f", "c", 165, "rustc 1.0", "now"))
  assert proof_gap(note, "t", "f", "c").nil?
  other = json_stringify(
    assoc(
      note_for("t", "f", "c", 165, "rustc 1.0", "now"),
      :command,
      "#{suite_command} --exclude blue-lang-test"
    )
  )
  assert other != note
  assert contains?(
    proof_gap(other, "t", "f", "c"),
    "the suite it stands for is"
  )
  bare = json_stringify(
    {schema: "blue-suite/1", tree: "t", flake_lock: "f", cargo_lock: "c"}
  )
  assert contains?(proof_gap(bare, "t", "f", "c"), "the suite it stands for is")
end

test "a proven commit runs only the crates its proof does not cover, and an unproven one the whole suite"
  assert test_args("true") == "-p blue-lang-wasm --no-fail-fast"
  assert test_args("false") == "--workspace --no-fail-fast"
  assert test_args("") == "--workspace --no-fail-fast"
  assert command_of(suite_words_for("cargo")) ==
    "CARGO_BUILD_JOBS=8 nix develop -c cargo test --workspace --exclude blue-lang-wasm"
end

test "a land skips only the tests a flake check of the same run holds, and every other ref runs them"
  whole = test_args("false")
  landed = land_args(whole, "land/batch-x", "")
  assert starts_with?(landed, "#{whole} -- ")
  assert count(split(landed, "--skip ")) == count(held_elsewhere) + 1
  assert every?((h) -> contains?(landed, "--skip #{h[:test]}"), held_elsewhere)
  assert land_args(whole, "main", "") == whole
  assert land_args(whole, "land/x", "off") == whole
  assert land_args("", "land/x", "") == ""
end

test "a held test is defined where its row says, and its check is declared", {
  allow: %i[environment filesystem]
}
  root = getenv("GEN_ROOT", cwd)
  undefined = reject(
    fn(h)
      contains?(read_file(path_join(root, h[:defined_in])), "fn #{h[:test]}()")
    end,
    held_elsewhere
  )
  unheld = reject(
    (h) -> contains?(read_file(path_join(root, h[:held_in])), h[:holder]),
    held_elsewhere
  )
  assert map((h) -> h[:test], undefined) == []
  assert map((h) -> h[:test], unheld) == []
end

test "the note names the command it proves and counts its binaries"
  note = json_parse(json_stringify(note_for("t", "f", "c", 2, "r", "a")))
  assert json_get(note, :command) == suite_command
  assert json_get(note, :binaries) == 2
  assert binaries_in(
    unlines(["  Executable a (x)", "Doc-tests b", "Executable c (y)"])
  ) == 2
end

@doc """
verify_in: Checks the proof in a directory.
"""
def verify_in(work)
  exec_capture(
    "env",
    "-C",
    work,
    self_exe,
    "run",
    "--quiet",
    path_join(getenv("GEN_ROOT", cwd), "gen/proof.b"),
    "--",
    "--verify",
    "HEAD"
  )
end

test "--verify reads the note origin holds for the commit, and a commit with none is not proven"
  needs_blue(self_exe)
  root = path_join(temp_dir("proof"), "proof")
  work = path_join(root, "work")
  mkdir_p(work)
  write_file(path_join(work, "flake.lock"), "{}")
  write_file(path_join(work, "Cargo.lock"), "")
  as_tester(root, %w[init -q --bare -b main origin.git])
  as_tester(work, %w[init -q -b main])
  as_tester(work, %w[add -A])
  as_tester(work, %w[commit -q -m base])
  as_tester(work, ["remote", "add", "origin", path_join(root, "origin.git")])
  as_tester(work, %w[push -q origin main])
  unproven = verify_in(work)
  assert stdout_of(unproven) == "false"
  assert contains?(stderr_of(unproven), "no refs/notes/blue-suite")
  note = json_stringify(
    note_for(
      as_tester(work, %w[rev-parse HEAD^{tree}]),
      as_tester(work, %w[rev-parse HEAD:flake.lock]),
      as_tester(work, %w[rev-parse HEAD:Cargo.lock]),
      1,
      "r",
      "a"
    )
  )
  as_tester(work, ["notes", "--ref=blue-suite", "add", "-m", note, "HEAD"])
  as_tester(work, %w[push -q origin refs/notes/blue-suite])
  as_tester(work, %w[update-ref -d refs/notes/blue-suite])
  assert stdout_of(verify_in(work)) == "true"
  write_file(path_join(work, "Cargo.lock"), "changed")
  as_tester(work, %w[commit -q -am moved])
  assert stdout_of(verify_in(work)) == "false"
  rm_rf(root)
end
