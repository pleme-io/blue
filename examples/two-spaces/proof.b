@moduledoc """
proof: the lock of `lock.b` gives one answer in every space. The questions are
every step the machine can take, so the doors are compared over all of them.
Each native door's receipt must say native code answered, since a door that
hands every call to the walker agrees with it and proves nothing.
"""

use("shisutemu", %i[blue_exe status_of stdout_of])
use("tesuto", [:skip_for])

@doc """
held: where a file the check declares is: under `GEN_ROOT` in the sandbox, else in the project directory.
"""
def held(name)
  path_join(getenv("GEN_ROOT", "."), name)
end

@doc """
answered: what `file` prints on a door, with its receipt.
"""
def answered(door, file)
  receipt = path_join(temp_dir("two-spaces"), "door.json")
  ran = exec_capture(
    blue_exe,
    "run",
    "--quiet",
    "--door",
    door,
    "--door-receipt",
    receipt,
    file
  )
  assert status_of(ran) == 0
  {said: stdout_of(ran), receipt: json_read(read_file(receipt))}
end

@doc """
needs_native_doors: end the test as skipped on a blue that ships no native door.
"""
def needs_native_doors()
  file = path_join(temp_dir("two-spaces"), "one.b")
  write_program(file, unlines(["def main()", "  nil", "end"]))
  ran = exec_capture(blue_exe, "run", "--quiet", "--door", "heapless", file)
  skip_for(
    if status_of(ran) != 0
      "this blue is the core host, which has no native door"
    end
  )
end

test "the vm and the walker give one answer over every step"
  walker = answered("walker", held("lock.b"))
  assert length(json_read(walker[:said])[1]) == json_read(walker[:said])[0]
  assert answered("vm", held("lock.b"))[:said] == walker[:said]
end

@doc """
natively: the walker's answers beside what each door says, where every door's receipt names `next_phase` and counts at least one native answer for each step.
"""
def natively(doors)
  walker = answered("walker", held("lock.b"))[:said]
  steps = json_read(walker)[0]
  runs = map((door) -> answered(door, held("lock.b")), doors)
  assert every?((r) -> r[:said] == walker, runs)
  assert every?((r) -> r[:receipt]["answered"] >= steps, runs)
  assert every?(
    (r) -> member?("%root/next_phase", r[:receipt]["constructs"]),
    runs
  )
end

test "heapless and Cranelift code answer every step as the walker does, and the receipts say native code answered"
  needs_native_doors
  natively(%w[heapless cranelift])
end

test "LLVM code answers every step as the walker does, and its receipt says so"
  needs_native_doors
  skip_for(
    if getenv("BLUE_LIBLLVM", "") == ""
      "BLUE_LIBLLVM names no LLVM, so the llvm door hands every call to the walker"
    end
  )
  natively(["llvm"])
end

test "the comparison can say no: a lock that skips the wait answers differently"
  broken = path_join(temp_dir("two-spaces"), "broken.b")
  text = read_file(held("lock.b"))
  rude = replace(text, "other == IDLE or turn == me", "other == other")
  assert rude != text
  write_program(broken, rude)
  assert answered("walker", broken)[:said] !=
    answered("walker", held("lock.b"))[:said]
end
