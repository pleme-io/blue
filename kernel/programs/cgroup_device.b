use("kaaneru/bpf", %i[ctx_int declare_map map_add])

@doc """
ASKED: How often a device was asked for.
"""
ASKED = declare_map(:device_asked, :array, 4, 8, 1)

@doc """
MEM_MAJOR: The number of the memory devices.
"""
MEM_MAJOR = 1

@doc """
ZERO_MINOR: The number of `/dev/zero` among them.
"""
ZERO_MINOR = 5

@doc """
no_dev_zero: Lets every device through but `/dev/zero`.
"""
def no_dev_zero(ctx)
  map_add(ASKED, 0, 1)
  if ctx_int(ctx, 4, 4) == MEM_MAJOR and ctx_int(ctx, 8, 4) == ZERO_MINOR
    0
  else
    1
  end
end
