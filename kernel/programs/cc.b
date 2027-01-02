use("kaaneru/bpf", %i[declare_map map_add])

@doc """
INITS: How many connections began this way.
"""
INITS = declare_map(:cc_inits, :array, 4, 8, 1)

@doc """
SSTHRESH: How much may be under way after a loss.
"""
SSTHRESH = 2

@doc """
init: Counts a new connection.
"""
def init(_ctx)
  map_add(INITS, 0, 1)
  0
end

@doc """
ssthresh: How much may be under way after a loss.
"""
def ssthresh(_ctx)
  SSTHRESH
end

@doc """
undo: How much may be under way when the loss was none.
"""
def undo(_ctx)
  SSTHRESH
end

@doc """
avoid: Does nothing when a jam threatens.
"""
def avoid(_ctx)
  0
end
