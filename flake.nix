{
  description = "blue — a Ruby/Elixir surface on tatara-lisp and Rust";

  inputs = {
    nixpkgs.follows = "substrate/nixpkgs";
    crate2nix.url = "github:nix-community/crate2nix";
    flake-utils.url = "github:numtide/flake-utils";
    substrate = {
      url = "github:pleme-io/substrate";
    };
    helmworks = {
      url = "github:pleme-io/helmworks";
      flake = false;
    };
    engenho = {
      url = "github:pleme-io/engenho";
      flake = false;
    };
    # blue native's emitter: a typed Rust AST as JSON in, Rust out
    # (nix/native.nix).
    tatara-rust-ast = {
      url = "github:pleme-io/tatara-rust-ast";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.substrate.follows = "substrate";
      inputs.crate2nix.follows = "crate2nix";
      inputs.flake-utils.follows = "flake-utils";
    };
    tameshi = {
      url = "github:pleme-io/tameshi";
      inputs.substrate.follows = "substrate";
    };
    blue-stage0 = {
      url = "github:pleme-io/blue/973efe37eb7fe3c41ecd055b8915f4464c67bc46";
      flake = false;
    };
  };

  outputs = {
    self,
    nixpkgs,
    crate2nix,
    flake-utils,
    substrate,
    helmworks,
    engenho,
    tatara-rust-ast,
    tameshi,
    blue-stage0,
  }: let
    inherit (nixpkgs) lib;
    inherit (lib) mkOption types;

    coreCrateSrc = crate: lib.fileset.toSource {
      root = ./.;
      fileset = lib.fileset.unions [
        ./Cargo.toml
        ./Cargo.lock
        (lib.fileset.difference ./crates/${crate} (lib.fileset.maybeMissing ./crates/${crate}/tests))
      ];
    };

    coreOfPkg = _: {
      BLUE_EMBED = "none";
      src = coreCrateSrc "blue-lang-pkg";
    };

    coreFiles = lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./Cargo.gen.lock ./Cargo.threshold.build-spec.json ./Cargo.heapless.build-spec.json ./crates ./spec/rows ];

    hosts = {
      core = { };
      threshold = { specFile = "Cargo.threshold.build-spec.json"; };
      heapless = { specFile = "Cargo.heapless.build-spec.json"; };
      native = { specFile = "Cargo.heapless.build-spec.json"; linuxAbi = "gnu"; };
    };

    coreTree = lib.fileset.toSource { root = ./.; fileset = coreFiles; };

    # ── The bounds, declared ONCE ─────────────────────────────────────────
    #
    # Each entry drives four things that would otherwise be four places to
    # forget: the Nix option, its type, its default, and the YAML key serde
    # reads on the Rust side. The `yaml` field is the whole translation layer
    # between nixpkgs' camelCase option convention and `BlueConfig`'s snake_case
    # fields — stated here, once, instead of relied on implicitly by spelling
    # the two names the same.
    #
    # All are BOUNDS, never preferences: raising or lowering one changes no
    # program's meaning, only whether a pathological input is refused. That rule
    # is what decides admission here, and it is argued in full in
    # `blue-lang-cli/src/config.rs`. Do not add a third knob without reading it.
    #
    # The defaults are the numbers `BlueConfig::prescribed_default()` returns by
    # naming `blue_lang_pkg::DEFAULT_MAX_STEPS` / `blue_lang_syntax::MAX_EXPR_DEPTH`.
    # Nix cannot read a Rust constant, so this is the one unavoidable restatement
    # — `prescribed_default_is_the_constants_themselves` pins the Rust side and
    # `every_field_is_emitted_by_the_module_trio` pins the key names against this
    # file.
    bounds = {
      solverMaxSteps = {
        yaml = "solver_max_steps";
        default = 100000;
        # An upper limit, not decoration: the solver is a search, and a value
        # large enough to run for hours is indistinguishable from the hang the
        # bound exists to prevent.
        type = types.ints.between 1 100000000;
        description = ''
          Search steps `blue deps` allows the version solver before it reports
          rather than keeps looking. Raising it never changes which resolution
          is correct — only how long blue is willing to search for one.
        '';
      };
      maxExprDepth = {
        yaml = "max_expr_depth";
        default = 256;
        # The ceiling is deliberately far below the measured stack-overflow
        # point. Above it the failure stops being a typed `Err` and becomes a
        # SIGABRT that `catch_unwind` cannot catch, so this is the line between
        # "refused" and "the process dies".
        type = types.ints.between 1 4096;
        description = ''
          Expression/statement nesting the parser accepts before refusing.
          Raising it never changes what a program means; it moves the line
          between a typed error and a stack overflow.
        '';
      };
      maxCallDepth = {
        yaml = "max_call_depth";
        # tatara-lisp-eval's `vm::DEFAULT_MAX_DEPTH`, named on the Rust side by
        # `ExecutionBounds::DEFAULT`.
        default = 100000;
        # The evaluator grows its stack on demand, so this bounds memory rather
        # than a thread's stack: about 3 KB a frame, measured at 100k frames
        # (310 MB resident). The ceiling keeps a typo from asking for tens of GB.
        type = types.ints.between 1 10000000;
        description = ''
          Nested (non-tail) calls a program may have alive at once. Past it the
          call is refused with a catchable `:depth_exceeded` error naming the
          function. Tail calls do not count.
        '';
      };
      maxSteps = {
        yaml = "max_steps";
        # Unbounded: a run longer than any finite count worked before this
        # bound existed (simulations, tools on nodes), and a default must not
        # take that away. A host running untrusted code sets one.
        default = null;
        type = types.nullOr types.ints.positive;
        description = ''
          Evaluation steps a run may take, or null for unbounded. Past it the
          run ends in a `:fuel_exhausted` error naming the function; a `try`
          observes it but cannot spend past it. A long simulation raises it.
        '';
      };
      maxAllocBytes = {
        yaml = "max_alloc_bytes";
        # Unbounded, for the reason maxSteps is: a run that holds a lot of
        # memory worked before this bound existed.
        default = null;
        type = types.nullOr types.ints.positive;
        description = ''
          Live bytes one evaluation of code its caller wrote may hold (`blue
          run`, an appliance, each test of `blue test`, each process they
          spawn), or null for unbounded.
          Past it the run ends in a fatal `memory-exhausted` error and a
          process exits a runaway its supervisor sees.
        '';
      };
      guestMaxAllocBytes = {
        yaml = "guest_max_alloc_bytes";
        # `blue_lang_runtime::memory::GUEST_MAX_ALLOC_BYTES`: 1 GiB, a runaway
        # guard for code a door did not write, not a quota.
        default = 1073741824;
        type = types.nullOr types.ints.positive;
        description = ''
          Live bytes one evaluation may hold at a door that runs code it did
          not write: a session (`eval`, `repl`, `serve`), live evaluation in
          the editor, a project rule, a Bluefile. Null lifts it.
        '';
      };
      flashBytesPerSecond = {
        yaml = "flash_bytes_per_second";
        default = 16384;
        type = types.ints.between 0 1073741824;
        description = ''
          Bytes a second one wire's Flash channel may send, and one second's
          worth at once. A send past it is refused with a catchable
          `:rate_limited` naming the wait; raising it changes only whether a
          burst is refused.
        '';
      };
      schedulers = {
        yaml = "schedulers";
        default = 1;
        type = types.ints.between 1 1024;
        description = ''
          Threads `blue run` runs a program's processes on when its project
          declares no `schedulers(n)`; the project's declaration wins. A
          program's answers are the same on any count, except where it
          declares a race.
        '';
      };
    };

    boundOptions = lib.mapAttrs (_: b: mkOption { inherit (b) type default description; }) bounds;

    # cfg → { solver_max_steps = <int>; max_expr_depth = <int>; }, the exact
    # shape `BlueConfig` deserializes.
    boundsYaml = cfg: lib.mapAttrs' (nixName: b: lib.nameValuePair b.yaml cfg.${nixName}) bounds;

    # True when the operator has moved any bound off its shipped default.
    boundsCustomized = cfg: lib.any (nixName: cfg.${nixName} != bounds.${nixName}.default)
      (lib.attrNames bounds);

    tierOption = mkOption {
      type = types.nullOr (types.enum [ "bare" "default" ]);
      default = null;
      description = ''
        Pin `BLUE_TIER`, forcing blue onto a built-in tier instead of the
        deployed YAML — `bare` is the zero-opinion floor, `default` the
        prescribed constants.

        Leave this `null` (the default) for normal use. `BLUE_TIER` outranks
        `BLUE_CONFIG` in `blue_lang_cli::config::resolve`, so setting it at all
        means the config file this module writes is not read. The assertion
        below refuses the combination where that silence would matter.
      '';
    };

    lspOptions = {
      enable = mkOption {
        type = types.bool;
        default = false;
        description = ''
          Write a descriptor telling an editor how to launch blue's language
          server (`blue lsp`, speaking LSP over stdin/stdout).

          This publishes the launch facts as typed data; it deliberately does
          NOT install a `blue-lsp` shim on PATH. module-trio owns exactly one
          shim generator (`withMcp`, hard-named `<tool>-mcp`) and a second,
          hand-rolled one here would be the duplication the fleet treats as a
          defect. A generic subcommand shim belongs in module-trio.
        '';
      };
      descriptorPath = mkOption {
        type = types.str;
        default = ".config/blue/lsp.json";
        description = "Path, relative to $HOME, for the language-server descriptor.";
      };
    };

    # The launch facts, derived from the package rather than restated.
    lspDescriptor = package: {
      command = "${package}/bin/blue";
      args = [ "lsp" ];
      languageId = "blue";
      extensions = [ ".b" ];
    };

    # `tier` bypasses the config file entirely. Setting a bound AND pinning a
    # tier is a contradiction the type system cannot see: each field is
    # individually valid, and together they mean "configure this bound, then
    # ignore it". Neither value is wrong; the PAIR is.
    tierAssertion = cfg: {
      assertion = cfg.tier == null || !(boundsCustomized cfg);
      message = ''
        blue: `tier` is set to "${toString cfg.tier}" while a bound has been
        moved off its default, and those cannot both take effect. BLUE_TIER
        outranks BLUE_CONFIG, so blue would run on the built-in "${toString cfg.tier}"
        tier and never read the value you configured.

        Fix: either unset `tier` (so the deployed YAML is used), or return every
        bound to its default (so nothing is silently discarded).
      '';
    };

    # System (NixOS + nix-darwin) config, shared verbatim — the two module
    # bodies differ only in which daemon helper they would call, and blue
    # declares no daemon.
    systemConfigFor = { cfg, pkgs, lib, ... }: {
      environment = {
        etc."blue/blue.yaml".source =
          (pkgs.formats.yaml { }).generate "blue.yaml" (boundsYaml cfg);
        # One attrset, not `// optionalAttrs { environment.variables = …; }` —
        # that `//` is shallow and would drop `etc` along with it.
        variables = {
          BLUE_CONFIG = "/etc/blue/blue.yaml";
        } // lib.optionalAttrs (cfg.tier != null) { BLUE_TIER = cfg.tier; };
      };
      assertions = [ (tierAssertion cfg) ];
    };
    # fenix is passed explicitly, as tatara-lisp does: the builder takes it as
    # `fenix ? null`, and without it the static-musl Linux package has no
    # prebuilt rust-std, so nixpkgs builds rustc and LLVM from source for the
    # musl target, and llvm-static-x86_64-unknown-linux-musl fails to link
    # (substrate lib/build/rust/overlay.nix documents the class). That was the
    # 52-minute red on every blue `ci` run: the Linux `blue` every check runs
    # never built.
    release = import "${substrate}/lib/rust-workspace-release-flake.nix" {
      inherit nixpkgs crate2nix flake-utils;
      inherit (substrate.inputs) fenix;
    };
    base = release (releaseArgs self);
    stage0 = release (releaseArgsWith blue-stage0 blue-stage0);
    releaseArgs = releaseArgsWith (coreCrateSrc "blue-lang-pkg");
    releaseArgsWith = pkgSrc: src: {
      toolName = "blue";
      packageName = "blue-lang-cli";
      variants = lib.mapAttrs (_: h: { inherit (h) specFile; } // lib.optionalAttrs (h ? linuxAbi) { inherit (h) linuxAbi; })
        (lib.filterAttrs (n: h: n != "core" && builtins.pathExists "${src}/${h.specFile}") hosts);
      inherit src;
      repo = "pleme-io/blue";
      memberSource = "own";
      tests.perCrate = {
        enable = false;
        reason = "nix/rust-tests.nix declares every rust-test-<crate> check with blue's skip rows, environment and corpus reads";
      };

      # `lld`, because a test needs it and the shell is where that belongs.
      #
      # `blue-lang-wasm/tests/in_engine.rs` shells out to
      # `cargo build --target wasm32-unknown-unknown` and runs the artifact in
      # a real engine with zero host imports. That build needs a wasm linker.
      #
      # It passed on every laptop and failed on the first CI run that ever
      # executed it — `error: linker 'lld' not found` — because a laptop has an
      # ambient toolchain and a nix shell has exactly what it declares. The
      # test was right; the shell was short. "Passes locally" had meant "passes
      # on machines that happen to have it", which is the property a hermetic
      # shell exists to remove.
      #
      # `devShellPackages` is dev-shell-only and distinct from
      # `nativeBuildInputs`: this is tooling the TESTS need, not the build.
      #
      # `duckdb` for the same reason: `bidamas/kueri`'s end-to-end test runs
      # its rendered SQL through the `duckdb` binary, and the distribution
      # gate (`cargo test`, in this shell on CI) runs every bidama's tests.
      devShellPackages = [ "lld" "duckdb" ];

      # The same test needs the wasm32 standard library in the shell's
      # toolchain. nixpkgs' rustc carried it implicitly; the fenix toolchain
      # this flake now passes (so the static-musl build stops compiling LLVM)
      # carries only the host, and CI's wasm tests failed with `can't find
      # crate for core` until the target was stated here.
      devShellTargets = [ "wasm32-unknown-unknown" ];

      crateOverrides.blue-lang-pkg = _: {
        BLUE_EMBED = "none";
        src = pkgSrc;
      };
      devShellHook = "export BLUE_EMBED_SOURCES=${(import ./nix/project.nix { inherit lib; }).embedSources}; git rev-parse --git-dir >/dev/null 2>&1 && git config core.hooksPath .githooks && git config alias.land '!.githooks/blue run --quiet gen/land.b -- --direct' && git config merge.blue-generated.driver '.githooks/merge-generated %O %A %B %P %Y' || true";

      # The module trio, deploying blue's configurable BOUNDS as a shikumi
      # YAML at `~/.config/blue/blue.yaml` and pointing `BLUE_CONFIG` at it.
      #
      # ── WHY THESE KEYS AND NOT THE THREE THE OLD WAIVER NAMED ────────────
      #
      # This block previously said blue had "no configuration surface to
      # deploy" and named three blocked knobs. Measured 2026-08-01, two of the
      # three were not blocked — they were settled AGAINST being configurable,
      # which is a stronger statement than "not yet decided":
      #
      #   - formatter width  — `blue-lang-fmt`'s own module docs: "There is no
      #     configuration type in this crate, and that is the feature… there is
      #     nowhere to put a knob." §0 (one way to write a thing) plus the
      #     content-addressed identity of §V.16.1 both rest on the single
      #     rendering. Typing it would be a REGRESSION.
      #   - posture ceiling  — §V.24 moved ceilings to the ROOT as a Bluefile
      #     input. `blue_lang_waku::Waku` deliberately carries none, and
      #     `blue_lang_bidama::resolve(bidama, ceiling)` takes it as an
      #     argument. A daemon knob would re-create the anti-pattern §V.24
      #     removed.
      #   - execution budget — was unsettled because no default constant
      #     existed; tatara-lisp-eval 0.3.63 gave both executors one, so it is
      #     now two bounds (`max_call_depth`, `max_steps`).
      #   - memory — two bounds on live bytes (`max_alloc_bytes` for `blue run`,
      #     `guest_max_alloc_bytes` for doors that run code they did not write).
      #   - flash rate — `flash_bytes_per_second`, the rate the host holds one
      #     wire's Flash channel to.
      #
      #   - schedulers — the threads `blue run` runs processes on when the
      #     project declares none.
      #
      # What is left are eight BOUNDS and resources, each with a shipped overridable default in
      # code. Raising either changes no program's meaning — only whether a
      # pathological input is refused — so exposing them cannot freeze a design
      # guess as a public interface, which was the whole objection.
      #
      # The values are NOT restated defaults; see the `bounds` block at the top
      # of this file, which is now the single declaration driving the option,
      # its type, its default and its YAML key.
      # `every_field_is_emitted_by_the_module_trio` (in `blue-lang-cli`'s
      # `config` module) reads THIS FILE and fails if a field is renamed on the
      # Rust side without being renamed here — serde ignores unknown keys, so
      # the drift would otherwise be silent and blue would run on defaults
      # while an operator read their own config and believed it.
      #
      # ── WHAT CHANGED, AND THE DEFECT THAT MOTIVATED IT ───────────────────
      #
      # This block used to be `shikumiDefaults = { solver_max_steps = …; … }`.
      # That is an UNTYPED surface: module-trio's `settings` option is
      # `types.attrs`, so `solver_max_steps = "lots"` or a misspelled key
      # evaluated cleanly, deployed cleanly, and was then dropped in silence by
      # serde. Every value now arrives through a typed option instead, so a bad
      # one is refused at module-eval time.
      #
      # It also fixes a defect that made the whole config surface inert:
      # module-trio writes `~/.config/blue/blue.yaml` but only ever exports
      # `BLUE_CONFIG` from inside its ANVIL-MCP registration block
      # (module-trio.nix:747), which blue does not use. blue therefore shipped a
      # config file that blue itself could not find, and ran on its compiled-in
      # defaults while an operator read their own YAML and believed it — exactly
      # the failure `every_field_is_emitted_by_the_module_trio` was written to
      # prevent, one level further out. `home.sessionVariables` below closes it.
      module = {
        description = "blue — the pleme-io language";

        withShikumiConfig = true;

        # Deliberately EMPTY. module-trio gives an authored `settings` priority
        # over every other source (`recursiveUpdate typedValues authored`), so a
        # default stated here would outrank the typed options below and they
        # would never take effect. The typed options are the only source.
        shikumiDefaults = { };

        # Do not write a config file for a tool the host did not ask for.
        shikumiGateOnEnable = true;

        extraHmOptions = boundOptions // {
          tier = tierOption;
          lsp = lspOptions;
        };

        extraSystemOptions = boundOptions // { tier = tierOption; };

        extraHmConfigFn = { cfg, pkgs, lib, config }: let
          typed = boundsYaml cfg;
        in {
          # mkDefault so an operator can still override the whole tree via
          # `services.blue.settings`; the warning below makes that override
          # loud rather than silent.
          services.blue.settings = lib.mkDefault typed;

          home.sessionVariables = {
            BLUE_CONFIG = "${config.home.homeDirectory}/.config/blue/blue.yaml";
          } // lib.optionalAttrs (cfg.tier != null) { BLUE_TIER = cfg.tier; };

          home.file = lib.optionalAttrs cfg.lsp.enable {
            ${cfg.lsp.descriptorPath}.text =
              builtins.toJSON (lspDescriptor cfg.package);
          };

          assertions = [ (tierAssertion cfg) ];

          # Not an assertion: overriding `settings` wholesale is legitimate.
          # Doing it WITHOUT noticing that the typed options stopped mattering
          # is the failure, so this reports rather than refuses.
          warnings = lib.optional (config.services.blue.settings != typed) ''
            blue: `services.blue.settings` has been set by hand, so it outranks
            the typed options under `programs.blue` and those are no longer
            being used. Configure the bounds through `programs.blue.*`, or
            accept that the authored tree is now the whole config.
          '';
        };

        extraNixosConfigFn = systemConfigFor;
        extraDarwinConfigFn = systemConfigFor;
      };
    };
  in
    # `nix flake check` already compiles the workspace (substrate's `build`) and
    # confirms the gen lock (`gen-confirm`). Neither of those looks at the module
    # trio, which until now had no gate of any kind — the modules were exported,
    # and nothing ever evaluated them. `module-surface` closes that.
    #
    # mapAttrs over the systems substrate actually emitted, rather than a fresh
    # system list that could drift from it.
    let
      # The project engine (`nix/project.nix`): a Bluefile.lock lowered to
      # packages, checks and apps. Every blue project's flake is one call to
      # it (`lib.project` below), and blue's own root Bluefile is lowered by
      # the same function, so the repository holds no second lowering of any
      # word — generate, catalog, packages, tool — to drift from the first.
      engine = import ./nix/project.nix { inherit lib; };
      systems = lib.attrNames base.packages;
      pkgsFor = system: nixpkgs.legacyPackages.${system};
      libllvmFor = system:
        let pkgs = pkgsFor system;
        in "${pkgs.llvmPackages_21.libllvm.lib}/lib/libLLVM${pkgs.stdenv.hostPlatform.extensions.sharedLibrary}";
      rustTestsWith = sub: system: import ./nix/rust-tests.nix {
        inherit lib;
        substrate = sub;
        pkgs = pkgsFor system;
        root = ./.;
        libllvm = libllvmFor system;
        inherit (import ./nix/project.nix { inherit lib; }) embedSources pinnedSources;
      };
      rustTestsFor = rustTestsWith substrate;
      coreFor = system: base.packages.${system}.default // { readsLaunchFile = true; };
      blueFor = system: standardFor system;
      hostCoreFor = host: system:
        if host == "core" then coreFor system
        else base.packages.${system}."blue-${host}" // { readsLaunchFile = true; };
      stage0HostCoreFor = host: system:
        if host != "core" && stage0.packages.${system} ? "blue-${host}" then stage0.packages.${system}."blue-${host}"
        else stage0.packages.${system}.default;
      coreByHost = host: choice: system:
        if !(hosts ? ${host}) then throw "blue.lib.project: host is one of ${lib.concatStringsSep ", " (lib.attrNames hosts)}, not ${host}"
        else if choice == "stage0" then stage0HostCoreFor host system
        else if choice == "head" then hostCoreFor host system
        else throw "nix/ship-tier.json: a checks core is stage0 or head, not ${choice}";
      coreBy = coreByHost "core";
      checkCoreFor = coreBy tiers.checks.blue;
      checkBlueFor = system: standardWith (checkCoreFor system) system;
      projectCheckCoreFor = coreBy tiers.checks.project;
      projectCheckBlueFor = system: standardWith (projectCheckCoreFor system) system;
      projectArgs = { inherit systems pkgsFor blueFor coreFor ociFor moduleTrio toolchainEntries chartLibraries componentFor applianceFor tameshi; };
      standardFor = system: standardWith (coreFor system) system;
      shippedHostFor = host: system: standardWith (hostCoreFor host system) system;
      standardWith = standardBuilt null;
      build =
        let
          rev = self.shortRev or self.dirtyShortRev or null;
          day = self.lastModifiedDate or "";
        in
        if rev == null then null
        else "${rev} ${lib.concatStringsSep "-" [ (lib.substring 0 4 day) (lib.substring 4 2 day) (lib.substring 6 2 day) ]}";
      namedFor = system: standardBuilt build (coreFor system) system;
      standardBuilt = build: core: system:
        (bidamaLibFor (pkgsFor system)).mkBlueWithBidamas {
          name = "blue";
          inherit build;
          blue = core;
          bidamas = { };
          roots = [ standardTree ] ++ engine.embedRoots;
          analysis = false;
        };
      standardTree = lib.fileset.toSource {
        root = ./bidamas;
        fileset = lib.fileset.fileFilter
          (f: f.hasExt "b" || f.hasExt "tsv" || f.name == "Bluefile" || f.name == "Bluefile.lock")
          ./bidamas;
      };
      # substrate's image builders (mkPackageImage, mkDistrolessImage,
      # hardenedBases) for a Linux system: what a Bluefile `image(...)` lowers
      # through. Images are Linux; elsewhere there is none to give.
      ociFor = system: if lib.hasSuffix "-linux" system then substrate.lib.${system} // {
        cargoAudit = import "${substrate}/lib/build/rust/cargo-audit-data.nix" { };
        hardenedImageSetArgs = {
          docaPkg = substrate.packages.${system}.oci-push;
          tataraScript = substrate.inputs.tatara-lisp.packages.${system}.tatara-script;
        };
      } else null;
      moduleTrio = import "${substrate}/lib/module-trio.nix" { inherit lib; };
      toolchainEntries = (substrate.blueBuilders.toolchain { inherit lib; trio = moduleTrio; }).entries;
      chartLibraries = { pleme-lib = "${helmworks}/charts/pleme-lib"; };

      wasmArtifactFor = { pname, package, target, artifact, stackBytes ? null }: system:
        let
          pkgs = pkgsFor system;
          fx = substrate.inputs.fenix.packages.${system};
          toolchain = fx.combine [ fx.stable.rustc fx.stable.cargo fx.targets.${target}.stable.rust-std ];
          rust = pkgs.makeRustPlatform { cargo = toolchain; rustc = toolchain; };
        in
        pkgs.stdenv.mkDerivation ({
          inherit pname;
          BLUE_EMBED_SOURCES = (import ./nix/project.nix { inherit lib; }).embedSources;
          version = (lib.importTOML ./Cargo.toml).workspace.package.version;
          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./crates ./bidamas ];
          };
          cargoDeps = rust.importCargoLock { lockFile = ./Cargo.lock; };
          nativeBuildInputs = [ rust.cargoSetupHook toolchain ];
          buildPhase = ''
            runHook preBuild
            cargo build --release --offline --locked -p ${package} --target ${target}
            runHook postBuild
          '';
          installPhase = ''
            runHook preInstall
            cp target/${target}/release/${artifact} $out
            runHook postInstall
          '';
          dontFixup = true;
        } // lib.optionalAttrs (stackBytes != null) {
          "CARGO_TARGET_${lib.toUpper (lib.replaceStrings [ "-" ] [ "_" ] target)}_RUSTFLAGS" = "-C link-arg=-zstack-size=${toString stackBytes}";
        });

      componentFor = wasmArtifactFor {
        pname = "blue-component";
        package = "blue-lang-component";
        target = "wasm32-wasip2";
        artifact = "blue-component.wasm";
      };

      wasmModuleFor = wasmArtifactFor {
        pname = "blue-wasm";
        package = "blue-lang-wasm";
        target = "wasm32-unknown-unknown";
        artifact = "blue_lang_wasm.wasm";
        stackBytes = 64 * 1024 * 1024;
      };

      applianceRelease = (import "${substrate}/lib/rust-workspace-release-flake.nix" {
        inherit nixpkgs crate2nix flake-utils;
        inherit (substrate.inputs) fenix;
      }) {
        toolName = "blue-appliance";
        packageName = "blue-lang-appliance";
        src = self;
        repo = "pleme-io/blue";
        memberSource = "own";
        crateOverrides.blue-lang-pkg = coreOfPkg;
      };
      applianceFor = system: applianceRelease.packages.${system}.default;

      iosAppsFor = system:
        let
          pkgs = pkgsFor system;
          fx = substrate.inputs.fenix.packages.${system};
          toolchain = fx.combine [
            fx.stable.rustc
            fx.stable.cargo
            fx.targets.aarch64-apple-ios-sim.stable.rust-std
            fx.targets.aarch64-apple-ios.stable.rust-std
          ];
          loop = pkgs.runCommand "blue-ios-sim" { nativeBuildInputs = [ pkgs.makeBinaryWrapper ]; } ''
            makeBinaryWrapper ${blueFor system}/bin/blue $out/bin/blue-ios-sim \
              --add-flags "run ${./crates/blue-lang-ios/sim.b} --" \
              --prefix PATH : ${toolchain}/bin \
              --suffix PATH : /usr/bin \
              --set-default DEVELOPER_DIR /Applications/Xcode.app/Contents/Developer \
              --unset SDKROOT
          '';
        in
        lib.optionalAttrs (system == "aarch64-darwin") {
          ios-sim = { type = "app"; program = "${loop}/bin/blue-ios-sim"; };
        };

      # This repository as a blue project. `base = { }` because its packages
      # ARE the public distribution every other project composes over.
      tiers = import ./nix/check-tiers.nix;

      checkEnvFor = system:
        let
          made = {
            heapless = "${shippedHostFor "heapless" system}/bin/blue";
            native = "${shippedHostFor "native" system}/bin/blue";
            component = "${componentFor system}";
            wasm = "${wasmModuleFor system}";
            node = "${(pkgsFor system).nodejs}/bin/node";
            wasmtime = "${(pkgsFor system).wasmtime}/bin/wasmtime";
            libllvm = libllvmFor system;
          };
        in
        lib.mapAttrs (_: lib.mapAttrs (_: n: made.${n})) (lib.importJSON ./nix/check-env.json);

      repositoryFor = assurance: repositoryWith blueFor coreFor assurance;
      repositoryWith = blueOf: coreOf: assurance: lib.genAttrs systems (system: engine.projectFor {
        pkgs = (pkgsFor system).extend (import ./nix/grammar-tools.nix);
        blue = blueOf system;
        core = coreOf system;
        src = ./.;
        base = { };
        oci = ociFor system;
        appliance = applianceFor system;
        inherit tameshi;
        inherit toolchainEntries;
        inherit (tiers) postMerge;
        inherit assurance;
        shards.heni-mutations = { env = "HENI_SPEC"; dir = "bidamas/heni/mutations"; suffix = ".json"; };
        checkEnv = checkEnvFor system;
      });

      repository = repositoryFor tiers.assurance;
      checkRepository = repositoryWith checkBlueFor checkCoreFor tiers.assurance;

      quarantined = map (q: q.check) tiers.quarantine;

      shipOf = repo: all:
        builtins.removeAttrs all (repo.postMergeNames ++ lib.optionals (!repo.assuranceOn) repo.assuranceNames ++ quarantined);

      # The bidama library bound to a package set: every nix function blue has
      # for bidamas and blue programs (mkBidama, mkDistribution, mkBluePath,
      # mkBlueWithBidamas, mkBlueApp, and the gates). ONE implementation,
      # `bidamas/mk-bidama.nix`; `lib.bidamas` and `overlays.bidamas` are its
      # doors, and substrate composes over them rather than keeping a copy.
      bidamaLibFor = pkgs: import ./bidamas/mk-bidama.nix {
        inherit (pkgs) lib runCommand symlinkJoin makeWrapper makeBinaryWrapper;
        # The formatter mkBidama holds every package canonical with: this
        # flake's own blue for the package set's system.
        blue = base.packages.${pkgs.stdenv.hostPlatform.system}.default or null;
      };

      # The fleet's blue commands, each a bidama's entry function installed by
      # mkBlueApp. This table is the only place a command is named; a new one
      # is a row. `tools` are what the program execs (suffixed to PATH, so a
      # node's own copy wins).
      commands = {
        souji = { level = "kakehashi/souji"; entry = "main"; tools = _: [ ]; }; # clean nix and Rust targets
        heni = { entry = "main"; tools = _: [ ]; }; # mutation testing for a blue package
        # macOS keeps /usr/bin/ssh, which reads /etc/ssh/ssh_config as nix does.
        tehai = { level = "kakehashi/tehai"; entry = "main"; tools = pkgs: lib.optionals pkgs.stdenv.isLinux [ pkgs.openssh pkgs.curl ]; }; # live nix builders and substituters
        keiyu = { entry = "main"; tools = _: [ ]; };
        ukai = { entry = "main"; tools = pkgs: lib.optionals pkgs.stdenv.isLinux [ pkgs.iproute2 pkgs.tailscale ]; };
        toride = { entry = "main"; tools = pkgs: lib.optionals pkgs.stdenv.isLinux [ pkgs.iproute2 ]; };
        kijun = { level = "kakehashi/kijun"; entry = "main"; tools = pkgs: [ pkgs.git ]; };
        kirikae = { level = "kakehashi/kirikae"; entry = "main"; tools = _: [ ]; };
        shinchoku = { entry = "main"; tools = _: [ ]; };
      };

      # Everything blue gives a package set, from one blue and one distribution.
      blueSetFor = { pkgs, blue }:
        let
          bl = bidamaLibFor pkgs;
          distribution = engine.distributionOf { inherit bl pkgs; };
          blueApp = args: bl.mkBlueApp ({ inherit blue; bidamas = distribution; } // args);
        in
        {
          blueLib = bl // { inherit distribution; };
          blue-with-bidamas = bl.mkBlueWithBidamas { inherit blue build; bidamas = distribution; };
          inherit blueApp;
        }
        // lib.mapAttrs (name: c: blueApp {
          inherit name;
          source = "use(\"${c.level or name}\", [:${c.entry}])\n${c.entry}\n";
          tools = c.tools pkgs;
        }) commands;

      # A `blue` already in the package set (an override, a pinned release, a
      # pure-blue build) is the one every bidama tool wraps; this flake's own
      # build is the default when the set holds none (docs/PURE-BLUE.md D1).
      bidamasOverlay = final: _prev: blueSetFor { pkgs = final; blue = final.blue or (coreFor final.stdenv.hostPlatform.system); };

      # blue's tree-sitter grammar, built from the grammar.js that kiwari emits
      # (bidamas/kiwari, gen/kiwari/); its version is the one the emitted
      # tree-sitter.json states, so the two cannot disagree.
      treeSitterBlueFor = pkgs: pkgs.tree-sitter.buildGrammar {
        language = "blue";
        version = (lib.importJSON ./tree-sitter-blue/tree-sitter.json).metadata.version;
        src = ./tree-sitter-blue;
        generate = true;
      };

      # blue native: native/ as a project, plus each
      # image and its QEMU check (nix/native.nix).
      native = lib.genAttrs systems (system: import ./nix/native.nix {
        inherit lib engine;
        pkgs = pkgsFor system;
        blue = blueFor system;
        core = coreFor system;
        inherit (substrate.inputs) fenix;
        emitter = tatara-rust-ast.packages.${system}.default;
      });

    in
    base // {
      # `blue.lib.project { src = ./.; }` — a blue project's whole flake body.
      lib.project = args:
        let
          host = args.host or "core";
          checkCore = coreByHost host tiers.checks.project;
        in
        engine.mkProjectOutputs (projectArgs // {
          blueFor = shippedHostFor host;
          coreFor = hostCoreFor host;
          checkBlueFor = system: standardWith (checkCore system) system;
          checkCoreFor = checkCore;
        }) (builtins.removeAttrs args [ "host" ]);

      # `blue.lib.bidamas pkgs` — the bidama library for any package set.
      lib.bidamas = bidamaLibFor;

      lib.rustTests = rustTestsWith;

      # `overlays.bidamas` adds pkgs.blueLib (the library, plus the standard
      # distribution as `blueLib.distribution`), pkgs.blue-with-bidamas,
      # pkgs.blueApp { name; program | source; tools; env; } and one package
      # per command (souji, tehai). `default` is blue itself plus that.
      overlays.bidamas = bidamasOverlay;
      overlays.default = lib.composeExtensions base.overlays.default bidamasOverlay;

      toolchains = lib.genAttrs systems (system: {
        "." = repository.${system}.toolchain;
        native = native.${system}.toolchain;
      });

      # `nix run .#regen`: rewrite every generated file in place (gen/regen.b).
      # Bluefile.lock files have their own command, `blue lock <dir>`.
      apps = lib.mapAttrs (system: existing:
        engine.disjoint "app"
          (engine.disjoint "app" (builtins.removeAttrs existing [ "regen" ]) repository.${system}.apps)
          (iosAppsFor system)
      ) base.apps;

      # `bidama-catalog` and every `generated-<name>`, from ./Bluefile.
      # Plus each command, so `nix run github:pleme-io/blue#souji -- rust` works
      # with no overlay.
      packages = lib.mapAttrs (system: existing:
        engine.disjoint "package"
          (engine.disjoint "package" (existing // { default = namedFor system; check-blue = checkBlueFor system; blue-threshold = shippedHostFor "threshold" system; blue-heapless = shippedHostFor "heapless" system; blue-native = shippedHostFor "native" system; }) repository.${system}.packages)
          (engine.disjoint "package"
            (lib.getAttrs (lib.attrNames commands)
              (blueSetFor { pkgs = pkgsFor system; blue = coreFor system; }))
            (engine.disjoint "package" native.${system}.packages {
              tree-sitter-blue = treeSitterBlueFor (pkgsFor system);
              blue-appliance = applianceFor system;
              blue-component = componentFor system;
              blue-wasm = wasmModuleFor system;
              rust-tests = (rustTestsFor system).all;
            } // lib.mapAttrs' (g: d: lib.nameValuePair "prepush-${g}" d) (rustTestsFor system).gates))
      ) base.packages;

      checksAll = lib.mapAttrs (system: existing:
        let
          pkgs = pkgsFor system;
          blue = blueFor system;
          bl = import ./bidamas/mk-bidama.nix { inherit (pkgs) lib runCommand symlinkJoin makeWrapper makeBinaryWrapper; inherit blue; };
          workspaceTests = args: (import "${substrate}/lib/build/rust/workspace-tests.nix" { inherit lib; }).mkWorkspaceTests pkgs (args // {
            config = args.config // { env = { BLUE_EMBED_SOURCES = engine.embedSources; } // (args.config.env or { }); };
          });
          ledger = import ./nix/hand-gates.nix;
          ledgered = lib.concatLists (lib.attrValues ledger);
          outsideBluefile = hand:
            let
              names = lib.attrNames hand ++ lib.attrNames native.${system}.checks;
              unledgered = lib.filter (n: !(lib.elem n ledgered)) names;
            in
            assert lib.assertMsg (unledgered == [ ]) "flake.nix declares the gates ${lib.concatStringsSep ", " unledgered} outside the Bluefile: declare each as a check row, or record it under its class in nix/hand-gates.nix, a ledger that only shrinks";
            hand;
        in
        engine.disjoint "check" (engine.disjoint "check" (engine.disjoint "check" (engine.disjoint "check" (engine.disjoint "check" existing (checkRepository.${system}.checks // lib.getAttrs (lib.filter (n: repository.${system}.checks ? ${n}) tiers.checks.head) repository.${system}.checks)) checkRepository.${system}.postMergeChecks) (builtins.removeAttrs checkRepository.${system}.assuranceChecks (lib.attrNames checkRepository.${system}.checks))) native.${system}.checks) (outsideBluefile ((rustTestsFor system).checks // {
          # Every .b file in the repository is in the one layout; each file
          # that is not is named. `mkBidama` holds each package the same way,
          # so this is the rest of the tree: specs, generators, fixtures.
          blue-fmt =
            let
              fx = substrate.inputs.fenix.packages.${system};
            in
            (bl.mkFmtCheck { inherit blue; root = ./.; }).overrideAttrs (o: {
              nativeBuildInputs = (o.nativeBuildInputs or [ ]) ++ [ fx.stable.cargo fx.stable.rustfmt ];
              buildCommand = ''
                cp -r ${./Cargo.toml} Cargo.toml
                cp -r ${./Cargo.lock} Cargo.lock
                cp -r ${./crates} crates
                chmod -R u+w .
                cargo fmt --all -- --check
              '' + o.buildCommand;
            });

          workflows-lint = pkgs.runCommand "workflows-lint" {
            nativeBuildInputs = [ pkgs.actionlint ];
            src = lib.fileset.toSource { root = ./.; fileset = ./.github; };
          } ''
            cd $src
            actionlint -config-file .github/actionlint.yaml .github/workflows/*.yml
            touch $out
          '';

          # The executable specification: every row in spec/rows/ on every
          # evaluator (walker, vm, wasm ABI, the shipped binary, the front
          # end, the engine component under wasmtime), and the missing-row
          # gate over RULES, FORMS, INFIX, the keywords, docs::NAMES and
          # okite's card. `cargo test` over the Cargo.lock-vendored workspace,
          # through substrate's runner, since the lockfile build path runs no
          # tests. STRICT makes a blind `cli` or `component` column red, so the
          # gate cannot pass without the binary and the component it names.
          conformance =
            workspaceTests {
              src = ./.;
              name = "blue-conformance";
              config = {
                runs = [
                  { args = [ "-p" "blue-lang-test" "--test" "conformance" ]; }
                  { args = [ "-p" "blue-lang-test" "--features" "threshold" "--test" "conformance" ]; harnessArgs = [ "threshold." ]; }
                ];
                env = {
                  BLUE_BIN = "${blue}/bin/blue";
                  BLUE_BIN_THRESHOLD = "${shippedHostFor "threshold" system}/bin/blue";
                  BLUE_BIN_HEAPLESS = "${shippedHostFor "heapless" system}/bin/blue";
                  BLUE_BIN_NATIVE = "${shippedHostFor "native" system}/bin/blue";
                  BLUE_LIBLLVM = libllvmFor system;
                  BLUE_COMPONENT = "${componentFor system}";
                  BLUE_WASMTIME = "${pkgs.wasmtime}/bin/wasmtime";
                  BLUE_CONFORMANCE_STRICT = "1";
                };
              };
            };

          no-leak =
            workspaceTests {
              src = ./.;
              name = "blue-no-leak";
              config = {
                runs = [ { args = [ "-p" "blue-lang-test" "--test" "conformance" ]; } ];
                env = {
                  BLUE_CONFORMANCE_LEAKS = "1";
                };
              };
            };

          reader-differential =
            workspaceTests {
              src = ./.;
              name = "blue-reader-differential";
              config = {
                runs = [ { args = [ "-p" "blue-lang-kiwari" "--test" "reader_in_blue" ]; } ];
              };
            };

          ir-conformance =
            workspaceTests {
              src = ./.;
              name = "blue-ir-conformance";
              config = {
                runs = [ { args = [ "-p" "blue-lang-test" "--test" "conformance" ]; } ];
                env = {
                  BLUE_BIN = "${blue}/bin/blue";
                  BLUE_CONFORMANCE_IR = "1";
                };
              };
            };
        }
        // lib.optionalAttrs (system == "x86_64-linux") {
          conformance-three-way =
            workspaceTests {
              src = ./.;
              name = "blue-conformance-three-way";
              config = {
                runs = [ { args = [ "-p" "blue-lang-test" "--test" "conformance" ]; } ];
                env = {
                  BLUE_BIN = "${blue}/bin/blue";
                  BLUE_COMPONENT = "${componentFor system}";
                  BLUE_WASMTIME = "${pkgs.wasmtime}/bin/wasmtime";
                  BLUE_CONFORMANCE_STRICT = "1";
                  BLUE_CONFORMANCE_NATIVE = "1";
                };
              };
            };

          native-bench =
            let
              fx = substrate.inputs.fenix.packages.${system};
            in
            pkgs.runCommand "native-bench" {
              nativeBuildInputs = [
                (fx.combine [ fx.stable.rustc fx.stable.rust-std ])
                tatara-rust-ast.packages.${system}.default
                pkgs.stdenv.cc
                pkgs.hyperfine
              ];
              BLUE = "${blue}/bin/blue";
            } ''
              export HOME=$TMPDIR XDG_CACHE_HOME=$TMPDIR/cache
              cd ${./.}
              $BLUE bench/bench.b native $BLUE "$TMPDIR/bench" > $out || { cat $out; exit 1; }
            '';
        }
        // {

          # The network primitives against real peers: a nats-server child
          # and a std TCP listener (`blue-lang-runtime/tests/net.rs`), a
          # PostgreSQL, a valkey-server (`tests/resp.rs`) and a JetStream
          # nats-server with a PostgreSQL for the outbox (`tests/jetstream.rs`).
          # REQUIRE makes a missing nats-server red rather than a skip.
          network =
            workspaceTests {
              src = ./.;
              name = "blue-network";
              config = {
                runs = [
                  { args = [ "-p" "blue-lang-runtime" "--features" "sys" "--test" "net" ]; }
                  { args = [ "-p" "blue-lang-runtime" "--features" "sys" "--test" "pg" ]; }
                  { args = [ "-p" "blue-lang-runtime" "--features" "sys" "--test" "resp" ]; }
                  { args = [ "-p" "blue-lang-runtime" "--features" "sys" "--test" "jetstream" ]; }
                ];
                nativeBuildInputs = [ "nats-server" "postgresql" "valkey" ];
                env = {
                  BLUE_VALKEY_SERVER = "${pkgs.valkey}/bin/valkey-server";
                  BLUE_REQUIRE_VALKEY = "1";
                  BLUE_NATS_SERVER = "${pkgs.nats-server}/bin/nats-server";
                  BLUE_REQUIRE_NATS_SERVER = "1";
                  BLUE_POSTGRES_BIN = "${pkgs.postgresql}/bin";
                  BLUE_REQUIRE_POSTGRES = "1";
                };
              };
            };

          # kiwari's differential: the parser built from the emitted grammar
          # against blue's own, over every corpus file and every prefix of one
          # (`blue-lang-kiwari/src/agree.rs` defines agreement), plus the spec's
          # tables against parse.rs's. REQUIRE makes a missing parser red
          # rather than a skip.
          kiwari =
            workspaceTests {
              src = ./.;
              name = "blue-kiwari";
              config = {
                runs = [
                  {
                    args = [ "--release" "-p" "blue-lang-kiwari" ];
                    harnessArgs = [ "--nocapture" ];
                  }
                ];
                env = {
                  KIWARI_RUNTIME = "${pkgs.tree-sitter}/lib/libtree-sitter${pkgs.stdenv.hostPlatform.extensions.sharedLibrary}";
                  KIWARI_PARSER = "${treeSitterBlueFor pkgs}/parser";
                  KIWARI_REQUIRE = "1";
                };
              };
            };

          tree-sitter-blue-test = pkgs.runCommand "tree-sitter-blue-test" {
            nativeBuildInputs = [ pkgs.tree-sitter pkgs.nodejs pkgs.stdenv.cc ];
          } ''
            cp -R ${./tree-sitter-blue} grammar && chmod -R u+w grammar && cd grammar
            export HOME=$TMPDIR
            test -d test/corpus && test -d test/highlight && tree-sitter generate && tree-sitter test && touch $out
          '';

          # Every rule being ratcheted in (`blue_lang_check::RULES`'
          # `ratchet`) measures EXACTLY its row's count over the repository:
          # a new violation, or progress the row has not recorded, is red.
          namespace-census = pkgs.runCommand "namespace-census" { pins = (import ./nix/project.nix { inherit lib; }).embedSources; } ''
            ${blue}/bin/blue census ${./.} > $out
          '';

          blue-wasm-held = pkgs.runCommand "blue-wasm-held" { } ''
            ${pkgs.nodejs}/bin/node ${./crates/blue-lang-wasm/host/held.mjs} ${wasmModuleFor system} > $out || { cat $out; exit 1; }
          '';

          bench-ratchet = pkgs.runCommand "bench-ratchet" { } ''
            cd ${./.}
            ${blue}/bin/blue bench/bench.b cost ${blue}/bin/blue "$TMPDIR/bench" > $out || { cat $out; exit 1; }
          '';

          node-from-blue =
            let
              system = "x86_64-linux";
              toplevel = m: builtins.unsafeDiscardStringContext (nixpkgs.lib.nixosSystem { inherit system; modules = [ m ]; }).config.system.build.toplevel.drvPath;
              rendered = toplevel ./nix/node-fixture/configuration.nix;
              oracle = toplevel ./nix/node-fixture/oracle.nix;
            in
            pkgs.runCommand "node-from-blue" { } (if rendered == oracle then ''
              echo ${rendered} > $out
            '' else ''
              echo "nix/node-fixture/configuration.nix, rendered from node.b, evaluates to ${rendered}; oracle.nix to ${oracle}" >&2
              exit 1
            '');

          test-closure-narrow =
            let
              checksOf = repository.${system}.checks // repository.${system}.postMergeChecks;
              nameOf = p: (builtins.parseDrvName (lib.removePrefix "bidama-" (builtins.substring 33 (-1) (baseNameOf (builtins.unsafeDiscardStringContext p))))).name;
              reach = c: lib.sort lib.lessThan (map nameOf checksOf.${c}.passthru.test.bluePath.paths);
              want = {
                bidama-test-todokede-empresa = [ "deeta" "jisho" "junjo" "kansuu" "kazu" "kousei" "kyohi" "moji" "retsu" "ronri" "shinsuu" "shuugou" "todokede" ];
              };
              wrong = lib.filterAttrs (c: w: reach c != w) want;
            in
            pkgs.runCommand "test-closure-narrow" { } (if wrong == { } then "touch $out" else ''
              echo "a test check's BLUE_PATH holds more than the closure its tests reach: ${lib.concatStringsSep "; " (lib.mapAttrsToList (c: w: "${c} holds ${toString (lib.length (reach c))} bidama(s), wants ${toString w}") wrong)}" >&2
              exit 1
            '');

          check-tiers =
            let
              all = self.checksAll.${system};
              plan = lib.attrNames self.checks.${system};
              repo = repository.${system};
              on = (repositoryFor (tiers.assurance // { enable = true; })).${system};
              planOn = lib.attrNames (shipOf on all);
              held = lib.filter (n: all ? ${n}) repo.assuranceNames;
              inPlan = lib.filter (n: lib.elem n plan) held;
              notRestored = lib.filter (n: !(lib.elem n planOn)) held;
              rowNotRestored = lib.filter (n: !(on.checks ? ${n})) (lib.attrNames repo.assuranceChecks);
              declared = plan ++ lib.attrNames self.postMerge.${system} ++ lib.attrNames self.assurance.${system} ++ lib.attrNames self.quarantine.${system};
              left = lib.filter (n: !(lib.elem n declared)) (lib.attrNames all);
              twice = lib.filter (n: lib.elem n plan) (lib.attrNames self.postMerge.${system});
            in
            assert lib.assertMsg (repo.assuranceOn || inPlan == [ ]) "check-tiers: the land's shard plan (attrNames checks.${system}) holds the assurance checks ${lib.concatStringsSep ", " inPlan}";
            assert lib.assertMsg (notRestored == [ ]) "check-tiers: assurance.enable = true leaves ${lib.concatStringsSep ", " notRestored} out of the shard plan";
            assert lib.assertMsg (rowNotRestored == [ ]) "check-tiers: assurance.enable = true leaves ${lib.concatStringsSep ", " rowNotRestored} out of the project's checks";
            assert lib.assertMsg (left == [ ]) "check-tiers: ${lib.concatStringsSep ", " left} left every tier: each check of checksAll is in checks, postMerge or assurance";
            assert lib.assertMsg (twice == [ ]) "check-tiers: ${lib.concatStringsSep ", " twice} sit in two tiers";
            assert lib.assertMsg (held != [ ]) "check-tiers: no assurance check exists on ${system}, so the gate cannot say no";
            pkgs.runCommand "check-tiers" { } ''
              {
                echo "ship: ${toString (lib.length plan)}"
                echo "post-merge: ${toString (lib.length (lib.attrNames self.postMerge.${system}))}"
                echo "assurance (off): ${lib.concatStringsSep " " held}"
              } > $out
            '';

          # A bidama whose code does not check does not build.
          bidama-check-refuses = bl.mkCheckRefusalCheck { inherit blue; };
          bidama-checks-in-its-own-root = bl.mkBidama {
            name = "naibu";
            src = ./nix/bidama-root-fixture/naibu;
            inherit blue;
          };

          bidamas-floor =
            let
              floor = import ./bidamas/floor.nix;
              count = bl.treeNodeCount ./bidamas;
            in
            assert lib.assertMsg (count >= floor)
              "bidamas: only ${toString count} package(s) and level(s) found, expected >= ${toString floor} (bidamas/floor.nix); refusing a thinned distribution";
            pkgs.runCommand "bidamas-floor" { } "echo ${toString count} > $out";

          bidama-bluefiles-refuses =
            let
              refused = pkgs.testers.testBuildFailure (bl.mkBluefilesCheck {
                roots = [{ label = "packages(\"fixture\")"; root = ./nix/bluefile-fixture; }];
              });
            in
            pkgs.runCommand "bidama-bluefiles-refuses" { } ''
              grep -q 'packages("fixture"): bare/ holds bare.b and no Bluefile' ${refused}/testBuildFailure.log
              if grep -q 'held/' ${refused}/testBuildFailure.log; then echo "a bidama with a Bluefile was named" >&2; exit 1; fi
              touch $out
            '';

          # A caller's BLUE_PATH overrides the wrapper's pinned distribution.
          blue-path-override = bl.mkOverrideCheck { inherit blue; inherit (repository.${system}) bidamas; };

          # The installed distribution never shadows the file's own project.
          blue-project-first = bl.mkProjectFirstCheck { inherit blue; inherit (repository.${system}) bidamas; };

          blue-dist-glosses = bl.mkGlossCheck { inherit blue; inherit (repository.${system}) bidamas; word = "websocket"; glossed = "eigyou::tsuushin::ws_open"; };
          blue-dist-repairs = bl.mkRepairCheck {
            inherit blue;
            inherit (repository.${system}) bidamas;
            inherit (pkgsFor system) jq;
          };

          # The distribution the wrapper ships is this binary's revision: the
          # overlay's wrapper must wrap the blue this flake builds.
          distribution-is-the-binarys =
            let
              wrapped = (bidamasOverlay (pkgsFor system) (pkgsFor system)).blue-with-bidamas;
              says = p: build != null && lib.hasInfix "BLUE_BUILD\t:\t${build}\n" (p.launchLines or "");
              silent = lib.attrNames (lib.filterAttrs (_: p: !(says p)) { "packages.default" = self.packages.${system}.default; "overlays.bidamas blue-with-bidamas" = wrapped; });
              named = lib.attrNames (lib.filterAttrs (_: says) { "the blue the head checks run on" = blueFor system; "check-blue" = checkBlueFor system; });
            in
            assert lib.assertMsg (build == null || silent == [ ]) "${lib.concatStringsSep ", " silent} does not say which commit it was built from: pass `build` to mkBlueWithBidamas, or `blue --version` cannot tell two builds apart";
            assert lib.assertMsg (named == [ ]) "${lib.concatStringsSep ", " named} names its commit: every check that runs it then rebuilds on every commit; only the blue a person installs takes `build`";
            if wrapped.passthru.blue.outPath == (coreFor system).outPath
            then pkgs.runCommand "distribution-is-the-binarys" { } "touch $out"
            else throw "overlays.bidamas wraps ${wrapped.passthru.blue.outPath}, not this flake's blue ${(coreFor system).outPath}: the distribution and the binary come from different revisions";

          checks-on-stage0 =
            let
              routed = self.checksAll.${system}.docs.drvPath;
              head = repository.${system}.checks.docs.drvPath;
            in
            if tiers.checks.blue != "stage0" || routed != head
            then pkgs.runCommand "checks-on-stage0" { } "touch $out"
            else throw "nix/ship-tier.json sets checks.blue to stage0, yet checks.${system}.docs is built by this tree's blue core: the repository's checks must come from checkRepository, so a change to the Rust core never rebuilds the pure-blue checks";

          hooks-on-check-blue =
            if lib.hasInfix "#\${BLUE_HOOK_BLUE:-check-blue}" (builtins.readFile ./.githooks/blue)
              && self.packages.${system}.check-blue.drvPath == (checkBlueFor system).drvPath
              && lib.hasInfix "mirrored(root, \"namespace-census\")" (builtins.readFile ./gen/prepush.b)
              && lib.hasInfix "[\"BLUE_HEAD\", head_blue(root, dir)]" (builtins.readFile ./gen/prepush.b)
              && lib.hasInfix "generator_blue(g[0], tier_heads, getenv(\"BLUE_HEAD\"), blue_exe)" (builtins.readFile ./gen/regen.b)
            then pkgs.runCommand "hooks-on-check-blue" { } "touch $out"
            else throw ".githooks/blue must run the blue the checks run on (packages.${system}.check-blue, BLUE_HOOK_BLUE selects another): a push or a land that runs this tree's core rebuilds Rust for a .b-only change; and gen/prepush.b's census gate must build checks.namespace-census, because the census ratchets are the head core's tables and the pinned blue holds older ones; and its regen gate runs the generators nix/ship-tier.json checks.head names on the head blue (BLUE_HEAD, gen/regen.b generator_blue)";

          project-checks-on-stage0 =
            let
              fixture = ./nix/project-fixture;
              routed = (self.lib.project { src = fixture; }).checks.${system};
              head = (engine.mkProjectOutputs projectArgs { src = fixture; }).checks.${system};
              released = (engine.mkProjectOutputs (projectArgs // { checkBlueFor = system: standardWith (coreBy "stage0" system) system; checkCoreFor = coreBy "stage0"; }) { src = fixture; }).checks.${system};
              onCore = lib.filter (n: released.${n}.drvPath != head.${n}.drvPath) (lib.attrNames head);
              same = lib.filter (n: routed.${n}.drvPath == head.${n}.drvPath) onCore;
            in
            assert lib.assertMsg (onCore != [ ]) "project-checks-on-stage0: no check of nix/project-fixture reads the blue core, so the gate cannot say no";
            if tiers.checks.project != "stage0" || same == [ ]
            then pkgs.runCommand "project-checks-on-stage0" { } "touch $out"
            else throw "nix/ship-tier.json sets checks.project to stage0, yet lib.project builds the checks ${lib.concatStringsSep ", " same} with this tree's blue core: a consumer's checks must run on the released stage0 blue, so its nix flake check never builds blue's Rust core";

          core-inputs =
            let
              coreOf = src: (release (releaseArgs src)).packages.${system}.default.drvPath;
              whole = coreOf self;
              rust = coreOf coreTree;
              blueIn = lib.fileset.fileFilter (f: f.hasExt "b") ./crates;
              without = drop: coreOf (lib.fileset.toSource { root = ./.; fileset = lib.fileset.difference coreFiles drop; });
              read = lib.filter (f: without f != rust) (lib.fileset.toList blueIn);
              bidamaIn = lib.fileset.toList (lib.fileset.intersection coreFiles (lib.fileset.fileFilter (f: f.hasExt "b") ./bidamas));
            in
            if bidamaIn != [ ]
            then throw "coreFiles admits distribution source: ${lib.concatMapStringsSep ", " (f: lib.removePrefix "${toString ./.}/" (toString f)) bidamaIn}. A .b file in the core rebuilds the Rust on every edit to it; the CLI reads it from the distribution (bidamas/zenbu/cli/, BLUE_DIST)"
            else if whole != rust
            then throw "the blue core reads files beyond crates/, spec/rows/ and the Cargo files: built from the whole tree it is ${whole}, from those alone ${rust}. A .b file, a Bluefile.lock pin or a generated table in the core rebuilds every check; move it to the distribution (zenbu/word-shapes.tsv, BLUE_DIST)"
            else if without blueIn != rust
            then throw "the blue core reads blue source under crates/: ${lib.concatMapStringsSep ", " (f: lib.removePrefix "${toString ./.}/" (toString f)) read}. A .b file in the core rebuilds the Rust on every edit to it; move it to the distribution (bidamas/zenbu/cli/, read at run time through BLUE_DIST)"
            else pkgs.runCommand "core-inputs" { } "echo ${builtins.unsafeDiscardStringContext rust} > $out";

          # D1: the overlay wraps the package set's own `blue` when it has one,
          # so an override reaches blue-with-bidamas and every blueApp.
          overlay-reads-final-blue =
            let
              marker = pkgs.runCommand "blue-override" { } "mkdir -p $out/bin";
              over = (pkgsFor system).extend (final: prev: { blue = marker; });
              wrapped = (bidamasOverlay over over).blue-with-bidamas;
            in
            if wrapped.passthru.blue.outPath == marker.outPath
            then pkgs.runCommand "overlay-reads-final-blue" { } "touch $out"
            else throw "overlays.bidamas wraps ${wrapped.passthru.blue.outPath}, not the package set's overridden blue ${marker.outPath}";

          # The binary nix builds runs a bare script with no Bluefile and no
          # BLUE_PATH, and the script's `use("retsu")` reaches the standard
          # distribution compiled into it (`blue_lang_pkg::embedded`).
          script-standard = pkgs.runCommand "script-standard" { } ''
            ${blue}/bin/blue ${./examples/00_script.b} standard > $out
            grep -qx STANDARD $out
          '';

          package-fidelity = import ./nix/package-fidelity.nix { inherit lib pkgs blue bl; src = ./.; };

          # Every word the engine lowers, read back from a built project: the
          # fixture states the words this repository's own Bluefile does not
          # (a root `needs`, a tool, runs reading runs, a check, an app).
          project-fixture = import ./nix/project-fixture/check.nix {
            inherit pkgs blue engine;
            src = ./nix/project-fixture;
            appliance = applianceFor system;
          };

          toolchain-matrix =
            let
              rows = {
                rust = {
                  package = blue;
                  conformance = self.checks.${system}.conformance;
                };
              };
              matrix = import ./nix/toolchain-matrix.nix {
                inherit lib rows;
                entries = toolchainEntries;
              };
              probe = import ./nix/toolchain-matrix.nix {
                inherit lib rows;
                entries = toolchainEntries // {
                  probe = {
                    runtime = "rust";
                    front = "rust";
                    memory = "counted";
                  };
                };
              };
            in
            assert lib.assertMsg (matrix.missing == [ ])
              "toolchain-matrix: buildable entries ${lib.concatStringsSep ", " matrix.missing} have no matrix row; add one beside rust";
            assert probe.missing == [ "probe" ];
            pkgs.runCommand "toolchain-matrix" { } ''
              ${lib.concatMapStrings (n: ''
                test -x ${rows.${n}.package}/bin/blue
                test -e ${rows.${n}.conformance}
                echo "${n}: blue builds and conformance holds" >> $out
              '') matrix.buildable}
            '';

          toolchain-selection =
            let
              lower = d: engine.projectFor { inherit pkgs blue toolchainEntries; src = ./nix/toolchain-fixture + "/${d}"; };
              refused = d: !(builtins.tryEval (lower d).name).success;
              chosen = lower "rust";
            in
            assert chosen.blueToolchain == "rust";
            assert refused "unknown";
            assert refused "later";
            pkgs.runCommand "toolchain-selection" { } ''
              test -e ${chosen.runner}
              echo "rust lowers and builds; an unknown entry and a not-yet-buildable entry are refused" > $out
            '';

          project-overlay =
            let extended = pkgs.extend (self.lib.project { src = ./nix/project-fixture; }).overlays.default;
            in pkgs.runCommand "project-overlay" { } ''
              test -x ${extended.greet}/bin/greet
              test -x ${extended.hello}/bin/hello
              touch $out
            '';

          source-fixture = import ./nix/source-fixture/check.nix {
            inherit pkgs blue engine;
            src = ./nix/source-fixture;
            tree = self;
          };

          # The golden corpus: examples/ is a blue project of its own, lowered
          # by the same engine every project uses. Its checks are this check's
          # inputs, so each example's tests, the example bidama's tests, its
          # collision gate against the public distribution and both lock gates
          # must pass. An example that stops working is a red build.
          examples =
            let ex = engine.projectFor { inherit pkgs blue; src = ./examples; };
            in pkgs.runCommand "examples" { } ''
              ${lib.concatMapStrings (c: "echo ${c} >> $out\n") (lib.attrValues ex.checks)}
            '';

          # The worked image-and-workload project (examples/service): its
          # workload file gated fresh everywhere and, on Linux, its image
          # built through substrate and gated distroless. The packages are
          # inputs too, so the image tarball itself is built, not only its
          # closure scanned.
          example-service =
            let ex = engine.projectFor { inherit pkgs blue; src = ./examples/service; oci = ociFor system; legacy = { directImages = true; rawWorkloads = true; }; };
            in pkgs.runCommand "example-service" { } ''
              ${lib.concatMapStrings (d: "echo ${d} >> $out\n") (lib.attrValues ex.checks ++ lib.attrValues ex.packages)}
            '';

          example-service-factory =
            let ex = engine.projectFor { inherit pkgs blue; src = ./examples/service; oci = ociFor system; legacy.rawWorkloads = true; };
            in pkgs.runCommand "example-service-factory" { } ''
              ${lib.concatMapStrings (d: "echo ${d} >> $out\n") (lib.attrValues ex.checks ++ lib.attrValues ex.packages)}
            '';

          example-service-workload-off =
            let
              ex = engine.projectFor { inherit pkgs blue; src = ./examples/service; oci = ociFor system; };
              refused = builtins.tryEval (builtins.deepSeq (builtins.attrNames ex.checks) true);
            in
            assert lib.assertMsg (!refused.success) "example-service-workload-off: a workload lowered with rawWorkloads off";
            pkgs.writeText "example-service-workload-off" "refused";

          component-fixture =
            let ex = engine.projectFor { inherit pkgs blue moduleTrio chartLibraries; src = ./nix/component-fixture; oci = ociFor system; component = componentFor system; };
            in ex.checks.service-greeter-component-serves or (pkgs.writeText "component-fixture" "no component on ${system}");

          example-http =
            let ex = engine.projectFor { inherit pkgs blue moduleTrio chartLibraries; src = ./examples/http; oci = ociFor system; component = componentFor system; };
            in pkgs.runCommand "example-http" { } ''
              ${lib.concatMapStrings (d: "echo ${d} >> $out\n") (lib.attrValues ex.checks ++ lib.attrValues ex.packages)}
            '';

          # A service that reaches the kernel, read back from its rendered chart
          # (`nix/chart-gate.b`): a DaemonSet with host network, bpffs, tracefs
          # and exactly its capabilities, and a release that cannot widen them.
          # It loads no program, so it needs no KVM.
          example-zero-trust-edge-gateway =
            let ex = engine.projectFor { inherit pkgs; blue = shippedHostFor "native" system; src = ./examples/zero-trust-edge-gateway; };
            in pkgs.runCommand "example-zero-trust-edge-gateway" { } ''
              ${lib.concatMapStrings (d: "echo ${d} >> $out\n") (lib.attrValues ex.checks ++ lib.attrValues ex.packages)}
            '';

          example-two-spaces =
            let ex = engine.projectFor { inherit pkgs; blue = shippedHostFor "native" system; src = ./examples/two-spaces; };
            in pkgs.runCommand "example-two-spaces" { } ''
              ${lib.concatMapStrings (d: "echo ${d} >> $out\n") (lib.attrValues ex.checks ++ lib.attrValues ex.packages)}
            '';

          example-kernel-agent =
            let ex = engine.projectFor { inherit pkgs blue moduleTrio chartLibraries; src = ./examples/kernel-agent; oci = ociFor system; };
            in pkgs.runCommand "example-kernel-agent" { } ''
              ${lib.concatMapStrings (d: "echo ${d} >> $out\n") (lib.attrValues ex.checks ++ lib.attrValues ex.packages)}
            '';

          # `vm_check` on both arms, read back at evaluation: a kernel that boots
          # is a check that needs KVM, a kernel built from source is a package
          # alone, and elsewhere there is one check whose name says it is absent.
          vm-check-lowering = import ./nix/vm-check-lowering.nix { inherit lib pkgs pkgsFor; };

          example-frontend =
            let ex = engine.projectFor { inherit pkgs blue; src = ./examples/frontend; };
            in pkgs.runCommand "example-frontend" { } ''
              ${lib.concatMapStrings (d: "echo ${d} >> $out\n") (lib.attrValues ex.checks ++ lib.attrValues ex.packages)}
            '';

          # The worked ibuki docking project (examples/docking):
          # a pure ceiling, a stepped clock and a seeded provider scoped to
          # shomei; its test docks its own lock's capability record as a
          # crystal, and its app is sealed into an appliance.
          example-docking =
            let ex = engine.projectFor { inherit pkgs blue; src = ./examples/docking; appliance = applianceFor system; };
            in pkgs.runCommand "example-docking" { } ''
              ${lib.concatMapStrings (d: "echo ${d} >> $out\n") (lib.attrValues ex.checks ++ lib.attrValues ex.packages)}
            '';
        } // lib.optionalAttrs (ociFor system != null) {
          # The distroless gate's positive control: an image built with a
          # shell must be refused as distroless-static, naming the shell, or
          # the gate above could be passing over a closure it cannot read.
          image-gate-refuses =
            let
              oci = ociFor system;
              ex = engine.projectFor { inherit pkgs blue oci; src = ./examples/service; legacy = { directImages = true; rawWorkloads = true; }; };
            in
            ex.imageGate {
              name = "image-gate-refuses";
              tier = "distroless-static";
              refuses = true;
              image = oci.mkDistrolessImage {
                service = "image-gate-control";
                package = blue;
                publishName = "localhost/image-gate-control";
                publishTag = "0";
                entrypoint = [ "${blue}/bin/blue" ];
                shell = true;
              };
            };
        } // lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          alsa = workspaceTests {
            src = ./.;
            name = "blue-alsa";
            config = {
              runs = [ { args = [ "-p" "blue-lang-senses" "--test" "alsa" ]; } ];
              env = {
                BLUE_AUDIO_LIBRARY = "${pkgs.alsa-lib}/lib/libasound.so.2";
                BLUE_REQUIRE_ALSA = "1";
              };
            };
          };
        } // {
          module-surface = import ./nix/module-surface-check.nix {
            inherit lib;
            # blue's own overlay, because `programs.blue.package` defaults to
            # `pkgs.blue` (module-trio.nix:367) — a bare nixpkgs has no such
            # attribute and the module cannot be evaluated at all without it.
            pkgs = import nixpkgs {
              inherit system;
              overlays = [ base.overlays.default ];
            };
            homeManagerModule = base.homeManagerModules.default;
            nixosModule = base.nixosModules.default;
            darwinModule = base.darwinModules.default;
          };
        }))
      ) base.checks;

      checks = lib.mapAttrs (system: all:
        let
          named = tiers.postMerge;
          nixOnly = [ "hello-virt32-qemu" "bench-ratchet" ];
          grown = lib.filter (n: !(lib.elem n nixOnly)) named;
          tier = repository.${system}.postMergeNames;
          off = lib.optionals (!repository.${system}.assuranceOn) repository.${system}.assuranceNames;
          pre = shipOf repository.${system} all;
          unknown = lib.filter (n: !(all ? ${n})) named;
          unknownQuarantine = lib.filter (n: !(lib.any (s: self.checksAll.${s} ? ${n}) (lib.attrNames self.checksAll))) quarantined;
          unexplained = lib.filter (q: (q.why or "") == "") tiers.quarantine;
          quarantinedTwice = lib.filter (n: lib.elem n (tier ++ repository.${system}.assuranceNames)) quarantined;
          unknownAssurance = lib.filter (n: !(lib.any (s: self.checksAll.${s} ? ${n}) (lib.attrNames self.checksAll))) repository.${system}.assuranceNames;
          members = lib.splitString "\n" all.project.buildCommand;
          leaked = lib.filter (n: all ? ${n} && lib.elem "echo ${all.${n}} >> $out" members) (tier ++ off);
          shardsLeft = lib.filter (n: lib.any (t: lib.hasPrefix "${t}-" n) (lib.attrNames shardsOf)) (lib.attrNames pre);
          shardsOf = lib.filterAttrs (t: _: lib.elem t named) repository.${system}.shards;
        in
        assert lib.assertMsg (grown == [ ]) "nix/check-tiers.nix names ${lib.concatStringsSep ", " grown}: it holds only the nix-only checks no Bluefile row declares, and only shrinks; a check row's tier is its {stage: :post_merge}";
        assert lib.assertMsg (unknown == [ ]) "nix/check-tiers.nix: postMerge names ${lib.concatStringsSep ", " unknown}, which no check of ${system} is";
        assert lib.assertMsg (unknownQuarantine == [ ]) "nix/check-tiers.nix: quarantine names ${lib.concatStringsSep ", " unknownQuarantine}, which no check of any system is; a fixed check leaves the list";
        assert lib.assertMsg (unexplained == [ ]) "nix/check-tiers.nix: every quarantine row says why its check is red (why = ...)";
        assert lib.assertMsg (quarantinedTwice == [ ]) "nix/check-tiers.nix: ${lib.concatStringsSep ", " quarantinedTwice} sit in quarantine and in another tier";
        assert lib.assertMsg (unknownAssurance == [ ]) "nix/check-tiers.nix: assurance.checks names ${lib.concatStringsSep ", " unknownAssurance}, which no check of any system is";
        assert lib.assertMsg (leaked == [ ]) "checks.project still builds the checks ${lib.concatStringsSep ", " leaked} of a tier that is off; pass the tier to projectFor";
        assert lib.assertMsg (shardsLeft == [ ]) "the pre-merge checks keep shards of a post-merge check: ${lib.concatStringsSep ", " shardsLeft}; projectFor's postMergeNames must carry each tier check's shards";
        pre
      ) self.checksAll;

      postMerge = lib.mapAttrs (system: all:
        lib.getAttrs (lib.filter (n: all ? ${n}) repository.${system}.postMergeNames) all
      ) self.checksAll;

      quarantine = lib.mapAttrs (system: all:
        lib.getAttrs (lib.filter (n: all ? ${n}) quarantined) all
      ) self.checksAll;

      assurance = lib.mapAttrs (system: all:
        lib.getAttrs (lib.filter (n: all ? ${n}) repository.${system}.assuranceNames) all
      ) self.checksAll;
    };
}
