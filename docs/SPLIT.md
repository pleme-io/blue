---
kind: reference
summary: every bidama still in blue, what it needs and what needs it, whether blue's own programs reach it, and the batch it moves to its own repository in (generated)
---

# The bidama split

Every bidama leaves this repository for one of its own, `pleme-io/bidama-<name>`, and blue keeps none (`theory/roadmap`, track S). No two bidamas share a repository: none changes with another often enough to earn it (the largest co-change Jaccard over the 647 commits since 2026-08-01 is 0.14; `theory/roadmap/ledger/ledger.b`, unit S.C0). A bidama blue's own programs reach moves like any other, and blue's root Bluefile pins it as a `source`.

78 bidamas; 49 reached by blue's own programs, pinned by blue's lock after they move. Leaves move first: batch 1 holds what nothing needs, and each bidama moves in the batch after its last dependent. The steps: `blue run gen/split.b -- consumers|declare|extract|retire NAME …`.

| batch | bidamas |
|---|---|
| 1 | 39 |
| 2 | 13 |
| 3 | 6 |
| 4 | 4 |
| 5 | 2 |
| 6 | 4 |
| 7 | 2 |
| 8 | 2 |
| 9 | 1 |
| 10 | 1 |
| 11 | 2 |
| 12 | 1 |
| 13 | 1 |

| bidama | tier | needs | needed by | blue reaches it | batch | repository |
|---|---|---|---|---|---|---|
| `angou` | - | kazu retsu | - | no | 1 | `pleme-io/bidama-angou` |
| `bunsho` | toolchain | fairu kazu moji retsu | - | yes | 1 | `pleme-io/bidama-bunsho` |
| `burauza` | - | gamen kyohi moji retsu | - | yes | 1 | `pleme-io/bidama-burauza` |
| `chokkan` | - | deeta kyohi moji retsu | - | no | 1 | `pleme-io/bidama-chokkan` |
| `chozou` | - | kueri kyohi maakuappu moji retsu tesuto | - | no | 1 | `pleme-io/bidama-chozou` |
| `fuuin` | - | kyohi moji retsu shomei | - | yes | 1 | `pleme-io/bidama-fuuin` |
| `gaisou` | toolchain | jisho moji retsu settei | - | yes | 1 | `pleme-io/bidama-gaisou` |
| `gurafu` | - | kyohi moji ran retsu shuugou | - | no | 1 | `pleme-io/bidama-gurafu` |
| `hannou` | toolchain | deeta kyohi retsu | - | yes | 1 | `pleme-io/bidama-hannou` |
| `hashiru` | toolchain | kaaneru kikaigo kuzushi kyohi retsu shisutemu | - | yes | 1 | `pleme-io/bidama-hashiru` |
| `heni` | toolchain | deeta hikisuu kansuu moji retsu settei shisutemu tesuto | - | yes | 1 | `pleme-io/bidama-heni` |
| `henkan` | toolchain | retsu | - | no | 1 | `pleme-io/bidama-henkan` |
| `hon` | toolchain | kyohi moji mokuroku retsu shisutemu tesuto | - | yes | 1 | `pleme-io/bidama-hon` |
| `junni` | - | moji retsu | - | yes | 1 | `pleme-io/bidama-junni` |
| `kakehashi` | - | deeta hadome hikisuu jisho junjo kansuu kazu kyohi moji retsu settei shisutemu shuugou tesuto | - | yes | 1 | `pleme-io/bidama-kakehashi` |
| `keiyu` | - | retsu shisutemu | - | no | 1 | `pleme-io/bidama-keiyu` |
| `khipu` | - | deeta kueri kyohi moji retsu | - | yes | 1 | `pleme-io/bidama-khipu` |
| `kitei` | - | retsu | - | yes | 1 | `pleme-io/bidama-kitei` |
| `kodou` | - | ibuki jisho kyohi moji retsu | - | yes | 1 | `pleme-io/bidama-kodou` |
| `koubou` | - | deeta junjo kazu maakuappu moji retsu ronri shuugou suugaku | - | no | 1 | `pleme-io/bidama-koubou` |
| `koutei` | - | deeta kyohi moji | - | no | 1 | `pleme-io/bidama-koutei` |
| `kurasuta` | - | - | - | no | 1 | `pleme-io/bidama-kurasuta` |
| `nezame` | - | deeta junjo mitoshi moji retsu | - | no | 1 | `pleme-io/bidama-nezame` |
| `okite` | toolchain | junjo kyohi moji ran retsu | - | yes | 1 | `pleme-io/bidama-okite` |
| `ongaku` | - | kazu retsu | - | no | 1 | `pleme-io/bidama-ongaku` |
| `sabi` | toolchain | deeta retsu | - | yes | 1 | `pleme-io/bidama-sabi` |
| `saishikou` | - | - | - | no | 1 | `pleme-io/bidama-saishikou` |
| `seimei` | - | kansuu retsu shinsuu | - | no | 1 | `pleme-io/bidama-seimei` |
| `shinchoku` | - | kazu retsu settei shisutemu | - | no | 1 | `pleme-io/bidama-shinchoku` |
| `shinsatsu` | - | hikisuu moji retsu | - | no | 1 | `pleme-io/bidama-shinsatsu` |
| `shuusei` | - | deeta jisho kousei kyohi retsu | - | no | 1 | `pleme-io/bidama-shuusei` |
| `todokede` | - | deeta jisho kousei kyohi moji retsu ronri shinsuu shuugou | - | no | 1 | `pleme-io/bidama-todokede` |
| `toride` | - | deeta fairu kyohi retsu shisutemu tesuto ukai | - | no | 1 | `pleme-io/bidama-toride` |
| `toriyose` | - | deeta eigyou fairu gamen hizuke isshou jisho kansuu kiwari kousei kyohi moji ran retsu shomei tesuto | - | no | 1 | `pleme-io/bidama-toriyose` |
| `touroku` | toolchain | deeta kousei kyohi moji retsu | - | no | 1 | `pleme-io/bidama-touroku` |
| `ugoki` | - | jisho kansuu kazu kyohi moji retsu | - | no | 1 | `pleme-io/bidama-ugoki` |
| `umu` | foundation | kyohi | - | yes | 1 | `pleme-io/bidama-umu` |
| `utsushi` | - | gitto kyohi moji retsu shisutemu | - | no | 1 | `pleme-io/bidama-utsushi` |
| `yomi` | toolchain | deeta junjo kazu kiwari kyohi retsu | - | yes | 1 | `pleme-io/bidama-yomi` |
| `eigyou` | - | deeta fairu gamen jisho kansuu kousei kyohi moji retsu ronri settei shinsuu | toriyose | no | 2 | `pleme-io/bidama-eigyou` |
| `gitto` | toolchain | deeta kyohi moji retsu shisutemu tesuto | utsushi | yes | 2 | `pleme-io/bidama-gitto` |
| `hizuke` | - | kazu retsu | toriyose | yes | 2 | `pleme-io/bidama-hizuke` |
| `ibuki` | - | jisho kyohi moji ran retsu seikika shomei shuugou | kodou | yes | 2 | `pleme-io/bidama-ibuki` |
| `isshou` | - | deeta junjo kansuu kazu kueri kyohi moji retsu shomei shuugou tesuto | toriyose | no | 2 | `pleme-io/bidama-isshou` |
| `kaaneru` | toolchain | baito jisho kansuu kazu retsu shisutemu shuugou | hashiru | yes | 2 | `pleme-io/bidama-kaaneru` |
| `kikaigo` | toolchain | kazu retsu | hashiru | yes | 2 | `pleme-io/bidama-kikaigo` |
| `kuzushi` | toolchain | junjo kyohi retsu shuugou | hashiru | yes | 2 | `pleme-io/bidama-kuzushi` |
| `maakuappu` | - | kyohi retsu | chozou koubou | no | 2 | `pleme-io/bidama-maakuappu` |
| `mitoshi` | - | jisho kyohi moji retsu shisutemu tesuto | nezame | no | 2 | `pleme-io/bidama-mitoshi` |
| `mokuroku` | toolchain | deeta hadome junjo kiwari kyohi moji retsu shuugou | hon | yes | 2 | `pleme-io/bidama-mokuroku` |
| `suugaku` | - | deeta junjo kazu kyohi ran retsu shuugou | koubou | no | 2 | `pleme-io/bidama-suugaku` |
| `ukai` | - | deeta fairu kyohi retsu settei shisutemu shuugou tesuto | toride | no | 2 | `pleme-io/bidama-ukai` |
| `fairu` | system | moji retsu | bunsho eigyou toride toriyose ukai | yes | 3 | `pleme-io/bidama-fairu` |
| `gamen` | - | jisho kazu kyohi moji retsu shinsuu shisutemu | burauza eigyou toriyose | yes | 3 | `pleme-io/bidama-gamen` |
| `kiwari` | toolchain | retsu | mokuroku toriyose yomi | yes | 3 | `pleme-io/bidama-kiwari` |
| `kueri` | - | deeta kansuu kazu kyohi moji retsu shisutemu shuugou | chozou isshou khipu | yes | 3 | `pleme-io/bidama-kueri` |
| `seikika` | - | baito ran retsu shinsuu | ibuki | yes | 3 | `pleme-io/bidama-seikika` |
| `shomei` | toolchain | deeta kansuu kazu kyohi moji retsu shinsuu | fuuin ibuki isshou toriyose | yes | 3 | `pleme-io/bidama-shomei` |
| `baito` | toolchain | retsu | kaaneru seikika | yes | 4 | `pleme-io/bidama-baito` |
| `ran` | toolchain | junjo kazu retsu ronri shuugou | gurafu ibuki okite seikika suugaku toriyose | yes | 4 | `pleme-io/bidama-ran` |
| `shinsuu` | system | kazu retsu | eigyou gamen seikika seimei shomei todokede | yes | 4 | `pleme-io/bidama-shinsuu` |
| `shisutemu` | system | deeta kyohi moji retsu settei tesuto | gamen gitto hashiru heni hon kaaneru kakehashi keiyu kueri mitoshi shinchoku toride ukai utsushi | yes | 4 | `pleme-io/bidama-shisutemu` |
| `settei` | system | deeta hikisuu jisho kousei kyohi moji retsu tesuto | eigyou gaisou heni kakehashi shinchoku shisutemu ukai | yes | 5 | `pleme-io/bidama-settei` |
| `shuugou` | foundation | retsu ronri | gurafu ibuki isshou kaaneru kakehashi koubou kueri kuzushi mokuroku ran suugaku todokede ukai | yes | 5 | `pleme-io/bidama-shuugou` |
| `deeta` | foundation | kazu kyohi retsu | chokkan eigyou gitto hannou heni isshou kakehashi khipu koubou koutei kueri mokuroku nezame sabi settei shisutemu shomei shuusei suugaku todokede toride toriyose touroku ukai yomi | yes | 6 | `pleme-io/bidama-deeta` |
| `hikisuu` | system | jisho kyohi moji retsu | heni kakehashi settei shinsatsu | yes | 6 | `pleme-io/bidama-hikisuu` |
| `kousei` | foundation | kyohi retsu | eigyou settei shuusei todokede toriyose touroku | yes | 6 | `pleme-io/bidama-kousei` |
| `tesuto` | toolchain | hadome moji retsu | chozou gitto heni hon isshou kakehashi mitoshi settei shisutemu toride toriyose ukai | yes | 6 | `pleme-io/bidama-tesuto` |
| `hadome` | toolchain | kyohi moji retsu | kakehashi mokuroku tesuto | yes | 7 | `pleme-io/bidama-hadome` |
| `jisho` | foundation | retsu | eigyou gaisou gamen hikisuu ibuki kaaneru kakehashi kodou mitoshi settei shuusei todokede toriyose ugoki | yes | 7 | `pleme-io/bidama-jisho` |
| `kyohi` | foundation | retsu | burauza chokkan chozou deeta eigyou fuuin gamen gitto gurafu hadome hannou hashiru hikisuu hon ibuki isshou kakehashi khipu kodou kousei koutei kueri kuzushi maakuappu mitoshi mokuroku okite settei shisutemu shomei shuusei suugaku todokede toride toriyose touroku ugoki ukai umu utsushi yomi | yes | 8 | `pleme-io/bidama-kyohi` |
| `moji` | foundation | junjo kazu retsu | bunsho burauza chokkan chozou eigyou fairu fuuin gaisou gamen gitto gurafu hadome heni hikisuu hon ibuki isshou junni kakehashi khipu kodou koubou koutei kueri mitoshi mokuroku nezame okite settei shinsatsu shisutemu shomei tesuto todokede toriyose touroku ugoki utsushi | yes | 8 | `pleme-io/bidama-moji` |
| `junjo` | foundation | kazu retsu ronri | isshou kakehashi koubou kuzushi moji mokuroku nezame okite ran suugaku yomi | yes | 9 | `pleme-io/bidama-junjo` |
| `ronri` | foundation | kansuu kazu retsu | eigyou junjo koubou ran shuugou todokede | yes | 10 | `pleme-io/bidama-ronri` |
| `kansuu` | foundation | - | eigyou heni isshou kaaneru kakehashi kueri ronri seimei shomei toriyose ugoki | yes | 11 | `pleme-io/bidama-kansuu` |
| `retsu` | foundation | kazu | angou baito bunsho burauza chokkan chozou deeta eigyou fairu fuuin gaisou gamen gitto gurafu hadome hannou hashiru heni henkan hikisuu hizuke hon ibuki isshou jisho junjo junni kaaneru kakehashi keiyu khipu kikaigo kitei kiwari kodou koubou kousei kueri kuzushi kyohi maakuappu mitoshi moji mokuroku nezame okite ongaku ran ronri sabi seikika seimei settei shinchoku shinsatsu shinsuu shisutemu shomei shuugou shuusei suugaku tesuto todokede toride toriyose touroku ugoki ukai utsushi yomi | yes | 11 | `pleme-io/bidama-retsu` |
| `kazu` | foundation | - | angou bunsho deeta gamen hizuke isshou junjo kaaneru kakehashi kikaigo koubou kueri moji ongaku ran retsu ronri shinchoku shinsuu shomei suugaku ugoki yomi | yes | 12 | `pleme-io/bidama-kazu` |
| `zenbu` | toolchain | angou baito bunsho burauza chokkan chozou deeta eigyou fairu fuuin gaisou gamen gitto gurafu hadome hannou hashiru heni henkan hikisuu hizuke hon ibuki isshou jisho junjo junni kaaneru kakehashi kansuu kazu keiyu khipu kikaigo kitei kiwari kodou koubou kousei koutei kueri kurasuta kuzushi kyohi maakuappu mitoshi moji mokuroku nezame okite ongaku ran retsu ronri sabi saishikou seikika seimei settei shinchoku shinsatsu shinsuu shisutemu shomei shuugou shuusei suugaku tesuto todokede toride toriyose touroku ugoki ukai umu utsushi yomi | - | no | 13 | `pleme-io/bidama-zenbu` |
