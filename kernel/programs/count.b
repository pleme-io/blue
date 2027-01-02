use("kaaneru/bpf", %i[declare_map map_add])

@doc """
HITS: How often something happened.
"""
HITS = declare_map(:hits, :array, 4, 8, 1)

@doc """
on_event: Counts one more.
"""
def on_event(_ctx)
  map_add(HITS, 0, 1)
  0
end
