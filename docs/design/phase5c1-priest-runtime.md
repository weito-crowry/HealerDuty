# Phase 5-C1 — Priestパッシブ・基本支援runtime

## 確定契約

基準checkoutは`5993c413314941cb3e34cb2242c30fa98ab01cb9`。数値・source handlerはrAthena Pre-RE `1c3305835acb7387463b9e1395c2b58082bc8a1b`、TaskHub #1023添付104 rev1、#1025添付105 rev1を照合する。contentは`demo-v5`から`demo-v6`へ進め、save schema v7を維持する。

今回runtimeへ接続する技能は以下の5つ。全rankでcoreの既存習得、CombatRequest、status、装備、resource上限経路を使う。

| Skill | 対象rank | 効果・cost | cast / ACD / duration |
| --- | --- | --- | --- |
| `MG_SRECOVERY` | 1–10 | 8秒ごとの自然SP回復に`rank×3 + rank×最大SP/500`を追加。passive、resource costなし | cast 0 / ACD 0 / durationなし |
| `PR_MACEMASTERY` | 1–10 | MaceまたはTwoHandMace装備中に通常攻撃weapon ATK `+3×rank`。passive、resource costなし | cast 0 / ACD 0 / durationなし |
| `PR_IMPOSITIO` | 1–5 | 味方1人のweapon ATKとmagic ATKを各`+5×rank`、MP 13/16/19/22/25 | cast 0 / ACD 3秒 / 60秒 |
| `PR_MAGNIFICAT` | 1–5 | 現在のparty全員の自然SP回復率を100%加算、MP 40 | 基準cast 4秒・既存DEX短縮 / ACD 2秒 / 30/45/60/75/90秒 |
| `PR_GLORIA` | 1–5 | 現在のparty全員のLUK `+30`、MP 20 | cast 0 / ACD 2秒 / 10/15/20/25/30秒 |

Suffragium、Kyrieを含む他のPriest catalog技能は`not_implemented`のままにし、今回のCombatRequest実行対象にしない。既存Acolyte技能、Acolyte/Novice tree継承、職別skill point履歴と転職条件を維持する。

## Sourceとの差異

- rAthenaのnatural SP intervalは`natural_healsp_interval`設定値で、参照commitのdefaultは8,000ms。HealerDutyのfixed tickは50msで、defaultを160 tickに写像する。既存coreに自然SP回復経路がないため、Pre-REのbase式`1 + INT/6 + maxSP/100`とINT 120以上の加算を入れ、そこへ`MG_SRECOVERY`分を加える。HealerDutyは同じplayer式・8秒intervalを全progression actorへ適用する。rAthenaはactor typeごとにSP natural intervalを調整するため、そこは同じ挙動ではない。
- `PR_IMPOSITIO`のsource targetはsupport single、rangeは9 cells。#1025添付105の既存mappingに従い、HealerDutyでは9mとして扱う。Pinned Pre-RE status handlerは`SC_IMPOSITIO`をweapon ATKへ加算する一方、MATK加算は`#ifdef RENEWAL`内にある。TaskHub #1035で指定された両方`+5×rank`を満たすため、HealerDutyではMATK側も効果対象にする。ここは明示的なsource差分。
- `PR_MAGNIFICAT`/`PR_GLORIA`はsourceのself target + `SplashArea: -1`（screen-wide）。HealerDutyでは現在party roster全員（project party NPCを含む）へ適用し、距離とLOSで除外しない。roster外actorと敵には付与しない。
- source weapon typeは`W_MACE`/`W_2HMACE`。HealerDutyは`mace`/`two_hand_mace`をtyped weapon enumへ加え、既存の通常攻撃ATK入力へpassive分を加算する。新しいweapon motion tableは本段階で追加せず、既存one-hand sword bucketを使う。練習用Mace itemの攻撃力・価格はHealerDuty demo値でありsource item性能ではない。
- Magnificat/Gloriaの`range_m=0`は`PartyArea + SelfOnly`に限定したglobal roster scope。passive self skillsも`range_m=0`を持つ。その他の使用可能skillに0m射程を許可するものではない。
- HealerDutyは既存のGCD/cooldown/ACD/cast、LOS、status lifetime、HP/MP、Pre-RE weapon/magic ATK計算を維持する。C1はsourceにないGCD/cooldownを付けず、既存status replace/expiry、`Mana.restore`の最大MP cap、KO中は回復しない条件を使う。

## 実装境界

Passiveの効果は習得済みrankから毎tickの計算時に読み、装備変更後もMace masteryを即時再計算する。Active buffはtyped effect/status definitionとして登録し、Impositioは既存の通常攻撃weapon ATK入力とPre-RE MATK式へ適用する。Magnificatはnatural SP recoveryだけを2倍にし、Rest recovery値を変更しない。

Magnificat/Gloriaは`SelfOnly` requestと`PartyArea` effect scopeを組み合わせる。area radius 0はこのself-centered party scopeに限定し、候補は決定的EntityId順で適用する。statusは既存のReplace stackingを使用し、同一status再適用ではrankとdurationを更新する。effectに追加のRNG判定はない。

GDExtensionのtyped skill presentationは`activation_kind`、実rankの`execution_state`とrank valuesに加え`effect_scope`を返す。HUD tooltipはparty roster範囲、ATK/MATK/LUK/SP回復効果、durationをcontent rankから表示する。skill tree node stateはcore rank stateを投影し、実装済み5技能の案内文からNotImplemented説明を除く。Luaのbehavior/player contextもrank別`execution_state`/`effect_ids`とskill `effect_scope`を投影し、activeの未実装rankを`ready`にしない。status名/説明/残り時間は既存PerceptionView境界を通す。

save schemaはv7を維持し、`demo-v1`〜`demo-v5`の既存recognized migrationを`demo-v6`へ加算移行する。C1 status、learned ranks、equipped weapon、MP値はSimulation snapshotに含む。

## 受入項目

- Rust: 5技能の全rank state/values/effect IDs、passive request拒否、SP不足のatomic rejection、Impositio rank refresh/status expiry/save roundtrip、Magnificat/Gloria party scopeと敵除外、160 tick natural recovery、rank式、MAX MP cap、KO skip、Mace/TwoHandMace切替後のpassive再計算とsave/load。Lua integrationはrank execution state/effect ID/effect scopeを投影し、未実装rankをnot readyとして確認する。
- Godot: typed bridgeで実装rank values/scopeを投影、skill treeで5技能のrank state、party scopeとactual effectをtooltipへ表示。通常main scene verifierから既存Acolyte/UI/save v7回帰も確認する。
- 実行コマンド、実経過時間、件数、結果はcloseoutで記録する。Windows GUI目視/OS mouse eventは行っていない場合`NOT_RUN`とする。

## 受入closeout — 2027-01-02

- `cargo fmt --all -- --check`: PASS、4.17秒。`cargo check --workspace`: PASS、18.97秒。`cargo test --workspace`: PASS、539件/41 test binary、失敗0、887.50秒。通常のLua player routine projection testは`execution_state`/`effect_scope`/effect IDsを実contextで確認した。
- `cargo run --quiet -p healer-duty-cli -- --progression-scenario`: PASS、11.98秒。通常progression/skill learning/item use/save v7・demo-v6 readbackを確認。`cargo run --quiet -p healer-duty-cli -- --phase3f-integration-scenario`: PASS、12.80秒。合成シナリオ再生一致を確認。
- Windows x64 VS 2022 native environmentで`./scripts/build-godot.ps1`: PASS、96.96秒。release DLLのsource/copy SHA-256は一致（`2A0574193011031D7C9A155F8658E2C1FF649CCADA3078CF82C1402B1828BB79`）。
- `./scripts/verify-godot.ps1`: PASS、6.07秒。`./scripts/verify-progression.ps1`: PASS、313.94秒。`./scripts/verify-hud.ps1`: PASS、16.91秒。`./scripts/verify-save.ps1`: PASS、6.03秒。`./scripts/verify-field.ps1`: PASS、22.59秒。`./scripts/verify-balance.ps1`: PASS、10.95秒。`./scripts/verify-boss.ps1`: PASS、34.82秒。
- Godot検証では既存Acolyte rank projection、転職UI、save v7/demo-v6 roundtrip、14技能hotbar、field combat、通常進行、guardian再戦を維持。Progression/balance verifierの同一fixture再生はPASS。balance scenarioのGUI/OS mouse/render FPSはNOT_RUN。
- 自然SP回復を通常runtimeに加えた影響でCLI guardian fixtureの回復判断を最大MPの25%以下へ調整した（旧条件は20 MP以下）。通常CombatRequestのまま実行し、再生一致とVictoryを確認。最終fixtureのparty HP deficit/healer MP spentは241/198。
- 計測した上記コマンド合計は1443.69秒（24分03.69秒）。`git diff --check`: PASS。Windows GUI目視とOS mouse event: `NOT_RUN`。

## 参照

- [skill_db.yml: Impositio target/range/SP/ACD/duration](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_db.yml#L2327-L2352)
- [skill_db.yml: Magnificat and Gloria cast/ACD/SP/duration/area](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_db.yml#L2614-L2668)
- [status.cpp: base SP and MG_SRECOVERY formulas](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L4950-L4985), [natural SP tick default](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L7826-L7828)
- [status.cpp: Impositio weapon ATK](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L6873-L6879), [MATK handler with Renewal guard](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L6957-L6973), [Magnificat natural SP rate](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L5093-L5095), [Gloria LUK bonus](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L6671-L6676)
- [battle.cpp: Mace and TwoHandMace +3 ATK per rank](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L2209-L2215)
- TaskHub #1023 attachment 104 rev1, TaskHub #1025 attachment 105 rev1, TaskHub #1029 Phase5-B2.
