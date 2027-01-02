@doc """
called?: Whether a form calls a word of this name.
"""
def called?(form, name)
  list?(form) and
    form != nil and
    symbol?(first(form)) and
    to_s(first(form)) == name
end

@doc """
loud_call: Finds a call of the loud word and quiets it.
"""
def loud_call(form)
  if called?(form, "loud")
    [
      {
        at: [],
        message: "loud(x) is quiet(x)",
        fix: quote
          quiet(unquote(form[1]))
        end
      }
    ]
  else
    []
  end
end

@doc """
still_loud: Finds the same call, with a repair that leaves it loud.
"""
def still_loud(form)
  if called?(form, "loud")
    [
      {
        at: [],
        message: "too loud",
        fix: quote
          loud(2)
        end
      }
    ]
  else
    []
  end
end
