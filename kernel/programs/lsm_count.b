use("kaaneru/bpf", %i[declare_map map_add])

@doc """
OPENS: How many files were opened.
"""
OPENS = declare_map(:lsm_opens, :array, 4, 8, 1)

@doc """
on_file_open: Counts an opened file, and lets it through.
"""
def on_file_open(_ctx)
  map_add(OPENS, 0, 1)
  0
end
