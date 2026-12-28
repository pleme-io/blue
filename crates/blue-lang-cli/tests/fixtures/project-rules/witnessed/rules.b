def called?(form, name)
  list?(form) and
    form != nil and
    symbol?(first(form)) and
    to_s(first(form)) == name
end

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
