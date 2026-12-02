{
  membersOff = [
    {
      crate = "blue-lang-wasm";
      why = "its engine tests need the wasm32 target and lld, which the test seed's toolchain does not carry; gen/proof.b names it unproven for the same reason, and cargo test runs it in the dev shell";
    }
  ];
  testsOff = { };
}
