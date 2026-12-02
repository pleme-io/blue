---
kind: reference
summary: every bidama still in blue, what it needs and what needs it, whether blue's own programs reach it, and the batch it moves to its own repository in (generated)
---

# The bidama split

Every bidama leaves this repository for one of its own, `pleme-io/bidama-<name>`, and blue keeps none (`theory/roadmap`, track S). No two bidamas share a repository: none changes with another often enough to earn it (the largest co-change Jaccard over the 647 commits since 2026-08-01 is 0.14; `theory/roadmap/ledger/ledger.b`, unit S.C0). A bidama blue's own programs reach moves like any other, and blue's root Bluefile pins it as a `source`.

4 bidamas; 1 reached by blue's own programs, pinned by blue's lock after they move. Leaves move first: batch 1 holds what nothing needs, and each bidama moves in the batch after its last dependent. The steps: `blue run gen/split.b -- consumers|declare|extract|retire NAME …`.

| batch | bidamas |
|---|---|
| 1 | 3 |
| 2 | 1 |

| bidama | tier | needs | needed by | blue reaches it | batch | repository |
|---|---|---|---|---|---|---|
| `heni` | toolchain | deeta hikisuu kansuu moji retsu settei shisutemu tesuto | - | yes | 1 | `pleme-io/bidama-heni` |
| `todokede` | - | deeta jisho kousei kyohi moji retsu ronri shinsuu shuugou | - | no | 1 | `pleme-io/bidama-todokede` |
| `ukai` | - | deeta fairu kyohi retsu settei shisutemu shuugou tesuto | - | no | 1 | `pleme-io/bidama-ukai` |
| `zenbu` | toolchain | angou baito bunsho burauza chokkan chozou deeta eigyou fairu fuuin gaisou gamen gitto gurafu hadome hannou hashiru heni henkan hikisuu hizuke hon ibuki isshou jisho junjo junni kaaneru kakehashi kansuu kazu keiyu khipu kikaigo kitei kiwari kodou koubou kousei koutei kueri kurasuta kuzushi kyohi maakuappu mitoshi moji mokuroku nezame okite ongaku ran retsu ronri sabi saishikou seikika seimei settei shinchoku shinsatsu shinsuu shisutemu shomei shuugou shuusei suugaku tesuto todokede toride toriyose touroku ugoki ukai umu utsushi yomi | - | no | 2 | `pleme-io/bidama-zenbu` |
