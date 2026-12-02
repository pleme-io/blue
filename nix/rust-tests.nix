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
in
{
  inherit seed checks;
  all = pkgs.linkFarm "blue-rust-tests" (lib.mapAttrsToList (name: path: { inherit name path; }) checks);
}
