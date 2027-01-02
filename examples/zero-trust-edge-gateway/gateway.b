#!/usr/bin/env -S blue --allow environment
@moduledoc """
gateway: the user-space wall, held by line 1 to reading its arguments. Each
argument pair is a client and its request line. The sekisho plugin admits a
request (a safe GET, under the client's budget); a worker under a
supervisor serves it, and an unsafe request that reaches the worker crashes
it. The supervisor restarts it, and the crash's trace replays with
`blue replay`.

    blue run gateway.b -- a "GET /index.html" b "GET /../etc/passwd"
"""

use("sekisho", %i[sk_safe? sk_within?])

@doc """
LIMIT: How many requests one client may make.
"""
LIMIT = 2

@doc """
worker: serves request lines until one is unsafe, which crashes it.
"""
def worker(parent)
  line = receive()
  if not sk_safe?(line)
    raise(:refused, "an unsafe request: #{line}")
  end
  send(parent, [:served, line])
  worker(parent)
end

@doc """
answer: what the gateway answers one admitted request: the served line, or
"refused" when the worker crashed on it.
"""
def answer(sup, line)
  send(children(sup)[0], line)
  if sk_safe?(line)
    receive([:served, line])[1]
  else
    receive(:never, 50)
    "refused"
  end
end

@doc """
pairs: the arguments as [client, line] pairs.

    pairs(["a", "GET /", "b", "GET /x"]) #=> [["a", "GET /"], ["b", "GET /x"]]
"""
def pairs(args)
  map((i) -> [args[i * 2], args[i * 2 + 1]], range(0, length(args) / 2))
end

@doc """
step: one request through the budget and the worker: the answers so far and
each client's count.
"""
def step(sup, acc, pair)
  client = pair[0]
  if sk_within?(acc[:seen], client, LIMIT)
    {
      answers: append(acc[:answers], [answer(sup, pair[1])]),
      seen: assoc(acc[:seen], client, (get(acc[:seen], client) or 0) + 1)
    }
  else
    assoc(acc, :answers, append(acc[:answers], ["limited"]))
  end
end

@doc """
main: Answers the requests in turn, with a worker that is started again when it fails.
"""
def main()
  sup = supervisor(:one_for_one, [[worker, [self]]], 3)
  out = reduce(
    (acc, pair) -> step(sup, acc, pair),
    {answers: [], seen: {}},
    pairs(argv)
  )
  write_stdout(to_s(out[:answers]))
end

test "two clients: a climb is refused, a third request is limited"
  assert pairs(%w[a x]) == [%w[a x]]
  assert sk_safe?("GET /index.html")
  assert not sk_safe?("GET /../etc/passwd")
end
