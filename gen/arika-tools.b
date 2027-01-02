# waive B0085: rendering debt recorded 2026-11-13: no test of this generator declared kind: :rendering feeds its output to the output's reader yet
use("shisutemu", %i[blue_exe status_of stderr_of stdout_of])

@doc """
main: Writes the tools that the word search offers.
"""
def main()
  out = getenv("GEN_OUT", "docs/arika-tools.json")
  r = exec_capture(blue_exe, "arika", "tools")
  if status_of(r) != 0
    raise(:arika, stderr_of(r))
  end
  write_file(out, stdout_of(r))
  true
end
