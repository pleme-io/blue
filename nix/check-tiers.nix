{
  inherit (builtins.fromJSON (builtins.readFile ./ship-tier.json)) ship suite;

  postMerge = [
    "hello-virt32-qemu"
    "bench-ratchet"
  ];

  budget.enforce = false;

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
