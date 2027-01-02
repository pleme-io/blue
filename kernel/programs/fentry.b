use("kaaneru/bpf", %i[declare_map emit helper kernel_read])

@doc """
EVENTS: The processes that opened a file.
"""
EVENTS = declare_map(:fentry_events, :ringbuf, 0, 0, 65536)

@doc """
on_open: Tells which process opens a file, from two sources.
"""
def on_open(_ctx)
  task = helper(:get_current_task)
  emit(
    EVENTS,
    [
      helper(:get_current_pid_tgid),
      kernel_read(task, "task_struct", ["pid"], 4)
    ]
  )
  0
end
