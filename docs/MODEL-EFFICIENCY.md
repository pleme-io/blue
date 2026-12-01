---
kind: explanation
summary: why blue's one canonical form per idea makes it cheap and accurate for language models, how its syntax evolves by measurement, and the editor and library work that follows
---

# Model efficiency: one form per idea, measured

Status: the rules below are built and enforced; the measurement, the editor
features and the libraries in sections 4 to 6 are planned (track L of
[`ROADMAP.md`](ROADMAP.md)). Every planned item says so.

## 1. The idea

blue has one canonical spelling for each idea, and every tool enforces it.
That makes programs short to send to a model, easy to cache and retrieve, and
checked before they are used. The same vocabulary repeats across problems,
so the work a model does on blue becomes, more and more often, a lookup into
something already computed.

The objective is the lowest cost per passing task **with quality held**:
first-try pass rate, correctness on tasks the tuning never saw, and editor
accept rate may not fall. A change that saves cost and loses quality is
refused.

### One language, three readers

Blue aims to be one consistent language for anything, easy on the human brain, easy for AI to
write, and easy for a human to debug even when AI wrote it. What makes AI-written blue
debuggable:

| Property | Why it helps | State |
|---|---|---|
| canonical form | AI output looks like human-written blue; diffs are minimal and meaningful | built |
| a small domain vocabulary | code reads as intent | built rule, growing |
| tests beside the code, and mutation testing | behaviour is pinned and the tests can say no | built |
| tools that explain | `blue context`, `blue arika why` and `uses` answer what, who and why with no model; `blue explain` for names and rule codes | built; `blue explain` planned (L.N3) |
| a record for each generated change | the request, the words used and the check results behind each change | planned |
| provenance in the corpus rewrite | each mechanical rewrite carries its equivalence proof | planned (L.M0) |

It will be measured: the time a person needs to find and fix a seeded bug in AI-written blue.

## 2. Why the idea is plausible: published results

| Link | Result | Source |
|---|---|---|
| a repeated prompt prefix is cheap | cached input is read at 0.1x the base price or less, and the prefix must be byte-identical | [Anthropic prompt caching](https://platform.claude.com/docs/en/build-with-claude/prompt-caching), [OpenAI prompt caching](https://developers.openai.com/api/docs/guides/prompt-caching) |
| less formatting variety means fewer tokens | removing formatting cut input tokens 24.5% with quality held | [arXiv 2508.13666](https://arxiv.org/abs/2508.13666) |
| one style helps retrieval | rewriting code into one style lifted retrieval by up to 35.7% | [arXiv 2401.04514](https://arxiv.org/abs/2401.04514) |
| a strict grammar means fewer errors | grammar-constrained decoding removed 96% of syntax errors | [arXiv 2403.01632](https://arxiv.org/abs/2403.01632) |
| canonical must not mean anonymous | code retrievers depend on names and docstrings | [arXiv 2506.20081](https://arxiv.org/abs/2506.20081) |
| the headwind | a language with little training data scores far lower at first (OCaml 6.9 against Python 30.6 for one model) | [arXiv 2308.09895](https://arxiv.org/html/2308.09895) |

No study measures the whole chain for one language. blue's claim stays a
hypothesis until its own benchmark measures it (section 4).

## 3. The rules that make it true (built)

- **One spelling per meaning.** The formatter has no options and writes the
  one form; the check stage refuses the others, each with a rule, a witness
  and a fix ([`CANONICAL-FORMS.md`](CANONICAL-FORMS.md)).
- **Fewest forms.** A new form is admitted only if it reduces the ways to say
  a thing; a synonym is refused. A word in a bidama beats new syntax.
- **Names stay.** Canonical form keeps every name, because names carry
  meaning for people and for retrievers.
- **The vocabulary carries the meaning.** A line a domain reader cannot follow
  is a missing word, and the word goes into a bidama.
- **Copies become words.** The reuse ratchet lets the number of copied shapes
  only fall (`blue census --reuse`), and `blue arika like` names the word a
  draft already is.

Measured over the distribution's bidamas on 2026-12-01: 7,181 definitions in
117 packages; 500 words carry 51.8% of all calls between definitions; 1.6% of
definitions of 12 or more nodes share a shape with another, because copies
are turned into words.

## 4. How syntax evolves: by benchmark and mechanical rewrite (planned)

1. **Measure.** A fixed task set, built from blue's model eval
   ([`HORIZON.md`](HORIZON.md) H9), records first-try pass rate, tokens and
   cache share per release.
2. **Change.** A syntax change is a rule with a witness and a fix, an okite
   law, or a formatter rule.
3. **Prove.** The change is kept only when the task set shows quality equal or
   better and cost not worse. A planned CI gate (L.L0) refuses a change to the
   grammar, the rules or the formatter laws without a benchmark receipt.
4. **Ship.** The change ships as a mechanical rewrite of every blue program,
   each definition proved equivalent (an equal `def_hash`, or an equal lowered
   tree with its law), so no two spellings ever coexist (L.M0).
5. **Ratchet.** The measured numbers may only improve.

The benchmark across languages (blue against Python, TypeScript, Go, Rust and
infrastructure languages on the same tasks and models) will be published with
its method, its raw results and a held-out task set, so anyone can check it.

## 5. The editor kit and the language server (planned)

`blue lsp` is the one engine; every editor gets what its client can show.

| Capability | Mechanism | neovim | helix, kakoune, vim-lsp |
|---|---|---|---|
| completion: words in scope and reachable with an import, record fields | completion | ✅ (names in scope built) | ✅ |
| completion from a known definition's shape | completion | planned | planned |
| model completion, checked by `blue check` before it is shown | inline completion | planned | where the client renders it |
| repair a diagnostic | code action (diagnostics carry their law, witness and fix today) | ✅ for machine fixes | ✅ |
| replace a body with the known word it already is | code action | planned | planned |
| explain, generate from intent, edit a selection | commands returning text or edits, every edit checked | planned | client-dependent |

The editor kit (L.P8) generates the neovim plugin, helix, kakoune and vim
configuration from one declaration. A canonical grammar export
(`blue.lark`, `blue.gbnf`, L.P1) lets model providers and local models decode
only canonical blue.

## 6. Public bidama families (planned)

The libraries a cached model service needs are planned as public bidamas, so
anyone can build one in blue:

| Family | Role |
|---|---|
| `taki` | a lookup cascade, cheapest tier first, where every tier has a miss path, a failure path with a time bound, a false-hit path, and a floor that always answers |
| `ruiji` | similarity: exact and shape tiers, nearest-neighbour search behind a Rust primitive, per-entry thresholds |
| `saigen` | replay of recorded request streams against alternative configurations |
| `keiryou` | metering by tier and by surface |
| `shigoto` | background workers, budgets and rate limits |

Existing bidamas grow with them: `junni` (ranking, rank fusion),
`chozou/sutoriimu` (JetStream streams, idempotency, dead letters, lag),
`kueri` (receipts as Parquet) and arika (word search and shape matching).
