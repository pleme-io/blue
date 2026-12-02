# waive B0085: rendering debt recorded 2026-11-13: no test of this generator declared kind: :rendering feeds its output to the output's reader yet
use("mokuroku", %i[graph_home graph_table])

write_file(
  getenv("GEN_OUT", "docs/verbs/contracts.tsv"),
  graph_table(graph_home(getenv("BLUE_PATH", "")), "contracts.tsv")
)
