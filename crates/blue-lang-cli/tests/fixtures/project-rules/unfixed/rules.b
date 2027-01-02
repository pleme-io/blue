@doc """
complain: Finds every form and offers no repair.
"""
def complain(form)
  [{at: [], message: "this is wrong"}]
end

@doc """
every_form: Finds every form and offers a repair.
"""
def every_form(form)
  [{at: [], message: "seen", help: "a repair beside it", fix: 1}]
end
