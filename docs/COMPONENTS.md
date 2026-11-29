---
kind: explanation
summary: the standards for component bidamas — where they live, the contract, styling, the dev loop, and the spread
---

# COMPONENTS — React-level goodness with full bidama spread

Status: **DESIGN** (operator, 2026-11-28: "we need bidamas created... standards
for everything from where and how we create and ship components to how we do
styling"). This doc is F12's working standard, extending
[`FRONTEND-PLAN.md`](FRONTEND-PLAN.md) §F12; where they differ, the plan's
milestone order wins and this doc's standards govern *how* each milestone's
work is shaped. Nothing here is built by existing; every section names its
tier. The freeze law holds: implementation waits on `docs/COHESION.md` §8 exit
unless the operator overrides.

## 0. What a component already is

The maku receipt (2026-11-28, repo `maku`, born through the full birth bar):
a component is a plain blue function — props in, view tree out, its data
declared as a colocated `danpen` fragment:

```
hero_frag = fragment(:hero, {on: "Site", fields: %i[name tagline version]})

def hero(site: Hero)
  view(:section, {class: "hero"}, [view(:h1, {}, [site.name]), ...])
end
```

`gamen` owns the tree (`view`, `component`, `render`, closed tag table,
escaped values, per-element refusals — 60 tests). `danpen` owns the document
(`fragment`, `compose`, `hash` — 32 tests, apollo-compiler agreement). The
component contract below standardizes this shape; it invents nothing.

## 1. Where components live — a family repo, not product trees

One bidama family repo for UI components (the wave-1 precedent:
`bidama-shiryou` moved bidamas into family repos). Working name for the
`/naming` rite: the gamen-adjacent family. Rules:

- A product repo (`maku`) composes components; it does not define library
  ones twice. Product-local one-offs are allowed exactly once — the second
  independent derivation promotes the shape into the family repo (two
  implementations that never coordinated arriving at the same shape is
  stronger evidence than any number of copies: convergence, not
  convenience, admits a primitive).
- The family repo versions and locks like any bidama (`blue lock`), ships
  through the nix cache products already trust, and its CATALOG row is the
  index `arika` reads.
- Kin placement: `gamen` stays the engine; the family repo holds components
  BUILT on it. A component never forks `view` semantics — that is
  re-implementing a near-miss, the cardinal sin.

## 2. The component contract — one typed shape

Every library component is `fn(props) -> tree` with, when it reads data, a
sibling fragment value (named `<component>_frag`, never the same binding as
the function — the maku shadowing lesson):

| Rule | Why |
|---|---|
| props are a map with keyword defaults; children are trees in props | composition stays `map`/`fold`; no slot machinery until F6 |
| keyed lists are values (`{key:, item:}` pairs) | reconciliation later diffs by the same key |
| the fragment declares ONLY the fields the component reads | colocation is the law; the page's `compose` builds the document |
| a component never fetches | data enters as props; `kyasshu`/the page feeds it — SSR-first, hydration-ready |
| refusals are per-element (`gamen`'s inline refusal comments) | a bad prop degrades that node, never the page |

Admission bar (the bidama bar, unchanged): doctests, red-run locks, catalog
rows, `blue check` clean. A component without a doctest rendering it does not
ship.

## 3. Styling — ishou tokens are the only source

- No ad-hoc class strings in library components. A component takes a
  `gaisou` theme/token set and derives its classes from it; `class: "hero"`
  in a product view is the product's own skin, not the library's.
- F14 (the design language) derives from the token set, never from
  per-component CSS. One token table, one theme bidama, every component
  reading it — the same single-source law as every other typed surface.
- Escape hatch: a product may pass arbitrary class props; the LIBRARY never
  emits them.

## 4. The dev loop — F11, with a tier-honest interim

The destination is `blue dev`: watch `.b` sources, re-render, hot-swap in the
browser (hydration makes module reload real). Until then (and until the
freeze lifts) the interim is the maku shape: a path-unit watcher re-runs the
whole program and atomically swaps `dist/`; at site scale whole-program
re-render IS module reload. The interim is documented here so nobody builds a
second, worse one.

## 5. The spread — a census, not a vibes list

Components are admitted by need, in this order (maku's real requirements
first, then F13's kensa console):

1. `hero`, `code_block`, `word_table` — maku's page, now
2. `nav`, `link_list`, `footer` — site chrome
3. `data_table`, `filter_bar` — the kensa console's auditor flow (F13's gate)
4. `form`, `field` — the first stateful shapes; gated on F6 signals

Each lands with its fragment (or fragment-free, data-in-props), its doctest,
and a `maku` or console page proving it in a product before the next.

## 5a. Batteries included: the reference library and compile-time CSS

Two extensions of the census, ratified by the operator 2026-11-29
("batteries included... full library of themed components equivalent to
the most popular out there... compile time resolution of things like css
so the end product is incredibly performance optimized"):

**The reference library.** The census does not stop at one product's
needs. The destination is a library whose coverage is measured against
the component inventories of the systems people already know — Material
Design's, GitHub's Primer, a CV/design-system set — not to clone their
look (the design language owns look; `vars_of` re-skins), but so that NO
product's familiar shape is missing: inputs and selects with labeled
errors, dialogs and drawers, tabs, toasts, tooltips, tables with sort and
pagination, virtualized lists, date pickers, avatars, badges, spinners,
progress, breadcrumbs, steppers, trees. Coverage is a counted number: the
library's README table lists every component with a ✓, the census gate
fails on a missing row, and the count is stated with its date (the
standing rule). Each ships themable (roles in, `vars_of` out), a11y-rowed,
and doctested — the admission bar never lowers for volume.

**Compile-time CSS.** Styling resolves at BUILD, not in the browser:
the renderer walks the composed tree once, computes the used styles per
element (the typed style table already closes the vocabulary), and emits
exactly the CSS the page uses — no runtime framework CSS, no unused
rules, class names hashed to their used rule sets. The `var(--color-role)`
indirection stays as the THEME seam (one `vars_of` block, swappable at
document level); everything structural — layout, spacing, typography,
per-component layout rules — is resolved and inlined at compile time.
The gate: a rendered page's total CSS is bounded by its components'
used rules (measured, in the F11 build), and there is no authored `.css`
anywhere (the F11 ratchet, already in FRONTEND-PLAN §5). This is the
same law the ABI holds for code: resolve once, verify, ship the minimum.

## 6. What "React-level" honestly means here, and what it waits on

| React property | Ours | Tier |
|---|---|---|
| compose components | `map`/`fold` over trees | ✅ built (`gamen`) |
| colocated data | `danpen` fragments + `compose` | ✅ built |
| normalized cache | `kyasshu` | ⏳ F5 |
| state/hooks | `signal`/`store`/`machine` | ❌ F6 |
| hydration, client interactivity | `blue-lang-wasm` + `burauza` | ⏳ F8 |
| instant dev loop | `blue dev` | ❌ F11 |
| component library | this doc's census | ❄️ F12 (this standard) |

The boundary is stated once: static-first components are buildable today and
forward-compatible; stateful ones wait on F6/F8 by the plan's own order.
