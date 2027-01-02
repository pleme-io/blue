@moduledoc """
proof: the zero-trust edge gateway end to end, the composite held to the
monolith. The composite runs each frame through the kernel (edge.b compiled
to BPF on the pure machine) and the admitted requests through the gateway
on a native door; the monolith answers the same traffic with edge.b's
`admits?` and the gateway, both on the walker. Every answer must agree.
"""

use("retsu", [:flat_map])
use("shisutemu", %i[blue_exe status_of stderr_of stdout_of])

@doc """
TRAFFIC: The packets and requests the proof sends through.
"""
TRAFFIC = [
  [64, 443, "a", "GET /index.html"],
  [64, 23, "a", "GET /telnet"],
  [3, 443, "b", "GET /runt"],
  [64, 443, "b", "GET /../etc/passwd"],
  [64, 443, "a", "GET /a"],
  [64, 443, "a", "GET /b"],
  [64, 443, "b", "PUT /x"]
]

@doc """
SERVED: What the gateway must answer to them.
"""
SERVED = "[\"GET /index.html\", \"refused\", \"GET /a\", \"limited\", \"refused\"]"

@doc """
held: where a file the check declares is: under `GEN_ROOT` in the sandbox,
else in the project directory.
"""
def held(name)
  path_join(getenv("GEN_ROOT", "."), name)
end

@doc """
blue: a run of blue with `args`, under the extra environment `env`.
"""
def blue(env, args)
  exec_with_env(*append([env, blue_exe], args))
end

@doc """
edge: what edge.b answers the traffic's frames, on the kernel or the walker.
"""
def edge(kernel)
  frames = flat_map(TRAFFIC, (t) -> [to_s(t[0]), to_s(t[1])])
  ran = blue(
    [],
    append(
      ["run", "--quiet", "--door", "walker", held("edge.b"), "--"],
      if kernel
        append(["--kernel"], frames)
      else
        frames
      end
    )
  )
  assert status_of(ran) == 0
  json_read(stdout_of(ran))
end

@doc """
requests: the gateway's arguments for the traffic the edge admitted.
"""
def requests(admitted)
  flat_map(
    range(0, length(TRAFFIC)),
    fn(i)
      if admitted[i]
        [TRAFFIC[i][2], TRAFFIC[i][3]]
      else
        []
      end
    end
  )
end

@doc """
gateway: the gateway's run of `args` on `door`: its capture and its door
receipt, with crash traces written under `traces`.
"""
def gateway(door, traces, args)
  receipt = path_join(temp_dir("gateway-receipt"), "door.json")
  ran = blue(
    [["BLUE_TRACE_DIR", traces]],
    append(
      [
        "run",
        "--quiet",
        "--door",
        door,
        "--door-receipt",
        receipt,
        held("gateway.b"),
        "--"
      ],
      args
    )
  )
  {ran:, receipt: json_read(read_file(receipt))}
end

test "the kernel answers every frame as the walker answers admits?"
  assert edge(true) == edge(false)
  assert edge(true) == [true, false, false, true, true, true, true]
end

test "every native door serves the admitted traffic as the monolith does"
  args = requests(edge(true))
  monolith = gateway("walker", temp_dir("traces"), requests(edge(false)))
  assert stdout_of(monolith[:ran]) == SERVED
  natives = map(
    (door) -> gateway(door, temp_dir("traces"), args),
    %w[heapless cranelift native]
  )
  assert every?((n) -> status_of(n[:ran]) == 0, natives)
  assert every?((n) -> stdout_of(n[:ran]) == SERVED, natives)
  assert every?((n) -> n[:receipt]["answered"] > 0, natives)
end

test "a request that crashed the worker replays the same way"
  traces = temp_dir("traces")
  gateway("walker", traces, requests(edge(true)))
  crashes = filter((f) -> ends_with?(f, ".json"), ls(traces))
  assert length(crashes) == 2
  replays = map((trace) -> blue([], ["replay", trace]), crashes)
  assert every?((r) -> status_of(r) == 0, replays)
  assert every?((r) -> contains?(stdout_of(r), "reproduced"), replays)
end

test "the gateway's hold is real: with no capability it is refused"
  ran = blue(
    [],
    ["run", "--quiet", "--allow", "none", held("gateway.b"), "--", "a", "GET /"]
  )
  assert status_of(ran) != 0
  assert contains?(stderr_of(ran), "environment")
end

test "the plugin is sealed: its floor in the lock is empty, inside the ceiling"
  caps = json_read(read_file(held("Bluefile.lock")))["capabilities"]
  assert caps["packages"]["sekisho"] == []
  assert caps["ceiling"] == %w[process filesystem environment]
end
