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
| `shisutemu` | システム | system — process, filesystem, env, clock | 2026-08-03 | KEEP_WITH_NOTE | Katakana loanword for *system*, written honestly rather than forced into a kanji compound — the package is the HOST side of the runtime (the `sys` feature seam: process captures, filesystem, env, clock), and that is the surface the gloss pins to, so the name cannot read as "system" the abstraction. **Measured 2026-08-03** over `~/code/github/pleme-io/` (`rg --no-ignore`, `.git`/`target`/`node_modules` excluded): `shisutemu` = 6 hits, all inside blue (this package + the zenbu facade) — 0 fleet repos, 0 crates, 0 vocabulary entries, 0 repo names. Not a prefix of, nor prefixed by, any sibling: `shigoto` 仕事, `shikumi` 仕組み, `shinsuu` 進数, `shuugou` 集合, `seimei` 生命 all diverge from `shisutemu` at the second mora. The near-homophone worth carrying is the ENGLISH *system* / `sistemas` — the same gloss in roman scripts, which is exactly why the gloss is the runtime surface and not the bare word. 1 importer (zenbu). |
| `deeta` | データ | data — JSON and YAML parsed (`parse(text, :yaml)`: YAML 1.2, core schema, held to yaml-rust2 by `blue-lang-yaml-diff`), read safely, written as JSON or YAML | 2026-08-03 | KEEP_WITH_NOTE | Katakana loanword for *data*, spelled with the full three mora `deeta` rather than the two-mora `deta` because **`deta` is a substring of the fleet's dense `data-` English words** (`dataset`, `datadog`, `data-plane`) and every `data`-prefixed identifier a search returns; `deeta` is contained in none of them. **Measured 2026-08-03** over `~/code/github/pleme-io/`: `deeta` = 6 hits — 5 inside blue, 1 base64 payload inside vendored `caixa-jpeg-decoder/jpeg-decoder.caixa.lisp` (the `emoji` noise class, not a live primitive). 0 fleet repos, 0 vocabulary entries. The GLOSS is the dense half — bare "data" would be the `kōshi` failure — so it is pinned to the JSON surface, and no live vocabulary entry glosses a primitive as just "data" (`dialeto`, `urdume`, `crivo` all carry specific data-*glosses*). Depends on nothing: the json primitives are runtime layer 4, so this is the leaf of leaves. 1 importer (zenbu). |
| `shinsatsu` | 診察 | a medical examination — the credential doctor: providers (Azure, AWS, Google Cloud, nerai), the failure classes their credential helpers show, and for each a diagnosis, remediation steps with their flow (plain, device, browser) and a verify step; `prompt_of` reads the URL and code a device flow prints | 2026-11-05 | KEEP_WITH_NOTE | Swept 2026-11-05: `rg --no-ignore -l -w -i shinsatsu` over the pleme-io root found only this package and its first home in banken; crates.io 404. The near word is `shindan` 診断 (diagnosis), a fleet repo that scores node connectivity: another head and another job, and the two romanizations diverge at the fourth character. Law 2: a doctor examines before it treats, which is the order this package keeps (diagnose, then remediate, then verify). |
| `toriyose` | 取り寄せ | fetching on order — what a frontend asks for and keeps. Its levels: `danpen` (断片, a fragment), `kyasshu` (キャッシュ, cache), `outou` (応答, a response) | 2026-11-05 | KEEP | Swept 2026-11-05 with `rg --no-ignore -w -i`: control `shikumi` 1703 files; `toriyose` and 取り寄せ 0 files outside blue, 0 repo dirs. The levels keep the sweeps of their own rows. |
| `mokuroku` | 目録 | catalogue — what every bidama on a BLUE_PATH provides: manifests, glosses, defs with their docs, tests; plus the collision gates | 2026-09-23 | KEEP | Clean with controls: 0 content hits, 0 repo dirs, 0 design docs (control `shikumi` = 1465 files, `caixa` = 138 dirs). **`sakuin` (索引, index) rejected**: a live repo directory and 2 org.yaml rows. The gloss "catalogue" is unclaimed in blue and in the fleet vocabulary, where the word appears only as prose. |
| `sabi` | 錆 | rust — Rust source from blue data: items as a tree, one renderer (escaping, indentation, identifier checks) | 2026-09-23 | KEEP_WITH_NOTE | The plain noun for the subject (錆 is literally "rust"). 0 repo dirs, 0 design docs, 0 keyword or org.yaml rows (control `shikumi` = 1466 files, `caixa` = 138 dirs); the only content hits are vendored charset test data (not claims) and `Sabiá` in `pleme-brazilian-utils` cities, a place name and Brazil's national songbird. Near in sound, not a false friend for a package of the public language (unlike `mogi`, whose rejection was about a Brazil-first product surface). |
| `saishikou` | 再試行 | retrying — call a step that can fail for a moment again, with a bounded count, a doubling pause and the kinds worth retrying | 2026-10-19 | KEEP | Swept 2026-10-19 with `rg --no-ignore -i "saishi"` over the whole corpus: 0 hits, 0 repo dirs, 0 design docs (control `kyohi` hits blue). The plain noun for retrying (再試行); `saikou` (再考, reconsider) and `sairiyou` (再利用, reuse) were rejected as wrong senses. First consumer: zenbu. |
| `kueri` | クエリ | queries — analysis authored in blue, SQL rendered as the bridge to DuckDB: a query IR, `:core`/`:duckdb` dialect layers, posture rungs, one renderer, ref→DAG | 2026-09-23 | KEEP_WITH_NOTE | Katakana loanword, the plain word a Japanese engineer uses for a database query (SQLクエリ), written honestly like `deeta` and `shisutemu`. Clean with controls (`shikumi` = 1466 files, `caixa` = 138 dirs): 0 repo dirs, 0 design docs, 0 `keywords.tlisp` or `org.yaml` rows, 0 hits in blue or makoto; the one content hit is Adminer's vendored Indonesian locale (`adminer/lang/id.inc.php`), where *kueri* is Indonesian for "query" — the same gloss, not a claim. **`toiawase` (問い合わせ, the Q of 構造化問い合わせ言語 = SQL) was the first choice and is REJECTED:** it contains `awase`, a live pleme-io repo, so every search for that primitive would also return this package (the `kika`→`kikai` direction); and 問い合わせ reads first as a customer inquiry — its four vendored hits are all contact-form strings. Near-homophones `kura`, `kurage`, `kurayami` and sibling `kumiawase` share only `ku`. Adjacent SENSES, recorded rather than merged: `dialeto` (a design-tier relational sub-IR, gloss "dialect" — here dialects are a feature, not the name); `sql-synthesizer` (Rust DDL AST, no SELECT); makoto's private `bunseki` (analysis — it RUNS SQL; kueri BUILDS it, and bunseki's `run_sql` duplicates `q_duckdb`). Every definition carries the `q_` prefix. |
| `shomei` | 署名 | signatures and hash chains — Ed25519 sign/verify, BLAKE3 hashes, tamper-evident chains, over the runtime's pure `crypto` layer | 2026-09-24 | KEEP_WITH_NOTE | The plain noun for the subject (署名 = signature, as in 電子署名). Clean with controls (`shikumi` = 1467 files, `caixa` = 138 dirs): `shomei` 0 content hits, 0 repo dirs, 0 design docs, 0 `keywords.tlisp` or `org.yaml` rows; near-homophone `shoumei` (証明, proof) 0 and 証明 0; `署名` appears once, in vendored `ansible-ui` Japanese locale strings (the same gloss, not a claim). **Sibling to `angou` by contrast:** angou (暗号, cipher) is the classical curriculum and says none of it is secure; shomei encrypts nothing, so a cipher word would teach a falsehood. **Near-homophone inside the distribution:** `seimei` (生命, cellular automata) shares the `-mei` ending; the first mora differs (sho/sei) and neither is a substring of the other, so search separates them. **Adjacent SENSE, recorded rather than merged:** `tameshi` (Rust attestation library: layer types, 3-leaf Merkle, Ed25519, HeartbeatChain) and the fleet's `OutcomeReceipt` chains chose the same pair (BLAKE3 + Ed25519) independently; shomei is the blue primitive surface, not an attestation model. `sign` is kazu's, so every definition names its role (`sign_message`, `hash_message`, `chain_*`). |
| `isshou` | 一生 | a lifetime — what a thing goes through, recorded and read back. Its levels: `raifusaikuru` (ライフサイクル, lifecycles, event-sourced), `nisshi` (日誌, logbook), `anaritikusu` (アナリティクス, analytics) | 2026-11-05 | KEEP | Swept 2026-11-05 with `rg --no-ignore -w -i`: control `shikumi` 1703 files; `isshou` and 一生 0 files outside blue, 0 repo dirs. The levels keep the sweeps of their own rows. |
| `kakehashi` | 架け橋 | a bridge — blue speaks Nix, Nix runs blue, and a rebuild does only the work that changed. Its levels: `tehai` (手配, arranging workers), `souji` (掃除, cleaning), `nikkusu` (ニックス, Nix, as data), `kijun` (基準, standard), `hyouka` (評価, evaluation), `kirikae` (切り替え, switching over) | 2026-11-05 | KEEP | The name the kakehashi skill already gives this family; the root takes it rather than minting another. |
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
