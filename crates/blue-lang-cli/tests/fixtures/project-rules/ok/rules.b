# Fixture rules for blue-lang-cli/tests/project_rules.rs.

# A call to `loud(x)` at the top of a definition's body: write `quiet(x)`.
@doc """
loud_call: Finds a definition that only calls the loud word.
"""
def loud_call(form)
  body = if list?(form) and length(form) > 2
    form[2]
  end
  if list?(body) and
      body != nil and
      symbol?(first(body)) and
      to_s(first(body)) == "loud"
    [
      {
        at: [2],
        message: "loud(x) is quiet(x)",
        fix: quote
          quiet(unquote(body[1]))
        end
      }
    ]
  else
    []
  end
end

# A top-level `todo()` call: write `done()`.
@doc """
todo_call: Finds a call that is still to be written.
"""
def todo_call(form)
  if list?(form) and
      form != nil and
      symbol?(first(form)) and
      to_s(first(form)) == "todo"
    [
      {
        at: [0],
        message: "a todo is left",
        help: "finish it",
        fix: quote
          done
        end
      }
    ]
  else
    []
  end
end
