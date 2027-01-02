# A package whose own function calls its own helper.
@doc """
sp_helper: Says that the package's own helper answered.
"""
def sp_helper()
  :bidama
end

@doc """
sp_call_helper: Calls the helper of this package.
"""
def sp_call_helper()
  sp_helper
end
