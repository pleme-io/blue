---
kind: explanation
summary: the standard for blue applications — one core, a placement per target, two bars, and the generator that makes them repeatable
---

# APPS — batteries included, every target, one command

Status: **DESIGN** (operator, 2026-11-28: "cohesive standards for everything,
how to store multiple apps... many different kinds of apps — web, backend,
ios, android, wasm, wasi... like forge-gen for bluelang"). The companion of
[`COMPONENTS.md`](COMPONENTS.md) (which governs the parts); this governs the
whole. Inputs: the maku receipt (born this day through the full bar), the
birth bar (`repo-forge` skill), `fueki` (one app, a renderer per placement),
`ibuki` (dock, classify, pace), [`FRONTEND-PLAN.md`](FRONTEND-PLAN.md) F15,
and `SUBSTRATE.md`'s three layers. The freeze law holds for every blue-core
rung; the repo-forge side is buildable now.

## 0. What an app is

An app is **one core model plus one directory per placement**:

```
myapp/
  Bluefile          packages, the core, the placement list
  core/             data model, logic, danpen fragments — target-free
  web/              placement: gamen views, static build, deploy
  ios/              placement: asobi shape (non-game: same substrate)
  wasm/             placement: defprogram today, blue-wasm at Phase 4
  schema.graphql    the app's entities (the SSoT every placement reads)
```

The core never branches on its placement. A placement is a renderer + a
target substrate + a deploy story + its own gate; nothing else. This is
`fueki`'s law stated as a directory layout, so the scaffold can emit it.

## 1. The placement lattice (what exists, per target)

| Target | Substrate | State |
|---|---|---|
| CLI | `blue new --script`; kakehashi is the worked example | ✅ finished shape |
| web (static) | gamen ⊕ danpen ⊕ content/data; maku is the receipt | ✅ |
| web (backend/API) | `kyuuji` route/router/resolve | ⏳ host seams |
| ios / android | asobi (objc2/Metal on device; APK pipeline) | ✅ for games; app-shape components pending |
| wasm | tatara-lisp `defprogram` | ✅; blue-native at BACKENDS Phase 4 |
| wasi | the wasm target with WASI syscalls | ⏳ bindings word |
| desktop | quadro/mado; F15's desktop build | ❌ F15 |
| agent/service | `blue new` project + engenho/nix placement | ✅ shape |

The lattice is open: a new target is a new substrate row, not a new app
shape. F15 ("phone and desktop from the same code") is this standard's
proof case, not a special one.

## 2. The two bars

- **The birth bar** (shipped, `repo-forge` skill): name rite, three
  declaration artifacts, both pins, scaffold green before push, CI to green.
  An app repo pays it like any repo — no app exception.
- **The app bar** (this doc's addition): an app is not an app until
  (a) at least one placement renders and its test runs, (b) `blue test .`
  is green at the repo root, (c) one command deploys the rendered placement,
  (d) the core has no placement branch in it. A scaffold that cannot show
  all four on a fresh clone is not batteries included.

## 3. Storage: one repo per app, a family repo per shared shape

- **One repo per app** (maku is the shape). An app is a product with a
  birth, a CI, a deploy cadence — it graduates from `examples/` the moment
  it has a user that is not its author (`project-growth` law).
- **Multi-app repositories are for cores that share nothing but a team** —
  blue's `examples/` and one-off experiments. The moment two apps share a
  component, that component moves to the component family repo
  (COMPONENTS.md §1) — shared shape lives in a library, never between apps.
- Monorepo-of-apps is refused until a third app demonstrates a shared core
  that is not itself a library (the convergence rule runs both ways).

## 4. The generator — forge-gen for blue

Three existing machines, one new seam:

1. **`repo-forge`** gains the app archetypes (`web-app`, `service`,
   `wasm-app`, ...). Each archetype is **maku's birth recorded as a
   template**: Bluefile, schema, views, cf-style interface words, CI,
   README, deploy story. Buildable now — repo-forge is its own repo, no
   blue-core change.
2. **`blue new --app NAME --to web,ios,wasm`** emits the core + placement
   directories from the Bluefile's placement list. A new CLI verb — waits on
   the freeze; the interim is repo-forge emitting the same tree.
3. **`nix run .#regen` + repo-forge drift checks** keep generated trees
   honest: a hand edit that diverges from the archetype goes red, the same
   regen that just indexed COMPONENTS.md into BOOK.md with no hand touch.

**App #2 is the receipt.** "Incredibly repeatable" is a measured claim: the
second app scaffolded by the generator, born under both bars, deploying one
placement, is the evidence. Until app #2 exists, this section is DESIGN.

## 5. What is deliberately NOT here

No app registry, no marketplace, no runtime app loader. Apps are repos,
placements are renderers, and the fleet's existing discovery (org.yaml,
tend, codesearch) already finds them. A new discovery surface earns its
keep only when apps number past the fleet's other repos — not before.
