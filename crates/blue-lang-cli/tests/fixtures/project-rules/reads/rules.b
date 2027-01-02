# A rule that reaches for the filesystem.

@doc """
peek: Reaches for a file, which a rule may not do.
"""
def peek(form)
  read_file("/etc/hosts")
  []
end
