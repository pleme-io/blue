# The bidama name ledger

**Every package directory in `bidamas/` must have a row here, and every row must
have a package directory. A mismatch is a red build**
(`blue-lang-pkg/tests/distribution.rs::every_bidama_has_a_name_ledger_row`).

## Why this file exists

Fourteen of these names were minted inline, in the middle of writing the
library, without running the `/naming` procedure. Step 4 of that procedure is
the collision sweep against the fleet, and skipping it cost three names:

- `narabi` (並び) collided **exactly** with a live Neovim tabline crate — same
  romanization, same kanji, same crate identifier;
- `koyomi` (暦) collided **exactly** with a live calendar app, on the same
  subject, across a repo, a binary and a config-app namespace;
- `kika` (幾何) was a strict one-character prefix of live `kikai` (機械) —
  measured at 665 occurrences of the string `kika` across five repos, **664 of
  them `kikai`**, so no query isolated the geometry package.

None of that was discoverable from inside this repo, and none of it was caught
by any test, because **nothing required a name to have been adjudicated before
it shipped.** A skill cannot enforce that: a skill only runs when somebody
invokes it, and the whole failure was not invoking it.

So the enforcement is here instead, and it is deliberately dumb: a package
without a row fails the build. That does not prove the sweep was *done well* —
a row can be written carelessly. It proves the question was *asked*, at the
moment the package landed, which is the step that was actually skipped.

**Tier: CI-caught, not unrepresentable.** A determined author can write a row
that says nothing. The honest claim is that adding a package silently is no
longer possible.

## What a row must record

| field | why |
|---|---|
| name + kanji | the word being claimed |
| gloss | the Law 2 test — can a reader guess the job from this? |
| swept | the date the fleet collision sweep ran |
| verdict | KEEP / KEEP_WITH_NOTE / RENAMED-FROM |
| note | the collision or hazard worth carrying forward, or `—` |

**Sweep the gloss, not only the word.** `kōshi` (格子) was rejected fleet-wide
on 2026-08-01 for a *gloss* collision — it glosses to "lattice", and blue
already had one in `waku`'s posture lattice. The words differ; the glosses were
one word, and a reader given romaji plus one English gloss is routed to the
wrong crate.

**And remember what makes this set dangerous** (the `goi`
語彙 rule): a metaphor family is inexhaustible, but a **domain lexicon is not**.
It draws from exactly the same well the fleet mines for its own Japanese
primitives, so collisions here are the expected case, not the surprising one.

## Names that are not a bidama's

| name | reserved for |
|---|---|
| `blue` | the builtins' qualifier: `blue::first` is the interpreter's `first`. No package may be named `blue` (the loader refuses it). |
| `mondou` | 問答, *question and answer*: blue's query engine (`blue-lang-mondou`), which every tool asks and which computes each answer once. Swept 2026-10-10: no claim in the fleet; the one hit is a design note listing `mondou` as a passed-over alternative for a witness primitive, a different sense; `mondo` hits are English test strings. |

A bidama's name is now written at its call sites (`kueri::join`), so Law 2 (a
transparent gloss) and its length cost at every call; a DEFINITION's name no
longer needs a fleet sweep, because it is always qualified outside its
package. The package name remains what this ledger adjudicates.

## Legacy prefixes

The prefix each bidama's definitions carried when blue had one namespace,
before per-bidama namespaces made it redundant. The bidama's own
`legacy_names(since, prefix)` declaration is the source (it keeps the old
spelling resolving as a bridge until the next minor version); this table
records it, and `every_legacy_prefix_is_in_the_ledger` fails when the two
disagree.

| bidama | prefix | since |
|---|---|---|
| `isshou/anaritikusu` | `la_` | 0.1.1 |
| `heni` | `hn_` | 0.1.1 |
| `koubou/kakou` | `kk_` | 0.1.1 |
| `suugaku/kinji` | `kj_` | 0.1.1 |
| `isshou/nisshi` | `el_` | 0.1.1 |
| `isshou/raifusaikuru` | `lc_` | 0.1.1 |
| `koubou/rittai` | `rt_` | 0.1.1 |
| `kakehashi/souji` | `sj_` | 0.1.1 |
| `kakehashi/tehai` | `th_` | 0.1.1 |
| `koubou/zumen` | `zu_` | 0.1.1 |

## Moved names

Definitions moved to one home instead of being copied: each moved-from
bidama's `legacy_names(since, [[old, "home::new"], …])` is the source, and
keeps the old name resolving as a bridge until its next minor version;
`every_moved_name_is_in_the_ledger` fails when this table and the declarations
disagree. A RETIRED word is a row whose declaration carries a third string,
the replacement's arguments (`kyohi::refuse(x)` is `kyohi::enforce(x, [(fs) ->
fs], {kind: :first})`): it never resolves, and `blue check --fix` writes the
replacement (`docs/COMPOUNDING.md`).

| bidama | old | new | since |
|---|---|---|---|
| `eigyou/bougyo` | `request_header` | `eigyou::kyuuji::header` | 0.1.1 |
| `eigyou/haibi` | `write_tree` | `fairu::write_tree` | 0.1.2 |
| `eigyou/heddaa` | `merge_state` | `jisho::merge` | 0.1.1 |
| `todokede/jitaku` | `unrefused` | `kyohi::standing` | 0.1.1 |
| `koubou/kakou` | `opt` | `deeta::get_or` | 0.1.2 |
| `koubou/kakou` | `rad` | `koubou::kikagaku::radians` | 0.1.2 |
| `toriyose/outou` | `render_ast` | `toriyose::danpen::render_value` | 0.1.2 |
| `suugaku/kinji` | `opt` | `deeta::get_or` | 0.1.2 |
| `suugaku/kinji` | `refusal` | `kyohi::refusal` | 0.1.2 |
| `suugaku/kinji` | `refusal_kind` | `kyohi::kind` | 0.1.2 |
| `suugaku/kinji` | `refusal_why` | `kyohi::why` | 0.1.2 |
| `suugaku/kumiawase` | `lucas_onward` | `suugaku::kumiawase::fib_onward` | 0.1.1 |
| `isshou/nisshi` | `refusal_detail` | `kyohi::why` | 0.1.2 |
| `isshou/nisshi` | `refusal_kind` | `kyohi::kind` | 0.1.2 |
| `koubou/rittai` | `index_edges` | `koubou::kikagaku::polygon_edges` | 0.1.2 |
| `kakehashi/souji` | `sum` | `kazu::sum` | 0.1.2 |
| `kakehashi/kirikae` | `keep_last` | `retsu::take_last_n` | 0.1.2 |
| `suugaku/toukei` | `total` | `kazu::sum` | 0.1.1 |
| `koubou/zumen` | `opt_lines` | `shuugou::as_set` | 0.1.2 |

## The ledger

| name | kanji | gloss | swept | verdict | note |
|---|---|---|---|---|---|
| `zenbu` | 全部 | the facade — every bidama in the distribution, as one dependency | 2026-08-02 | KEEP_WITH_NOTE | The only STRUCTURAL name in the set. Every sibling is a subject noun (numbers, lists, geometry); this one names the *collection*, deliberately — the `goi` (語彙) rule says a domain lexicon is exhaustible, so a facade that spent a subject word would burn one for nothing. **`soroi` (揃い) was the first choice and is REFUTED by the sweep:** it is already live in blue's OWN spec as `(defsoroi …)`, glossed *"a matched set — nothing missing"*. Same word, same kanji, same gloss, same repo — the `koyomi` failure exactly, and invisible from inside `bidamas/`. That hit also refutes **`ichishiki` (一式, "one complete set")**, which is clean on the *word* (0 fleet hits) and collides on the *gloss* — the `kōshi` (格子) rejection of 2026-08-01 repeated. **Measured 2026-08-02** over the 970 repo directories under `~/code/github/pleme-io/` (`rg --no-ignore`, excluding `.git`/`target`/`node_modules`/`.direnv`; positive control `kikai` = 1163 occurrences in 176 files, so the absences below were *read*, not assumed): `zenbu` = 8 raw hits, **0 real** — every one is base64 payload inside a vendored `*.caixa.lisp` or Japanese prose in `caixa-erased-serde/benches/twitter.json`. That is the `emoji` class of noise, not a live primitive. 0 repo-name hits; 0 vocabulary entries; 0 inside blue. **The one containment worth carrying:** bare `zen` IS live (`opencode-zen`, `kura-provider/src/zen.rs`, `dougu/src/zen.rs`). It is the benign direction — `zenbu` is the LONGER string and therefore self-retrievable, and 禅 shares neither kanji nor meaning with 全部, so a reader who lands here while searching `zen` cannot believe they arrived. Contrast `kika`→`kikai`, where the interferer *was* the answer 664 times in 665 and offered no such signal. 0 importers, and structurally there will never be any: the facade is the leaf every other bidama is upstream of. |
| `heni` | 変異 | mutation — mutation testing for a blue package: each literal find/replace (exactly once) runs in its own fresh copy, first on BLUE_PATH, after an unmutated control; caught / survived / refused / blind, non-zero unless every mutation is caught | 2026-09-27 | KEEP_WITH_NOTE | 変異 is the mutation in 突然変異 (mutation testing borrows it). Swept with working controls (repo names by `/bin/ls`, `kaiseki` fires with 23 index hits): `heni`, `henni`, `hen-i` 0 repo names, 0 NAMES rows, 0 index hits across 1,193 repos. Replaces the bash `redrun()` loop hand-written seven times on 2026-09-27; its first run caught all four of that day's tehai mutations. Prefix `hn_`, 0 `^def hn_` before it. `blind` exists because a test run that could not start caught nothing. |
| `ukai` | 迂回 | detour — keep an overlay VPN's control plane and DERP relays reachable around a full-tunnel corporate VPN: observe routes and tailscale, decide over a total typed state (Noop / Bypass / Refused / Blind), act by host routes (darwin) or policy routing (nixos) | 2026-10-08 | KEEP_WITH_NOTE | Swept 2026-10-08 with a firing control (`shikumi` → 1590 files): no repo, crate, design doc, keyword or org.yaml claim; the only `-w ukai` hit is vendored Go (`keda/vendor/golang.org/x/net/websocket`). Near-homophone `zukai` (図解, a repo) contains the string; different morpheme, different domain. The homograph 鵜飼 (cormorant fishing) is not a fleet claim. |
| `todokede` | 届出 | filings — what a household or a business declares and keeps on record. Its levels: `jitaku` (自宅, one's own home), `kinko` (金庫, a safe, a vault), `empresa` (会社, a company, in Portuguese), `motenashi` (もてなし, hospitality, how a house receives a guest and what it lays out), `kurashi` (暮らし, daily life, the way a person lives in a house) | 2026-11-05 | KEEP | Swept 2026-11-05 with `rg --no-ignore -w -i`: control `shikumi` 1703 files; `todokede` and 届出 0 files, 0 repo dirs. The levels keep the sweeps of their own rows. |

## Adding a package

1. Run `/naming` — **before** writing the code, not after.
2. Sweep the word, its near-homophones **and its gloss** against the fleet
   (~966 repos under `~/code/github/pleme-io/`, plus the fleet vocabulary).
   A bare recursive grep at the org root reads zero files and returns empty,
   which reads as "no matches" and is a lie — use `find | xargs`, and run a
   positive control that fires before trusting any absence.
3. Add the row here in the same commit as the package.
4. Raise the package-count floor in `bidamas/flake.nix`, the `pkgs.len()` and
   `total` test floors in `distribution.rs`, and regenerate `CATALOG.md`
   (`nix run .#regen`).
5. Add a `needs(...)`/`use(...)` pair to **`zenbu`**, the facade. It is an
   ordinary bidama that declares every other one, so a consumer can take the
   whole distribution as a single dependency — and a package left out of it is
   a package the facade silently stops covering.
   `granularity.rs::the_facade_is_an_ordinary_bidama_with_many_needs` fails the
   build if you forget.
