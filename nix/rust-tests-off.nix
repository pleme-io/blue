{
  membersOff = [ ];
  testsOff = {
    blue-lang-wasm = map (test: {
      inherit test;
      why = "it builds the module for wasm32, and the test seed's toolchain carries neither the wasm32 target nor lld; the check blue-wasm-held runs host/held.mjs on the module the release builds, and cargo test runs all three in the dev shell";
    }) [
      "an_open_program_answers_many_texts_in_an_engine"
      "blue_runs_inside_a_wasm_engine_with_zero_imports"
      "a_blue_instances_linear_memory_round_trips_through_a_fresh_instance"
    ];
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
    ] ++ map (test: {
      inherit test;
      why = "its ./FILE door has the kernel run line 1's /usr/bin/env, which the Linux build sandbox does not carry (NotFound in auto-release run 47338908815); the blue FILE and blue run doors pass there, and cargo test runs every door in the dev shell; it returns when the sandbox carries /usr/bin/env";
    }) [
      "a_shebang_states_the_capabilities_of_its_script"
      "a_script_is_held_to_its_line_one_on_every_door_and_ambient_is_the_off_switch"
      "a_declared_script_is_never_looser_than_an_undeclared_one"
      "a_line_one_blue_cannot_read_is_refused_alike_on_every_door"
      "a_line_one_word_blue_cannot_spell_is_refused_on_every_door_and_kept_as_written"
      "a_comment_on_line_one_ends_its_words_on_every_door_and_stays_as_written"
      "a_shebang_script_runs_directly"
    ] ++ map (test: {
      inherit test;
      systems = [ "aarch64-darwin" ];
      why = "stop.rs:103 fails in the aarch64-darwin build sandbox (2026-12-07, again at 3671c932 on 2026-12-23); it passes on x86_64-linux, so only darwin skips it";
    }) [
      "ctrl_c_stops_blue_run_and_its_children_within_a_second"
      "ctrl_c_stops_one_blue_run_within_a_second_while_others_run"
      "a_blue_run_that_inherits_an_ignored_ctrl_c_keeps_running_with_its_children"
    ] ++ [
      {
        test = "one_program_in_the_cli_and_in_a_page_served_by_blue_gives_one_receipt";
        why = "it builds blue-lang-wasm for wasm32 through that crate's test harness, and the test seed's toolchain carries neither the wasm32 target nor lld (linker `lld` not found), the reason three blue-lang-wasm tests are off; it runs in the dev shell";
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
