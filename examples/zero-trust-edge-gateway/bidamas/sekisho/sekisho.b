@moduledoc """
sekisho (関所): the gateway's policy plugin, a checkpoint that reads one
request and says whether it passes. It names no host capability, so its
floor in the gateway's lock is empty and it runs under a gateway that
grants none.

    sk_safe?("GET /index.html") #=> true
    sk_safe?("GET /../etc/passwd") #=> false
    sk_within?({"a" => 2}, "a", 2) #=> false
"""

@doc """
sk_get?: whether a request line is a GET of an absolute path.

    sk_get?("GET /a") #=> true
    sk_get?("PUT /a") #=> false
    sk_get?("GET") #=> false
"""
def sk_get?(line)
  cs = chars(line)
  length(line) > 4 and
    cs[0] == "G" and
    cs[1] == "E" and
    cs[2] == "T" and
    cs[3] == " " and
    cs[4] == "/"
end

@doc """
sk_climbs?: whether the characters from `i` on hold two dots in a row, a
step out of the root.

    sk_climbs?(chars("/a/../b"), 0, 7, false) #=> true
    sk_climbs?(chars("/a.b/c"), 0, 6, false) #=> false
"""
def sk_climbs?(cs, i, n, dot)
  if i == n
    false
  elsif cs[i] == "."
    if dot
      true
    else
      sk_climbs?(cs, i + 1, n, true)
    end
  else
    sk_climbs?(cs, i + 1, n, false)
  end
end

@doc """
sk_safe?: whether a request passes the checkpoint: a GET that never climbs
out of the root.

    sk_safe?("GET /a/b") #=> true
"""
def sk_safe?(line)
  sk_get?(line) and not sk_climbs?(chars(line), 0, length(line), false)
end

@doc """
sk_within?: whether a client that `seen` has counted may send one more
request under `limit`.

    sk_within?({}, "a", 2) #=> true
    sk_within?({"a" => 1}, "a", 2) #=> true
"""
def sk_within?(seen, client, limit)
  (get(seen, client) or 0) < limit
end

test "a climb anywhere in the path is refused"
  assert not sk_safe?("GET /a/b/..")
  assert sk_safe?("GET /a/.b")
end

test "only a GET of an absolute path is a GET"
  assert sk_get?("GET /")
  assert not sk_get?("GET x")
  assert not sk_get?("get /a")
end

test "two dots in a row climb, one dot or two apart does not"
  assert sk_climbs?(chars(".."), 0, 2, false)
  assert not sk_climbs?(chars("./."), 0, 3, false)
  assert not sk_climbs?(chars(""), 0, 0, false)
end

test "a client under its budget may send one more, at the budget it may not"
  assert sk_within?({"a" => 0}, "a", 1)
  assert not sk_within?({"a" => 1}, "a", 1)
  assert sk_within?({"a" => 5}, "b", 1)
end
