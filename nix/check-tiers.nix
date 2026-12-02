{
  postMerge = [
    "hello-virt32-qemu"
    "bench-ratchet"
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
