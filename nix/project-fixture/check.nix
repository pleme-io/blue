# `checks.project-fixture`: the project engine (nix/project.nix), read back
# from a built project.
#
# The fixture's own checks (its bidama test, collisions, the lock gates, its
# `check` word) are inputs, so each is built and must pass. The runner must run
# the package's tests. Then `gate.b` reads the runs' outputs and the app's.
#
# `src` is a parameter so a red run can point the SAME gate at a broken copy of
# the fixture, with a built `blue`, and no rebuild of blue itself.
#
# Red runs, 2026-09-24, each on a scratch copy of the fixture with a built
# `blue`, each red naming its fault:
#   - a run that ignores RUN_OUT     "run first: the program wrote nothing into $RUN_OUT"
#   - `second` writing first + 2     "FAIL a run reads the run it names through RUN_READS"
#   - checks/smoke.b with no tests   "…smoke.b: no `test` blocks, so nothing was tested"
#   - the package defining `unique`  bidama-collisions: (("unique" ("fixture" "shuugou")))
# and at evaluation, each a `lib.project:` error naming it:
# `tool("no-such-tool-xyz")`, a lock key `service` no word lowers,
# `check("bidama-collisions", …)`, and `needs("no-such-pkg", …)`.
# The unbroken copy: "4 test(s): 4 passed, 0 failed".
{ pkgs, blue, engine, src, appliance }:

let
  fx = engine.projectFor { inherit pkgs blue src appliance; };
  twice = builtins.tryEval (engine.projectFor { inherit pkgs blue src appliance; postMerge = [ "smoke" ]; }).checks;
  tierOf = enable: engine.projectFor { inherit pkgs blue src appliance; assurance = { inherit enable; checks = [ "bidama-collisions" "project" ]; }; };
  off = tierOf false;
  on = tierOf true;
  assuranceRow = builtins.tryEval (engine.projectFor { inherit pkgs blue src appliance; assurance.checks = [ "smoke" ]; }).checks;
  assurancePostMerge = builtins.tryEval (engine.projectFor { inherit pkgs blue src appliance; postMerge = [ "bidama-collisions" ]; assurance.checks = [ "bidama-collisions" ]; }).checks;
  members = pkgs.lib.splitString "\n" off.assuranceChecks.project.buildCommand;
in
assert pkgs.lib.assertMsg (!(off.checks ? bidama-collisions) && !(off.checks ? project) && off.assuranceChecks ? bidama-collisions && off.assuranceChecks ? project && off.checks ? smoke)
  "project-fixture: an assurance check stays in checks while the tier is off: checks ${builtins.toJSON (builtins.attrNames off.checks)}";
assert pkgs.lib.assertMsg (!(pkgs.lib.elem "echo ${fx.checks.bidama-collisions} >> $out" members))
  "project-fixture: the project aggregate builds an assurance check while the tier is off";
assert pkgs.lib.assertMsg (on.checks ? bidama-collisions && on.checks ? project && on.checks ? smoke && !(on.checks ? deep))
  "project-fixture: assurance.enable = true does not return the tier to checks: ${builtins.toJSON (builtins.attrNames on.checks)}";
assert pkgs.lib.assertMsg (builtins.attrNames fx.checks == builtins.attrNames on.checks)
  "project-fixture: a project that declares no assurance tier and one whose tier is on hold different checks";
assert pkgs.lib.assertMsg (!assuranceRow.success) "project-fixture: assurance naming a check row was accepted; a row's stage is its tier";
assert pkgs.lib.assertMsg (!assurancePostMerge.success) "project-fixture: assurance naming a post-merge check was accepted; a check holds one tier";
assert pkgs.lib.assertMsg (fx.postMergeNames == [ "deep" ] && fx.postMergeChecks ? deep && !(fx.checks ? deep) && fx.checks ? smoke)
  "project-fixture: the {stage: :post_merge} row is the post-merge tier, out of checks: postMergeNames ${builtins.toJSON fx.postMergeNames}";
assert pkgs.lib.assertMsg (!twice.success) "project-fixture: postMerge naming a check row was accepted; a row's stage is its tier";
assert pkgs.lib.assertMsg (fx.checks ? app-greet-checks && !(pkgs.lib.hasInfix "/bin/blue check" fx.packages.greet.buildCommand))
  "project-fixture: the app greet runs blue check when it builds; an app is the core and its source, and its check is checks.app-greet-checks";
pkgs.runCommand "project-fixture" { } ''
  : ${pkgs.lib.concatStringsSep " " (pkgs.lib.attrValues fx.checks)}
  : ${fx.postMergeChecks.deep}
  GREET_OUT=$PWD/greet ${fx.apps.greet.program}
  test "${fx.apps.greet.program}" = "${fx.packages.greet}/bin/greet"
  GREET_OUT=$PWD/greet-installed ${fx.packages.greet}/bin/greet
  cmp greet greet-installed
  test -x ${fx.packages.hello}/bin/hello
  if grep -aq figlet ${fx.packages.hello}/bin/hello; then figlet_on_path=yes; else figlet_on_path=no; fi
  test "$figlet_on_path" = ${if pkgs.stdenv.isLinux then "yes" else "no"} || { echo "project-fixture: tool(\"figlet\", %i[linux]) is $figlet_on_path on PATH here" >&2; exit 1; }
  ${fx.packages.appliance-hello}/bin/hello > appliance
  : ${pkgs.lib.optionalString pkgs.stdenv.isLinux "${fx.packages.appliance-hello-image}"}
  ${fx.runner}/bin/project-fixture test ${src + "/bidamas/fixture/fixture.b"} > runner.log
  FIRST=${fx.packages.first} SECOND=${fx.packages.second} GREET=$PWD/greet APPLIANCE=$PWD/appliance \
    FRONTEND=${fx.checks.frontend-console-declared} \
    BLUE_PATH=${fx.bluePath} ${blue}/bin/blue test ${./gate.b} > $out
''
