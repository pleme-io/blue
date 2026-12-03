{
  membersOff = [
    {
      crate = "blue-lang-wasm";
      why = "its engine tests need the wasm32 target and lld, which the test seed's toolchain does not carry; gen/proof.b names it unproven for the same reason, and cargo test runs it in the dev shell";
    }
  ];
  testsOff = {
    blue-lang-pkg = [
      {
        test = "every_bidama_passes_its_own_tests";
        why = "1054 s, and since the split every bidama passes its own tests in its own repository's CI; the pre-push distribution gate skipped it for the same cost. It returns when the bidamas left in blue are retired and the test reads only blue's own tree";
      }
    ];
    blue-lang-cli = [
      {
        test = "a_program_slow_only_by_cheap_calls_records_once_then_runs_without_the_store";
        why = "a wall-clock test (a stored result must cost 20 ms or more): on a loaded machine the first run passes the bar and is recorded; it returns when the memo decision is tested by its counted cost, not elapsed time";
      }
    ];
    blue-lang-runtime = [
      {
        test = "a_witness_sees_the_sys_words_as_the_host_s_only_where_the_build_lacks_them";
        why = "in the per-crate build the dev-dependency cycle (runtime -> pkg -> runtime) links a second runtime whose host words the interpreter binds, so HOST is false while write_file resolves; it returns when the witness reads one runtime's registry, or the cycle is cut";
      }
    ];
  };
}
