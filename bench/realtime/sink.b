@moduledoc """
sink: a garasu-scene/1 server that draws nothing, for the cab bench's upload
row. It listens on a free local port, writes the port to the file argv[0]
names, and answers every op ok until a client sends close. It runs as its own
process, so its work is never counted in the measured run's steps or bytes.

    reply_to("pick")["ok"] #=> true
"""

@doc """
reply_to: The answer to one op: an open names the scene and its size; any other op is ok.

    reply_to("open")["scene"] #=> 1
"""
def reply_to(op)
  if op == "open"
    {
      "ok" => true,
      "scene" => 1,
      "width" => 320,
      "height" => 200,
      "scale" => 2.0,
      "monitor" => {"x" => 0, "y" => 0, "width" => 1920, "height" => 1080}
    }
  else
    {"ok" => true}
  end
end

@doc """
frame_size: The bytes one whole frame takes, header line and payload, and its op; nil until the header line has arrived.

    frame_size(text_bytes(unlines(["{}"])))[:size] #=> 3
    frame_size([123]) #=> nil
"""
def frame_size(bytes)
  at = line_at(bytes, 0)
  if at.nil?
    nil
  else
    h = json_read(bytes_text(take(at, bytes)))
    n = h["bytes"] or 0
    {op: h["op"], size: at + 1 + n}
  end
end

@doc """
line_at: Where the next line ends, or nil.
"""
def line_at(bytes, i)
  if i >= count(bytes)
    nil
  elsif bytes[i] == 10
    i
  else
    line_at(bytes, i + 1)
  end
end

@doc """
more: What came so far with more, or nil at the end.
"""
def more(c, acc)
  got = tcp_read(c, 4_194_304)
  if got.nil?
    nil
  elsif count(got) == 0
    net_wait([[c, :read]], 600_000)
    more(c, acc)
  else
    append(acc, got)
  end
end

@doc """
frame: The next whole message, or nil at the end.
"""
def frame(c, acc)
  f = frame_size(acc)
  if f.nil? or count(acc) < f[:size]
    next_acc = more(c, acc)
    if next_acc.nil?
      nil
    else
      frame(c, next_acc)
    end
  else
    {op: f[:op], rest: drop(f[:size], acc)}
  end
end

@doc """
serve: Answers every message until the end.
"""
def serve(c, acc)
  f = frame(c, acc)
  if f.nil?
    :gone
  else
    tcp_write(c, text_bytes(unlines([json_write(reply_to(f[:op]))])))
    if f[:op] == "close"
      :closed
    else
      serve(c, f[:rest])
    end
  end
end

@doc """
accept_one: The next connection.
"""
def accept_one(l)
  c = tcp_accept(l)
  if c.nil?
    net_wait([[l, :read]], 600_000)
    accept_one(l)
  else
    c
  end
end

@doc """
run: Serves one connection after another.
"""
def run(l)
  if serve(accept_one(l), []) != :closed
    run(l)
  end
end

@doc """
main: Listens, and writes its port down.
"""
def main()
  l = tcp_listen("127.0.0.1:0")
  write_file(argv[0], to_s(tcp_port(l)))
  run(l)
end

test "an open names its scene and every other op is ok"
  assert reply_to("open")["width"] == 320
  assert reply_to("close") == {"ok" => true}
end

test "a frame waits for its whole payload"
  head = text_bytes(unlines(["{\"bytes\":3,\"op\":\"mesh\"}"]))
  assert frame_size([]).nil?
  assert frame_size(append(head, text_bytes("ab")))[:size] == 27
  assert frame_size(text_bytes(unlines(["{\"op\":\"close\"}"])))[:op] == "close"
end
