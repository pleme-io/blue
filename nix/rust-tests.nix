{ lib, pkgs, substrate, root, embedSources, pinnedSources ? "", libllvm ? "", extraNativeBuildInputs ? [ ] }:

let
  cache = import "${substrate}/lib/build/rust/workspace-test-cache.nix" { inherit lib; };
  workspace = lib.importTOML (root + "/Cargo.toml");
  rows = import ./rust-tests-off.nix;
  off = map (r: r.crate) rows.membersOff;
  members = lib.filter (m: !(lib.elem (baseNameOf m) off)) workspace.workspace.members;
  others = lib.filter (p: builtins.pathExists (root + "/${p}")) (lib.attrNames (lib.filterAttrs
    (n: _: !(lib.elem n [ "crates" "target" ".git" "result" ]))
    (builtins.readDir root)));
  corpus = map (p: lib.removePrefix "${toString root}/" (toString p))
    (lib.fileset.toList (lib.fileset.fileFilter (f: f.hasExt "b") (root + "/crates")));
  reads = { blue-lang-kiwari = corpus; };
  testFeatures = {
    blue-lang-runtime = [ "threshold" ];
    blue-lang-cli = [ "threshold" "heapless" ];
  };
  testEnv = { BLUE_EMBED_SOURCES = embedSources; BLUE_TEST_SKIP = "allow"; } // lib.optionalAttrs (pinnedSources != "") { pins = pinnedSources; } // lib.optionalAttrs (libllvm != "") { BLUE_LIBLLVM = libllvm; };
  seedInputs = [ pkgs.git pkgs.stdenv.cc ];
  nativeBuildInputs = seedInputs ++ [ pkgs.duckdb pkgs.procps ] ++ extraNativeBuildInputs;
  seed = cache.mkTestSeed pkgs {
    inherit root members;
    name = "blue";
    nativeBuildInputs = seedInputs;
  };
  checkOf = member:
    let crate = baseNameOf member;
    in lib.nameValuePair "rust-test-${crate}" (cache.mkMemberTests pkgs {
      inherit root member seed nativeBuildInputs;
      seedMode = "copy";
      others = others ++ reads.${crate} or [ ];
      name = "blue";
      skip = map (r: r.test) (lib.filter (r: !(r ? systems) || lib.elem pkgs.stdenv.hostPlatform.system r.systems) (rows.testsOff.${crate} or [ ]));
      testArgs = lib.concatMap (f: [ "--features" f ]) (testFeatures.${crate} or [ ]);
      env = testEnv;
    });
  checks = lib.listToAttrs (map checkOf members);
  runOf = gate: r:
    let
      base = cache.mkMemberTests pkgs {
        inherit root seed nativeBuildInputs;
        seedMode = "copy";
        name = "blue";
        member = "crates/${r.crate}";
        others = others ++ lib.optionals (r.workspace or false) members;
        env = testEnv;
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
  against = patches: { crate ? "blue-lang-test", targets ? [ "conformance" ] }:
    cache.mkMemberTests pkgs {
      inherit root others nativeBuildInputs patches;
      seedMode = "copy";
      seed = cache.mkTestSeed pkgs {
        inherit root members patches;
        name = "blue";
        nativeBuildInputs = seedInputs;
      };
      name = "blue";
      member = "crates/${crate}";
      testArgs = lib.concatMap (t: [ "--test" t ]) targets;
      env = testEnv;
    };
  gates = lib.mapAttrs
    (gate: runs: pkgs.linkFarm "prepush-${gate}" (lib.imap0 (i: r: { name = "${toString i}-${r.crate}"; path = runOf gate r; }) runs))
    (import ./prepush-gates.nix);
in
{
  inherit seed checks gates against;
  all = pkgs.linkFarm "blue-rust-tests" (lib.mapAttrsToList (name: path: { inherit name path; }) checks);
}
