# waive B0085: rendering debt recorded 2026-11-13: no test of this generator declared kind: :rendering feeds its output to the output's reader yet
use("mokuroku", [:package_roots])
use("shisutemu", %i[blue_exe status_of stderr_of])

@doc """
main: Writes the word search's snapshot of every package.
"""
def main()
  roots = package_roots(
    path_join(getenv("GEN_ROOT", "."), "bidamas"),
    getenv("BLUE_PATH", "")
  )
  out = getenv("GEN_OUT", "bidamas/SNAPSHOT.json")
  r = exec_capture(blue_exe, "arika", "emit", "--out", out, *roots)
  if status_of(r) != 0
    raise(:arika, stderr_of(r))
  end
  true
end
