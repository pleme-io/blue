gap(
  "G1",
  :open,
  "a tatara-lisp word whose name holds a `-` has no blue spelling (the kebab wall), so `cond`, `keys` and `values` are unbound",
  opened("2026-09-29")
)

gap(
  "G2",
  :closed,
  "no data-definition surface: a record could only be faked with a macro",
  opened("2026-09-29"),
  closed("2026-11-06")
)

gap(
  "G3",
  :open,
  "macros expand out of order with the check stage and can reach the host at expansion",
  opened("2026-09-29")
)

gap(
  "G4",
  :open,
  "an error value does not print, compare or render as a value, and a catch-all swallows a bug as it swallows a refusal",
  opened("2026-09-29")
)

gap(
  "G5",
  :closed,
  "integer arithmetic wrapped silently",
  opened("2026-09-29"),
  closed("2026-11-06")
)

gap(
  "G6",
  :closed,
  "the main path had no execution bounds and no call stack",
  opened("2026-09-29"),
  closed("2026-11-06")
)

gap(
  "G7",
  :closed,
  "a persistent update copied the whole structure",
  opened("2026-09-29"),
  closed("2026-11-06")
)

gap(
  "G8",
  :open,
  "the typed contract is not enforced at its boundary, and the check stage stops at its first error",
  opened("2026-09-29"),
  owner("docs/SAFETY.md row 7")
)

gap(
  "G9",
  :open,
  "effects are declared and enforced nowhere on a program: a configured-off host word still binds",
  opened("2026-09-29"),
  owner("docs/SAFETY.md row 8")
)

gap(
  "G10",
  :open,
  "a package's identity and version decide nothing at load",
  opened("2026-09-29"),
  owner("docs/SAFETY.md row 13")
)

gap(
  "G11",
  :open,
  "tatara's channel words have no blue spelling, so a channel cannot be put to and taken from",
  opened("2026-09-29")
)

gap(
  "G12",
  :open,
  "values print more than one way, and a JSON object does not read back as the map it came from",
  opened("2026-09-29")
)

gap(
  "G13",
  :closed,
  "no destructuring, rest parameters or keyword arguments: rest parameters and `**` arguments landed first, and `case` patterns with a destructuring binding closed it (spec/rows/patterns.b)",
  opened("2026-09-29"),
  closed("2026-11-08"),
  owner("docs/HORIZON.md H1")
)

gap(
  "G14",
  :closed,
  "tooling could not observe a running program",
  opened("2026-09-29"),
  closed("2026-10-11")
)

gap(
  "G15",
  :closed,
  "most of the language had no executable specification",
  opened("2026-09-29"),
  closed("2026-09-29"),
  owner("spec/README.md")
)

gap(
  "G16",
  :open,
  "the wasm ABI runs no packages, and a primitive needs a Rust edit to cross it",
  opened("2026-09-29")
)

gap(
  "G17",
  :open,
  "lazy sequences do not compose with the list words, and realizing an endless one aborts the process",
  opened("2026-09-29")
)

gap(
  "G18",
  :open,
  "a closure is a foreign value on the VM, so it is not equal to itself and not a procedure",
  opened("2026-09-29")
)

gap(
  "G19",
  :open,
  "a VM failure is rendered by its wrapper, with a byte range for a place, and some words refuse in their own words",
  opened("2026-09-29")
)

gap(
  "G20",
  :open,
  "the wasm component holds no execution bounds, and its stack runs out before the call-depth budget",
  opened("2026-11-07"),
  owner("spec/README.md, the evaluators")
)

gap(
  "G21",
  :open,
  "a host error on the component carries the platform's errno",
  opened("2026-11-07"),
  owner("spec/README.md, the evaluators")
)

gap(
  "G22",
  :open,
  "a capability the component lacks refuses in its own words",
  opened("2026-11-07"),
  owner("spec/README.md, the evaluators")
)

gap(
  "G23",
  :open,
  "`nats_connect` panics on the component for want of a pid, and only sometimes",
  opened("2026-11-07"),
  owner("spec/README.md, the evaluators")
)

gap(
  "G24",
  :open,
  "the wasm component carries no TLS (ring's C has no wasm build), so an https or TLS connect is refused there in words of its own",
  opened("2026-11-16"),
  owner("spec/README.md, the evaluators")
)

gap(
  "G25",
  :closed,
  "false and the empty list were both nil in native code",
  opened("2026-11-20"),
  closed("2026-11-21"),
  owner("spec/README.md, the evaluators")
)

gap(
  "G26",
  :closed,
  "a map was an association list in native code",
  opened("2026-11-20"),
  closed("2026-11-21"),
  owner("spec/README.md, the evaluators")
)

gap(
  "G27",
  :closed,
  "deep and tail recursion, an index past either end and the interpolation of a number crashed a native program",
  opened("2026-11-20"),
  closed("2026-11-21"),
  owner("spec/README.md, the evaluators")
)

gap(
  "G28",
  :closed,
  "rest parameters and `drop` answered wrongly in native code",
  opened("2026-11-20"),
  closed("2026-11-21"),
  owner("spec/README.md, the evaluators")
)

gap(
  "G29",
  :open,
  "native code gives nil back from `to_s` unchanged, where every other column renders it as the empty string",
  opened("2026-11-25"),
  owner("spec/README.md, the evaluators")
)

gap(
  "G30",
  :closed,
  "tatara-lisp-eval 0.4.26 lifted a value back to code twice at each level of a one-argument macro call, so nested expansion doubled its work per level",
  opened("2026-11-25"),
  closed("2026-11-30"),
  owner("docs/COHESION.md, U11")
)

gap(
  "G31",
  :closed,
  "on tatara-lisp-eval 0.4.26 a quote inside a quote evaluated to an opaque value, not a walkable list",
  opened("2026-11-25"),
  closed("2026-11-30"),
  owner("docs/COHESION.md, U11")
)

gap(
  "G32",
  :closed,
  "tatara-lisp-eval 0.4.26's `Display` walked a map in hash order, so a map it wrote had more than one text: through the Lisp printers, as a process's exit text (a crash whose error holds the map, or a map exit reason), and in the message of the fault that ends a run",
  opened("2026-11-25"),
  closed("2026-11-30"),
  owner("spec/README.md, the evaluators")
)

gap(
  "G33",
  :open,
  "one authority vocabulary: a service's access effects and the runtime's capabilities are two enums spelled two ways",
  opened("2026-11-07"),
  owner("docs/HORIZON.md H11"),
  was("G24")
)

gap(
  "G34",
  :open,
  "pure by default: a run, a hosted load and an embedder with no declaration reach the host",
  opened("2026-11-07"),
  owner("docs/HORIZON.md H12"),
  was("G25")
)

gap(
  "G35",
  :open,
  "authority per bidama at run time: one hold covers the whole interpreter",
  opened("2026-11-07"),
  owner("docs/HORIZON.md H13"),
  was("G26")
)

gap(
  "G36",
  :open,
  "authority as a value: no grant, attenuation or revocation per call",
  opened("2026-11-07"),
  owner("docs/HORIZON.md H15"),
  was("G27")
)

gap(
  "G37",
  :open,
  "every placement derived from `access`: most placements run with a boundary written by hand, or none",
  opened("2026-11-07"),
  owner("docs/HORIZON.md H16"),
  was("G28")
)

gap(
  "G38",
  :open,
  "parity of authority: each placement keeps its own effect table, and nothing proves they agree",
  opened("2026-11-07"),
  owner("docs/HORIZON.md H17"),
  was("G29")
)

gap(
  "G39",
  :open,
  "blue-seam: flat ABI layouts, a verifier and marshalers (BACKENDS-PLAN phase 2)",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track A2"),
  was("G1")
)

gap(
  "G40",
  :open,
  "the heapless posture and its negative battery (BACKENDS-PLAN phase 3)",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track A3"),
  was("G2")
)

gap(
  "G41",
  :open,
  "a Cranelift backend (BACKENDS-PLAN phase 4a)",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track A4"),
  was("G3")
)

gap(
  "G42",
  :open,
  "an LLVM AOT backend (BACKENDS-PLAN phase 4b)",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track A4"),
  was("G4")
)

gap(
  "G43",
  :open,
  "capability-enforced codegen (BACKENDS-PLAN phase 5)",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track A5"),
  was("G5")
)

gap(
  "G44",
  :closed,
  "the ABI conformance harness: the corpus and a differential matrix over the backends",
  opened("2026-11-29"),
  closed("2026-11-29"),
  owner("docs/ROADMAP.md, Track A1"),
  was("G6")
)

gap(
  "G45",
  :open,
  "a composite-artifact linker and its corpus class",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track A5"),
  was("G7")
)

gap(
  "G46",
  :open,
  "`mokei`: the once-declared data model",
  opened("2026-11-29"),
  owner("docs/FRONTEND-PLAN.md D1"),
  was("G8")
)

gap(
  "G47",
  :open,
  "the schema and type renderings of the data model (G46)",
  opened("2026-11-29"),
  owner("docs/FRONTEND-PLAN.md D2 and D3"),
  was("G9")
)

gap(
  "G48",
  :open,
  "a fragment-validity lint against the data model",
  opened("2026-11-29"),
  owner("docs/FRONTEND-PLAN.md D4"),
  was("G10")
)

gap(
  "G49",
  :open,
  "model-derived invalidation in kyasshu",
  opened("2026-11-29"),
  owner("docs/FRONTEND-PLAN.md D6"),
  was("G11")
)

gap(
  "G50",
  :open,
  "`signal`, `store` and `machine`, and `gamen::diff`",
  opened("2026-11-29"),
  owner("docs/FRONTEND-PLAN.md D7 and F6"),
  was("G12")
)

gap(
  "G51",
  :open,
  "graphql-ws subscriptions",
  opened("2026-11-29"),
  owner("docs/FRONTEND-PLAN.md F9 and D8"),
  was("G13")
)

gap(
  "G52",
  :open,
  "hydration and the `Capability::Dom` import table",
  opened("2026-11-29"),
  owner("docs/FRONTEND-PLAN.md F8"),
  was("G14")
)

gap(
  "G53",
  :open,
  "the `blue dev` hot loop",
  opened("2026-11-29"),
  owner("docs/FRONTEND-PLAN.md F11"),
  was("G15")
)

gap(
  "G54",
  :open,
  "PWA offline routes and persist policies",
  opened("2026-11-29"),
  owner("docs/FRONTEND-PLAN.md F10"),
  was("G16")
)

gap(
  "G55",
  :open,
  "dogu's GitHub birth",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track B0"),
  was("G17")
)

gap(
  "G56",
  :open,
  "maku's real `source()` dependency on dogu, and its lock",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track B1"),
  was("G18")
)

gap(
  "G57",
  :open,
  "repo-forge blue-app archetypes",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track B2"),
  was("G19")
)

gap(
  "G58",
  :open,
  "app #2, scaffolded by the generator",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track B3"),
  was("G20")
)

gap(
  "G59",
  :closed,
  "census wave 4 of the reference library: `data_table` and `filter_bar` in dogu",
  opened("2026-11-29"),
  closed("2026-11-29"),
  owner("docs/ROADMAP.md, Track B4"),
  was("G21")
)

gap(
  "G60",
  :open,
  "the reference library past census wave 4",
  opened("2026-11-29"),
  owner("docs/COMPONENTS.md"),
  was("G22")
)

gap(
  "G61",
  :open,
  "a compile-time CSS resolver and its emission",
  opened("2026-11-29"),
  owner("docs/FRONTEND-PLAN.md"),
  was("G23")
)

gap(
  "G62",
  :open,
  "ishou TokenSet ingestion into `language()`",
  opened("2026-11-29"),
  owner("docs/FRONTEND-PLAN.md"),
  was("G24")
)

gap(
  "G63",
  :open,
  "the web-service app shape (kyuuji placement)",
  opened("2026-11-29"),
  owner("docs/APPS.md, ROADMAP Track C1"),
  was("G25")
)

gap(
  "G64",
  :open,
  "the wasm and wasi app shapes",
  opened("2026-11-29"),
  owner("docs/APPS.md, ROADMAP Track C2 and C3"),
  was("G26")
)

gap(
  "G65",
  :open,
  "the ios and android non-game app shape",
  opened("2026-11-29"),
  owner("docs/APPS.md, ROADMAP Track C4"),
  was("G27")
)

gap(
  "G66",
  :open,
  "a desktop build from one Bluefile",
  opened("2026-11-29"),
  owner("docs/APPS.md, ROADMAP Track C5"),
  was("G28")
)

gap(
  "G67",
  :open,
  "the `blue ci` workflow renderer and a gate on hand-written YAML",
  opened("2026-11-29"),
  owner("docs/SDLC.md S1"),
  was("G29")
)

gap(
  "G68",
  :open,
  "the `blue release` verb",
  opened("2026-11-29"),
  owner("docs/SDLC.md S2"),
  was("G30")
)

gap(
  "G69",
  :open,
  "the `blue deploy` verb",
  opened("2026-11-29"),
  owner("docs/SDLC.md S3"),
  was("G31")
)

gap(
  "G70",
  :closed,
  "`blue status`, the project's health in one verb",
  opened("2026-11-29"),
  closed("2026-11-29"),
  owner("docs/SDLC.md S5"),
  was("G32")
)

gap(
  "G71",
  :open,
  "the promotion ladder in the Bluefile",
  opened("2026-11-29"),
  owner("docs/SDLC.md S6"),
  was("G33")
)

gap(
  "G72",
  :open,
  "rio's power-cycle",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track D0"),
  was("G34")
)

gap(
  "G73",
  :open,
  "the root cause of the egress flap",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track D1"),
  was("G35")
)

gap(
  "G74",
  :open,
  "the kensa-pentest-access leaf fix",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track D2"),
  was("G36")
)

gap(
  "G75",
  :open,
  "the kensa-site 502 fix",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track D3"),
  was("G37")
)

gap(
  "G76",
  :open,
  "the runner pool and the origin reverted on rio's return",
  opened("2026-11-29"),
  owner("docs/ROADMAP.md, Track D4"),
  was("G38")
)

gap(
  "G77",
  :open,
  "a minus before a number is written as 0 less the number, so -0.0 is 0.0",
  opened("2027-01-01"),
  owner("spec/README.md, the evaluators")
)
