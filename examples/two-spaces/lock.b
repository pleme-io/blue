@moduledoc """
lock: one decision, proved once and run in every space. `next_phase` is Peterson's
lock for two sides, as plain blue: no type, no ownership word, no memory regime.
The frontend space explores it as a machine and proves its claims. The backend
space compiles the same definition for each door, and for the kernel. `main`
prints what this door answers for every step the machine can take, so `proof.b`
compares the doors over all of them, not over a sample.

    blue run lock.b
    blue run lock.b -- --kernel
"""

use("gurafu", [:reach])
use("kaaneru/bpf", %i[compile packet_int packet_len xdp_aborted])
use("retsu")
use("tesuto/tansaku", [:prove])

@doc """
IDLE: The phase of a side that wants nothing.
"""
IDLE = 0

@doc """
ASKS: The phase of a side that asks for the lock.
"""
ASKS = 1

@doc """
WAITS: The phase of a side that waits for its turn.
"""
WAITS = 2

@doc """
HOLDS: The phase of a side that holds the lock.
"""
HOLDS = 3

@doc """
next_phase: the phase side `me` moves to from `mine`, given the other side's phase and whose turn it is to go first; the same phase when it must wait.

    next_phase(2, 0, 1, 0) #=> 3
    next_phase(2, 2, 1, 0) #=> 2
"""
def next_phase(mine, other, turn, me)
  if mine == HOLDS
    IDLE
  elsif mine == WAITS
    if other == IDLE or turn == me
      HOLDS
    else
      WAITS
    end
  else
    mine + 1
  end
end

@doc """
step: side `me` moves, or nil when it must wait. Going from asking to waiting gives the turn away.

    step(0, {phases: [1, 0], turn: 0}) #=> {phases: [2, 0], turn: 1}
"""
def step(me, s)
  mine = s[:phases][me]
  other = s[:phases][1 - me]
  next = next_phase(mine, other, s[:turn], me)
  if next != mine
    {
      phases: if me == 0
        [next, other]
      else
        [other, next]
      end,
      turn: if mine == ASKS
        1 - me
      else
        s[:turn]
      end
    }
  end
end

@doc """
START: Both sides idle, with the first one to go.
"""
START = {phases: [0, 0], turn: 0}

@doc """
machine: the lock as tansaku explores it, over the step it is given.

    prove(machine(step), {deadlock: :refused})[:verdict] #=> :proved
"""
def machine(step)
  held = (side) -> (s) -> s[:phases][side] == HOLDS
  asked = (side) -> (s) -> s[:phases][side] == ASKS
  {
    start: [START],
    moves: (_s) -> [0, 1],
    step:,
    always: [["one holder", (s) -> s[:phases] != [HOLDS, HOLDS]]],
    sometimes: [["zero holds", held(0)], ["one holds", held(1)]],
    eventually: [
      ["zero is served", asked(0), held(0)],
      ["one is served", asked(1), held(1)]
    ]
  }
end

@doc """
questions: every [mine, other, turn, me] the lock is ever asked, over all the states it reaches.

    member?([0, 0, 0, 0], questions) #=> true
"""
def questions()
  states = reach(
    [START],
    (s) -> filter((n) -> n != nil, map((me) -> step(me, s), [0, 1]))
  )
  retsu::flat_map(
    states,
    fn(s)
      map((me) -> [s[:phases][me], s[:phases][1 - me], s[:turn], me], [0, 1])
    end
  )
end

@doc """
in_kernel: The next phase of a side, worked out as the kernel would.
"""
def in_kernel(ctx)
  if packet_len(ctx) >= 4
    next_phase(
      packet_int(ctx, 0, 1),
      packet_int(ctx, 1, 1),
      packet_int(ctx, 2, 1),
      packet_int(ctx, 3, 1)
    )
  else
    xdp_aborted
  end
end

@doc """
answers: the next phase for each question, from the compiled kernel program when `kernel` is set, else from this door.

    answers(false, [[2, 0, 1, 0]]) #=> [3]
"""
def answers(kernel, asked)
  if kernel
    program = compile(
      "lock.b",
      {entry: :in_kernel, kind: :xdp, on_fault: xdp_aborted}
    )
    map((q) -> kaaneru::bpf::run(program, {packet: q}).ret, asked)
  else
    map((q) -> next_phase(q[0], q[1], q[2], q[3]), asked)
  end
end

@doc """
main: Prints the answers to every question, from blue or from the kernel.
"""
def main()
  asked = questions
  write_stdout(
    json_stringify([length(asked), answers(argv == ["--kernel"], asked)])
  )
end

test "the lock is proved over every state it reaches: one holder, no deadlock, and whoever asks is served"
  assert prove(machine(step), {deadlock: :refused})[:verdict] == :proved
end

test "the kernel answers every step the lock can take as this door does"
  asked = questions
  assert length(asked) > 20
  assert answers(true, asked) == answers(false, asked)
end
