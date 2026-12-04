# Phase 7 成長・報酬・アイテム

## 目的

森林fieldの戦闘で得た経験値・報酬を使い、playerと味方NPCを育てて次の戦闘へ進む循環をcore正本で実装する。7A/Bの契約は[Phase 7A/B設計](../design/phase7ab-progression-rewards.md)。

## 段階

| 段階 | 範囲 | 状態 |
| --- | --- | --- |
| 7A | Base/Job level、累積XP、基礎/派生stat、stat配分、level/point表示 | 実装・自動受入済み |
| 7B | 勝利報酬、enemy reward/drop定義、wallet、最小item stack、報酬report | 実装・自動受入済み |
| 7C | Job skill tree、skill point消費、正式感知能力の習得 | 実装・自動受入済み |
| 7D | inventory UI、equipment、consumable使用、item instance、safe-camp shop | 実装・自動受入済み |
| 7E | character ID、version付きsave/load、content互換性確認 | 実装・自動受入済み |
| 7F | 育成loop、報酬/敵強度/成長量の統合調整 | 実装・自動受入済み。最終バランスはPhase 8 |

Phase 7A/B当時の対象外だったPhase 9の持続NPC社会、自律配分、商取引、他party world simulationは引き続き後続段階で扱う。Phase 7E/Fでは通常fieldの永続進行をJSON snapshotで保存する。training resetは成長を保持する。

## P0 性能改善

6E/F `verify-boss.ps1`を同一main scene・同一fixtureで計測した。2026-12-04 baseline 3runはいずれもVictory/582 combat tick、最大actor node 15、pair 7978、候補345280、明示combat LOS ray10182。平均CPU 18.549/20.194/22.422ms、最大45.975/96.800/76.749ms (中央値平均20.194ms、中央値max76.749ms)。従来scriptにはsample分布/p95/p99、Nav path・候補LOS・spawn query・core tickの区間内訳がなく、baseline分布は未確認。

受入結果: Windows native、Godot 4.7.2、release GDExtension、headless main sceneを3runし全てVictory/582 tick。1 tickの手動`_physics_process(1/60)`実行時間は各run平均11.582/10.894/11.448ms、p50 10.029/9.934/10.017ms、p95 23.666/21.904/22.653ms、p99 37.870/29.361/32.875ms、最大48.253/44.241/98.786ms。run間中央値は平均11.448ms、p50 10.017ms、p95 22.653ms、p99 32.875ms、最大48.253ms。中央値平均は16.7ms、p99は50ms目標内。1746 sample中253が16.7ms超過、1が50ms超過。最大98.786ms outlierと同tickにNav `map_get_path` 69.180ms、candidate-query interval 93.470msが計測された。発生原因は確定していない。GUI FPSは未計測。

P0のcandidate/Nav候補数はbaselineと変更後でpair 7978→7978、spatial candidate 345280→128592 (62.8%減)、combat LOS ray 10182→10182。変更後の1runあたりNav closest-point 162672、Nav path 156301、candidate LOS ray 162672、spawn point確認320。3run中央値の平均区間はcandidate collection 6.502ms、combat LOS 0.163ms、core advance 0.140ms、spawn checks 0.053ms。candidate collectionにはNav/LOS区間を含むため合算しない。平均・p99は目標を満たすが、最大は1runで未達。確認できたのはNav path/candidate collectionに対応する単発遅延までなので、OS負荷とは断定せず、測定条件を記録して通常開発を継続する。

instrumentation helper変更後に追加で1runしVictory/582 tick、avg 12.589ms、p50 10.662ms、p95 26.083ms、p99 37.366ms、max 71.475msを観測した。同run core advance maxは42.907ms。3run集計とは分け、run間変動/単発遅延として記録する。

実装: Nav candidate計算はscheduled/urgent AI判断、target LOS変化に合わせて要求し、非判断tickでは既存movement intentを維持。actual combat LOSは毎tick取得。field/boss spawnはinitial/respawn due/rechallenge時、summonは生成し得るboss phase中に同tick fresh confirmationを行い、retry待機はdue tickに限定する。Godot performance diagnosticsはacceptance verifierからのみ有効化し、通常game_demoでは無効。

### Phase 7A/B統合後の最終計測

Windows native、Godot 4.7.2 Standard、release GDExtension、同一`verify-boss.ps1`/実main sceneで5runした。全runがVictory/582 combat tick、最大15 actor node、`npc_pairs=7978`、`candidates=128592`、combat LOS rays=10182だった。run別のcore tickを進める`game_demo._physics_process` CPU時間:

| run | avg ms | p50 ms | p95 ms | p99 ms | max ms | 50ms超sample |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 11.105 | 9.671 | 21.928 | 31.831 | 46.445 | 0 |
| 2 | 12.560 | 10.388 | 26.161 | 36.460 | 58.539 | 1 |
| 3 | 11.867 | 10.736 | 23.730 | 30.401 | 48.106 | 0 |
| 4 (最終release rebuild後) | 14.140 | 12.075 | 30.091 | 47.693 | 83.314 | 2 |
| 5 | 18.204 | 13.179 | 43.633 | 121.302 | 294.623 | 24 |
| 5run中央値 | 12.560 | 10.736 | 26.161 | 36.460 | 58.539 | — |

1run 582 sample、5run計2910 sample中683が16.7ms超過、27が50ms超過。run平均は4/5で16.7ms未満、5run中央値p99は50ms未満だが、run内maximumは3/5で50msを超過し、最終run最大294.623ms。5run stage-averageの中央値はcandidate collection 6.943ms (Nav/LOSを含む)、candidate LOS 0.430ms、actual combat LOS 0.185ms、core advance 0.149ms、spawn query 0.058ms。最終runではcandidate query最大180.775ms、Nav path最大165.242ms、core advance最大271.401msを同時に観測した。区間時間は包含するため足し合わせない。負荷の原因は確定していない。GUI FPSは未計測。

6E/F基準の3run中央値平均20.194ms/最大76.749msに対し、Phase 7A/B統合後5run中央値は平均12.560ms (37.8%減)/最大58.539ms (23.7%減)。baselineのp95/p99と各区間内訳は保存値がなく比較不可。candidate数は345280から128592へ62.8%減、NPC pair/actual combat LOSは維持。16.7ms平均目標は5run中央値では満たし、全runでは1run未達。50ms最大目標は継続残件として記録し、今回のquery削減を越える最適化は追加せず通常開発を継続する。

P0変更直後の3runでは平均・p99・run間中央値が目標内で、最大は1runのoutlierにより未達だった。Phase 7A/B統合後は上記5run中央値の平均/p99が目標内だが、run内最大は3runで未達し、最終runは294.623msだった。更なるquery最適化は行わず、ゲーム性能のWindows GUI実測で傾向を見た際に再検討する。headless時間をGUI FPSと扱わない。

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

## 7C/D 実装・自動受入

確定契約・暫定値・7Eへ保存するstateは[7C/D契約](../design/phase7cd-skill-tree-inventory-equipment.md)に記録する。healer skill treeは回復/防護/強化/浄化救命/感知/自己管理の6系統、starter技能5つ、残り9技能とHP/MP/status/threat/telegraphの10段階nodeを採用した。Job capは20、levelごと1 pointで19 pointを得られる。レベル1〜10までの既存XP閾値は維持し、11〜20を追加した。14 hotbar slotと既存キーは維持し、未習得技能はcoreの通常CombatRequestで拒否する。自由skill/tierは明示practice fixtureに限定する。

7Dはwallet/stack/equipment instanceを`CharacterProgression`の正本にまとめた。HP/MP薬、weapon/armor/accessory、能力/感知補助、中央camp radius 6mの購入・素材売却をcore requestで検証する。current HP/MPを装備変更で回復させず、装備感知解除後は学習tierだけを残す。通常fieldのwait/restで新規自然pullを止める。Retreat後のgrace/clear-windowによる再索敵は既存Phase 6契約を保つ。

Windows nativeの最終workspace testは243件すべて成功し、`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`も成功した。既存CLI全10 modeを実行しすべて成功。`--progression-scenario`は通常報酬からBarrierを習得して次戦で使用、HP感知none→basic→precise、護符を外しても学習tierを維持、治癒杖装備、HP薬の実効回復62、shop取引を確認した。

Windows nativeでrelease GDExtension buildは47.08秒で成功し、`verify-godot.ps1`、`verify-field.ps1`、`verify-hud.ps1`、`verify-field-roster.ps1`、`verify-boss.ps1`、`verify-progression.ps1`はすべて成功した。Godot実main scene有限frameでskill locked拒否→field reward→UI習得→通常CombatRequest使用、装備感知補助/解除/hidden clear、薬、shop、reportを確認した。progression verifier出力はBase/Job XP 525/340、Level 6/6、能力point 12、skill point 2、max MP 140、wallet 46、次enemy EntityId 22。HUD verifierは1024x640/1280x720/1920x1080でdock境界・scroll・field視認領域を確認した。Windows exportは109,127,680 bytesで成功し、export exeのheadless smokeはexit 0。GUI目視/OS mouseはheadlessと分け、未実施は`NOT_RUN`とする。

`verify-boss.ps1`のこの受入時のheadless診断1runはVictory/582 tick、avg 12.869ms、median 11.417ms、p95 25.174ms、p99 37.894ms、max 55.457msだった。これはPhase 7A/Bの5run計測表・中央値に加えず、性能傾向の評価や追加最適化は行わない。5run中央値avg 12.560ms/max 58.539msと最終run max 294.623msは継続課題として保持し、実機性能評価はPhase 8で扱う。

## 全体受入と記録

Phase 6までの既存217件とCLI 9 modeを維持し、Phase 7 progression 11件を追加した。最終workspace testは233件すべて成功。`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`を実行した。初回full buildのtest profileは4m01s、最終core修正後の増分full rerunは35.42s。CLIの既存9 modeと`--progression-scenario`の計10 modeが成功し、同シナリオはBase/Job Lv.2到達、支援のみhealer、NPC別XP、INT+3のmax MP+24/current MP維持、magic bolt 20→21、同条件再現、guardian本体のみ報酬候補を出力した。

Windows nativeで最終release GDExtension build (40.52s)、`verify-godot.ps1`、`verify-field.ps1`、`verify-hud.ps1`、`verify-field-roster.ps1`、`verify-boss.ps1`、`verify-progression.ps1`が成功。HUDは1024x640/1280x720/1920x1080、成長dock、allocation入力、報酬report境界を確認。progression verifier実測はBase/Job XP205/130、Level4/4、能力point6/skill point3、max MP124、wallet35、次session enemy EntityId15。実main scene有限8 frame、Windows export (109,127,680 bytes)、export exe headless smokeもexit 0。Windows GUI目視/OS mouseは`NOT_RUN`。Node環境は変更なし。

## Closeout

Phase 7A/BとP0はcloseout済み。提出branchは`codex/phase7ab-progression-rewards`。main統合とPRはこの範囲に含めない。操作と仮値はREADME、本契約、上記計測/受入結果に記録した。GUI目視/OS mouseは`NOT_RUN`。

## Phase 7C/D Closeout

skill tree、正式感知、消耗品、装備instance、safe-camp shopを確定契約の範囲で実装し、自動受入済み。7C/D時点では後続だった7E/Fは下記closeoutで完了した。GUI目視/OS mouseは`NOT_RUN`。Phase 8実機性能評価、Phase 9 NPC自律育成/社会、Phase 10動的市場/製作/精錬は後続。

## Phase 7E/F Closeout

確定契約は[Phase 7E/F save/load・成長統合契約](../design/phase7ef-save-load-progression-integration.md)。pure Rust coreをSimulation状態の正本にし、Serde JSON v1 snapshotを採用した。SQLiteはMVPの1slot全状態snapshotには不要なため採用せず、複数slot・検索・履歴要件が出た段階の候補とした。v1以前の実データがないのでmigrationは作らず、将来version dispatchを残した。

保存先はWindows user dataの`user://HealerDuty/save.json`、同directoryに直前backupを持つ。保存・読込は通常fieldのtick完了境界だけで、active combat、未解決cast、未処理request、practice状態は理由を出して拒否する。停止中にtickは進まない。field内の状態効果/pulse/盾、HP/MP/KO、cooldown、respawn/corpse、party/order/hunting、boss lifecycle、最新reportと報酬/採番状態は保持する。runtime EntityIdから独立するCharacterIdを初期4人に付与し、ID対応と非再利用sequenceを保存する。派生stat、装備補正、感知tierはcontentとprogressionから再構築する。

Storage adapterは同directory tempへwrite/flush/syncし、readback検証後にWindows `ReplaceFileW` semanticsでprimaryを置換する。既存primaryを先に削除しない。失敗注入では以前のprimary/backupを維持し、壊れたprimaryからのbackup復元も明示操作にした。Rust testはtempdirだけを使う。Godot main sceneの「保存」「読込」「backup復元」「新規開始」は保存先を表示し、新規開始時にslotを消さない。失敗読込時はSimulation/worldを維持し、load直後はbody/NavigationAgent/selection/HUD/field rosterを同期しfresh spatial queryまでtickを進めない。practiceから通常進行へ状態を移さない。

7Fの統合scenarioでは通常CombatRequestの勝利報酬からBase/Job level、stat allocation、Barrier/HP sensing習得、素材取引、装備/薬使用、継続戦闘、保存、新Simulation/new processへのload、次戦と新しいsession reward/IDを確認した。save/load前のreport session 8は再grantされず、再読込後の勝利はsession 9として新規付与された。CLI read smokeはPASS。出力はtick 1182、CharacterId 1〜4、active cooldown actor 1、field live/pending respawn 6/2で、status=0はscenarioの保存時点でactive statusがないことを示す。active status/pulse/shieldの保存はcore統合testで別途確認した。

Windows native最終検証:

- `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`成功。
- `cargo test --workspace`: 255件成功（今回追加はcore save/load 8件、Windows storage 4件を含む）、最終run 43.94秒。
- 既存CLI 10 modeと`--save-scenario`の11 modeすべて成功。
- `verify-godot.ps1`、`verify-field.ps1`、`verify-hud.ps1`、`verify-field-roster.ps1`、`verify-boss.ps1`、`verify-progression.ps1`、`verify-save.ps1`すべて成功。HUD viewport 1024x640/1280x720/1920x1080を維持した。
- `verify-save.ps1`: tick 1、party 4、field actor 13、backup restore、失敗読込時world維持、復元後battle、3 viewportがPASS。
- Windows release GDExtension build成功（最終修正後58.64秒）。Windows exportは109,127,680 bytes、専用APPDATA一時rootを使ったexport exe headless smokeはexit 0。テストuser-dataは削除し、利用者slotは使っていない。
- Windows GUI目視/OS mouse eventは`NOT_RUN`。Node環境の変更なし。

`verify-boss.ps1`の最終修正後headless受入診断はVictory/582 tick、平均14.331ms、median 12.664ms、p95 26.937ms、p99 38.341ms、max 73.532ms（50ms超1 sample）だった。この1runは7A/Bの5run履歴に加えず、最適化判断にも使っていない。既存5run中央値max 58.539ms、最終run max 294.623msおよび50ms超過は残件として保持し、追加最適化をしていない。

Phase 7E/F feature branchは`codex/phase7ef-save-load-progression-integration`。mainへの7E/F統合・PRは対象外。Phase 8でWindows実機性能、GUI/OS mouseによる人手操作、最終バランス、50ms超過/P0、Camp釣り戻し/leash、クリック移動を引き継ぐ。Phase 9の複数party・NPC社会とPhase 10の動的経済も後続。
