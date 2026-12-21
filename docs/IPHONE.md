---
kind: explanation
summary: the iPhone placement, a whole iPhone app written in blue with one open Rust shell, a nix pipeline from source to simulator, device and CI (design; I0 and I1 tested, 2026-11-10)
---

# IPHONE: a whole iPhone app in blue

Status: DESIGN, 2026-11-10; I0 and I1 TESTED. Owner of the design: this file. It refines
[`SUBSTRATE.md`](SUBSTRATE.md) layer 2 (L2.3 Mobile) and
[`FRONTEND-PLAN.md`](FRONTEND-PLAN.md) F15. The tier ledger at the end is the
only place a status is claimed.

## 1. Destination

An iPhone app is one blue program. The game loop, the scene, input handling,
the interface, the network and the save format are blue. One open Rust shell
runs every such app: it starts UIKit, owns the Metal layer and the display
link, gives touches to blue, and draws what blue returns. No app has Rust code
of its own.

One nix pipeline takes the program to the simulator, to a phone and to CI. The
pipeline is blue too: the bundle manifest, the entitlements and the deploy
steps are blue values, rendered to plist and run by blue. A screenshot of the
simulator is the test oracle, and a golden diff gates every change.

The framework, the shell and the pipeline are open source. A product (Aqui) is
a private repo that holds only blue sources and assets.

World-facts that bound this:

| # | World-fact | Consequence |
|---|---|---|
| W1 | iOS forbids executing code that the app did not ship (App Store Review 2.5.2) and forbids JIT outside the system browser | the interpreter, or compiled blue, ships inside the bundle; live edit is for dev builds only |
| W2 | UIKit and Metal are Objective-C ABIs | the shell speaks them through `objc2` (CONTAIN THE C: the lowest ABI, one seam) |
| W3 | a device install needs a signing identity; a free team gives 7-day profiles; TestFlight needs a paid Apple Developer membership | device and TestFlight phases wait on an operator decision |
| W4 | the simulator needs no signature beyond ad hoc, and renders Metal on the host GPU | all visual iteration and CI run on the simulator |
| W5 | iOS builds need macOS and Xcode | CI for a public repo runs on GitHub-hosted macOS runners (free for public repos); a private repo needs a self-hosted macOS runner |

## 2. Ground (measured 2026-11-10)

The Rust loop exists in `pleme-io/asobi` (private). Its stages:

| Stage | Where | Tier |
|---|---|---|
| Cross-compile `aarch64-apple-ios`, `aarch64-apple-ios-sim` | `substrate/lib/build/rust/ios-game-flake.nix` | tested |
| Bundle: typed Info.plist and entitlements | `asobi/crates/embarque` (`bundle.rs`, `plist.rs`, `entitlements.rs`) | tested |
| Ad hoc and device signing, `simctl`/`devicectl` deploy | `embarque/src/sim.rs` | tested (device: 2026-06-16) |
| Screenshot and golden diff | `embarque/src/main.rs`, `nix run .#integ-sim` | exists, run by hand only |
| CI | `substrate/.github/workflows/ios-game-ci.yml` | exists, never run |
| TestFlight | `actions/app-store-connect` | exists, never used |

The app shell is `asobi/crates/asobi-smoke` (UIApplication, scene delegate,
`CAMetalLayer`, `CADisplayLink`, UITouch). The Metal backend is
`asobi/crates/engawa-metal` over the public render-graph IR `pleme-io/engawa`.

Blue today: `blue-lang-host` embeds the interpreter in Rust with `#[host]`
blocks; `blue-lang-runtime` is pure Rust. Both build for `aarch64-apple-ios`
and `aarch64-apple-ios-sim` with no source change (I0, section 8).
`blue-lang-wasm` has no import table. `blue run` runs each program on the
bytecode VM or on the tree-walker, by the door rule of
[PERFORMANCE.md §1.4](PERFORMANCE.md#14-the-vm-against-the-tree-walker), and
blue's native backends (chuuzou to Rust, hashiru to x86-64,
[PURE-BLUE.md](PURE-BLUE.md)) have no `aarch64-apple-ios` target.
`crates/blue-lang-ios` is the shell (I1, section 8).

## 3. Decisions

| Decision | Chosen | Rejected, and why |
|---|---|---|
| How blue runs on the phone | the native interpreter (`blue-lang-runtime` through `blue-lang-host`) linked into the shell; compiled blue later through H7 | a wasm engine: iOS forbids JIT, so it is an interpreter inside an interpreter, and blue-lang-wasm has no import table |
| The seam between blue and the shell | blue exports `init`, `frame(state, input) -> {state, draw}` and `event(state, ev) -> state`; `draw` is a value (a list of draw commands, later an engawa render graph) | blue calling Metal: puts the Objective-C ABI into blue and makes a frame unreplayable |
| Where the shell lives | `blue/crates/blue-lang-ios` (public), a placement host beside `blue-lang-wasm` | inside asobi: private, and a second copy per app |
| The Metal backend | `engawa-metal` moves from asobi to `pleme-io/engawa` (public) after a `mekakushi` scan | keep it private: then the open shell cannot draw |
| The pipeline | a blue bidama: the app spec, plist and entitlement rendering, sign, deploy, screenshot and diff are blue words over `proc`; nix builds and caches | keep embarque as the driver: business logic in Rust; embarque stays, configured off, as the parity oracle until the blue pipeline matches it |
| The app spec | a blue `app(...)` value (bundle id, version, min OS, orientation, capabilities) | `defgame` in tatara-lisp: a second language for the same fact |
| CI | the framework runs on GitHub-hosted macOS (public repo, free); a product repo runs on a self-hosted macOS runner pool on a fleet Mac | a Linux pod runner: cannot run Xcode |

## 4. States

A run of the pipeline is in exactly one state:

```mermaid
stateDiagram-v2
    [*] --> Built: nix build (shell + bundled .b)
    Built --> Bundled: render plist and entitlements from app(...)
    Bundled --> SignedAdHoc: codesign ad hoc (simulator)
    Bundled --> SignedDevice: codesign with identity (device)
    Bundled --> Refused: no identity for a device run
    SignedAdHoc --> Running: simctl install + launch
    SignedDevice --> Running: devicectl install + launch
    Running --> Shot: screenshot after N frames
    Shot --> Green: diff within tolerance
    Shot --> Red: diff over tolerance
    Shot --> Blind: no frame drawn (black or no process)
    Red --> [*]
    Green --> [*]
    Blind --> [*]
```

`Blind` is its own state: a black screen or a dead process is not a red diff
and never a green one. `Refused` names what is missing (an identity, a
profile) and stops only that run.

## 5. Flow of one frame

```mermaid
sequenceDiagram
    participant D as CADisplayLink
    participant S as shell (Rust, objc2)
    participant B as blue program
    participant M as engawa-metal
    D->>S: tick(t)
    S->>B: frame(state, {t, touches})
    B-->>S: {state', draw}
    S->>M: encode(draw)
    M-->>S: drawable presented
```

The shell keeps `state` as an opaque blue value. A recorded list of inputs
replays a session frame by frame (the H4 replay rule).

## 6. Phases

| Phase | Builds | Gate (red run first) |
|---|---|---|
| I0 | `blue-lang-runtime` and `blue-lang-host` build for both iOS targets in nix | a simulator process evaluates a bundled `.b` and prints its result to the console |
| I1 | `blue-lang-ios`: the shell, `frame`/`event` seam, draw commands `clear` and `rect` | a screenshot shows the colour and rectangle that the `.b` chose; golden diff in a test |
| I2 | the pipeline bidama: `app(...)`, plist and entitlement rendering, ad hoc sign, deploy, screenshot, diff | `blue` runs the whole simulator loop with no embarque; parity with embarque's plist |
| I3 | CI: a public workflow on hosted macOS for the framework; a self-hosted macOS runner pool for product repos | a pushed change runs the golden loop in CI |
| I4 | the engine surface as bidamas: touch gestures, text, sprites and atlases, save, rollback simulation (reuses the P2P netcode) | an example game in blue plays on the simulator |
| I5 | device deploy and TestFlight | the app runs on a phone; a TestFlight build uploads (W3) |
| I6 | speed: the VM door on the phone build, then an aarch64 native backend (H7) | a frame fits the 120 Hz budget on a phone |
| IS | the sensor seam: every phone sensor reaches blue as a typed sample event | a `.b` on a phone shows a live IMU sample and sends it off the phone |

### 6.1 Order

```mermaid
flowchart LR
    I2[I2 pipeline bidama] --> I3[I3 CI]
    I2 --> I5[I5 device + TestFlight]
    IS0[IS0 host words on iOS] --> IS[IS1-IS7 sensors]
    I2 --> IS
    I4U[I4.1-I4.4 UI surface] --> IS
    I3 --> IS7[IS7 replay goldens in CI]
    IS --> IS7
    I4U --> I4G[I4.5 game words]
    I4G --> I6[I6 speed]
```

The first app on this placement is a sensor app, not a game. So the UI half
of I4 and the sensor seam come before the game half of I4.

### 6.2 Units (enumerated 2026-12-21)

Each unit has a reuse column. A unit that reuses nothing names why.

**I2: the pipeline bidama (simulator)**

| Unit | Builds | Reuses | Gate |
|---|---|---|---|
| I2.1 | one pipeline bidama, extracted from the two copies that exist | `crates/blue-lang-ios/sim.b` (plist writer, build, ad hoc sign, simctl); a private product's `ios.b` (856 lines: `bless`, `screens`, typed entitlements, fenix toolchain) | both callers are thin callers of the bidama |
| I2.2 | the `app(...)` spec: bundle id, version, min OS, orientation, capabilities, sensors | `embarque` `bundle.rs` (16 typed plist keys), `entitlements.rs` | byte parity with embarque's plist for one spec; then embarque is configured off, kept as the oracle |
| I2.3 | sign: ad hoc, and identity with an embedded profile | `embarque/src/sim.rs` codesign arguments (`--generate-entitlement-der`) | a device run with no identity is `Refused` and names what is missing |
| I2.4 | deploy verbs: `simctl` and `devicectl` install and launch | `embarque/src/sim.rs` commands; the words `exec_capture` and `status_of` | the example launches on the simulator from the bidama alone |
| I2.5 | shot and diff | `tests/golden.rs` stays the diff (slack 8, 1 % of pixels) until a PNG word exists | a changed colour is red; a flat frame is `Blind` |
| I2.6 | `bless` and a screens matrix | the private `ios.b` verbs | one command re-blesses every golden |
| I2.7 | replay: a taped list of `event`s drives the simulator | H4 `blue run --record` and `blue replay` | the golden of a replayed session matches |
| I2.8 | the dev loop docs point at the blue path | the `ios-dev-loop` skill (asobi shape today) | the skill names no embarque command |

**I3: CI**

| Unit | Builds | Reuses | Gate |
|---|---|---|---|
| I3.1 | a reusable blue iOS flow: build for the simulator, golden, replay goldens | `substrate` `ios-game-ci.yml` (Rust shape: lint, test, build-sim); a blue variant row, not a replacement | the flow runs on a caller |
| I3.2 | two runner variants, selected per repo: GitHub-hosted macOS (public framework) and a self-hosted macOS pool on a fleet Mac (product repos) | the fleet's engenho GitHub runner pools (darwin module exists; a pool serves one repo) | a pushed change in each variant runs the loop |
| I3.3 | the job sees Xcode, the simulator set and the keychain | — (the pool job replaces `HOME`; measure whether `simctl` still sees its devices) | a red run: a job with the wrong `HOME` reports `Blind`, not green |
| I3.4 | CI is configured per repo (`PLEME_CI`, `PLEME_DARWIN_CI`; darwin CI is off by default) | the fleet CI tier switches | the flow is off until a repo turns it on |

**I4: the UI surface first, the game surface second**

| Unit | Builds | Reuses | Gate |
|---|---|---|---|
| I4.1 | draw commands `text` and `image` | `src/draw.rs` (a bad command is refused alone) | a golden shows text the `.b` chose |
| I4.2 | `render(tree, :ios)`: a gamen element tree lowers to the draw list | `bidama-gamen` (`view`, `table`, `meter`, `check`; `render` has one working target, `:html`; `:ios` is a new row) | one tree renders to `:html` and `:ios` |
| I4.3 | hit test: a touch becomes a gamen event | gamen `signal`, `machine` (F6) | a tap on a golden replay toggles a `check` |
| I4.4 | a settings screen generated from settei knobs | `bidama-settei` `knob`, `control` | a knob added to the spec appears on the screen with no view code |
| I4.5 | sprites, atlases, save, rollback simulation | the P2P netcode | as in the phase table |

**I5: device and TestFlight**

| Unit | Builds | Reuses | Gate |
|---|---|---|---|
| I5.1 | a device run of the example with the free team | I2.3, I2.4; embarque `device-run` (ran on a phone 2026-06-16) | the example draws on the operator's phone |
| I5.2 | profile renewal: a vigy watches profile expiry and renews through `xcodebuild -allowProvisioningUpdates` | `defvigy`; the renewal steps (manual today) | an alert fires 48 h before a profile expires; renewal needs no command by hand |
| I5.3 | the signing identity and profiles are declared credentials, placed by IaC from secret refs into a dedicated keychain | the fleet's sops plane | no hand `security import` step remains |
| I5.4 | an `.ipa` export step (paid team) | — (absent everywhere) | an `.ipa` validates with `altool --validate-app` |
| I5.5 | TestFlight upload on a tag (paid team) | `actions/app-store-connect` (never run; it does not place the `.p8` key: fix that) | a build reaches TestFlight |
| I5.6 | CD: main green installs on the phone when it is reachable (network pairing) | I2.4 | a merge reaches the phone with no manual step |

**IS: the sensor seam**

| Unit | Builds | Reuses | Gate |
|---|---|---|---|
| IS0 | host words on iOS: `blue-lang-host` turns on the runtime `host` and `sys` features | the runtime's `now_ns`, `append_log`, `nats_*`, `http_request` (tested on desktop; not reachable on the phone today) | a `.b` in the simulator publishes one NATS message to the host Mac |
| IS1 | the sensor table: one row per kind `{kind, framework, rate, unit, usage, background, enable}` | the closed-table idiom (`capability_table!`, a loader table) | an unknown kind is refused alone; a disabled row starts nothing |
| IS2 | the sample event `{kind: :sample, sensor, seq, at_ns, values, unit}`, monotonic time plus one wall-clock anchor per session | the `event` seam; `shinchoku` `sample(at_ms, value)` | a test feeds samples and reads them back from state |
| IS3 | the rows, in this order: motion (CoreMotion: accel, gyro, magnetometer, attitude), altimeter, location, device state (battery, thermal, network path), microphone, camera frames, depth and mesh (ARKit, LiDAR models), health (HealthKit, read only) | microphone: `blue-lang-senses` `capture_audio` over AudioToolbox (tested on macOS, not on iOS); all else: one objc2 module per framework inside the one `unsafe` seam | each row shows a live value on the phone |
| IS4 | permissions derived from the table: each enabled row adds its usage string and background mode to `app(...)` | I2.2 | an enabled sensor with no usage string does not build; only location and audio claim background modes (iOS world-fact) |
| IS5 | sample bytes: a canonical root per batch, packed floats | `seikika` `root`; `baito` `pack` (it refuses `f32` today; a float word exists in one app: lift it through the concept merge) | the same batch gives the same root on the phone and the host |
| IS6 | an offline buffer: a hash-chained log per session, sent when the network is back | `isshou/nisshi` (`el_append`, `el_verify`); `chozou` `sutoriimu` outbox | a session recorded offline arrives whole, and its chain verifies |
| IS7 | replay goldens in CI: the simulator has no IMU, so a taped session feeds IS2 | I2.7 | a sensor screen gets a golden with no hardware |

## 7. Open questions

| Question | Type |
|---|---|
| Paid Apple Developer membership for TestFlight (I5.4, I5.5) | world-fact, operator decision |
| Which fleet Mac hosts the private macOS runner pool | ours (a darwin pool exists on one fleet Mac with Xcode) |
| Pixel diff in blue needs PNG decode: a host word or a bidama | ours; `golden.rs` stays the diff until then |
| Is the interpreter fast enough for a 2D game frame before I6 | ours, measured at I1 (p50 0.8 to 1.7 ms per step) |
| The pipeline bidama's name | ours, by the naming ceremony |

## 8. Tier ledger

| Item | Tier |
|---|---|
| Destination and phases | DESIGN |
| I0 | TESTED, 2026-11-10 |
| I1 | TESTED, 2026-11-10 |
| I2 to I6 | DESIGN; units enumerated 2026-12-21 (section 6.2) |
| IS | DESIGN; units enumerated 2026-12-21 (section 6.2) |

Evidence for I0 and I1 (iPhone 17 Pro simulator, iOS 26.1, Xcode 26.4.1,
debug build):

| Item | Evidence |
|---|---|
| I0 build | `blue run crates/blue-lang-ios/sim.b -- build` builds `blue-lang-runtime`, `blue-lang-host` and `blue-lang-ios` for both iOS targets; `nix run .#ios-sim -- build` runs the same file with the fenix iOS toolchain |
| I0 gate | `simctl launch --console-pty` prints `blue-ios: init() = {:taps 0}` from the bundled `app.b` |
| I1 seam | `crates/blue-lang-ios`: `init`, `frame(state, input) -> {state, draw}`, `event(state, ev) -> state`; draw commands `clear` and `rect`; a bad command is refused alone and its siblings draw (`tests/program.rs`) |
| I1 gate | `blue run crates/blue-lang-ios/sim.b -- golden` builds, bundles, signs ad hoc, installs, launches, takes a screenshot and runs `tests/golden.rs` against `golden/iphone-17-pro.png` |
| Red run | the rectangle colour changed in the `.b`: the diff is red, 12.5 % of the pixels differ; back to the committed `.b`: green |
| Frame time | the blue `frame` call: p50 0.2 to 0.5 ms; the whole step with Metal: p50 0.8 to 1.7 ms (120-frame windows) |

The shell keeps all `unsafe` code in `src/shell.rs`: the crate root has
`#![deny(unsafe_code)]` and one `#[allow(unsafe_code)]` on that module.
