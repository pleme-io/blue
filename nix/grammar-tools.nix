final: prev: {
  python-lark = prev.python3.withPackages (p: [ p.lark ]);

  llama-gbnf-validator = prev.stdenv.mkDerivation {
    pname = "llama-gbnf-validator";
    inherit (prev.llama-cpp) version src;
    buildInputs = [ prev.llama-cpp ];
    dontConfigure = true;
    buildPhase = ''
      runHook preBuild
      $CXX -std=c++17 -O2 -Iinclude -Iggml/include -Isrc tests/test-gbnf-validator.cpp \
        -L${prev.llama-cpp}/lib -Wl,-rpath,${prev.llama-cpp}/lib -lllama -lggml-base -o llama-gbnf-validator
      runHook postBuild
    '';
    installPhase = ''
      runHook preInstall
      install -Dm755 llama-gbnf-validator $out/bin/llama-gbnf-validator
      runHook postInstall
    '';
    meta.mainProgram = "llama-gbnf-validator";
  };
}
