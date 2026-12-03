# Phase 7 成長・報酬・アイテム

## 目的

森林fieldの戦闘で得た経験値・報酬を使い、playerと味方NPCを育てて次の戦闘へ進む循環をcore正本で実装する。7A/Bの契約は[Phase 7A/B設計](../design/phase7ab-progression-rewards.md)。

## 段階

| 段階 | 範囲 | 状態 |
| --- | --- | --- |
| 7A | Base/Job level、累積XP、基礎/派生stat、stat配分、level/point表示 | 今回実装対象 |
| 7B | 勝利報酬、enemy reward/drop定義、wallet、最小item stack、報酬report | 今回実装対象 |
| 7C | Job skill tree、skill point消費、正式感知能力の習得 | 後続 |
| 7D | inventory UI、equipment、consumable使用、item instance | 後続 |
| 7E | character ID、save/load、content version移行 | 後続 |
| 7F | 育成loop、報酬/敵強度/成長量の統合調整 | 後続 |

Phase 9の持続NPC社会、自律配分、商取引、他party world simulationはPhase 7A/Bに含めない。セーブは未実装で、アプリを終了すると進行/所持品が失われる。training resetは成長を保持する。

## P0 性能改善

6E/F `verify-boss.ps1`を同一main scene・同一fixtureで計測した。2026-12-04 baseline 3runはいずれもVictory/582 combat tick、最大actor node 15、pair 7978、候補345280、明示combat LOS ray10182。平均CPU 18.549/20.194/22.422ms、最大45.975/96.800/76.749ms (中央値平均20.194ms、中央値max76.749ms)。従来scriptにはsample分布/p95/p99、Nav path・候補LOS・spawn query・core tickの区間内訳がなく、baseline分布は未確認。

受入結果: Windows native、Godot 4.7.2、release GDExtension、headless main sceneを3runし全てVictory/582 tick。1 tickの手動`_physics_process(1/60)`実行時間は各run平均11.582/10.894/11.448ms、p50 10.029/9.934/10.017ms、p95 23.666/21.904/22.653ms、p99 37.870/29.361/32.875ms、最大48.253/44.241/98.786ms。run間中央値は平均11.448ms、p50 10.017ms、p95 22.653ms、p99 32.875ms、最大48.253ms。中央値平均は16.7ms、p99は50ms目標内。1746 sample中253が16.7ms超過、1が50ms超過。最大98.786ms outlierと同tickにNav `map_get_path` 69.180ms、candidate-query interval 93.470msが計測された。発生原因は確定していない。GUI FPSは未計測。

P0のcandidate/Nav候補数はbaselineと変更後でpair 7978→7978、spatial candidate 345280→128592 (62.8%減)、combat LOS ray 10182→10182。変更後の1runあたりNav closest-point 162672、Nav path 156301、candidate LOS ray 162672、spawn point確認320。3run中央値の平均区間はcandidate collection 6.502ms、combat LOS 0.163ms、core advance 0.140ms、spawn checks 0.053ms。candidate collectionにはNav/LOS区間を含むため合算しない。平均・p99は目標を満たすが、最大は1runで未達。確認できたのはNav path/candidate collectionに対応する単発遅延までなので、OS負荷とは断定せず、測定条件を記録して通常開発を継続する。

instrumentation helper変更後に追加で1runしVictory/582 tick、avg 12.589ms、p50 10.662ms、p95 26.083ms、p99 37.366ms、max 71.475msを観測した。同run core advance maxは42.907ms。3run集計とは分け、run間変動/単発遅延として記録する。

実装: Nav candidate計算はscheduled/urgent AI判断、target LOS変化に合わせて要求し、非判断tickでは既存movement intentを維持。actual combat LOSは毎tick取得。field/boss spawnはinitial/respawn due/rechallenge時、summonは生成し得るboss phase中に同tick fresh confirmationを行い、retry待機はdue tickに限定する。Godot performance diagnosticsはacceptance verifierからのみ有効化し、通常game_demoでは無効。

目標はheadless tick CPU平均16.7ms以下、最大50ms以下。今回平均/p99/run間中央値は目標を満たし、最大は1runの計測outlierにより未達。更なる最適化は行わず、ゲーム性能のWindows GUI実測で傾向を見た際に再検討する。headless時間をGUI FPSと扱わない。

## 7A 契約・受入

- typed pure-Rust progression moduleを追加し、actor単位のlevel/XP、Base stat points、Job skill points、STR/VIT/AGI/INT/MND/DEX/LUK、wallet、item stackを持つ。
- `ContentPack`にcurve、cap、class初期値、派生係数、item/loot/reward定義を持ち、unknown/duplicate/reference/負数/非単調curve/cap超過/不正stackを検証する。初期値はLevel1、Base cap20、Job cap10、Base levelごと3point、Job levelごと1point。閾値は累積配列とし、forestの数戦で最初のBase/Job level upを確認する。
- 既存role別HP/MPのLevel1値を維持し、派生値を共通damage/heal/status pulse経路へ適用する。整数scale/丸め/飽和、status modifier→reduction→shield→Health/threat/report順、HoT/DoT dynamic scaling、最大値更新とKO/current値維持を検証する。
- allocationはtyped multi-stat requestとして全件検証後にatomic applyする。戦闘中、point不足、stat上限、未知/重複/0量、不正actorで状態を変えない。NPC stateはactorごとに維持し、自律配分せずskill pointを保持する。
- 通常HUDの成長panelで自己level/XP/gauge/point/stat、配分結果/拒否、party公開levelを表示する。14 hotbar skill、5 perception tier、combat report、training/reset、field pickingとpanel open/focus/Escape/wheelを維持する。

## 7B 契約・受入

- forest monsterごとにBase/Job XP、個別currency、loot tableを定義。probability basis points、count、item参照、確率境界、ID重複、u64/stack上限、overflowを検証する。playerとNPCに個別配布し、stable integer rollで同条件を再現する。
- session開始/join時にenemy definition/reward可否/EntityIdを固定し、正常retirement後も結果まで残す。Victoryのみで1回grant、report再読で不変。Defeat/Retreat/Interrupted、training/diagnosticのみ、未参加者、boss summonは無報酬。通常boss本体/再戦は新EntityId/sessionで報酬対象。
- session内のparty実combat actionに基づく共有資格を定義どおり確認し、support-only/healer無傷/KO後も資格を落とさない。overheal/無効skill/診断HP操作のみでは成立しない。
- 受取rewardとlevel-up eventをimmutable reportに分離記録。player wallet/item stack上限時にreward一式をatomic拒否し、NPC個別状態と再読readbackを確認する。
- 実core CLI `--progression-scenario`で通常狩り→Victory→報酬/level up→stat配分→次戦での派生差を実証する。勝利fixtureは通常CombatRequestのみ。支援職・NPC別配分・boss報酬・同条件rollを確認する。
- Godot実main scene finite-frameで通常敵/boss戦闘→report報酬→成長panel→配分→次戦を検証する。3 viewport、入力合成、既存field/HUD/AI/autonomous hunting/telegraph/reportと情報境界を回帰する。GUI目視/OS mouseは別記する。

## 全体受入と記録

既存workspace 217件・CLI 9 modeとPhase 6 historyを維持する。対象core unit/integration、Phase 6 boss/field回帰後、最後に全suiteを一度実行する。`cargo fmt --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、既存CLI mode、`--progression-scenario`、Godot release extension、field/HUD/field roster/boss/progression、実main scene、Windows export/smoke、`git diff --check`を記録する。Node環境は変更しない。

## Closeout

未実施。feature branchでPhase 7A/Bをcommit・通常pushする。main統合/PRは行わない。closeout時に性能前後、試験件数/時間、報酬/成長実測、操作、GUI `NOT_RUN`の有無、7C/D/E/FとPhase 9引継ぎを追記する。
