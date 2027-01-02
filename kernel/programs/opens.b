use("kaaneru/bpf", %i[declare_map emit helper])

@doc """
EVENTS: The processes that opened a file.
"""
EVENTS = declare_map(:opens_events, :ringbuf, 0, 0, 65536)

@doc """
on_open: Tells which process opens a file.
"""
def on_open(ctx)
  emit(EVENTS, [helper(:get_current_pid_tgid), 7])
  0
end
