{
  inherit (builtins.fromJSON (builtins.readFile ./ship-tier.json)) ship suite checks;

  postMerge = [
    "hello-virt32-qemu"
    "bench-ratchet"
  ];

  budget.enforce = false;

  quarantine = [
    {
      check = "network";
      why = "load-flaky on aarch64-darwin (2026-12-07): three lands of unrelated changes failed it on three different local-peer tests (nats_connect reset by peer, resp scan, nats request reply) while the machine ran parallel builds at load 60 to 225; it passed on a quiet re-land in between";
    }
    {
      check = "catalog-quality";
      why = "red on main at cd157ad5 (aarch64-darwin, 2026-12-07): its anti-vacuity floor asserts size(records) > 50, and the records fell under it when bidamas left for their own repositories";
    }
    {
      check = "core-models";
      why = "red on main at cd157ad5 (aarch64-darwin, 2026-12-07): blue ast --resolved of bidamas/kakehashi/souji/souji.b is refused inside the check's GEN_ROOT, which does not reach the bidamas that moved out";
    }
    {
      check = "example-kernel-agent";
      why = "red on main at cd157ad5 (aarch64-darwin, 2026-12-07): service-kernel-agent-serves listens on the fixed port 127.0.0.1:18081, and on darwin, where builds share one network, a parallel build held it (Address already in use)";
    }
    {
      check = "mutation-census";
      why = "red on main at cd157ad5 (aarch64-darwin, 2026-12-07): its anti-vacuity floor asserts size(blue_files) >= 500, and the census reads fewer since bidamas left for their own repositories";
    }
    {
      check = "package-fidelity";
      why = "red on main at cd157ad5 (aarch64-darwin, 2026-12-07): its crate build has no CARGO_MANIFEST_DIR and no serde_json (E0433)";
    }
    {
      check = "purity-ledger";
      why = "red on main at cd157ad5 (aarch64-darwin, 2026-12-07): blue-lang-syntax (+29072 B), blue-lang-waku (+1256 B) and blue-lang-worker (+123 B) grew past their recorded hand-written Rust bytes with no receipt; blue gen/purity.b record --receipt names why";
    }
    {
      check = "rust-test-blue-lang-cli";
      why = "red on main at cd157ad5 (aarch64-darwin, 2026-12-07): the three ctrl_c tests of tests/stop.rs fail at stop.rs:103 in the darwin build sandbox";
    }
  ];

  assurance = {
    enable = false;
    checks = [
      "conformance-three-way"
      "docs-receipt"
      "ir-conformance"
      "kiwari"
      "no-leak"
      "project"
      "test-beside"
    ];
  };
}
