{
  ledgers = [
    { crate = "blue-lang-pkg"; targets = [ "distribution" ]; filters = [ "every_moved_name_is_in_the_ledger" ]; }
    { crate = "blue-lang-fmt"; targets = [ "corpus" ]; filters = [ "no_formatted_line_is_wider_than_the_width_unless_it_must_be" ]; }
  ];
  distribution = [
    { crate = "blue-lang-pkg"; targets = [ "distribution" ]; skip = [ "every_bidama_passes_its_own_tests" ]; }
  ];
  tests = [
    { crate = "blue-lang-cli"; targets = [ "registry_graph" "check_corpus" "verb_graph" "twins" ]; }
    { crate = "blue-lang-pkg"; targets = [ "distribution" ]; }
  ];
  owed = [
    { crate = "blue-lang-cli"; targets = [ "census_owed" "census_undeclared" "census_reuse" ]; }
  ];
  test-targets = [
    { crate = "blue-lang-cli"; workspace = true; noRun = true; }
  ];
}
