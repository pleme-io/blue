{ lib, pkgs, substrate, root, embedSources, extraNativeBuildInputs ? [ ] }:

let
  cache = import "${substrate}/lib/build/rust/workspace-test-cache.nix" { inherit lib; };
  workspace = lib.importTOML (root + "/Cargo.toml");
  rows = import ./rust-tests-off.nix;
  off = map (r: r.crate) rows.membersOff;
  members = lib.filter (m: !(lib.elem (baseNameOf m) off)) workspace.workspace.members;
  others = lib.filter (p: builtins.pathExists (root + "/${p}")) (lib.attrNames (lib.filterAttrs
    (n: _: !(lib.elem n [ "crates" "target" ".git" "result" ]))
    (builtins.readDir root)));
  seedInputs = [ pkgs.git pkgs.stdenv.cc ];
  nativeBuildInputs = seedInputs ++ [ pkgs.duckdb ] ++ extraNativeBuildInputs;
  seed = cache.mkTestSeed pkgs {
    inherit root members;
    name = "blue";
    nativeBuildInputs = seedInputs;
  };
  checkOf = member:
    let crate = baseNameOf member;
    in lib.nameValuePair "rust-test-${crate}" (cache.mkMemberTests pkgs {
      inherit root member seed others nativeBuildInputs;
      name = "blue";
      skip = map (r: r.test) (rows.testsOff.${crate} or [ ]);
      env = { BLUE_EMBED_SOURCES = embedSources; BLUE_TEST_SKIP = "allow"; };
    });
  checks = lib.listToAttrs (map checkOf members);
  runOf = gate: r:
    let
      base = cache.mkMemberTests pkgs {
        inherit root seed nativeBuildInputs;
        name = "blue";
        member = "crates/${r.crate}";
        others = others ++ lib.optionals (r.workspace or false) members;
        env = { BLUE_EMBED_SOURCES = embedSources; BLUE_TEST_SKIP = "allow"; };
      };
      selection = if r.workspace or false then [ "--workspace" ] else [ "-p" r.crate ];
      cargoArgs = [ "test" "--frozen" ] ++ lib.optional (r.noRun or false) "--no-run" ++ selection
        ++ lib.concatMap (t: [ "--test" t ]) (r.targets or [ ]);
      harnessArgs = (r.filters or [ ]) ++ lib.concatMap (s: [ "--skip" s ]) (r.skip or [ ]);
    in
    base.overrideAttrs (_: {
      pname = "prepush-${gate}-${r.crate}";
      buildPhase = ''
        runHook preBuild
        set -o pipefail
        cargo ${lib.escapeShellArgs cargoArgs} -- ${lib.escapeShellArgs harnessArgs} 2>&1 | tee "$TMPDIR/test.log"
        passed=$(grep -c '^test .* ok$' "$TMPDIR/test.log" || true)
        runHook postBuild
      '';
    });
  gates = lib.mapAttrs
    (gate: runs: pkgs.linkFarm "prepush-${gate}" (lib.imap0 (i: r: { name = "${toString i}-${r.crate}"; path = runOf gate r; }) runs))
    (import ./prepush-gates.nix);
in
{
  inherit seed checks gates;
  all = pkgs.linkFarm "blue-rust-tests" (lib.mapAttrsToList (name: path: { inherit name path; }) checks);
}
