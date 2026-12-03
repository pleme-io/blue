---
kind: explanation
summary: the default platform for a blue service, from Bluefile to a running node (design)
---

# BUILD-STACK — the default platform for a blue service, from Bluefile to a running node

Status: ⏳ in progress. The runtime rung (§2), its judge, the engine component
and the wasm chart are built. The [Ledger](#ledger) at the end says what else
is built. This doc joins designs into one chain: `SERVICE-ACCESS.md` (what a
service may touch) and `BUILD-ASSURANCE.md` (what a build proves, how fast,
from which cache), with blue compiled to wasm. The whole-stack architecture
that this chain serves (business logic in blue, everything else rendered, three
layers) is `SUBSTRATE.md` (2026-11-09).

## 1. Destination

A blue service is one declaration. Compiling it produces, with nothing written
by hand: one **wasm component** that engenho runs on its wasm backend (the
default) or one **native** artifact (the typed fallback: a nix closure on an
engenho node, a distroless image on a foreign cluster), one **Helm chart**, and
the **Flux objects** for each place it runs. The build runs once, on the build node, and lands in the **sui** cache;
every other machine substitutes. **engenho** runs the chart on any node.
GitHub Actions is the trigger and the face; sui is the scheduler and the cache.
No Hydra, no hand-written YAML, no image with a shell, no service with a
writable disk.

```mermaid
flowchart LR
  BF[Bluefile service + model + access] --> C{runtime}
  C -->|default| W[wasm component<br/>engine + program bundle]
  C -->|named WASI gap| D[native<br/>nix closure or distroless image]
  W --> H[Helm chart<br/>haibi, values schema]
  D --> H
  H --> F[Flux HelmRelease + Kustomization<br/>per placement]
  F --> E[engenho on any node]
  subgraph build node
    A[Actions: blue-project.yml] --> S[sui: schedule, build, cache]
  end
  S -. substitutes .-> E
```

## 2. The runtime rung (the standard; operator, 2026-10-28)

**A blue service's default runtime is a WASI preview 2 component on engenho's
wasm backend. Native is the fallback, and it requires a named WASI-capability
gap.** Native stays one typed field away: behaviour is configured off, never
deleted.

| Rung | When | What runs |
|---|---|---|
| **wasm** (default, no field) | every service whose `access` WASI can grant | blue's engine component (`crates/blue-lang-component`, built once per blue revision for `wasm32-wasip2`) plus the service's program bundle (`packages.service-<name>-component`); on engenho the pod carries `runtimeClassName: wasm` and image `nix:<closure>` from the chart (S4; the release sets `runtime.component.closure` to that package's store path, and the chart refuses to render without it), and engenho's `kidou` preopens the bundle read-only at `/app` and derives the grants from `access` |
| **native** | `runtime: :native, because: :<gap>`, where the gap is real | the program as a native process: a nix closure on an engenho node, `mkHardenedImageSet`'s distroless image on a cluster that runs OCI |
| never | — | an image with a shell, a writable root filesystem, a service that reads or writes outside its declared `access` |

### 2.1 The decision rule: which access WASI grants, which forces native

The judge is `blue_lang_pkg::deploy::runtime` (`needs`, `runtime_of`). It reads
the service's `access` and its `host`, never a guess:

| Declaration | WASI grant | Rung |
|---|---|---|
| `:network`, `listen` | `wasi:sockets` TCP bind on each listen port | wasm |
| `:network`, `egress: ["host:port"]` | `wasi:sockets` connect and `wasi:http` outgoing to exactly those peers | wasm |
| `:filesystem`, `reads` / `writes` | `wasi:filesystem` preopens, read-only for reads, writable for writes | wasm |
| `:clock`, `:entropy`, `:environment` | `wasi:clocks`, `wasi:random`, `wasi:cli/environment` | wasm |
| `exec: [...]` or `:process` | none: WASI preview 2 has no process spawn or exec | native, `because: :process` |
| `host: "<package>"` | none: the program is a native host binary | native, `because: :host_program` |
| `:kernel_bpf` | none: WASI reaches no kernel ABI | native, `because: :device`, and the chart is a DaemonSet with exactly `BPF`, `PERFMON` and `NET_ADMIN`, bpffs and a read-only tracefs (`KERNEL.md`) |
| a device, GPU or other kernel ABI (CONTAIN THE C) | none | native, `because: :device` (a world fact the access cannot show) |

The judge refuses each bad entry alone and names it:

- wasm while the service needs a gap: *"a service runs as a wasm component by
  default, and its access declares exec /bin/git: WASI preview 2 has no process
  spawn or exec; state `runtime: :native, because: :process`"*;
- `runtime: :native` with no `because`, an unknown gap, or a gap nothing in the
  service needs (a stale reason would keep a service native for nothing);
- `because` without `runtime: :native`.

This keeps one rule: the declaration states what the service needs; the rung
follows from it, and *where* it runs stays placement.

## 3. Everything is a Helm chart

engenho runs a chart on any node, so the chart is the one packaging unit for
every kind of workload. haibi already renders each service's chart, values
schema, config and migration into `deploy/<service>/`; the chart gains:

| Piece | wasm rung | native rung |
|---|---|---|
| workload (S4) | a Deployment with `pleme-lib.runtimeclass` (`runtimeClassName: wasm`), image `pleme-lib.wasm-component.image` (`nix:<closure>`), annotations `pleme-lib.wasm-component.annotations` (`blue.pleme.io/access`, `wasm.pleme.io/app`) | a Deployment of the nix closure or the image, or for `:kernel_bpf` a DaemonSet; annotation `blue.pleme.io/native-because` |
| access | `SERVICE-ACCESS.md` §4: NetworkPolicy egress, read-only volumes for `reads`, nothing writable unless `writes` names it | the same |
| values schema | generated, closed (`additionalProperties: false`) | the same |
| Flux | a `HelmRelease` and `Kustomization` per `placement`, rendered in the GitOps repo from the pinned service flake (`SERVICE-ACCESS.md` §5) | the same |

### 3.1 The vocabulary, and how it lowers (all nix-native)

The Bluefile describes everything; nothing below it is written by hand. Each word
lowers through `blue.lib.project` to substrate's nix (`lib/service/helm-build.nix`).

| Bluefile word or field | Describes | Lowers to |
|---|---|---|
| `service(name, {...})` | the program, port, probes, config | haibi's chart (values plus pleme-lib `include`s) |
| `access: {effects, egress, reads, writes, listen, exec, host_network, per_node}` | what it may touch (`SERVICE-ACCESS.md` §3) | pleme-lib access network policy and volumes; the engine posture; unit sandbox |
| `runtime: :native, because: :process` (absent: wasm) | the runtime rung (§2) | `packages.service-<name>-component` and the wasm workload, or the native workload; `checks.service-<name>-component-serves` runs the component under wasmtime |
| `schema: {...}` / `model(...)` | its data; since 2026-11-09 the model lives in its own bidama (`SERVICE-ARCHITECTURE.md` §5c) | DDL and the shinka migration |
| `cache: {...}`, `secrets: [...]` | bindings; a secret is a cofre `SecretRef` | pleme-cache values; pleme-lib typed secret refs |
| `supervision: {...}` | the OTP tree (§5.1) | the service runtime's supervisor; probes |
| `placement(name, {node: "plo"})` / `placement(name, {cluster: "...", namespace: "..."})` | where it runs, with per-place values | `mkHelmRender` with those values → engenho manifests (node) or a Flux HelmRelease/Kustomization (cluster) |
| `chart_library("pleme-lib", from: :helmworks)` | a library chart the chart uses | `mkHelmChart` vendoring it from the flake input; the dependency names a vendored path |

A word not in this table is a request for a new word, made in blue's Bluefile
vocabulary (`blue_lang_pkg::bluefile::WORDS`), never a hand-written nix or YAML file.

This table owns the two placement arms, a node and a cluster;
`SUBSTRATE.md` §7 keeps both and points here. The pleme-lib `include`s above
are today's rendering, not a kept part of the path: from 2026-11-09 typed
objects are the source, and pleme-lib and haibi's string templates are
configured off per chart as typed rendering covers them (`SUBSTRATE.md` §7,
L1.3).

A node that runs no Kubernetes (a NixOS host) still runs the chart: engenho
renders it into its manifests directory (`pleme.engenho.helm.releases`). So one
artifact serves a cluster, a single node and a developer's tailnet alike.

## 4. Build and cache: sui with Actions, no Hydra

| Hydra's job | Here | Where |
|---|---|---|
| jobset evaluation | the plan of `checks.<system>.project` | `pleme-io/actions` `blue-build-plan` |
| build scheduling | sui's typed `BuildSite` dispatch, a dead builder a typed error in milliseconds | sui `docs/BUILDER-PLATFORM.md` |
| binary cache | the sui origin on the build node | `sui-cache-push`, pull on by default (`BUILD-ASSURANCE.md` §7) |
| status and history | GitHub check runs and step summaries | `koutei` writes them from every blue action |
| triggers | push, pull request, schedule | the reusable `substrate/.github/workflows/blue-project.yml` |

One build per change: a developer machine edits and dispatches, the build node
builds and pushes, every runner and host substitutes. A workstation of another
architecture never builds a service it does not run.

### 4.1 Three layers: a Rust core, the distribution as data, checks by input

```mermaid
flowchart LR
  rust["crates/, spec/rows/, Cargo files"] --> core["blue core (packages.blue)"]
  pins["Bluefile.lock pins"] --> dist["distribution: bidamas + zenbu/word-shapes.tsv"]
  tree["bidamas/*.b"] --> dist
  core --> std["standard blue (packages.default): core + BLUE_DIST"]
  dist --> std
  core --> app["app(name, file): one wrapper, no blue step"]
  dist --> app
  std --> checks["checks: core + declared inputs"]
```

| Layer | Depends on | Lock |
|---|---|---|
| core (`packages.blue`) | `crates/`, `spec/rows/`, `Cargo.toml`, `Cargo.lock`, `Cargo.gen.lock` | `checks.core-inputs`: the core's drvPath from the whole tree equals its drvPath from those files alone |
| distribution | the pinned sources and the in-tree bidamas; the word-shape table is `bidamas/zenbu/word-shapes.tsv`, read at run time | B0070 reads it from `BLUE_PATH`, then `BLUE_DIST`, then the compiled-in distribution |
| standard blue (`packages.default`) | the core plus the distribution's sources on `BLUE_DIST` | `checks.script-standard` |
| an app row | the core, the distribution and its file; its `blue check` is `checks.app-<name>-checks` | `checks.project-fixture` refuses an app build that runs `blue check` |

Embedding the distribution in the binary is a configured option, not the
default of blue's own build: `BLUE_EMBED=none` (the nix core) compiles no
bidama in, and a cargo build with the `embedded` feature (arnes, crates.io)
still does. Evaluation builds nothing: `mkBidama` refuses a source that is a
derivation output, so `allow-import-from-derivation = false` evaluates every
check.

Measured on 2026-12-03, aarch64-darwin, the derivations of every check and
package that change for one edit (`nix-store -qR` of the before and after
sets):

| Edit | Before | After | Rust crates, before → after | Bidama derivations, before → after |
|---|---|---|---|---|
| a `gen/*.b` program | 96 | 96 | 0 → 0 | 9 → 9 |
| an in-tree bidama `.b` and its word-shape row | 601 | 472 | 34 → 0 | 144 → 54 |
| a `source(...)` pin | 564 | 460 | 8 → 0 | 144 → 53 |
| a `crates/` file | 597 | 601 | 58 → 57 | 144 → 144 |

The core build the second and third rows no longer pay took 45 minutes on this
Mac under load. What still moves on every edit: the 28 `rust-test-*` and
whole-tree checks (`src = ./.`), and every check whose `BLUE_PATH` is the whole
distribution; narrowing each to its declared inputs is the next step.

An untyped app, edit to runnable (`nix build .#<app>` of a 217-line program
against a warm store, three runs each): wall time is not comparable here, the
machine's load average was 75 to 117 on 10 cores, so the counted cost is CPU:
19.1 s user before, 10.8 s after. The app's builder alone: 12.3 s before (with
`blue check`), 6.2 s after (the wrapper only). `go build` of an equivalent 324-line Go program after an edit, warm
cache: 0.21 s. Evaluation dominates: blue's Rust crate graph is 10.5 s of CPU
and 2.26 million of the 2.28 million thunks, and every consumer pays it.

## 5. Defaults and cycles a service gets for free

From one `service(...)`: OTP-style supervision of every process the service
runs (below), the access posture and its renderings (§3), the
platform rung (§2), the chart and Flux objects, health, readiness and metrics,
the migration, the default assurance set and the blueshift floor
(`BUILD-ASSURANCE.md` §3, §4), the build plan budget, and the CI sentence. The
author writes the program and the declaration; every other file is a rendering,
and the `generated-tree` hook and `-fresh` checks refuse a hand edit of one.

### 5.1 Supervision is the default (operator, 2026-10-27)

What Erlang/OTP gives a BEAM service, a blue service gets with no
configuration: each request handler, worker and connection is its own
process with a private environment, a crash ends only that process, and a
supervisor restarts it under a policy. The pieces exist: `blue-lang-proc`'s
supervisor (one-for-one, one-for-all, rest-for-one, simple-one-for-one, max
restarts; per-process VM isolation) and the `saishikou` bidama, which holds
a retry policy as data (`{times, wait_ms, on}`), not a restart policy. The
gap is the wiring: no service runs its handlers
under `blue-lang-proc` yet, and the supervisor has no restart window and no
backoff (`SERVICE-ARCHITECTURE.md`, Supervision row).

| Default | Value | Configured by |
|---|---|---|
| tree | the service is the root; each listener, worker pool and binding (database, cache) a child | a `supervision` entry on `service(...)` |
| strategy | one-for-one for handlers, rest-for-one for a binding and what depends on it | the same entry |
| restarts | at most 5 in 60 s, exponential backoff from 100 ms, then the subtree fails upward | `saishikou` policy fields |
| a crash | the process ends, the error and its trace go to the structured log, the request gets a typed 500 | nothing; a `try` around a handler is refused (let it crash) |
| beyond the root | the OS supervisor (systemd, engenho, kubelet) restarts the whole service | the module trio and the chart probes |

Turning it off is a typed waiver on the entry, never a missing entry.

## 6. Decisions

| Question | Chosen | Rejected, and why |
|---|---|---|
| Default artifact | a wasm component on engenho's wasm backend | **a container image by default**: a filesystem, a libc and a process model the service never asked for, each a place a CVE lives |
| Who decides the rung | the judge, from `access` and `host`; the author states only the gap | **a free `platform` field**: an author picks native for convenience and nothing records why |
| How a service becomes a component | one engine component per blue revision, plus a per-service bundle the kubelet preopens read-only at `/app` | **a component compiled per service**: a full Rust build per service; **composition with a data plug**: a second toolchain (wac) for what a preopen does |
| The fallback's reason | a closed set of WASI gaps (`process`, `host_program`, `device`) | **free text**: a reason no judge can check goes stale silently |
| How access binds the artifact | import presence | **runtime checks only**: a refusal that exists only while the checker is right |
| Fallback | native with a named WASI gap; distroless when it is an image | **any base image**: the reason disappears and the base grows |
| Packaging unit | a Helm chart for every rung | **a NixOS module for hosts and a chart for clusters**: two renderings drift; engenho makes the chart run on a host |
| CI scheduler | sui behind Actions | **Hydra**: a second scheduler, cache and UI beside the ones the fleet already runs |
| Where builds run | the build node only | **every workstation**: each iteration builds twice, once for the wrong architecture |

## 7. Build order

| Step | Work | Gate |
|---|---|---|
| S1 | `runtime` and `access` on `service`, default wasm, native with a named gap | parse tests, each refusal alone (`deploy::service` tests) |
| S2 | blue engine to a WASI preview 2 component once per revision, cached in sui | a service component is the engine plus its program bundle; `checks.service-<name>-component-serves` |
| S3 | imports from `access.effects` | a component built under the default access has no filesystem import (inspect the module) |
| S4 | haibi chart for the wasm rung, on pleme-lib's `pleme-wasm-component` mode (helmworks H4) | rendered chart test (`checks.service-<name>-chart`) |
| S5 | Flux objects per `placement` in the GitOps repo | that repo's `-fresh` check |
| S6 | `blue-project.yml` adopted by every Bluefile repo, sui scheduling builds | a fresh runner builds with zero local Rust (`BUILD-ASSURANCE.md` B1) |
| S7 | kensa: the native rung today with its gap, and the path off it | kensa's Bluefile states `runtime: :native, because: :host_program` |
| S8 | the service runtime runs every handler under `blue-lang-proc` with the §5.1 defaults; the supervisor gains a restart window and backoff | a handler that raises answers 500 and the next request succeeds; a crash loop backs off and fails upward (counted in a test) |

## Ledger

The state of each step, measured on 2026-11-09.

✅ built and tested · ⏳ in progress · ❌ not built

| Item | State | What makes it true |
|---|---|---|
| haibi chart, values schema, migration, freshness check | ✅ built | `bidamas/eigyou/haibi/haibi.b`, 22 tests |
| Capability to wasm import table | ✅ built | `crates/blue-lang-waku/src/imports.rs` |
| Engine posture (`Load::posture`) | ✅ built | `crates/blue-lang-host/tests/host.rs` |
| The blue actions and `blue-project.yml` | ✅ built | `blue-check`, `blue-build-plan`, `blue-service-release` and `blue-reuse` in the pleme-io/actions repository; the reusable `blue-project.yml` in the substrate repository |
| S1: `runtime` and `access` on `service`, the judge (§2.1) | ✅ built | `crates/blue-lang-pkg/src/deploy/runtime.rs`, tested in `deploy/service.rs` |
| S2: the engine as one WASI preview 2 component, a per-service bundle | ✅ built | `crates/blue-lang-component`; `checks.service-<name>-component-serves` in `nix/service.nix` runs it under wasmtime and fails when the probe never answers |
| kidou preopens the bundle at `/app` (`wasm.pleme.io/app`) | ✅ built | `engenho-kubelet/blue/kidou/kidou.b`; the chart check in `nix/service.nix` |
| S3: a component's imports derived from `access.effects` | ❌ not built | One engine serves every service. Done when a component built under the default access has no filesystem import |
| S4: the haibi wasm chart on pleme-lib's wasm mode | ✅ built | `checks.service-<name>-chart` in `nix/service.nix` renders the wasm Deployment and refuses one with no closure. ola-mundo's release pins its closure and serves on engenho (`SUBSTRATE.md` L1.1) |
| S5: Flux objects per `placement` | ❌ not built | blue has no `placement` word |
| S6: `blue-project.yml` in every Bluefile repo, sui schedules the builds | ❌ not built | Done at `BUILD-ASSURANCE.md` B1 |
| S7: kensa states its native rung and its gap | ⏳ in progress | kensa's Bluefile states `runtime: :native, because: :host_program`. The path off the native rung is not built |
| OTP supervisor (`blue-lang-proc`), restart policy as data (`saishikou`) | ⏳ in progress | Both exist (`crates/blue-lang-proc/src/lib.rs`, `bidamas/saishikou/saishikou.b`). `kyuuji::serve_supervised` runs each handler as a `supervisor_adopt`ed child (2026-11-17); no deployed service uses it yet |
| S8: supervision as a service default, with a restart window and backoff | ⏳ in progress | The supervisor word carries `{window_ms:, backoff_ms:}` and `supervisor_adopt` (simple-one-for-one), both locked in `crates/blue-lang-proc/tests/node.rs` (2026-11-17); the window counts restarts inside it and backoff parks a restart until the node clock passes its entry. Done when a handler that raises answers 500, the next request succeeds, and a crash loop backs off over the wire (counted in a test); the over-the-wire row waits on parked I/O (ASYNC A3) and lands with monban's docker-push e2e, and a closure whose body crosses a `use` import still fails spawn recompilation with a misleading error (tracked for `code.rs`) |
