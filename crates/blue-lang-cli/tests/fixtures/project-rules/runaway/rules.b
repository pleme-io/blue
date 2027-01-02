# A rule that never returns, beside one that does.

@doc """
spin: Calls itself and never ends.
"""
def spin(n)
  spin(n + 1)
end

@doc """
spin_forever: A rule that never answers.
"""
def spin_forever(form)
  spin(0)
end

@doc """
every_form: Finds every form it is shown.
"""
def every_form(form)
  [{at: [], message: "seen", fix: 1}]
end
