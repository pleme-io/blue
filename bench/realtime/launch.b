@moduledoc """
launch: runs one measured command beside the scene sink. The cab bench writes
this file with a Bluefile of two schedulers into its work directory, so the sink
(its own process, never counted) and the measured run (another process) wait on
two threads. argv: the blue, the sink program, the port file, the capture file,
then the command, where the word `{scene}` becomes the sink's address.

    with_scene(["run", "{scene}"], "127.0.0.1:9") #=> ["run", "127.0.0.1:9"]
"""

@doc """
with_scene: The command with the word `{scene}` replaced by the sink's address.

    with_scene([], "a") #=> []
"""
def with_scene(command, addr)
  map(
    fn(w)
      if w == "{scene}"
        addr
      else
        w
      end
    end,
    command
  )
end

@doc """
port_of: The port in a file, when it is there.
"""
def port_of(file, tries)
  if path_exists(file) and trim(read_file(file)) != ""
    trim(read_file(file))
  elsif tries == 0
    raise(:bench, "the scene sink wrote no port to #{file}")
  else
    receive({never: :_}, 100)
    port_of(file, tries - 1)
  end
end

@doc """
main: Starts the listener, and then the program that is measured.
"""
def main()
  blue = argv[0]
  file = argv[2]
  spawn(
    fn()
      exec_within(
        3_600_000,
        blue,
        "run",
        "--quiet",
        "--allow",
        "host",
        argv[1],
        file
      )
    end,
    []
  )
  addr = "127.0.0.1:#{port_of(file, 300)}"
  cap = exec_capture(*with_scene(drop(4, argv), addr))
  write_file(argv[3], json_write({status: cap.status, stderr: cap.stderr}))
end

test "only the scene word is replaced"
  assert with_scene(%w[a {scene} b], "x:1") == %w[a x:1 b]
end
