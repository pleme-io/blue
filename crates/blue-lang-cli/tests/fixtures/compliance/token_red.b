use("settei")

@doc """
parse_token: Reads a token from a path that is not allowed, and so refuses.
"""
def parse_token(path)
  settei::prescribed("token", path)
end

@doc """
pure_token: Reads a token from a text, and reaches nothing outside.
"""
def pure_token(text)
  json_parse(text)
end

test "a parse that reaches no host does not breach", {
  satisfies: [:nist_ac_6],
  target: pure_token
}
  assert_panics pure_token("{}")
end

test "a breach outside assert_panics ends the test", {
  satisfies: [:nist_ac_6],
  target: parse_token
}
  token = parse_token("/etc/hosts") rescue "swallowed"
  assert token == "swallowed"
end
