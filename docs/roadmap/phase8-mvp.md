# Phase 8 MVP ロードマップ

Phase 8は現在の4人party/forest fieldをMVPとして、実行性能と初回からの遊びやすさを整え、8C実戦バランス/8D統合受入・配布、8Eカメラ・救援帰還、8F HUD/pause、8G skill/party overlay、8H下部tab/通知/log、8I-A actor model/8I-B環境/8I-C motion・effect・audio、8J改善版Windows試遊候補、8K/8L試遊後UI改善、8M移動応答性改善、8N外部ルーチン基盤の段階実装を扱う。8A/Bの確定範囲と受入契約は[性能・操作性契約](../design/phase8ab-performance-playability.md)、8E契約は[カメラ・救援帰還契約](../design/phase8e-camera-camp-recovery.md)、8F契約は[HUD基盤・ポーズメニュー契約](../design/phase8f-hud-pause-menu.md)、8G契約は[skill icon・仲間表示契約](../design/phase8g-skill-party-overlays.md)、8H契約は[下部tab・操作・log契約](../design/phase8h-tabbed-command-log.md)、8I-A契約は[ボクセル風Actorモデル](../design/phase8ia-voxel-actors.md)、8I-B契約は[森林環境](../design/phase8ib-forest-environment.md)、8I-C契約は[モーション・演出・音](../design/phase8ic-combat-motion-effects.md)、8J契約は[Windows試遊パッケージ](../design/phase8j-windows-playtest-package.md)、8K契約は[試遊後UI改善](../design/phase8k-playtest-ui-refinement.md)、8L契約は[戦闘feedback表示](../design/phase8l-combat-feedback-ui.md)、8M契約は[移動応答性改善](../design/phase8m-movement-responsiveness.md)、8N設計は[外部ルーチン基盤](../design/phase8n-routine-platform.md)に記録する。

## 境界

- 8A: 実測、必要な局所最適化、決定性・戦闘結果・空間情報境界の回帰。
- 8B: 通常起動案内、save/load/new gameの説明、実scene操作競合、局所HUD改善、通常exportの起動確認。
- 8C: 戦闘難易度/育成/報酬バランス。8A/B中に戦闘係数や進行曲線を調整しない。
- 8D: 8A-CをまとめたMVP統合受入と配布手順。
- 8E: camera follow/snapと救援帰還buttonの可視性・理由を改善する。戦闘/成長条件は変更しない。
- 8F: HUDを自己/skill/仲間/操作領域へ再配置し、SceneTree pause、Esc/X操作、管理menu、独立settingsを実装する。
- 8G: 14 skill icon、許可済み頭上HP/MP、右側party status iconを追加し、選択overlay配置とbody anchorを維持する。
- 8H: CommandPanel内の操作/メッセージ/戦闘ログtabを実装し、型付き通知と既存投影combat logを統合する。save v1/core/perception境界は維持する。
- 8I-A: primitive meshで役割別partyとappearance別monsterを造形し、KO/flash/yaw/head anchorを共通visual adapterへ移す。操作・collision/Nav・core規則は変えない。
- 8I-B/C: 森林/環境とアニメーション/魔法/必要最小音を別段階として扱う。
- 8J: winding/culling verifierを修正し、改善版Windows試遊候補を作成する。
- 8K: 試遊後の指摘に合わせてskill tree/modalとhead overlay、上部skill/右partyの寸法を調整する。core、perception、既存操作/save v1は維持する。
- 8L: 試遊で見えなかった戦闘数値を実効HP量の公開event fieldから表示し、頭上barをanchorへ固定、pauseにresume buttonを追加する。
- 8M: player/NPCの移動速度、通常Nav更新頻度、明示指示反映、camera follow defaultを試遊値で改善する。敵速度/core AI/戦闘cadence/save v1を維持し、GUI体感/FPSは自動受入と分ける。
- 後続: Phase 9 NPC社会/複数party、Phase 10経済/新content、本格Camp釣り戻し、クリック移動。現行操作、既存契約、save format v1を維持する。

## 8A/B 作業と証跡

- [x] `main`をPhase 7E/F SHA `1a60d5001cd670bf5cbb67e2cef53c0272dcdd0d` まで`--ff-only`で統合し、通常push後に`codex/phase8ab-performance-playability`を作成。
- [x] 8A/Bの短い確定契約とPhase 8 roadmapを作成。
- [x] 変更前に同じboss main-scene fixtureをheadlessで3runし、各run Victory/582 tick・同じquery数を確認。p95のrun中央値32.391 ms、p99 54.403 ms、max 90.498 ms。詳細と履歴値は[8A/B契約](../design/phase8ab-performance-playability.md)。
- [x] field idle、通常field combat、通常連戦、boss+増援、HUD dock open/closed、save/loadを既存verifier/CLI scenarioで計測。回数/時間のfixture境界とheadless条件は[8A/B契約](../design/phase8ab-performance-playability.md)に記録。通常Windows exportのframe pacingはGUI起動承認が得られず未計測。
- [x] 静的map closest-pointの重複queryを再利用。boss fixtureを前後3run比較し、候補/AI pair/LOS、勝敗/tickを維持。fresh Nav path/LOS、LOS遮蔽、危険回避cadence、session/rechallenge、spawnとload後のcache invalidationを自動受入。
- [x] 初回案内、save/load/new game/backup restoreの説明・確認を実装。New Gameはprimary/backupを保持。失敗時現world維持・postcommit空間同期失敗時のtick停止/回復を実装。
- [x] save preflightでMVP固定4人のrole、unique CharacterId、party membership、world registration/projection/position/skill presentationsを確認。staged body/disabled collisionを準備してからcommitし、failure injectionでprecommit・postcommit failureを受入。正常load/new gameでcollision・camera/selection/cache/HUD・tick復帰を確認。
- [x] 実main sceneのheadless合成入力で操作競合、1024x640/1280x720/1920x1080、初回案内/保存dialog/失敗回復、HUD input、通常combat/save/reloadを検証。GUI目視/OS mouseとは区別。
- [x] `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（256 passed/0 failed）、CLI 11 mode、7 existing Godot verifiers、release GDExtension、main scene、Windows export/headless smokeを実行。
- [x] READMEにPhase 8A/Bの操作、通常GUI起動、Windows手動受入手順、測定条件/結果と8C/D引継ぎを記録。GUI目視/OS mouseは`NOT_RUN`、Node環境更新/installなし。

## 8A開始時の変更前計測

変更前fixtureは[契約のrun表](../design/phase8ab-performance-playability.md)に記録。3runすべて通常CombatRequestのboss Victory/582 tick、AI pair 7,978、candidate 128,592、combat LOS 10,182、candidate LOS 162,672、Nav closest point 162,672、Nav path 156,301、spawn points 320だった。平均tick中央値16.637 ms、p50 14.465 ms、p95 32.391 ms、p99 54.403 ms、max 90.498 ms、50 ms超過中央値6。

この記録はheadless上で手動physics処理する`verify-boss.ps1`の測定であり、Windows GUIのrender FPSやOSのcauseを示さない。8Aの前後比較では同じfixtureと入力、run数を使い、8A/B契約で区間の包含関係を保つ。

## 8A/B 結果

同じboss fixtureを変更後も3run実行し、Victory/582 tick・actor max 15・AI pair 7,978・candidate 128,592・combat LOS 10,182・candidate LOS 162,672・path 156,301・spawn request/point 320を維持した。Nav closest request 162,992のうち158,366がcache hit、actual closest callは4,626。変更前run中央値に対して平均/p50/p95/p99、16.7ms/50ms超過数は低下したが、maxのrun中央値は90.498msから104.093msへ上がった。通常連戦の`--field-scenario` 3runは18/13/14msで、2つのVictory report、3 KO/despawn/respawn lifecycleを維持した。詳細、各run、追加のidle/combat/HUD/save/load計測は[8A/B契約](../design/phase8ab-performance-playability.md)を参照。

save異常系では壊れたprimaryの非破壊拒否、backup復元確認、precommit failureで現world/cache維持、postcommit spatial sync failureでtick停止・再起動導線、normal load後の通常戦闘再開を実main sceneで確認した。core save validationにMVP固定4人のrole uniqueness/party対応を追加し、guardian reward CLI fixtureを新しい契約へ合わせた。

自動受入はworkspace 256 test、CLI 11 mode、Godot 7 verifierすべて成功。release GDExtension build、main scene finite-frame smoke、Windows export `godot/export/HealerDuty.exe`（109,127,680 bytes）とheadless smokeも成功。各コマンドと数値は契約書に記載。

Windows GUI目視/OS mouseは`NOT_RUN`。Computer Useのexport起動は`Computer Use was not approved to use healerduty`で拒否された。GUI render FPS、viewportの実機描画、人手操作、実OS mouseは未確認で、キャプチャもない。8C/D最終コードで再実行したboss headless verifierの単一runはVictory/582 tick、p50 14.112ms、p95 26.669ms、p99 44.992ms、max 96.389msだった。これは8Aの3run履歴を置換せず、GUI FPSとも扱わない。手動確認はVisual Studio x64 Native Tools PowerShellからrepository rootで`& .\godot\export\HealerDuty.exe`を実行し、README記載のGUI checklistを使う。headless finite-frame/合成入力の成功は手動確認の代わりにしない。

## Closeout

8A/Bの実装と自動受入は完了。GUI/OS mouse手動受入は上記のとおり`NOT_RUN`で、通常exportのGUI起動とrender FPSは未確認のまま8B手動checkへ引き継ぐ。専用3runのrun中央値maxは104.093ms、個別maxは87.656〜114.138ms。最終verifierの追加boss runはp95 35.509ms/p99 56.977ms/max 73.656msで、run間の幅が出た。原因を未特定のまま残し、単発spikeに追随した最適化は追加しない。8Cでは戦闘難易度・育成・報酬バランス、8DではMVP統合受入と配布を扱う。Phase 9/10、本格Camp leash、クリック移動は対象外。Phase 7の歴史・計測記録は上書きしていない。

## 8C/D自動受入マトリクス

以下はPhase 0〜7の各closeoutを保ったまま、現在のcheckoutで再確認した自動受入の対応表。今回の人手確認列は8C/D中に実施した範囲のみを表し、過去段階の手動記録を上書きしない。

| Phase | 自動受入の主な証拠 | 今回の人手GUI / OS mouse / render FPS |
| --- | --- | --- |
| 0 | Rust core / CLI / GDExtension技術接続の既存closeout。workspace test/buildで維持 | NOT_RUN（このcloseoutでは再確認なし） |
| 1 | typed content / observer projection / CLIの既存closeoutとworkspace tests | NOT_RUN（このcloseoutでは再確認なし） |
| 2 | field/nav/LOSの既存closeout。`verify-field.ps1`とmain scene headless | NOT_RUN（このcloseoutでは再確認なし） |
| 3 | combat/status/threat/KO/reportの既存closeout。combat系CLIとcore tests | NOT_RUN（このcloseoutでは再確認なし） |
| 4 | AI / party order / hazardの既存closeout。`--autonomous-combat`、`verify-field.ps1` | NOT_RUN（このcloseoutでは再確認なし） |
| 5 | HUD/privacy/input/reportの既存closeout。`verify-hud.ps1`有限frame・合成入力 | NOT_RUN（このcloseoutでは再確認なし） |
| 6 | roster/spawn/hunt/bossの既存closeout。field/hunting/boss CLI、roster/boss verifiers | NOT_RUN（このcloseoutでは再確認なし） |
| 7 | progression/shop/equipment/saveの既存closeout。progression/save CLIとverifiers | NOT_RUN（このcloseoutでは再確認なし） |
| 8 | 8A/B履歴を維持。8C balance / rescue / save API、8D release export/package headlessを本書に記録 | NOT_RUN（GUI起動、OS mouse、描画FPS） |

実行した総合セットは`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（260 passed / 0 failed）、CLI既存11 mode、既存Godot 7 verifier、Phase 8 balance verifier。pending request救援拒否の回帰testを追加し、request追加前に失敗・境界check追加後にPASSした。GDExtension debug/release build、実main sceneの8-frame headless、Windows release export、APPDATAを隔離したexport版main-scene smokeも実行した。Godot headless / syntheticのPASSを人手GUIのPASSとは扱わない。

## 8C balance比較

fresh fieldはcontent `reward_seed=70401`、ascending spawn candidate order、practice無効、Base/Job 1、初期5技能、感知/装備なし、初期walletで開始。実際のforest fieldにいる各敵種1体/2体を通常CombatRequestで比較し、同じ16ケースを2回実行して出力の一致を確認した。繰り返しは決定性検証で、独立試行数や勝率ではない。表の報酬はplayerのBase XP / Job XP / currency。

| 敵 / 数 | 支援 | 結果 / tick | 戦闘終了時party HP不足 / healer MP消費 | heal / overheal / shield / cleanse | KO / revive | player reward XP / job XP / currency |
| --- | --- | --- | --- | --- | --- | --- |
| slime 1 | なし | Victory / 322 | 392 / 0 | 0 / 0 / 0 / 0 | 4 / 0 | 105 / 65 / 18 |
| slime 1 | 初期skill支援 | Victory / 246 | 229 / 61 | 85 / 0 / 0 / 0 | 3 / 0 | 105 / 65 / 18 |
| slime 2 | なし | Defeat / 329 | 510 / 0 | 0 / 0 / 0 / 0 | 5 / 0 | 0 / 0 / 0 |
| slime 2 | 初期skill支援 | Victory / 279 | 222 / 76 | 85 / 0 / 0 / 0 | 4 / 0 | 130 / 80 / 22 |
| forest_wolf 1 | なし | Victory / 194 | 243 / 0 | 0 / 0 / 0 / 0 | 2 / 0 | 80 / 50 / 14 |
| forest_wolf 1 | 初期skill支援 | Victory / 193 | 198 / 22 | 15 / 0 / 0 / 0 | 2 / 0 | 80 / 50 / 14 |
| forest_wolf 2 | なし | Victory / 206 | 153 / 0 | 0 / 0 / 0 / 0 | 2 / 0 | 80 / 50 / 14 |
| forest_wolf 2 | 初期skill支援 | Victory / 165 | 108 / 32 | 15 / 0 / 0 / 0 | 2 / 0 | 80 / 50 / 14 |
| poison_spider 1 | なし | Retreat / 294 | 280 / 0 | 0 / 0 / 0 / 0 | 2 / 0 | 0 / 0 / 0 |
| poison_spider 1 | 初期skill支援 | Retreat / 293 | 146 / 74 | 110 / 0 / 0 / 0 | 2 / 0 | 0 / 0 / 0 |
| poison_spider 2 | なし | Retreat / 292 | 240 / 0 | 0 / 0 / 0 / 0 | 2 / 0 | 0 / 0 / 0 |
| poison_spider 2 | 初期skill支援 | Retreat / 266 | 140 / 63 | 60 / 0 / 0 / 0 | 2 / 0 | 0 / 0 / 0 |
| forest_caster 1 | なし | Retreat / 351 | 228 / 0 | 0 / 0 / 0 / 0 | 4 / 0 | 0 / 0 / 0 |
| forest_caster 1 | 初期skill支援 | Retreat / 326 | 147 / 37 | 55 / 0 / 0 / 0 | 3 / 0 | 0 / 0 / 0 |
| forest_caster 2 | なし | Victory / 314 | 180 / 0 | 0 / 0 / 0 / 0 | 4 / 0 | 160 / 110 / 28 |
| forest_caster 2 | 初期skill支援 | Victory / 244 | 151 / 61 | 45 / 0 / 0 / 0 | 4 / 0 | 160 / 110 / 28 |

ここでの「戦闘終了時party HP不足」は累積被ダメージではなく、終了時点のparty各actorの`max_hp - current_hp`合計。healやreviveを含む試合の最終残量指標として読み、累積damage takenとは扱わない。

進行後の同種solo比較は、上の8体を通常報酬で倒したsaveからforestの自然respawnを待ち、通常のparty role / Follow / CombatRequestで実行した。Base/Job 5、BarrierとHP/status/telegraph Basic、治癒杖装備、通常MP/HPから開始し、poison_spider 1体はRetreat / 268 tick、戦闘終了時party HP不足118、healer MP消費87、heal/overheal/shield/cleanse 58/0/30/1、KO/revive 2/0、報酬0だった。初期basic soloの終了時party HP不足146から118へ減り、防護・浄化も使ったが、このfixture policyでは勝利していない。結果を勝利へ読み替えず、固定seed再実行一致を確認した。

### fresh progression と guardian

- 通常開始から初期field 8/8を通常requestで撃破し、healer Base/Job 5/5、XP 290/190、BarrierとHP/status/telegraph Basicを習得。safe campでstaff/potion/charm購入、staff装備、fiber売却、通常item requestのpotion heal 62、wallet 7、stat/skill point 9/0を記録した。
- RestはHP 56→86、MP 0→70。通常auto huntはCamp/MoveWithPlayerとspace adapterで1回実行され、Retreat / 387 tick / target EntityId 13 / recipients 0。停止・帰還・Rest・明示再開後のSearchを確認した。
- 同じ通常progression状態からguardianを開始しVictory / 713 tick。phase「毒気」「激昂」、summon 2/2退役、cone/circle 2/1、player evade 2/1、戦闘終了時party HP不足352、healer MP消費208、heal/overheal/shield/cleanse 32/0/176/8、KO/revive 5/0、reward recipients 4、player reward 500/400/100、最終Base/Job 8/8、wallet 107。Barrier・浄化・回復・範囲回避を通常requestで使用し、save schema v1 roundtripを確認した。
- 既存`--boss-scenario`のpractice比較もCLI受入でsupported=Victory / unassisted=Defeat、OFF/ON replay一致を確認。過去記録の初回473 tick Defeat / 1065 tick VictoryはPhase 6/READMEの履歴のまま維持する。
- 数値変更でしか解けない詰まりはこの自動試験から確定しなかったため、content戦闘値/XP/報酬/価格は変更していない。これは人間の操作感・面白さの証明ではない。

### 敗北復帰・save/load境界

core `phase8cd` testでcamp救援を確認。敗北reportを保持し、成長/所持品を変えず、救援自体は報酬を付与しない。KO memberを1 HP/0 MPでsafe campへ移動、健在者のHP/MPは保持、dispellable harmful statusをclearし、Restにしてauto hunt停止。combat/cast/practice中は要求を拒否する。

`verify-save.ps1`の最終結果は`SAVE_VERIFY_PASS tick=31 party=4 field_actors=13 backup_restore=true backup_snapshot_single_read=true active_load_guard=true failed_load_kept_world=true next_battle=true viewports=3`。current coreのsave可否をload/backup/new game入口で検証し、直接signal/APIによるcombat中load拒否、precommit失敗時のworld保持、backup restoreのstage済みsnapshot単一readを確認した。postcommit spatial sync failureのtick停止/復旧経路は維持した。save schema/content versionはv1/demo-v1のまま。

## 8C/D配布候補と残件

Windows exportはGodot 4.7.2 Standard、Windows x86_64で作成。export成果物の実体はEXE/PCKと別置きGDExtension DLLで、EXE単体probeはexit 1。DLLのPE import tableで`VCRUNTIME140.dll`が追加依存、他のimportはOS system/API-set DLLだったため、local release候補にMSVC redistributableのx64 `VCRUNTIME140.dll`を同梱する。Godot app presetは`scripts/verify_*.gd`をrelease PCKから除外し、開発用verifierを配布物へ入れない。source projectのheadless verifierは維持する。

ローカル候補は`D:\HealerDuty-MVP-8CD-2026-12-05`（47 files、非圧縮合計117,254,112 bytes）と`D:\HealerDuty-MVP-8CD-2026-12-05.zip`（41,721,881 bytes）。EXE 109,127,680 bytes / SHA-256 `4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668`、ZIP SHA-256 `63293FCAAF2DE36E7696E2FE81082A6D43F2F95696E3522F052B083A09EF66EA`。Game artifact source commitは`3492f04c4536a3294700f6f2d8417d2e6cf3e6fe`。同梱物はEXE/PCK/GDExtension DLL、依存するMSVC `VCRUNTIME140.dll`、日本語HOW_TO_PLAY、build SHAとSHA256SUMS、HealerDuty/Godot/Cargo dependency license notices。EXE単体probeはmissing PCKでexit 1、release PCK内のGodot verifier名は検出されず、展開ZIPからのheadless smokeはexit 0。隔離APPDATAにはGodot logのみが作成され、配布版自体のsave/loadは`NOT_RUN`（source main-scene `verify-save.ps1`はPASS）。ソース/projectファイルはZIPに含めていない。

Godot GUI目視、OS mouse、実機render FPSは`NOT_RUN`。Computer UseによるGUI起動拒否は回避しない。人手確認はREADMEのchecklistへ引き継ぐ。Phase 9/10、本格Camp釣り戻し、クリック移動は後続。既存P0/8A性能履歴（3run p99 median 54.403→44.066ms、max median 90.498→104.093ms、別run max 73.656ms、過去最悪294.623ms）は保持し、8C/Dで追加最適化していない。

## 8E カメラ・救援帰還

### 現象と原因

- **#172の原因確認**：通常追従はカメラ位置を指数補間する一方で、各描画frameに物理60Hz更新の直後位置へ`look_at`していた。追従残差に応じてcamera basisが変わる。初期camera位置もtarget高さを含まず、同期後のpositionと一致していなかった。
- **#174の原因確認**：`game_hud.gd`は`camp_recovery_available`がfalseのときbutton自体を非表示にしていた。active combat中のKO、KOなし、pending request/cast、practice、空間同期中等で、buttonと拒否理由の両方が見えない構造だった。
- **実機症状**：ユーザーから複数報告されたが、Windows GUI/OS mouseによる再現は未実施。該当UI構造をコードで確認し、正常fieldの実main-scene testへ対象状態を追加した。実機症状を再現したとは扱わない。

### 8E実装・自動受入

- カメラtarget高さ0.75m、offset `(0, 24, 24)`を初期化・同期・追従で共有する。位置のみ描画frameで指数補間し、smoothed anchorから固定俯瞰basisを保つ。物理位置の追加補間は重ねず、既存Orthographic/zoom、raycast/遮蔽/選択を維持する。load/new gameは空間同期後、救援後はroster/body同期後にcameraをsnapする。
- 救援の可否理由はGDExtensionの共通boundaryとcoreの共通`CampRecoveryError`判定から返す。UIへ条件を複製せず、既存の同期中/失敗停止も可視理由として表示する。CommandPanel内のbuttonは常時表示し、利用不可時disabledにする。
- `verify-field.ps1`のcamera回帰、`verify-hud.ps1`のKOなし/active combat表示・理由、`verify-camp-recovery.ps1`の通常field KO→Retreat→button帰還、関連verifierとworkspace testsの実行結果をcloseoutで記録する。
- Windows GUI目視、OS mouse、描画FPSは自動受入から推定しない。未実施は`NOT_RUN`。Phase 8F〜8J、HUD tab再設計、pause、visual/配布改善は今回対象外。

### 8E受入結果

- `& .\scripts\verify-field.ps1`：PASS。初期offset、斜め移動中のcamera追従、固定basis、停止後offset、zoom、raycast/地形遮蔽を確認した。
- `& .\scripts\verify-hud.ps1`：PASS。通常fieldのKOなし・active combat・撤退後no-KOでbuttonが常時表示され、disabled時はcoreが返す理由labelが可視であることを確認した。既存の選択、14 hotbar、感知/ログprivacy、3 viewport回帰もPASS。
- `& .\scripts\verify-camp-recovery.ps1`：PASS。通常森林のwolfを選択してF5、通常戦闘経路でparty KO、KO中の救援不可理由、通常Retreat完了、救援button経由の帰還を確認した。reportと成長/装備/所持金/所持品、健在者HP/MPを保持し、KOはHP1/MP0、Rest、自律狩り停止、roster同期後camera snapとなる。帰還後も現存field enemyのGodot body/role/EntityId ring mappingを保持する。
- `crates/game-core/tests/phase8cd.rs`：生存memberを含むparty recoveryでKO memberがHP1/MP0、生存memberのHP/MPとplayerのfull progression/inventory/equipment/wallet、敗北reportが維持されることをcore integrationで確認した。
- `& .\scripts\verify-save.ps1`：PASS。backup restore中の`空間同期中`、postcommit位置同期失敗の理由とworld停止、復旧後のload/new gameを確認した。各同期中・失敗中に救援buttonはvisible/disabled。
- `& .\scripts\verify-field-roster.ps1`、`& .\scripts\verify-boss.ps1`：PASS。既存field actor/EntityId選択ring/respawnとguardian/report/rechallenge regressionを確認した。
- `cargo test --workspace --quiet`：260 passed / 0 failed。`cargo fmt --all -- --check`、`git diff --check`、`scripts/build-godot.ps1`もPASS。
- headlessではユーザー報告のGUI症状を再現したとは扱わない。Windows GUI目視、OS mouse、実機render FPSは`NOT_RUN`。

## 8F HUD基盤・ポーズメニュー

### 実装内容

- 8E統合後の`4291fd3994671e1f5decd9249f0bcbae535d17de`をbaseに、`codex/phase8f-hud-pause`で作業した。mainへの再統合はこのPhase 8Fレビュー後に行う。
- HUDを左上自己情報、上中央14slot skill、右上3人の仲間、中央field、下中央操作へ再配置した。自己HP/MPの重複をなくし、対象詳細は「対象情報」から開く。通常fieldの練習導線は隠し、fixture限定を維持する。救援・report/log・成長・skill tree・inventory/equipment/shopは下部操作またはpause menuから到達する既存機能を保つ。
- SceneTree pauseを単一のgameplay停止境界にした。別Nodeのcoordinatorがpaused中もHUD入力とload空間同期を進め、`game_demo`はpending同期を処理した後にtickへ進まずreturnする。pause/再開境界で固定tick accumulatorをclearする。通常skill/指示/移動/zoom/world pickは停止する。Escはdialog/dock/settingsから順に戻り、最上位で再開する。従来の詠唱中断はXへ移した。
- save利用不可理由はGDExtensionの`save_blocking_reason()`が既存のsave boundary判定結果から用途別文言へ変換する。可否条件をUIへ複製しない。同期中と同期失敗を表示し、同期失敗時はpause menuからload/new gameで復旧できる。
- 操作設定はsave schema v1と独立した`user://HealerDuty/settings.cfg`に保存する。window mode、30/60/120/unlimited FPS、camera追従速度/zoom感度を適用する。8F時点ではHP警告閾値10%を表示のみとし、8Gで5〜30%の編集・頭上HP色判定へ接続した。

### 自動受入結果

| 検証 | 結果 |
| --- | --- |
| `& .\scripts\verify-pause.ps1` | PASS。Mainの二重callbackなし、paused中12 physics frameのcore tick、party/body位置、HP/MP/status、cast/CD、selection、camera不変。pause/resume時のtick accumulator clear、Esc階層、X cancel、settings persistence/live FPS-camera値、management routes、save boundary、3 viewport確認。 |
| `& .\scripts\verify-hud.ps1` | PASS。1024x640/1280x720/1920x1080、重複なしself表示、14 skill、target on-demand、party tier privacy、選択/遮蔽、report/growth/log/fixture dock scrollと中央field領域を確認。 |
| `& .\scripts\verify-save.ps1` | PASS。save/load/backup/new game、未保存確認、active combat直接load拒否、paused空間同期、postcommit同期失敗停止・復旧、通常戦闘再開。 |
| `& .\scripts\verify-camp-recovery.ps1`, `verify-field.ps1`, `verify-field-roster.ps1`, `verify-boss.ps1`, `verify-progression.ps1` | PASS。救援帰還、camera/field input、roster/boss、通常progression/reportを維持。 |
| `& .\scripts\verify-godot.ps1`, `& .\scripts\verify-balance.ps1` | PASS。GDExtension projection、通常field progression/recovery/guardianと決定的replay。 |
| `cargo test --workspace` | PASS: 260 passed / 0 failed。 |
| `cargo fmt --all --check` / `& .\scripts\build-godot.ps1` | PASS。Windows x64 Release GDExtension buildを実行し、`godot/bin/healer_duty_gdextension.dll`を更新。 |

`verify-boss.ps1`のheadless manual-callback単一runはVictory/582 tick、median 12.223 ms、p95 24.294 ms、p99 32.068 ms、max 72.196 ms、50 ms超過1回だった。これはGodot GUI render FPSではなく、8Fで新たな最適化を追加していない。自動入力とheadless受入の成功は、手動操作/描画性能の証明として扱わない。

### 未実施

Windows GUI目視、OS mouse event、実描画FPS、fullscreen/window modeの実機切替は`NOT_RUN`。操作手順とchecklistは[README](../../README.md)へ更新した。画面素材は8I、本格tab/log統合は8Hで扱う。Phase 9、save v1変更、既存core規則変更は対象外。

## Phase 8G スキルアイコン・頭上HPMP・右側party支援

### 実装範囲

- 8F統合SHA `6edf739d9b2fc7e1f3df67be8feb5a2ef05f0168`をbaseに、`codex/phase8g-skill-party-overlays`で実装した。8G完了commitとpush先はcloseoutへ記録する。8Gのmain統合はレビュー後に行う。
- 14skill ID/キー（`1`〜`0`/`U M T R`/`Q` alias）と既存CombatRequestを維持し、通常fieldでは習得済みskillだけ表示、practice fixtureでは全枠表示とした。素材はrepo内自作SVGで14種すべて色・silhouetteを分け、skill/panel status iconで共通registryを使う。tooltipと必要なcast/CD/recovery/MP表示はcontent projectionから生成する。
- 右側party rowはname/role/level/life/selection/status iconへ整理し、従来の補助HP/MP bar/value controlを撤去した。脅威情報はhover tooltipと既存対象情報に保持する。status IDが効果源と一意に結び付かない毒はgeneric harmful iconで示し、誤ったskill対応を表示しない。
- `EntityId` keyed overhead controlsはmesh geometryからanchorを取得して再利用する。companionにはPerceptionViewで許可されたHP/MP、敵は選択中に限り簡易情報を表示する。None/Basic/Precise、KO、解除・期限切れ・tier低下・actor交換/load後clear、遮蔽/viewport外/配置調整を受け入れる。自分の値は既存左上HUDにのみ表示する。
- HP警告閾値を既存`user://HealerDuty/settings.cfg`の5〜30%/初期10%へ接続した。設定変更は即時反映・保存し、Basicでは投影済み丸め割合だけを使って閾値未満を赤、ちょうど一致を緑にする。save schema v1/Core/GDExtensionは変更していない。
- Camera後の同一描画frameにoverlay projectionを更新し、pause時もPauseCoordinator経由で位置だけ追従する。headless診断は40 samples、position update平均158 µs、occlusion平均84 µs、2 physics rays。これは描画FPSを示さない。

### 自動受入

| 検証 | 結果 |
| --- | --- |
| `& .\scripts\verify-phase8g.ps1` | PASS。14 distinct SVG/color/silhouette、通常未習得非表示・fixture全枠、key/content tooltip、MP/CD/cast/pause disabled、HP/MP/status tierとclear、丸めHP閾値9/10/11%、KO/蘇生、roster/EntityId交換、選択敵、pause追従、3 viewport/overlap/HUD avoidance、behind/offscreen/occlusionを実main sceneで確認。最初はControl.sizeの厳密float比較が1回失敗し、比較をapproxへ修正後に再実行はPASS。Windows PowerShell 5.1/7両方で終了コード0を確認。 |
| `& .\scripts\verify-hud.ps1` / `verify-pause.ps1` | PASS。既存選択/遮蔽、14skillとtier privacy、party projection、pause操作/設定永続化/即時反映/3 viewportを新layoutへ適合して確認。 |
| `& .\scripts\verify-save.ps1`, `verify-progression.ps1`, `verify-field.ps1`, `verify-field-roster.ps1`, `verify-boss.ps1`, `verify-camp-recovery.ps1`, `verify-balance.ps1`, `verify-godot.ps1` | すべてPASS。save復旧/space同期、通常成長、field/boss/roster/救援、通常balance replay、GDExtension projectionを確認。 |
| `cargo fmt --all -- --check`, `cargo test --workspace` | PASS。260 passed / 0 failed。 |
| `& .\scripts\build-godot.ps1` / `git diff --check` | PASS。Visual Studio 2022 x64 Developer ShellでRelease GDExtensionをbuild/copyし、差分whitespace checkもclean。 |

`verify-boss.ps1`の今回headless runはVictory/582 tick。manual callback p50 12.847 ms、p95 28.756 ms、p99 50.880 ms、max 92.135 ms、50 ms超過7回だった。8Fの記録値はp50 12.223 ms、p95 24.294 ms、p99 32.068 ms、max 72.196 ms、50 ms超過1回。machine/headless run間の変動を8G表示負荷へ因果帰属しない。専用overlay計測は40 sample/run、表示更新平均152〜273 µs、遮蔽判定平均78〜146 µs、2〜4 physics rays。これらはheadless値でGUI FPSではない。

### 手動確認と対象外

Windows GUI目視、OS mouse event、実描画FPS、実機fullscreen切替は`NOT_RUN`。headless合成入力/配置検査から視覚的な快適さやrender FPSを推定しない。8Hの下部tab、8Iの3D model/material、Phase 9、save v1変更、感知tier/API境界変更は対象外。確定契約・ closeoutの詳細は[8G設計契約](../design/phase8g-skill-party-overlays.md)を参照する。

## Phase 8H 下部tab式操作・メッセージ・戦闘ログ

### 実装範囲

- 8G統合SHA `5c581f0e23f45e161df99f76d8d3df8a9642c1b0`をbaseに、`codex/phase8h-tabbed-command-log`で実装した。mainへの統合は8Hレビュー後に行う。
- 既存CommandPanelを単一の下部領域として使い、`操作` / `メッセージ` / `戦闘ログ` tab、初期操作、折畳み/再展開、tab外の新着表示を追加した。viewport基準の高さは640で141px、720で144px、1080で216px。表示中のpanel rectをworld overlay reserved rectへ渡す。
- 操作tabはF5/F6、J/K/G/B、C/P/H、常時表示する救援帰還とcore理由、result、育成、pause、boss再挑戦を維持する。救援のpause時説明を加え、空間同期理由はpause表示に上書きしない。練習/診断は明示fixture内だけで表示する。
- 独立CombatLogPanel、Log開閉button、旧hotbar feedback labelを撤去した。戦闘logは従来の最大150件、連続rejection集約、past scroll保持、eviction/latest復帰、`consume_combat_feedback`単一消費をtabへ移した。`set_feedback`は型付き`system/通知/message`として独立した最大150件historyへ蓄積し、pathを伏せ、同じ連続通知は重複追加しない。戦闘eventはmessageへ複製しない。
- tier低下、成功load/newgame、training resetはcombat logと通知履歴をclearする。失敗したloadは現worldとともにmessageを保持する。Escape/dock/pause、既存操作shortcut、report/latest1戦、save v1、core可否/感知境界を維持した。
- 8Gレビュー軽微修正として、選択中companionも頭上配置優先対象とし、anchorは明示`HeadAnchor`、続いて`ProfessionBody`を使う。高い位置にある武器/ringなどの兄弟meshは頭上中央をずらさない。

### 自動受入

| 検証 | 結果 |
| --- | --- |
| `& .\scripts\verify-phase8h.ps1` | PASS。実main sceneで三tab/単一表示/折畳み、実GUI合成clickによるtab切替とworld選択非伝播、折畳み中の未読、型付きmessage 150上限/連続通知集約/path除去、past scroll位置とeviction/latest復帰、message/combat非重複、operation導線、救援理由、scroll/wheel、3 viewport/overlay reserved rectを確認。 |
| `& .\scripts\verify-hud.ps1` | PASS。既存selection/privacy/hotbar/combat log 150件/rejection集約/past scroll/latest復帰/field wheel/report/dock/3 viewportを新layoutへ適合して維持。tier低下/resetのmessage clearも追加確認。 |
| `& .\scripts\verify-phase8g.ps1` | PASS。既存skill/perception/roster/overlay受入に、dense overlay中のselected ally優先、offset sibling accessoryでanchor不変、明示HeadAnchor優先を追加。8H検証中の2 runはoverlay update平均581/216 µs、occlusion平均109/83 µs、各physics ray 4回だった。headless単発値の差から最適化は追加しない。 |
| `& .\scripts\verify-save.ps1` | PASS。save/load/backup/staged sync/failed load/new game既存境界を維持し、失敗loadでmessage保持、成功backup restore/new gameで旧world message clearを確認。 |
| `& .\scripts\verify-pause.ps1` | PASS。pause中のcore/world/cast/CD/status/resource停止、Esc階層、X詠唱中断、管理導線、save境界と3 viewportを確認。 |
| `& .\scripts\verify-field.ps1`, `verify-field-roster.ps1`, `verify-boss.ps1`, `verify-camp-recovery.ps1` | PASS。camera/field input、EntityId roster/aggro/respawn/hunting、guardian/retreat/rechallenge、通常KO→撤退→救援/報告/成長/restを維持。今回のboss headless runはp99 42.086ms/max 175.994ms（manual physics callback、582 tick、1 run）。描画FPSではなく、単発の揺れを最適化理由にしない。 |
| `& .\scripts\verify-progression.ps1`, `verify-balance.ps1` | PASS。通常報酬/成長/装備/shop/技能/guardian、16 fixtureの決定的replayと復帰境界を確認。独立勝率測定ではない。 |
| `& .\scripts\build-godot.ps1`, `verify-godot.ps1` | PASS。Visual Studio 2022 x64 Developer環境でRelease GDExtensionをbuild/copy後、Godot 4.7.2からloadしAPI回帰を確認。 |
| `cargo fmt --all -- --check`; `cargo test --workspace` | PASS。Rust format clean、26 test targetsで260 passed / 0 failed / 0 ignored。Rustソース変更はないがworkspace回帰を実行。 |
| `git diff --check` | PASS。 |

Windows GUI目視、OS mouse、実描画FPSはheadless自動受入と区別し、未実施を`NOT_RUN`とする。

### 手動確認と対象外

Windows GUI目視、OS mouse event、render FPS、実window-modeは`NOT_RUN`。tab/input synthetic testは実OS mouseや実描画体験の証明ではない。8I 3D model/material、8J配布、Phase 9、save schema変更、core/API/感知規則変更は対象外。契約は[8H設計契約](../design/phase8h-tabbed-command-log.md)を参照する。

## Phase 8I-A ボクセル風キャラクター・モンスターモデル

### 実装範囲

- 8H統合SHA `5721d9086e895078ec844114d4cab9b4703a5671`をbaseに、`codex/phase8ia-voxel-actors`で実装した。8I-Aはレビュー後にmainへ統合する。
- `ActorVisualFactory`でHealer/Tank/Melee/Mage/training fixtureとslime/wolf/spider/caster/guardianの低ポリprimitive modelを生成する。未知appearanceは既存fallbackへ通す。Godot組込みBox/Cylinder/Sphere meshとリポジトリ内の自作色・配置だけを使用し、外部素材やBlender projectは含めない。
- `ProfessionBody`をNode3D visual rootへ変更し、`ModelPose`、`HeadAnchor`、`WeaponAnchor`、`OffhandAnchor`を追加した。body/collision/layer/mask/Nav/EntityId/world placement、選択ring/raycast、save/load staging、roster/core規則は維持する。装備形状はvisual anchorに置き、equipment instance/statとは結び付けない。
- 共通visual adapterはActor単位のmaterial paletteを使い、KO時に全身poseを倒して暗くし、復帰時に基準pose/materialを復元する。flash時刻はgameplay deltaで進みpause中は止まる。移動yawはvisual rootだけへ適用する。head label/8G overlayはHeadAnchorへ揃える。
- 8Hの投影済み戦闘logへ一度だけ記録したplayer拒否/cast/boss phaseの短いfeedbackを、操作tab用previewへ表示する。message historyへの複製はしない。tier低下/load/reset/救援でpreviewを消す。
- save schema v1/core/perception boundaryは変更していない。8I-Bの森林・環境、8I-Cのanimation・魔法・音、Phase 9/10と性能最適化は対象外。

### 自動受入

| 検証 | 結果 |
| --- | --- |
| `& .\scripts\verify-phase8ia.ps1` | PASS。main sceneの4職、training fixture、5通常monster appearance、guardian、unknown fallback、部品/anchor/足元、既存collision/Nav寸法、Actor別material、pause中flash停止、KO/復帰、移動yaw、feedback previewとmessage/log非重複・clearを確認。Release build後にも再実行してPASS。 |
| `& .\scripts\verify-phase8g.ps1`, `verify-hud.ps1`, `verify-phase8h.ps1` | PASS。skill/overlay/privacy、tab/notification/log/操作入力を既存契約のまま確認。 |
| `& .\scripts\verify-field.ps1`, `verify-field-roster.ps1`, `verify-camp-recovery.ps1` | PASS。camera/selection、monster respawn、KO救援後のvisual復元とEntityId/rosterを確認。 |
| `& .\scripts\verify-save.ps1`, `verify-pause.ps1` | PASS。staged load/backup/new game後のmodel再生成、preview clear、pause中のworld/gameplay停止と復旧を確認。 |
| `& .\scripts\verify-boss.ps1`, `verify-progression.ps1`, `verify-balance.ps1` | PASS。guardian/rechallenge、通常progression、balance fixture回帰を確認。boss headless single runはp99 33.005 ms/max 70.508 ms。8H single-run p99 42.086 ms/max 175.994 msとの差から表示負荷の因果関係を推定せず、追加最適化はしていない。どちらもGUI render FPSではない。 |
| `& .\scripts\verify-godot.ps1` | PASS。Release GDExtensionを再buildした後、Godot 4.7.2でload/API projectionを確認。 |
| `cargo fmt --all -- --check`; `cargo test --workspace --quiet` | PASS。Rust変更はないがworkspace回帰を実施し、26 targets / 260 passed / 0 failed。 |
| `& .\scripts\build-godot.ps1`; `git diff --check` | PASS。Visual Studio 2022 x64 Developer環境でRelease GDExtensionをbuild/copyした。 |

### 手動確認と対象外

Windows GUI目視、OS mouse、実描画FPS、実画面captureは`NOT_RUN`。headless検査は造形の視覚的品質を証明しない。今回はOS GUI操作を行わず、capture artifactも作成していない。8I-B/8I-C、8J配布、Phase 9/10は後続。確定範囲と暫定寸法・素材出所は[8I-A設計契約](../design/phase8ia-voxel-actors.md)を参照する。

## Phase 8I-B 森林フィールド・環境・ライティング

### 実装範囲

- 8I-A統合SHA `8626b72516f9d0b5c87f04050e54c0d88af5938c`をbaseに、`codex/phase8ib-forest-environment`で作業する。mainへの再統合は8I-Bレビュー後に行う。
- 表示生成を`FieldEnvironmentVisuals`へ分離した。64m×64m field、平坦なy=0歩行面、既存6樹木/3岩cluster/4遺跡wall・pillar/4境界と全collision transform/shape/layer/mask/navigation source、道/草patch、camp/guardian zone位置と14m範囲を維持する。
- Groundは32×32 vertex-colorの単一ArrayMeshで緑の色むらを加え、既存の地面topより0.004mだけ上に描画する。既存道/patchの名前・transform・寸法は維持する。低草と小石は固定seedで生成して2 MultiMeshへ集約し、通路/zoneを空け、collision/Nav sourceに加えない。
- 樹木は根張り・幹・枝・4段樹冠、岩clusterは同じfaceted low-poly meshの3 boulder、遺跡は目地を付けた一体stonework meshと苔色trimで表示する。visual boundsは対応する既存collider内に留める。
- cool ambient fillと暖色directional light、影opacity/bias/distanceを使う。rendererとcameraは変更せず、camp/guardian zoneの淡いfill・輪郭・label、selection/telegraph/HUD色を保つ。
- 出所はGodot 4.7.2 primitive mesh、自作ArrayMesh、vertex/instance colorと固定seedのみ。外部素材/Blenderは使わない。palette/採取率/寸法/光量は文章参考画像から置いた暫定値で、確定art directionではない。save v1/core/戦闘規則/Phase 8J/9は変更しない。

### 自動受入

| 検証 | 結果 |
| --- | --- |
| `& .\scripts\verify-phase8ib.ps1` | PASS。既存18 static bodiesと18 nav sourcesの位置/shape寸法/offset/layer/mask/group、64m地面と平面mesh、path/patch、MultiMesh数とlayout配列決定性/通行域回避、zone、tree/rock/ruin geometry、lightとrendererを確認。環境計数: grass 373、pebbles 174、visual nodes 115、unique meshes 16、materials 28、MultiMesh 2。 |
| `& .\scripts\verify-phase8ia.ps1`, `verify-phase8g.ps1`, `verify-phase8h.ps1`, `verify-hud.ps1`, `verify-pause.ps1` | PASS。8I-A actor visual/adapter/preview、skill・overlay privacy、通知/操作tab、HUD/selection、pause停止と3 viewportを維持。8G headless診断40 samplesはposition平均93µs/160 entries、occlusion平均21µs/physics ray 4回。 |
| `& .\scripts\verify-field.ps1`, `verify-field-roster.ps1`, `verify-boss.ps1`, `verify-camp-recovery.ps1`, `verify-save.ps1`, `verify-progression.ps1`, `verify-balance.ps1`, `verify-godot.ps1` | PASS。LOS/selection/movement/Nav/path/telegraph、roster/respawn/hunting、camp救援、boss再戦、staged load/new game、成長・balance・GDExtension loadを維持。boss headless single runはVictory/582 tick、manual physics callback p99 36.368ms/max 54.363ms（1回50ms超過）。描画FPSではなく、8H prior runとの差から因果や最適化要否を推定しない。 |
| `cargo fmt --all -- --check`; `cargo test --workspace --quiet` | PASS。26 test targets / 260 passed / 0 failed / 0 ignored。Rust sourceは変更なし。 |
| `& .\scripts\build-godot.ps1`; `& .\scripts\verify-godot.ps1` | PASS。x64 Native Tools environmentでRelease GDExtensionをbuild/copyし、Godot 4.7.2からload/API projectionを確認。最初の通常PowerShell呼出しはlink.exe未設定を検出してcompile前に終了し、VS 2022 `VsDevCmd.bat`で環境を設定して再実行した。 |
| `git diff --check` | PASS。 |

### 手動確認と対象外

Windows GUI目視/OS mouse/実描画FPS/実画面captureは`NOT_RUN`。Headless有限frameとinstance layoutは描画品質・実機FPSを証明しない。環境mesh/material/node数はverifierの診断値として記録し、headless callback時間を描画FPS扱いしない。8I-Cのanimation/magic/audio、8J配布、Phase 9/10は後続。確定契約と素材・仮値は[8I-B設計契約](../design/phase8ib-forest-environment.md)を参照。

## Phase 8I-C モーション・戦闘エフェクト・効果音

### 実装範囲

- 8I-B統合SHA `7bc58db2a15cc5fd4a4dea78fa16d8072409f860`をbaseに、`codex/phase8ic-combat-motion-effects`で実装した。8I-Cのmain統合はChatGPTレビュー後に行う。
- `ActorVisualAdapter`が既存`ModelPose`部品を水平velocityに合わせて動かす。humanoid/wolf/spider/slimeの歩行または揺れ、短いcast/strike/hit motion、KO固定と復帰時の基準transform復元を行い、物理root/collision/Nav/core timingは変えない。同値alive状態の再同期でmotionをリセットしない。
- `CombatPresentation`は投影済みfeedbackのkind/actor IDだけから一時visualを作り、heal/barrier/rescue/impact/cast/statusを既存経路で表示する。最大10 effect slot、最大3 audio voiceを再利用する。状態の分類・量・残tick・stack等を見た目や音へ反映せず、戦闘log/messageへの重複登録は行わない。
- 効果音はコード生成の22.05kHz mono 16-bit PCMを使用し、短いkind別再要求抑制、pause stop/resume時再生なしを実装した。音量0〜100%とmuteは独立settings.cfgへ保存し、旧設定fileは50%/unmuted defaultを補う。save schema v1は不変。
- 8I-Bレビュー修正を併記し、rock底面triangle windingとrock/stonework法線生成を数値検査する。修正は面向きの整合確認であり、GUIで欠けて見える問題があったとの主張ではない。
- 素材はGodot primitive, 自作geometry/palette, コード生成toneのみ。外部モデル/audio素材やBlender projectは追加していない。仮のmotion/effect/audio時間・音量は[8I-C設計契約](../design/phase8ic-combat-motion-effects.md)に記録した。

### 自動受入

| 検証 | 結果 |
| --- | --- |
| `& .\scripts\verify-phase8ic.ps1` | PASS。main sceneの4職/5 monster appearance/explicit training fixture、移動・idle・KO・復帰、anchor/role label、cast/cancel、優先順位、単一feedback routing、heal/barrier/cleanse/revive/cast/hitのkind mapping、generic status privacy、同種SEの連続抑制、10枠/3 voice上限、寿命/pause/sync/load・reset clear、旧settings default・値検証・即時反映とPCM生成を確認。ヘッドレスでは音源生成/再生要求を確認し、実際の聴取とは扱わない。 |
| `& .\scripts\verify-phase8ib.ps1` | PASS。18 static body/Nav source、environment counts（grass 373、pebbles 174、visual nodes 115、unique meshes 16、materials 28、MultiMesh 2）とGround/Rock/Stoneworkのtriangle winding/normal方向を確認。 |
| `& .\scripts\verify-phase8g.ps1`, `verify-phase8h.ps1`, `verify-hud.ps1`, `verify-pause.ps1` | すべてPASS。skill/perception/privacy、overlay、tab/message/log、選択/入力、pause停止・設定・3 viewportを確認。 |
| `& .\scripts\verify-phase8ia.ps1`, `verify-save.ps1`, `verify-field.ps1`, `verify-field-roster.ps1`, `verify-boss.ps1`, `verify-camp-recovery.ps1`, `verify-progression.ps1`, `verify-balance.ps1` | すべてPASS。actor/model、staged load、通常field/roster/boss/camp救援、progression/balanceを確認。通常GUI練習操作ではなく既存fixture/verifierを使用。 |
| `cargo fmt --all -- --check`; `cargo test --workspace --quiet` | PASS。26 test targets / 260 passed / 0 failed / 0 ignored。Rust source変更なし。 |
| `& .\scripts\build-godot.ps1`; `& .\scripts\verify-godot.ps1` | PASS。通常PowerShellは`link.exe`未設定でcompile前に停止。Visual Studio 2022 Communityの`VsDevCmd.bat -arch=x64 -host_arch=x64`配下でRelease GDExtension build/copy後、Godot 4.7.2のextension load/API projectionを確認。 |
| `git diff --check` | PASS。 |

既存`verify-boss.ps1`の今回headless single runはVictory/582 tick。manual main physics callbackはp99 37.997ms/max 225.457ms、`game_demo._physics_process`全体はp99 61.058ms/max 225.457msだった。これは単発headless診断で`visual_nodes=0`、GUI描画や今回のeffect render負荷を測った値ではない。8I-B記録のp99 36.368ms/max 54.363msとの差を因果や最適化根拠として扱わない。

### 手動確認と対象外

Windows GUI目視、OS mouse、実描画FPS、実画面capture、実際の効果音聴取は`NOT_RUN`。capture artifactはない。headless検証は視覚品質・実機性能・音の聞こえ方を証明しない。8J配布、Phase 9/10、BGM/voice、ゲームbalance変更は対象外。確定範囲と暫定値は[8I-C設計契約](../design/phase8ic-combat-motion-effects.md)を参照する。

## Phase 8J 改善版Windows試遊パッケージ

### 実装と修正

- 8I-Cは`dc63b19a3dab8e874c88f94582176eaac3bc7810`でmainへ統合済み。そのSHAから`codex/phase8j-mvp-playtest-package`を作成した。
- 8I-Bの旧winding verifierは右手系cross `(b-a).cross(c-a)`をclockwise front-face normalとして扱っていた。Godot公式ArrayMeshのfront-face規約と逆で、meshの面向きが誤っていてもPASSし得た。実sceneの旧cull modeはground=2、rock=0、stonework=2、grass=2。
- Ground/stonework/grassが同じcolor+vertex-color material cache entryを共有し、grass生成時の`CULL_DISABLED`変更がgroundとstoneworkへ伝播していた。cache keyへcull modeを含め、作成時に明示設定。ground/rock/stoneworkは`CULL_BACK`、grassのみ両面表示を保つ。
- Groundの頂点順をclockwise front faceへ修正し、rock/stonework triangleを反転。rock/stonework normal生成も`generate_normals(false)`へ揃えた。verifierはGodot規約のclockwise幾何normal `(c-a).cross(b-a)`、外向き期待値、stored normalと実material modeを確認する。collision、Navigation、world layoutは変えていない。GUIでmeshが欠けていたと確認した、という意味ではない。
- 実装・package export commitは`530f006a97011a9b0c4cc058861a972132c38110`。ドキュメント更新はpackage export後の別commit。

### 自動受入

| 検証 | 結果 |
| --- | --- |
| `& .\scripts\verify-phase8ib.ps1` | 修正前の実scene mode `2/0/2/2`で失敗を再現。修正後PASS、mode `0/0/0/2`。clockwise winding/stored normals、18 static body/Nav sourceの既存設定、forest detail/zone/lightingを確認。counts: grass 373、pebbles 174、visual nodes 115、unique meshes 16、materials 29、MultiMesh 2。 |
| 8I-A/B/C、8G/H、HUD/pause/save/field/roster/boss/camp/progression/balance/Godotの15 verifier | すべてPASS。main scene、selection/LOS/Nav、UI/privacy/input、pause/save復旧、roster/camp/boss/progression、GDExtension loadを確認。 |
| `cargo fmt --all -- --check`; `cargo test --workspace -- --quiet` | PASS。26 test targets、260 passed、0 failed。 |
| 既存CLI regression | PASS。`--internal`, `--combat`, `--combat --internal`, `--combat-report`, `--autonomous-combat`, `--field-scenario`, `--hunting-scenario`, `--boss-scenario`, `--progression-scenario`, `--save-scenario`, `--balance-scenario`の11 mode。 |
| `& .\scripts\build-godot.ps1`; `& .\scripts\verify-godot.ps1` | PASS。Visual Studio 2022 Community `VsDevCmd.bat -arch=x64 -host_arch=x64`からRelease GDExtensionをbuild/copyし、Godot 4.7.2でload/API projectionを確認。 |
| `& .\scripts\export-windows.ps1` | PASS。Godot 4.7.2 StandardのWindows x86_64 Release templateを使ってexport。EXE/GDExtension PE dependenciesを確認し、同梱するMSVC runtimeはVCRUNTIME140.dll。 |
| 展開ZIP headless smoke | PASS、exit 0。`HealerDuty.exe --headless --quit-after 120`を隔離APPDATAで起動し、GDExtension initializationとexport main sceneを読み込んだ。隔離先にsave/settingsは作成されなかった。package固有save/loadは未実施。 |
| `& .\scripts\verify-boss.ps1` | PASS。Victory/582 ticks、manual physics callback p99 53.343ms/max 126.569ms、sampled tick p99 70.090ms/max 126.569ms、`visual_nodes=0`。1回のheadless値で、render FPSや最適化要否を示さない。 |
| `git diff --check` | PASS。 |

### Windows試遊候補

- Directory: `D:\HealerDuty-MVP-8J-2026-12-06`、48 files、117,415,165 bytes。
- ZIP: `D:\HealerDuty-MVP-8J-2026-12-06.zip`、41,855,824 bytes、SHA-256 `D3B6CF514ACC151D34493602DFB3AAD3C6A522143C60F7AC4B78F4D8720B9DE7`。
- EXE 109,127,680 bytes / SHA-256 `4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668`。PCK 315,596 bytes / SHA-256 `C9A4978E42E40D0422343517C36AC59D10874BC139F01A1ADE3B90B6D53144B7`。GDExtension 7,551,488 bytes / SHA-256 `6B1C4A1A9368680B80A3BD70F89CF2D430986899CD227F3F6124A529A3BAE469`。
- EXEの絶対pathは`D:\HealerDuty-MVP-8J-2026-12-06\HealerDuty.exe`。操作説明、manifest/checksum、HealerDuty/Godot/Rust license noticesを同梱した。旧8C/D package directory/ZIPは上書きしていない。GitHub release/tagなし。

Windows GUI、OS mouse、通常rendererの実画面capture、描画FPS、実聴、package GUI save/load/restartは`NOT_RUN`。repoに既存の通常viewport capture手段は見つからなかった。headless outputは人手受入の代替ではない。操作説明と手動checklistは[README](../../README.md)およびpackageの`HOW_TO_PLAY.txt`に記録した。8Jの確定修正/配布契約は[Phase 8J design](../design/phase8j-windows-playtest-package.md)を参照する。

## Phase 8K 試遊後UI改善

8J試遊の画面指摘を受け、育成一覧、頭上表示、上部skill/右party panelの余白を調整する。設計契約は[Phase 8K UI refinement](../design/phase8k-playtest-ui-refinement.md)。

### 実装

- 育成/スキルbuttonとpause menuから中央85%暗色modalを開く。初期表示はskill tree、既存能力配分/所持品・装備/shopはtabで維持する。通常fieldから開くとpauseし、閉じるとresume。pause階層から開いた場合はpause menuへ戻す。
- `player_skill_tree()`全24 nodeのID/branch/前提/Job Lv/cost/利用可否を使い、branchとDAG depthによる決定配置、前提edge、skill SVGと感知iconを表示する。利用可能nodeカードのclickだけでcore取得要求を送り、二重clickをまとめる。条件と効果の詳細は既存projection/presentationに限定。
- 自己/party/選択enemyの頭上はalpha0背景と細いtier別HP/MP bar。数値や感知/生命状態の文字列はbarから除き、名前を足元に固定pixel Label（14px以上、2px dark outline）で表示。RoleLabel3Dは隠す。選択優先、画面外/遮蔽/HUD reserved rect/重複時のclearとマウス透過を維持。
- 上部skillは5/11/14 slotに応じた中央実寸とし、左右HUDに収まらない場合だけwrap。cast/GCD/recoveryは短いstatus rowへまとめ、長い感知表示は除いた。右partyは3行へ高さ追従する。
- save v1、core/perception境界、習得条件、既存入力、8J配布物に変更なし。

### 自動受入

| 検証 | 結果 |
| --- | --- |
| `& .\scripts\verify-phase8k.ps1` | PASS。1024x640/1280x720/1920x1080、初期5/途中11/全14 skill、24 node/前提edge、取得可否・hover・既存tab・pause/Escape、上部/party寸法、head overlay/名前・tier privacyを実main sceneで確認。1024x640ではtreeの縦scroll 718px、modal boundsは各viewportの82〜88%。 |
| HUD/8G/8H/8I-A/B/C/pause/progression/save/field/roster/boss/camp/balance verifier | PASS。新layoutへ期待値を更新し、既存projection/privacy/選択/入力/save復旧/通常成長・買物/戦闘の検査を維持。 |
| `cargo fmt --all -- --check`; `cargo test --workspace --quiet` | PASS。Rust source変更なし。260 passed、0 failed。 |
| `& .\scripts\verify-godot.ps1` | PASS。既存Release GDExtension load/API projectionを確認。Rust/GDExtension sourceに変更なしのため再buildなし。 |
| `git diff --check` | PASS。 |

レビュー修正後に通常rendererのcaptureを3枚保持した。出力先は`D:\HealerDuty-MVP-8K-2026-12-07-Captures`で、startup/modal/撮影用dense-partyを各1280x720で記録した。dense-partyは撮影用actor配置であり通常プレイの発生状況を示さない。GUI対話受入とは区別する。

頭上配置レビュー修正ではbarをactor anchorより上、nameをfoot anchorと同じ高さまたは下へ制約し、viewport端で反対側へ反転しないようにした。空きがない低優先controlは非表示にする。選択/self優先・遮蔽・reserved rect・15px nameを維持し、8K verifierで3 viewport/密集/端の配置を確認した。

### 8K review closeout / Windows試遊候補

- 修正commit `8e3f0153db831d348bf64dccfb8ce183fc4eede4`をfeatureからmainへfast-forward統合・pushした。package export source SHAも同じ。レビューcloseout後の文書commitは別途記録する。
- `verify-phase8k.ps1`と関連15 verifierはすべてPASS。Rust/GDExtension sourceは変更なし。既存のRust format/workspace 260 tests証跡を維持した。
- 8I-Aとprogression verifierの標準実行後に各1回、終了コード0で`2 ObjectDB instances were leaked at exit`警告が出た。8I-Aのverbose実行では同警告が再現しなかった。原因は未特定、ゲームruntime leakとは断定しない。
- directory `D:\HealerDuty-MVP-8K-2026-12-07`: 48 files / 117,453,556 bytes。EXE `D:\HealerDuty-MVP-8K-2026-12-07\HealerDuty.exe`。ZIP: 41,890,709 bytes / SHA-256 `3BC81310A262828D13CB1B55B85B0248A6EDC81090B63FFF7754EC300889AE05`。
- EXE SHA-256 `4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668`; PCK SHA-256 `9808B765D98A4DD514AA9FCF81636C85B7E187D97F0603479837718FEC325566`; GDExtension SHA-256 `6B1C4A1A9368680B80A3BD70F89CF2D430986899CD227F3F6124A529A3BAE469`。ZIP展開後の47 checksum entriesはすべて一致し、展開EXEの隔離APPDATA headless smokeはexit 0。isolated側にlogのみを作り、save/settingsは生成しなかった。
- HOW_TO_PLAY/BUILD_INFO/MANIFEST/SHA256SUMS/license noticesを含めた。既存8J ZIP SHA-256 `D3B6CF514ACC151D34493602DFB3AAD3C6A522143C60F7AC4B78F4D8720B9DE7`と一致し、8J配布物は変更していない。新captureは上記専用folder内にあり、package payloadに含めていない。
- Windows GUI/OS mouse/実描画FPS/対話的save-load・restart/実聴は`NOT_RUN`。通常renderer captureはstartup/modalと撮影用dense partyで確認したが、人手操作受入とは別。
- 通常user save/settingsは変更していない。GitHub release/tagは作成せず、Phase 9/10へ進まない。

## Phase 8L 8K試遊後の追加UI改善

### 実装

- main/origin/main `15de4a72bf03ebe5460f2542a18785fc03ff3603`をbaseに`codex/phase8l-combat-feedback-ui`で作業した。限定レビューで同tick致死hit/despawnの競合がないことを確認し、verifier/docsだけを追加修正した。featureをmainへfast-forward統合し、配布source SHAは`e5ed349eef83a0633349359e206eafaf62e7a9af`。8J/8K配布物、通常user save/settings、save v1、Rust/GDExtension、Phase 9/10は変更していない。
- `WorldOverlayLayer`の自己/仲間/選択敵HP/MP barをHeadAnchor画面投影から固定8px上へ配置する。他actor/bar/name/HUDとの重なりで移動/非表示にせず、viewport端で反対側へ回り込ませない。既存behind/画面外/地形遮蔽/感知tier/選択敵境界は維持し、選択対象は描画順だけを優先する。foot nameは8Kの配置/サイズと重複回避を維持する。
- pause menu最上段に全幅の「ゲームに戻る」buttonを追加し、既存signalから通常のresume経路へ接続した。空間同期中はbuttonをdisabledにし、`game_demo._resume_game()`にも同期pending時の解除防止を置く。pause subpage/Esc/save-load/newgame経路は維持する。
- 既存`PerceivedCombatEvent`のtarget IDと許可済み実効`amount`から、回復/蘇生を緑`+量`、damageを赤`−量`、盾吸収を既存の水色表現で画面座標表示する。overheal/request量/HP差分/感知外の値を使わず、amountなし/0は非表示。1秒/約36pxの独立labelを最大128枠で再利用し、同額eventを合算/上書き/queueしない。枯渇数を記録し既存表示を残す。pause/同期中の時間停止、KO最終位置の保持、その他actor消失と既存load/newgame/rescue/reset/tier-lower clearを実装した。Rust側に必要な投影情報が既にあったためRust/API変更はない。
- 既存8G verifierには重複barの移動/抑制を必須とする旧期待があったため、8L契約に合わせて固定位置/同位置表示/選択描画順を検査するよう更新した。最初の一括回帰では旧期待のまま1件失敗し、更新後の再実行はPASS。

### 自動受入

| 検証 | 結果 |
| --- | --- |
| `& .\scripts\verify-phase8l.ps1` | PASS。1024x640/1280x720/1920x1080の固定bar、選択/カメラ/zoom/遮蔽、選択敵、pause buttonの寸法と合成click/Esc/subpage/sync guard、自己/仲間/敵のeffective heal/damage、蘇生/DoT/HoT、非公開/0/overheal、同額3 eventの独立表示、上昇/alpha/約1秒寿命、pause/sync freeze、遮蔽/KO位置/通常despawn clear、128枠とexhaustion、全clearを確認。 |
| `& .\scripts\verify-phase8k.ps1`, `verify-phase8g.ps1` | PASS。3 viewport固定pixel配置、bar overlap時も不移動/非抑制、端でclip、選択draw priority、behind/offscreen/遮蔽、名前の8K契約を確認。8G verifierは固定bar契約へ更新後に再実行。 |
| `& .\scripts\verify-phase8h.ps1`, `verify-hud.ps1`, `verify-pause.ps1` | PASS。tab/log/message、入力/選択、既存HUD/skill、pauseのworld停止/階層/設定/同期制約を確認。HUD verifierの従来Label3D参照はpool labelへ更新。 |
| `& .\scripts\verify-phase8ia.ps1`, `verify-phase8ib.ps1`, `verify-phase8ic.ps1`, `verify-progression.ps1`, `verify-save.ps1` | PASS。actor/環境/演出、成長とsave v1回帰を確認。Progression verifierの終了時に既知の`2 ObjectDB instances were leaked`警告が今回1回出た。原因調査は行っておらず、runtime leakとは断定しない。 |
| `& .\scripts\verify-field.ps1`, `verify-field-roster.ps1`, `verify-boss.ps1`, `verify-camp-recovery.ps1`, `verify-balance.ps1` | PASS。通常field/roster、実core戦闘の致死hitで有効damage数値がKOと同じtickに生成されactor bodyが残ること、40 corpse tick後の退場、boss/camp/balance回帰を確認。限定レビュー確認の詳細は[8L設計記録](../design/phase8l-combat-feedback-ui.md)を参照。 |
| `& .\scripts\verify-godot.ps1` | PASS。既存Release GDExtension load/API projectionを確認。Rust/GDExtension source変更がないため再buildなし。 |
| `cargo fmt --all -- --check`, `cargo test --workspace --quiet`, Release build | NOT_RUN。Rust sourceは変更していない。過去のworkspace 260 tests/build証跡は今回の8L検証に数えない。 |
| `git diff --check` | PASS。stage後の`git diff --cached --check`も実施してからcommitする。 |

### 手動確認・配布

Godot 4.7.2 Standard/OpenGL Compatibilityで通常rendererの1280x720 captureを取得した。密集barは撮影用にpartyを近接配置し、pause画像は`_pause_game()`経由。combat-number画像は既存`_show_combat_event_visual`を使った表示専用verifier fixtureで、実戦の証明ではない。通常renderer表示をheadless受入や人手操作と混同しない。

8L packageは`D:\HealerDuty-MVP-8L-2026-12-08`（48 files、117,460,544 bytes）、ZIPは`D:\HealerDuty-MVP-8L-2026-12-08.zip`（41,897,497 bytes、SHA-256 `97671F25E8DB63117743D09FB32D595E3066F7FF8B4445B49855B833A9532E71`）。export source SHAは`e5ed349eef83a0633349359e206eafaf62e7a9af`。EXE/PCK/GDExtension/VCRUNTIMEのサイズ・SHA、47 checksum照合、隔離APPDATA smokeは[8L設計・closeout](../design/phase8l-combat-feedback-ui.md)に記録した。8J ZIP SHA `D3B6CF514ACC151D34493602DFB3AAD3C6A522143C60F7AC4B78F4D8720B9DE7`と8K ZIP SHA `3BC81310A262828D13CB1B55B85B0248A6EDC81090B63FFF7754EC300889AE05`は既存記録と一致した。全captureはpackage payload外。

Windows GUI/OS mouse/実描画FPS/実聴/配布版GUI save-load-restartは`NOT_RUN`。既存8J/8K packageと通常user save/settingsを変更せず、GitHub release/tagは作成していない。Phase 9/10は開始していない。確定仕様と実装判断は[Phase 8L設計契約](../design/phase8l-combat-feedback-ui.md)に記録する。

### #196再open hotfix・試遊candidate closeout（2026-12-08）

- 試遊版で攻撃/回復数値が表示されない報告を受け、fresh untrained normal fieldでwolf damage eventがcombat logへ届く一方、actor map/occlusionはvisibleでfloating number poolが空という事前修正再現を行った。原因は初期/Basic時に既存`PerceivedCombatEvent.amount`が`can_observe_hp`で省かれ、UIに数値が届かなかったこと。
- `effective_hp_amount`をDamage/Heal/Revivedへ追加し、実適用HP量のみを表示経路へ渡す。旧`amount`、overheal、現在HP/最大HP/割合、MPと他tier境界は維持。戦闘/要求/診断規則を変更せず、既存単一event投影と固定bar上の独立1秒floatを使う。
- `verify_phase8l_live_combat_numbers.gd`は初期untrained ordinary fieldでwolf→tank実damage、tankへの通常quick-heal、player magic-bolt→enemy damageを検査。通常renderer capture3枚で各実core eventの表示を目視確認。captureは`%TEMP%\HealerDuty-Phase8L-Live-Combat-Numbers`、package外。
- core projection testはself/ally/enemyとUntrained/LifeSense/Precise、Damage/Heal/Revived/HoT/DoT/KO/overkill/overheal/同額複数event/既存amount・HP投影を確認。GDExtension projectionは新fieldを検査。
- `cargo fmt --all -- --check` PASS、`cargo test --workspace -- --quiet` PASS（263 passed/0 failed）、VS 2022 x64 Release GDExtension build/copy PASS、`verify-godot.ps1` PASS。`verify-phase8l-live-combat-numbers.ps1`と通常`verify-phase8l.ps1`もRelease DLLでPASS。
- `verify-phase8k`, `verify-phase8g`, `verify-phase8h`, `verify-phase8ia`, `verify-phase8ib`, `verify-phase8ic`, `verify-hud`, `verify-pause`, `verify-field`, `verify-field-roster`, `verify-progression`, `verify-save`, `verify-camp-recovery`, `verify-boss`, `verify-balance`もPASS。計18 Godot verifier。CLI/core unit regressionはworkspace testsに含み、balance verifierも通常成長/guardian/replayでPASS。隔離`APPDATA`を初期化した最初の8I-C実行はlegacy-settings parent directory不足で失敗したが、Godot project user-data path `HealerDuty (仮称)\HealerDuty`を用意した2回の再実行はPASS。製品コード変更はしていない。
- `cargo fmt --all -- --check`, workspace 263 tests, VS 2022 x64 Release GDExtension build, `verify-godot`と18 Godot verifierはPASS。`git diff --check`/staged checkもPASS。
- review承認後feature `codex/phase8l-combat-number-hotfix`をmainへfast-forward・pushした。main/source SHA `615ed358f086cdda29df2d1d75b1a4a923beb644`。package path `D:\HealerDuty-MVP-8L-Hotfix-2026-12-08`、48 files / 117,460,803 bytes。ZIP 41,898,160 bytes / SHA-256 `C2E715D9A6C597EC1B858C8E79813083682A2685AC3712D17C2FBD2FAE1F7244`。
- package EXE/PCK/DLL/VCRUNTIME SHAは設計書に記録。GDExtension DLL SHA `E900CA12E1358DDA75FDA76EEA917E6D6F069D63EA6B99FD1AEA77015AE407FF`はhotfix VS release buildと一致し、旧8L DLLとは異なる。展開checksum47件、隔離APPDATA headless smoke exit 0、隔離save/settings作成なし。旧8L ZIP SHA `97671F25E8DB63117743D09FB32D595E3066F7FF8B4445B49855B833A9532E71`は変更なく一致した。
- 実core renderer capture3枚はpackage外の`D:\HealerDuty-MVP-8L-Hotfix-2026-12-08-Captures`へコピーした。対話GUI/OS mouse/render FPS/実聴/package GUI save-load-restartは`NOT_RUN`。配布candidateは正式releaseではない。既存save/settings、8J/8K/旧8L package、GitHub release/tagは変更せず、Phase 9/10は開始しない。

## Phase 8M 移動応答性改善（TaskHub #48）

8L試遊の「反応が鈍い・移動自体が遅い」という報告に対し、通常fieldでplayer/NPC速度、明示命令からNav target反映まで、camera follow、physics callback時間を変更前後比較した。詳細な計測条件/run値と設計判断は[8M設計・測定記録](../design/phase8m-movement-responsiveness.md)。

### 実装

- 作業branchは`codex/phase8m-movement-responsiveness`。baseは8L hotfix配布記録後のclean main `d316762c1ef9f0261ce3ad365c28f6e4613bd0a8`。このcloseout時点ではfeature branchでレビュー待ちとし、mainへ統合しない。
- player水平速度を4.5から試遊値6.0m/sへ、非戦闘party Navを5.5から7.0m/sへ変更。active combat中はparty Nav 5.5m/sとcombat Nav更新cadence 0.8m/12 physics framesを維持。通常非戦闘followは0.4m/5 physics framesへ短縮。敵速度、core AI 20Hz、physics 60Hz、combat規則は変更しない。
- 受理された新party order、movement kind、target EntityId、reposition/evade目的地の切替では次physics updateにNav targetを更新する。同じorder/actionの再送で毎frame再計算しない。明示保存済みcamera rateは保持しつつ新規defaultを5から10へ変更。
- 最初の一括回帰でtraining fixtureのenemy sweep castがtick325開始・342移動中断となる問題を再現。訓練敵もparty factory経由で通常非戦闘7.0m/sが漏れていたため、敵fixtureだけ従来5.5m/sへ戻しverifierに固定。修正後field回帰はPASSし、通常monster/core戦闘値は変えていない。

### 前後比較と自動受入

| 同一通常field計測 | baseline | 8M後 |
| --- | ---: | ---: |
| player実水平速度 | 4.500m/s | 6.000m/s |
| 4m移動 | 0.900秒（baselineは速度からの60Hz換算、独立計時なし） | 0.667秒（実測） |
| 非戦闘party Nav / 実測追従速度 | 5.500m/s | 7.000m/s |
| follow gap max/end | 1.983m / not measured | 1.983m / 1.000m |
| camera target gap max、follow rate 5 | 0.857m @ 4.5m/s | 1.143m @ 6.0m/s |
| physics callback p50/p95/p99 run中央値 | 1.178 / 9.396 / 12.090ms | 0.985 / 8.554 / 10.330ms |

rate10のcamera target gap maxは6.0m/s同条件で0.551m。通常followのpath updateは12/60 frames（約83ms）、Gather切替はgoal差0.2mでも次physics frameに反映し、同じGather再送はNav update countが2→2のまま。movement kind/target ID/0.1mのgoal変更時も実Nav targetを次の呼出で更新し、同じgoalを再送した場合はpath updateを増やさない。rate5の既存保存値はverifierで保持を確認した。callback pctsは短いheadless sampleの観測値で、改善の原因を限定しない。別の一回に117.870ms max spikeがあったが再現せず、local CPU原因は未特定。

`verify-phase8m-movement.ps1`、`verify-field.ps1`（訓練敵5.5m/s fix後再実行）、`verify-boss.ps1`（active combat party speed 5.5m/s追加確認、Victory/574 ticks）、`verify-godot.ps1`、`verify-field-roster.ps1`（despawn時のNav/action cache clear）、`verify-hud.ps1`、`verify-pause.ps1`、`verify-progression.ps1`、`verify-save.ps1`、`verify-camp-recovery.ps1`、`verify-balance.ps1`、8G/H/I-A/I-B/I-C/8K/8L/8L live combat number verifierはPASS。8M verifierではorder/kind/target/0.1m destinationの即時Nav更新と、同じorder/destinationの再送抑制を確認した。各testは隔離APPDATAで実行し、通常user save/settingsは触っていない。Rust/GDExtension source変更なしのためcargo format/test/Release buildは不要。`git diff --check`の結果と最終branch SHAはreview closeoutへ記録する。

Windows GUI、OS keyboard/mouse、人間の指示反応、通常renderer FPS/frametimeは`NOT_RUN`。InputMap合成入力とheadless callback時間を実機体感・描画性能として扱わない。8Mではpackage/exportを作成せず、8J/K/L配布物を変更していない。通常user settings/saveも変更せず、Phase 9/10を開始しない。

### 8M Windows試遊候補 closeout（2026-12-08）

- ChatGPT review承認後、featureをmainへfast-forwardし通常pushした。export対象のsource main SHAは 9ef8590e678ae01c894747e8ca0b489183347266。Phase 8M以降の配布記録commitは文書のみ。
- Godot 4.7.2 Standard Windows x86_64 Release templateで scripts/export-windows.ps1 を実行しPASS。8MはGDScript/文書/verifierのみでRust/GDExtensionに変更なし。8L hotfixのVS 2022 x64 Release GDExtension DLLを再利用し、SHA-256 E900CA12E1358DDA75FDA76EEA917E6D6F069D63EA6B99FD1AEA77015AE407FFを維持した。直前hotfixでのworkspace 263 testsとRelease build PASSを引き継ぎ、8Mでcargo再実行はしていない。
- candidate directory D:\HealerDuty-MVP-8M-2026-12-08、EXE D:\HealerDuty-MVP-8M-2026-12-08\HealerDuty.exe、ZIP D:\HealerDuty-MVP-8M-2026-12-08.zip。48 files / 117,465,270 bytes。ZIPは41,901,303 bytes / SHA-256 B62F02E8D78994D399EAC67C863B27CF28CA63E6B059087707EBAAF65B6F82D6。
- Export source SHAは9ef8590e678ae01c894747e8ca0b489183347266。EXEは109,127,680 bytes / SHA-256 4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668。PCKは362,620 bytes / SHA-256 AAE28A159825C875B167F13F2F7AF0242870CD4183977332F68CA7AD73513C4B。GDExtension DLLは7,551,488 bytes / SHA-256 E900CA12E1358DDA75FDA76EEA917E6D6F069D63EA6B99FD1AEA77015AE407FF。VCRUNTIME140.dllは124,544 bytes / SHA-256 D5E4D9A3E835FA679450145D6A7D94E36573A509317111904D9B3712C30D9066。
- BUILD_INFO、MANIFEST、HOW_TO_PLAY、SHA256SUMS、HealerDuty/Godot/Rust license noticesを同梱。ZIP展開後の47 checksum entriesは全件一致。展開版HealerDuty.exe --headless --quit-after 120は隔離APPDATAでexit 0、save/settingsファイルを作成しなかった。
- 旧8J ZIP SHA D3B6CF514ACC151D34493602DFB3AAD3C6A522143C60F7AC4B78F4D8720B9DE7、8K ZIP SHA 3BC81310A262828D13CB1B55B85B0248A6EDC81090B63FFF7754EC300889AE05、8L ZIP SHA 97671F25E8DB63117743D09FB32D595E3066F7FF8B4445B49855B833A9532E71、8L-hotfix ZIP SHA C2E715D9A6C597EC1B858C8E79813083682A2685AC3712D17C2FBD2FAE1F7244を再確認し、すべて一致した。旧package directoriesとZIPは変更していない。
- 対話GUI/OS mouse・keyboard/実描画FPS・frametime/実聴/配布版GUI save-load-restartはNOT_RUN。通常save/settingsは変更せず、release/tagは作成していない。8Mの暫定速度/追従設定を実試遊で確認する段階としてcloseoutする。Phase 9/10は開始しない。

## Phase 8N — 外部Luaルーチン・NPC人格/記憶基盤

2026-12-10: 8Mの移動調整はユーザー試遊で受入。8N-Aは限定review修正後main `c6c154e64e12ab58e7b1e3d384be4959c83ed154`へ統合済み。8N-Bは限定review修正を含む`e1d5bd9f84f381eb5c8f808cb76b84b452ce7ac3`、8N-Cは限定修正を含む`d0e33cd703988c82a1628e192731417971d36cb0`、8N-Dは限定修正を含む`ead6c29cffb0bde47634c83d8941afe841e407ff`、8N-Eは`7b9d209044d0e36b3b934bf4f2f5ccc0f3385d57`、8N-Fは`176bf2b039b6419b0bae5056f2b2e05d8cf03aec`でmainへ統合済み。F reviewで受入。回復閾値の4tick確認周期による最大150ms遅延は許容値として記録し、E guardian短時間比較のtailはHで区間分解する。D verifierのObjectDB 4件warning/exit 0はHで再現性を確認し、実game leakとは断定しない。8N-Gはfeature branchで実装・自動受入済み、ChatGPT review待ち。8N-Hは未着手。

### 8N-A 実装契約と接続

- `crates/game-core/src/routine.rs`に`RoutineProvider`、`BuiltinRoutineProvider`、`BehaviorContext`/`BehaviorDecision`、`GrowthContext`/`GrowthDecision`、`PartyContext`/`PartyDecision`、opaque `RoutineCandidateId`を追加。既存の公開tick APIはbuiltin providerを用い、`Simulation::advance_autonomous_combat_tick_with_provider`からproviderを差し替えて同じcore tick経路を呼べる。providerはSimulation clone/serde/save対象にしない。
- Behavior DTOはactor別PerceptionView、self CombatStatus、合法skill metadata、active session、現在tickのspatial candidates、actorが認識済みのshape-only telegraph/反応遅延を使う。未queryとquery済み空配列を区別。candidate IDはdomain/actor/target/tick/indexに束縛し、coreは同じadapter snapshotから到達可能候補を再解決する。不正target/skill/cast/candidateは既存CombatRequest validationまたは`RoutineTickResult.failures()`へ分類し、直接状態変更しない。provider error/不正decisionは種類を記録してbuiltinへfallbackする。
- `BuiltinRoutineProvider`は既存`decide_npc_action`を入力参照で呼び、既存AI規則・actor役割/EntityId順・判断cadence・query plannerを維持する。party providerはcore FSMがSearchを許可したtickの合法・LOS/NAV検査済候補から対象を選ぶ。近傍未投影敵数などcore内部の集計はPartyContextに出さない。明示Wait/Rest/Retreat、KO/recover/return/grace/leash、自然aggro/session開始/報酬はcore正本を維持し、外部party FSMの適用は8N-Fへ延期。
- Growthは既存progression record/player tree、ポイント/前提/JobLv/上限を投影し、既存`allocate_base_stat`/`learn_node`条件と同じcore record cloneで提案の合法性のみを確認する。Simulation本体は変更しない。NPC skill treeなしの状態とskill point保持を維持。
- 8Lの`effective_hp_amount`/感知契約、save schema v1、settings、8M速度/経路、通常手動/自律狩りを変更していない。Lua/mlua、filesystem/manager、player automation、NPC auto-growth、save migration、配布は対象外。

### 8N-A 検証

- 新規`phase8na_routine_contract.rs` 19 tests: injected legal actor-bound request、non-session target rejection、all HP/MP perception tiers、recognized telegraph reaction delay、unqueried vs queried-empty spatial candidates、stale candidate token、KO callback skip、explicit Party Wait priority、Growth advisory/no mutation/invalid point、provider errorと通常rejection分類を検証。
- 同一入力のlegacy/injected builtin比較: 初回tick/action一致、combat終了までのaction/movement/tick/report一致、autonomous huntingのspace query/LOS/candidate/action/state/position/session Victory/報酬recipient/progression一致を検証。狩りfixtureは通常field spawn/CombatRequest/reward経路を用い、diagnostic HP変更なし。role/EntityId callback順も確認。
- `cargo fmt --all -- --check`, `cargo test --workspace -- --quiet` 282 passed/0 failed, `cargo check --workspace`, `cargo clippy --workspace --all-targets` warning 0, VS2022 x64 Release GDExtension build/copy PASS。CLI 11 modes PASS。
- Release DLLでGodot verifier 19/19 PASS: verify-godot/field/hud/field-roster/boss/progression/save/balance/camp-recovery/pause/phase8g/phase8h/phase8ia/phase8ib/phase8ic/phase8k/phase8l/8l-live-combat-numbers/8m-movement。field/HUD/save/roster/boss/camp/progression/balanceおよび8G/H/IA/B/C/K/L/M既存契約を維持。
- 現コードのboss headless 574 tick 2runはcallback p50/p95/p99/maxが1.105/23.482/42.498/91.823msと1.139/23.460/43.446/120.083ms、候補118,800件・query pair 7,350・candidate LOS ray 152,368件で同数。既存main scene verifierはbuiltin APIを使う。過去ロードマップには同じscene/sampling条件での8N直前callback baselineがないためp99の単純な前後判定はしていない。Rust parity testは毎tickのquery list/candidate、action/request/result/report/rewardをlegacyと注入builtinで直接比較する。Headless callback時間は実描画FPSではない。
- `git diff --check` PASS。Windows GUI/OS mouse/実描画FPSは`NOT_RUN`。通常save/settings、8M packageは未変更。featureをpush後、ChatGPT review待ちで停止し、main統合/8N-B/配布作成は行わない。

### 8N-A 限定review修正とcloseout

- review指摘に合わせ、外部providerのBehaviorContext skill一覧を通常role skillまたは現monster/boss loadoutのattack/secondaryに限定した。既知だが許可されていないskillは`InvalidDecision`、未知skillと許可skillのMP/CD/GCD/射程等は既存combat validatorへ渡す。boss phase変更後は現在phaseのloadoutだけを次のdecisionへ投影する。
- 現在の`PartyOrder::Attack(live_target)`に対し、味方NPCのhostile skill/focus/Approach/Repositionを指定対象へ束縛し、hostile focusとcombat targetの不一致を拒否する。self/friendly support、別caster由来の認識済み危険へのEvade、敵actorの判断は制限しない。指定対象死亡後は既存fallbackを維持。現NPCに蘇生skillはなく、将来のplayer蘇生は8N-Eの`FriendlyKnockedOut`規則を使う。
- 追加11件の実core regression testを含め、`phase8na_routine_contract.rs` 30 tests、workspace 293 testsがPASS。許可skillのNotEnoughMana通常拒否、通常slimeとguardianのphase 0/1、他hostileへの攻撃/接近拒否、許可攻撃・self support・別caster回避・死亡対象fallbackを確認した。前回の282 tests/19 routine testsの証跡は上記A実装時の結果として保持する。
- `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、VS 2022 x64 Release GDExtension build/copyがPASS。CLI現行12 mode、Godot headless verifier 19/19がPASS。各Godot verifierは個別の隔離APPDATAで実行し、8I-Cの既知fixture parent directoryも隔離先だけに作成。通常save/settingsは変更していない。
- Windows GUI/OS mouse/実描画FPSは今回も`NOT_RUN`。headless結果は実画面/実機操作の受入を示さない。

### 8N-B Lua runtime・manager

- 8N-A限定review修正commitを含むmain `c6c154e64e12ab58e7b1e3d384be4959c83ed154`から`codex/phase8nb-lua-runtime-manager`を作成した。8N-Bはこのfeature上で実装し、限定review修正を反映してからmainへ統合する。package/export、通常save/settings・8M配布物の変更は行っていない。
- `healer-duty-routines`をworkspaceへ追加し、mlua 0.12.3 Lua 5.4 vendored backendを`Cargo.lock`固定。manifest schema/API v1、明示rootとdefault-root helper、UTF-8日本語の相対path、root外/絶対/親参照/ADS/symlink/reparse拒否、依存moduleの決定的compile、source/active SHA-256 revision、atomic activation/failed reload rollbackを実装した。CLI `--routines-validate <root>`とGDExtension `HealerRoutineManager`から明示操作できる。
- actor別のBehavior/Growth/Party provider instanceを既存8N-A DTOへ接続した。実Lua behavior/party/growthが通常core tick/evaluate経路を通る統合fixtureを用意し、未割当時のbuiltin維持、growth advisory、partyの候補選択/Waitまでを確認した。通常main sceneのAI移行・個体/種族routing・player自動化・自動育成・party FSM移行は対象外のまま。
- Luaは基本関数と限定math/string/table/utf8 allowlistに限定し、OS/FS/process/time/random/任意module/pcall等を公開しない。string methodも同じallowlist/wrapperを使い、`pairs`は最大1024要素、string key総量64KiBまでの決定的順序にした。1 call 50,000命令、Behavior+Party合算200,000命令/tick、Growth 50,000命令/評価、Lua VM 4MiB、最大24 instance、actor/kindごとの16KiB/depth8 state、3回連続runtime/decode/budget異常で隔離・builtin fallback、明示reloadで解除を実装した。100命令hookのため上限超過は最大100命令分。decode/size検証後の合法core拒否ではstateをcommitし、runtime異常と区別する。C libraryの大きな処理も引数/出力上限を設けた。
- workspace `cargo test --workspace -- --quiet`: **323 passed / 0 failed**（8N-B review fixes後）。内訳として8N-A contract 30、8N-B manager 7、Lua provider 21、provider perf 1を含む。`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`git diff --check`もPASS。
- CLI既存12 modeをRelease binaryで再実行し12/12 PASS。`--routines-validate`では日本語root/relative filename/common moduleのvalid fixtureがexit 0、unsupported API versionがexit 1で拒否された。VS 2022 x64 Developer環境でRelease GDExtensionをbuild/copyし、Godot 4.7.2で`verify-godot.ps1`と19 verifier（verify-godot/field/hud/field-roster/boss/progression/save/balance/camp-recovery/pause/phase8g/phase8h/phase8ia/phase8ib/phase8ic/phase8k/phase8l/phase8l-live-combat-numbers/phase8m-movement）を19/19 PASS。新しいGDExtension runtime manager classの日本語path検証・activate・reloadも含む。
- 通常fieldとguardian bossのmanual core tickを各120 tick×3 run、builtin/Lua同一fixtureで比較。全Lua runのcallback p95は1ms以内（field 337〜614µs、boss 534〜736µs）。boss Lua run 3のp99は1.155ms、max 1.404ms。field候補32/tick、boss128/tickは両providerで一致。各runのp50/p95/p99/max、decision/call/instruction数とLua peak call時間は[8N設計・測定記録](../design/phase8n-routine-platform.md)に記載。これはheadless Rust callback測定で、描画FPSではない。
- DLLはx64 Releaseでload/build成功し、`dumpbin /DEPENDENTS`でLua側の外部runtime DLLなしを確認（Lua 5.4はvendored static）。依存crateのpackage metadata licenseはMIT。コンパイラは現在利用可能なrustc 1.100.1、workspace floorは1.94。exact 1.94 toolchainでのbuildは`NOT_RUN`。
- Windows GUI/OS mouse/実描画FPS/通常main sceneへのLua割当/8N-B package/exportは`NOT_RUN`または対象外。test fixtureは既存save/settingsや8M packageを使わず、Godot verifierは隔離APPDATAで実行した。Phase 9/10は開始していない。

### 8N-B限定review closeout・main統合

- `string` globalと文字列metatable methodの両入口を同じallowlist/wrapperへ統一し、`dump`等の未許可native methodへの迂回がないことを実Lua fixtureで確認した。`pairs`はboolean、数値昇順、UTF-8 byte順stringの安定順となり、複数fresh VMで反復一致する。`ipairs`は従来のarray orderを保つ。
- instruction hookの100命令granularity、成功decode後のstate commitと合法core refusal、Lua execution/decode failureの区別を設計記録へ明示した。正確なRust 1.94 toolchain testは`NOT_RUN`、現在の1.100.1を利用し環境は変更していない。
- 限定修正commit `e1d5bd9f84f381eb5c8f808cb76b84b452ce7ac3`をmainへfast-forward統合し、local/origin/mainを一致させた。workspace 323 tests、CLI 12 mode、Godot 19 verifier、format/check/clippy、VS 2022 x64 Release GDExtensionはPASS。save/settings/8M packageは変更していない。

### 8N-C 種族別monster行動routine

- 8N-B統合main `e1d5bd9f84f381eb5c8f808cb76b84b452ce7ac3`から`codex/phase8nc-monster-routines`を作成した。外部rootのdefault layoutは`routines/manifest.toml`、`routines/common/monster_combat.lua`、`routines/monsters/<definition_id>/behavior.lua`。route対象は`slime`/`forest_wolf`/`poison_spider`/`forest_caster`/`forest_guardian`で、表示名や一時EntityIdによらずcontent definition IDを使う。
- GDExtension `HealerCore`が通常field非practice tickへ`RoutineManager`を注入し、CLIの`--monster-routines-scenario`も同じcore provider pathを呼ぶ。開発rootはrepo隣の`routines`、export rootはexe隣。起動時に検証・activateし、missing/invalid rootはbuiltin fallbackで通常プレイを継続する。reload失敗時はactive revision保持。practice fixture、NPC/player以外のGrowth/Partyはbuiltin。
- species sourceは共有し、VM/stateはEntityIdごとに分離。Despawn/guardian rechallengeでinstanceをretireし、24 simultaneous actor lifecycleを3 cycle反復してretire後count=0、cap以内を確認した。同一actorのboss phase変更ではinstance stateを保ち、その判断時点のcore loadout/ready/cooldownを投影する。
- 新規Behavior DTOはactor視点PerceptionView/self CombatStatus、現loadout/skill readiness、threat target、公開位置と当tick LOS、認識済telegraph、opaque candidate IDを使う。Luaはskill/action priorityと候補ベースapproach/reposition/evadeを判断し、任意座標/HP/MP/stat/session/threat変更は持たない。通常AI rejection、LOS/range/timing、aggro/social/leash/respawn/boss phase/summon/rewardはcore正本。
- 通常sessionで全target candidateをspecies actorへ渡すとmovement candidate上限96を超えるprovider failureをmain-scene verifierで再現した。projectionを現threat target/認識済telegraph casterに限定して修正。再実行で通常main sceneのnon-practice sessionからLua calls>0、EntityId-local route、Lua action reason `slime:lua_combat_policy`、core event上の実`slime_slam` cast、provider failure 0を確認。verifierはAPPDATA/LOCALAPPDATA隔離で実行。
- `--monster-routines-scenario routines`でslime/wolf/spider/caster/guardianをbuiltin/Lua各3回比較。四種のfield skill request/cast/主要HP結果とguardian phase2・summon2・主要結果が一致、rejection/provider failure 0。route別calls/run、instance peak、candidate rows/positions、callback percentilesは[8N設計・実装記録](../design/phase8n-routine-platform.md)へ記録した。callback値はmanual Rust whole-core headless測定でGodot physics/render FPSではない。physics callback p50/p95/p99/maxの3run比較は`NOT_RUN`。
- `cargo test --workspace -- --quiet`は**334 passed / 0 failed**。内訳は8N-A contract 33、8N-B manager 8、Lua provider tick 28（実標準Slime Luaの到達可能candidate接近、missing/invalid root builtin fallback、24個体を3 respawn cycleで作成/retire）、provider perf 1を含む。`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`はPASS。VS 2022 x64 Developer環境でRelease CLI buildとGDExtension build/copyは直前C実装時にPASSし、review修正はLua/GDScript/test/docsのみ。
- 修正前の通常Slime Luaで`math.huge`を比較初期値に使い、B sandboxのmath allowlistに存在しないため到達可能candidateが入る実行分岐で`ProviderError`になることを再現した。math libraryは変更せず、nil-safeなbest-candidate選択へ限定修正した。Release CLI 13/13 PASSでは5 routeすべて3runでrequest/cast/主要結果一致、rejection/provider failure 0。
- 新しいmain-scene区間は通常fieldのパーティーをSlimeから7.5m離し、実Nav/LOS adapterが返した到達可能candidateとLua由来のapproach destinationをassertする。後段で近接し実`slime_slam`を確認。今回出力: `reachable_candidate=true`, destination `(-26.0, 0.2, -18.4)`, calls_delta 6, provider_failures空, last_diagnostic空, ordinary_monsters 8。既定ルーチンでprovider failure/manager diagnosticがないことを検証する。
- 修正後に`verify-phase8nc-routines.ps1`と全Godot suite（verify-godot.ps1と既存18、新C verifier）を同じRelease GDExtensionで20/20 PASS。Windows GUI/OS mouse/実描画FPSは`NOT_RUN`。既存通常save/settingsと8M packageは変更していない。
- C限定修正・回帰・文書を含むmain統合SHAは`d0e33cd703988c82a1628e192731417971d36cb0`。C当時のworkspace 334 tests、CLI 13/13、Godot 20 verifierはPASS。
- C closeout時点では通常save/settings、save schema v1、8M配布物、戦闘規則、8M速度/命令頻度を変更していない。

### 8N-D NPC個体別routine・campaign identity

8N-DはC main `d0e33cd703988c82a1628e192731417971d36cb0`から`codex/phase8nd-npc-individual-routines`を作成し、限定review修正後main `ead6c29cffb0bde47634c83d8941afe841e407ff`へ統合済み。以下はD実装・closeout記録。

- save envelopeをschema v2へ進め、32桁小文字hexのCampaignIdを保持。schema v1は読める。v1の元bytes SHA-256先頭16 bytesで決定IDを作るため同じ未移行saveを繰り返し読んでもIDは安定し、read時の自動書換えはない。次回明示saveでv2へ移行する。異なるv1 bytesは異なるID、同じbytesの複製は同一campaignを表す。新規gameはGodot hostで独立乱数IDを生成しcoreへ設定する。既存primary/backup atomicityとinvalid-load非破壊を維持。
- `routines/npc_templates/{tank,melee,mage}/`にSOUL.md/MEMORY.md/profile.toml/behavior.lua/growth.luaの初期資料を用意。初回だけ`routines/npcs/<campaign_id>/<character_id>/`へcopyし、既存folder/fileは上書きしない。個体IDは永続CharacterIdとcampaignの組合せで、role/display name/runtime EntityIdに結び付けない。Markdownはruntime解釈しない。growth.luaは型検証だけで、8N-Gまで実行しない。`routines/npcs/`はgitignore。
- GDExtensionが通常field非practice AI tickへ同じRoutineManagerを注入。Tank/Melee/Mage behaviorはLuaで個体別に動き、7軸profile、role loadout、taunt/defense/fade/meditation、PartyOrder Attack、既存telegraph回避を認可済みDTOで判断する。通常skill/CombatRequest/LOS/range/CD/GCD/cast/KO/session/candidate tokenの最終権限はRust core。未割当/不正個体routineは当該actorだけbuiltinへfallbackし、monster 5 routesと同じinstance上限を共有。
- `provider_tick.rs`に、Tank/Melee/Mageのbuiltin比較に加え、8 live hostile targets×13 candidate positionsのmulti-target sessionを追加。各roleの個体Lua routeは候補総数96上限内に絞られ、provider failureなしで正規actionを出すことを確認する。候補対象は有効な明示Attack、tank focus、最近接hostile、認識済みtelegraph casterだけで、session中の全hostile候補を一律Luaへ渡さない。8N-C通常scene回帰でこの上限超過も再検出しない。
- D限定review修正で、同一identityのactive個体routineがcandidate読込/compileに失敗しても旧Lua VM/revision/stateを維持し、diagnosticへcandidate source revisionと旧active revisionを併記する。初回/別identityでactive版がなければ当該NPCだけbuiltin fallback。別個体・monsterのcandidate更新は継続する。growth.luaのcompile/read/path異常はbehaviorのfallback理由にせず、独立diagnosticを記録する。成功reload時の個体state resetは従来どおり。
- `profile.toml`の7軸overrideはDでは未実装。既存core personality profile IDの照合のみを行う。override管理はHで検討し、Dに先行実装しない。
- 通常main-scene verifierはLua call/routeと`taunt`/`melee_strike`、初回個体資料作成、v1 repeated read安定、明示v2 save、invalid load非破壊、staged loadの空間sync failure時tick停止/new game復旧を確認。camp rescue verifierは通常Wolf戦KO→Retreat→救援で個体instance/calls/diagnosticsがclearされ、report/progression/roster維持を確認する。各runnerはisolated APPDATA/LOCALAPPDATA/routine rootを使う。
- 120 tickの同一field fixtureでbuiltin/Luaを各3run測定。`cargo test --release`のRust headless whole-core callback p50/p95/p99/max (µs)は次の通り。各Lua runは143 calls、162,500 instructions、304 candidate positions。これはGodot physics/render値ではない。

| run | Builtin p50/p95/p99/max µs | 個体Lua p50/p95/p99/max µs | Lua peak call µs |
| --- | --- | --- | ---: |
| 1 | 22 / 43 / 60 / 242 | 564 / 2,225 / 3,600 / 3,840 | 884 |
| 2 | 23 / 57 / 70 / 171 | 573 / 2,722 / 3,525 / 3,958 | 1,376 |
| 3 | 30 / 85 / 101 / 121 | 574 / 2,403 / 3,647 / 3,693 | 797 |

- D限定修正後のRust workspaceは342 tests、CLI14経路、x64 Release GDExtension、Godot verifier 21/21、format/check/clippyがPASS。Godot 8N-C verifierはprovider failure/diagnosticなしを再確認。`verify-phase8ia.ps1`と8N-C verifierはそれぞれ終了時に2 ObjectDB instance warningを出したがprocess exitは0だった。既知警告を深追いせず、実game leakとは扱わない。通常save/settings・8M配布物は変更なし。初回のC回帰時にrepo既定rootへ自動生成した試験用template copyは内容照合後に削除し、それ以降は隔離routine rootで検証した。`routines/npcs/`は空の親directoryのみで、campaign/CharacterId別の個体folderは残っていない。
- exact Rust 1.94 toolchain build、Windows GUI/OS mouse、実描画FPSは`NOT_RUN`。使用可能なrustcは1.100.1、宣言floorは1.94。性能比較はRelease `cargo test`のheadless Rust callbackで、Builtin p95は43〜85µs、個体Lua p95は2,225〜2,722µs（3 run）。描画FPSを示さない。
- D限定修正は同一identityのactive behavior/revision/state維持とgrowth資料compile失敗の独立に限定。`profile.toml`の7軸override未実装を記録し、Hで検討する。修正後workspace 342 tests、CLI14経路、Godot 21/21、Release GDExtension、format/check/clippyをPASSし、mainへ統合済み。

### 8N-E player行動slot・手動優先

- EはD closeout main `ead6c29cffb0bde47634c83d8941afe841e407ff`から`codex/phase8ne-player-behavior-slots`を作成。player専用typed context/providerを追加し、通常player CombatRequestをcoreへ戻す。Luaが扱えるskillは習得済みのみ。targetは既存PerceptionView、party/active session、自己/selected targetへ束縛し、KO味方蘇生は同partyの他actorだけ。NPC role偽装、未習得skill、他actor操作、任意座標/速度/状態変更は不可。
- `routines/manifest.toml`に安定slot ID/表示名/behavior pathを追加。初期例は`heal-first`、`attack-support`、`mp-conserve`、`boss-support`の4 slot、manifest上限32。選択とauto実行は別操作で、同時実行は1 slot。runtime stateはactor/slot切替で初期化。
- auto行動は4 core tick周期で、起動/load/new game/rescue/KO/nav sync中にOFF。settingsは選択slot IDだけ保持し、既存settings互換を維持する。手動skill/item/cancel requestは拒否時も同tickのauto combatより優先。Luaはcast cancelを要求できず、手動X cancelとauto castの中断は通常経路を使う。auto toggleで進行中castを中断しない。
- 自動移動は独立設定で初期OFF。選択中の有効session targetへのfollowだけを許可し、通常NavigationAgent/8M速度を使う。WASD/明示移動で経路をclearし、入力後10tick抑止する。失敗時はautoを停止して手動playを保つ。
- Esc pause内にslot選択、行動/移動toggle、停止、状態/エラー表示を追加し、通常HUDにauto状態を表示する。3 viewport layout、pause tick停止、Escape階層復帰を実sceneで検証。
- `verify-phase8ne-player-routines.ps1`は通常field/practiceなしで、manual rejection優先、手動cast保護/X cancel、Lua由来magic_bolt/basic_heal、公開HP projection、KO蘇生core規則、Nav follow/WASD抑止、runtime failure auto OFF、isolated load/newgame auto OFFを確認した。Rustの`phase8ne_player_routines.rs` 5 testsに加え、蘇生対象限定testも個別PASS。
- 同Godot verifierの最後にactive guardian combatでOFF/ON各24 tick×3runを測定し、functional checks後に保存済みisolated snapshotへloadして戻す。各runのheadless p50/p95/p99/max、provider calls、cast events、候補数は[8N設計記録](../design/phase8n-routine-platform.md)へ記載。Lua ONの2 runにtail spikeが出たが、短いheadless batchからLua費用/renderer FPSへ帰属できないため参考値とし、全体最適化を行わない。
- `cargo test --workspace -- --quiet`: **351 passed / 0 failed**。`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、VS 2022 x64 Release GDExtension build/copy、Release CLI build、`git diff --check` PASS。CLIは従来11 mode、routine validate/monster scenario、save scenario内のnew-process read-save smokeを含む14 entry path PASS。manifest validateは9 routines/2 modules。
- 既存21+8N-E Godot verifierは22/22 PASS。8N-C/D/camp用isolated routine rootへ新player sourceを追加コピーし、8I-Aのplayer NavigationAgent期待を既存寸法0.52/1.7と8M player速度6.0の検証へ更新した。8I-A変更は今回の追加NavAgentだけを受け入れ、collision/既存NPC速度の検査は保つ。
- Windows GUI、OS keyboard/mouse、実renderer FPS、exact Rust 1.94 toolchainは`NOT_RUN`。通常user save/settingsと8M packageは変更していない。Eは`7b9d209044d0e36b3b934bf4f2f5ccc0f3385d57`でmainへ統合済み。F feature `codex/phase8nf-party-hunting-routines`は実装・自動受入後にChatGPT review待ち、G/H・package・Phase 9/10は未着手。

### 8N-F party自律狩りルーチン

- E統合main `7b9d209044d0e36b3b934bf4f2f5ccc0f3385d57`から`codex/phase8nf-party-hunting-routines`を作成した。`routines/manifest.toml`に`party.camp_hunting`/`party.mobile_hunting` route、`routines/common/party_hunting.lua`に既定の候補順位・休憩閾値を実装した。Hは従来どおり初期OFFでplayerの8N-E slotと独立する。
- Coreに型付きPartyContext/Decisionを追加し、必要なVictory/Search/RecoveryCheck/Recovery cadenceでproviderを呼ぶ。tank ownerのexact HP/MPと認可済みparty health/personality、decision phase/mode/order/state、coreがLOS/Nav/anchor範囲確認済みのopaque候補ID・距離・同spawn内4m danger countだけを投影する。EntityIdは文字列として扱い精度を保つ。他actor MP/raw threat/任意座標は出さない。
- Luaは既存の方針値を維持する。Camp 12m/MoveWithPlayer 16m、同spawn内4m danger→anchor距離→EntityId候補順位、候補なし20tick再試行、Victory後10tick、entry HP `3500 + 20*caution`bp/MP `3000 + 30*resource_management`bp、exit HP `8500 + 5*caution`bp/MP `8000 + 10*resource_management`bp。CoreがH OFF/明示Wait・Rest・Retreat/KO停止、session start/finish/report/reward、natural aggro/social join、grace/leash、rest amount、候補再検証、invalid request fallbackを維持する。
- Lua外部編集は初期版では明示root内`routines/party/{camp_hunting,mobile_hunting}.lua`を直接変更し`reload_monster_routines()`でreloadする。失敗時active revisionを維持し、H OFF/mode/lifecycleで古いparty instanceを切替・解放する。24 runtime instance/200,000 instructions per tick予算は既存shared limitを使う。
- `cargo run --release -p healer-duty-cli -- --party-routines-scenario routines`: 最終確認で3 run、各Builtin/Lua 120 tickを同じ初期snapshotから再実行。両方のparty calls/rows/candidatesは1/1/1、LOS/Nav candidate positionsは7,880。core callback p50/p95/p99/max msはrun 1 builtin `0.016/0.091/0.111/0.177`、Lua `0.010/0.104/0.150/0.348`; run 2 builtin `0.010/0.091/0.140/0.162`、Lua `0.009/0.078/0.125/0.149`; run 3 builtin `0.005/0.044/0.079/0.098`、Lua `0.004/0.041/0.046/0.132`。LOS/Nav adapter各run builtin/Lua maxは0.061/0.043ms、0.075/0.060ms、0.033/0.026ms。50ms超tickは両provider 0。これはheadless Rust/CLI adapter計測で、Godot physics/render FPSではない。
- `verify-phase8nf-party-routines.ps1`はisolated APPDATA/LOCALAPPDATA/routines rootで通常non-practice `main.tscn`を起動する。既定H OFF、Camp/Mobile route、編集/reloadしたMobile Wait、H OFF/Waitの新規pull停止、共有NPC/monster routeを確認する。通常fieldで選択対象以外の敵だけを離して自然狼合流を防ぎ、actual core/LOS/Nav candidateから開始した通常sessionのVictory→Lua policy→core Recover→再索敵と新sessionを確認する。Recovery経路の明示Restはisolated Lua fileの一時変更で発生させ、standard recovery/search logicへ戻して検査する。最終runはtarget 6で勝利後、Recoverを通りLuaがtarget 14を再選択、F provider failure 0、H OFF後instance unassigned。通常戦闘規則・敵HP・本番配置は変更していない。
- `cargo test --workspace -- --quiet`は**358 passed / 0 failed**。`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`git diff --check`、VS 2022 x64 Release GDExtension build/copy、Release CLI buildはPASS。既存14 CLI entry paths＋`--party-routines-scenario`は15/15 PASS。既存22 Godot verifier＋Fは23/23 PASS。manifest validateは11 routines/3 modules/34,243 source bytes。C/D/Eのroutine fixture scriptはmanifest参照先`party/`も隔離rootへcopyするよう更新した。
- F通常main-scene verifierはtarget 6をLuaで選び、non-practice通常fieldで一体の敵との通常戦闘をVictoryまで進めた。隔離した検証用Camp LuaからRestを一度要求し、core-owned Recover後に標準Recovery/Search方針へ戻してLua target 14の次sessionを開始した。party calls=78、party provider failure=0。敵移動とtest route編集は隔離main-scene verifierの再現用setupで、通常game content/balance/配置には適用しない。8N-D verifierだけでexit 0時に既知の4 ObjectDB exit warningが再現した。8N-F verifierではwarningなし。いずれも実game leakとは断定せず、8N-Hで再現性を確認する。
- 通常save/settings、8M配布物、save schema、8M移動速度・戦闘バランスは変更していない。Windows GUI/OS keyboard/mouse/renderer FPS/exact Rust 1.94 buildは`NOT_RUN`。F feature branchでChatGPT review待ちであり、main統合/package/G/H/Phase 9/10は未実施。
- 8N-Eの24tick×3run Lua ONではp95 10.154〜48.228ms/max51.904msが観測されたがOFF/ONでactor action・候補数が異なり、Luaのみの費用とは言えない。8N-C/D verifier終了時のObjectDB 2/4 instance warningは過去の既知観測で、実game leakと断定しない。8N-H性能受入では同一snapshot/inputの十分な長さの比較、core/LOS/Nav/adapter/UI/Lua projection/runtime各区間、p50/p95/p99/max/50ms超tick数を記録し、可能なら実renderer FPS/frametimeを測る。headless callbackで代用しない。
- Windows GUI/OS keyboard/mouse/renderer FPS、正確なRust 1.94 buildは`NOT_RUN`。Fは`176bf2b039b6419b0bae5056f2b2e05d8cf03aec`でmainへ統合済み。Gはその後`c28bf76d72830b2193a10adc6bdb522a5d5f41fb`でmainへ統合済み。

### 8N-G 育成ルーチン closeout

- F統合main `176bf2b039b6419b0bae5056f2b2e05d8cf03aec`から`codex/phase8ng-growth-routines`を作成した。Gはplayer行動slotと独立するgrowth slot、NPC個体別stat配分、pause内設定、通常field非戦闘境界を実装し、review承認後`c28bf76d72830b2193a10adc6bdb522a5d5f41fb`でmainへ統合済み。
- GrowthDomain別の型付き提案をcoreの既存配分/習得APIで再検証する。player stat/skill autoは独立し初期OFF、slot IDのみをsettingsへ保存する。手動配分/習得は同passのautoを抑止する。load/new game/rescue後にauto OFF。NPCはTank VIT/MND、Melee STR/VIT、Mage INT/MND/VITを既定例とし、NPC用skill tree未定義のためskill pointは保持する。wait/error/同条件はattempt fingerprint、1 tickあたり8要求上限により無制限な再試行を防ぐ。
- `routines/manifest.toml`には15 routine/3 moduleがあり、4 player growth slotを追加した。追加後のroutine総数に合わせ、8N-C main-scene verifierのactive routine countを従来の11から「5 monster + 4 behavior + 4 growth + 2 party = 15」へ更新した。8N-Cの通常field到達可能candidate/Lua接敵/実core skill検査は保持し、修正後に再PASSした。
- `cargo test --workspace -- --quiet`は**364 passed / 0 failed**。同じactor/domain/input fingerprintでGrowth providerを繰返し呼ばず、point/source revision等が変わった場合と別domainでは再試行できるunit testを含む。`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、VS 2022 x64 Release GDExtension build/copy、Release CLI buildはPASS。CLI 15/15 entry pathsもPASS。
- `verify-phase8ng-growth-routines.ps1`は通常main sceneのVictory報酬からのNPC stat配分、手動優先、player stat/skill auto、save/load/new game OFF、3 viewportのpause UIを確認。既存23 verifierと合わせGodot **24/24** PASS。先行wrapper確認でWindows PowerShell 5.1の`WaitForExit()`後ExitCode空値と一部`Start-Process` option非対応が見えたため、該当16 verifierをPowerShell 7で再実行した。8N-C verifierの件数不一致を修正後、8N-C/Dでは終了コード0とともにObjectDB 2/4件warningを観測した。これはverifier終了時の出力で、実ゲームのmemory leakとは断定せず、8N-Hで再現性を確認する。
- Growth schedulerの8要求上限と同条件での再試行抑制はコード/回帰で確認した。G専用の3run timing benchmarkは未実施で、定量的なgrowth負荷比較は`NOT_RUN`として8N-Hの全体区間測定へ引き継いだ。Rust exact 1.94、Windows GUI/OS input/実描画FPSも`NOT_RUN`。通常save/settings、8M配布物は変更していない。

### 8N-H 統合管理・総合受入・Windows試遊候補

8N-HはG統合main `c28bf76d72830b2193a10adc6bdb522a5d5f41fb`から`codex/phase8nh-routine-acceptance-package`を作成した。

- 現在の実装: pause「ルーチン」pageでexe隣routine root/source/active revision、登録route/domain、instance/calls/quarantine/instruction/memory/runtime diagnosticsを表示し、明示reloadを行う。新しいmanifestからselected slotが消えた場合は該当player autoを停止し、元slotが後で戻っても自動再開しない。不正candidateはactive revisionを維持し、Simulation/session/cast/reportをresetしない。profile.tomlの7軸overrideは各0〜100をcore型で検証し、既定profile ID/未指定軸を保持する。SOUL/MEMORYは編集用静的資料のまま。
- `_process_growth_routines`はapplied actionがない場合player UI signatureをclearしない。offensive-magic例は実在node `starter_meditation`を使用する。UI update cache保持とmanifest ID照合をverifierに追加した。
- `verify-phase8nh-routine-acceptance.ps1`は通常non-practice main sceneで3 viewport、編集→reload反映、不正sourceのactive維持、slot削除時auto stop/復元時不再開、growth無操作cacheを検証し、同一hashの通常field save snapshotからfield/guardian×builtin/Lua player OFF/ON各3run、200 core tickで比較する。各run 600 physics callback、phase p50/p95/p99/max/>50ms、LOS/Nav/candidate count、Lua call/instruction/memory/instance、growth checksを記録する。H verifierの最終出力と再現ability/object warning結果はここへ追加する。
- 性能比較は同じsnapshot SHA `d5bae607a7c153d05173a57664f2214e1448d27052a5730d93b3e4135014cdca`（tick 6、actor 13、practice=false）から開始し、各条件200 core tick×3runを実行した。表のp50/p95/p99は3runのrun-level値の中央値、maxは各run最大値の最大、`>50`は3run総数。

| 通常field / target wolf | core tick ms p50/p95/p99/max, >50 (600) | physics callback ms p50/p95/p99/max, >50 (1,800) |
|---|---|---|
| builtin | 10.35 / 22.52 / 64.91 / 86.91, 17 | 1.11 / 23.44 / 43.69 / 96.08, 19 |
| Lua; player behavior OFF | 9.78 / 24.23 / 69.60 / 86.80, 20 | 1.00 / 23.95 / 61.37 / 95.36, 23 |
| Lua; player attack-support ON | 9.48 / 22.04 / 57.11 / 74.66, 17 | 0.96 / 23.08 / 38.78 / 83.14, 18 |

| Guardian encounter | core tick ms p50/p95/p99/max, >50 (600) | physics callback ms p50/p95/p99/max, >50 (1,800) |
|---|---|---|
| builtin | 8.38 / 17.02 / 58.24 / 113.78, 11 | 1.11 / 20.85 / 26.74 / 120.01, 11 |
| Lua; player behavior OFF | 8.49 / 19.80 / 56.30 / 79.65, 11 | 0.92 / 19.56 / 33.92 / 105.12, 15 |
| Lua; player attack-support ON | 8.68 / 20.63 / 54.40 / 96.85, 11 | 0.91 / 20.98 / 30.42 / 102.49, 13 |

- 区間別p95の中央値はcore advanceがbuiltin約0.33〜0.36ms/Lua約3.0〜4.0ms、候補query約11.3〜17.3ms、HUD投影約7.1〜9.4ms、Lua runtime約1.6〜2.5ms、Lua DTO投影約1.1〜1.9msだった。growth schedulerの毎tick時間は約11〜14µs p95、run内maxは46µs、戦闘中のgrowth適用は0。したがって主な測定負荷は候補query/HUDで、50ms超tickは少数残るが一貫した単一原因は特定できず、追加の広域最適化は行わない。
- 200 tickごとのLua call/instruction/instance/memoryはfield player OFF 422/239,400/9/579,146B、field player ON 457/226,300/9/614,474B、guardian player OFF 449/251,000/9/485,145B、guardian player ON 440/217,400/9/510,629B。Lua instance memory peakはfield 167,683B、guardian 166,793B。spatial pair/LOS/Nav candidateはfield builtin 5,014/3,306/38,432（他runは5,588/3,594/42,800）、field Lua 4,978/3,286/38,672、guardian builtin 2,800/2,200/32,560、guardian Lua 2,800/2,200/30,512。`spawn_candidates`はguardian各run 400。
- 実際の行動差としてwolf戦のparty/enemy cast-start数はbuiltinが15/13、13/16、13/16、Luaは17/9を3run、guardian戦はbuiltin 11/3を3run、Lua 15/4を3run記録した。player slot ONのこの固定snapshotではplayer castは0で、8N-E verifierが通常main sceneのplayer Lua攻撃/回復requestを別途確認している。200 tick間の実actor移動量はfield builtin 54.50/70.21/70.21m、field Lua 57.19m×6run、guardian builtin 63.33m×3run、guardian Lua 61.30m×6run。測定対象による行動差があり、Lua単体負荷と戦闘結果の差を同じものとして扱わない。
- Godot verifierは既存24本+Hの**25/25 PASS**。H targeted verifier最終再実行はexit 0。workspaceは**366 tests PASS**、15/15 CLI entry path、`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`とVS2022 x64 Release CLI/GDExtension build/copyがPASS。`rustup toolchain list`に1.94がなくexact Rust 1.94は`NOT_RUN`。
- ObjectDB確認: 8N-Cは再実行ごとにwarningなし/2件の揺れがあり、最終package-payload検査後のverbose rerunはexit 0でwarningなしだった。8N-Dは反復で4件warningが出てexit 0。抽出routineでのverbose rerunは`AudioStreamWAV` 2件、`AudioStreamPlaybackWAV` 2件、`StringName Master` 1件をverifier終了時に記録した。通常main scene 60 frame起動とextracted EXE startupはwarningなし。verifier teardown時の音声参照観測に留め、実game leakとは断定しない。
- これらはheadless timing/callbackで、Windows GUI/OS keyboard/mouse/実renderer FPS/実聴を示さない。instance lifecycleではRust verifierが24 monster instancesを3 respawn cycle連続で作成/retireし、各cycleで0へ戻ることを確認した。Godot verifierではload/new/rescue/reload経路、runtime上限24、性能run中の9 instancesとmemory peak（field 167,683B、guardian 166,793B）を確認した。長時間の実GUI soakとprocess heapの時系列は`NOT_RUN`。
- Windows試遊candidateは`D:\HealerDuty-MVP-8N-2026-12-10`（162 files / 119,917,228 bytes）と[同名ZIP](D:/HealerDuty-MVP-8N-2026-12-10.zip)（42,913,054 bytes、SHA-256 `9FAB3D0C18EF50B26190E44FAE9C1A4DEB9DE6A0779F4EB1EEF4AE00CB453A08`）。配布sourceはfeature source commit `f70f3057f6bb3fe7423de69cdb36190b0de40acb`。EXE 109,127,680 bytes / `4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668`、PCK 409,804 bytes / `88A9650CB80CF675AEF4569246D83BF5E9B7F6D4461E7CDF78E41F89D2A4F11F`、Release GDExtension DLL 9,473,536 bytes / `89B083F48B132EF4021F33BF6EA4D8A1CA05568A537BCB27ACEA02FDE9796D5F`、VCRUNTIME140 124,544 bytes / `D5E4D9A3E835FA679450145D6A7D94E36573A509317111904D9B3712C30D9066`。
- Initial payload `routines/`は34 file、source revision `e184038240c46bf6c90de82a1f703256dd93b7056ba198c20388ba8f0b3f545c`。15 route / 3 common module / 39,681 source bytesのRelease CLI validation PASS。`routines/npcs/`は含まず、runtime個体file 45件の生成を抽出copyのisolated test rootで確認した。Cargo metadata dependency closure 71 packagesの一覧とlicense textを同梱。配布folderは162 files、MANIFESTはpayload 160 path entries（MANIFEST自身とSHA256SUMSを除く）、SHA256SUMSは161 entries（SHA256SUMS自身を除く）。ZIP展開後162 filesを検査し161/161 hash一致。
- Extracted EXEをexe隣rootからisolated APPDATA/LOCALAPPDATAで`--headless --quit-after 720`起動しexit 0、起動diagnosticなし、save/settings作成0。package PCK/EXE起動とroutine実行を分け、抽出されたroutine payloadを外部rootとして通常main-scene `verify_phase8nd_routines.gd`と`verify_phase8nc_routines.gd`で検査した。8N-DはNPC 3体の個体route/calls 6/通常skill実行、8N-Cはactive revision `e184038240c46bf6c90de82a1f703256dd93b7056ba198c20388ba8f0b3f545c`・calls delta 13・slime Lua routeから`slime_slam`実行、provider failure/diagnosticなし。両exit 0。抽出routine rootのisolated試験では個体資料45 files（3 actor×5 template files×3 test campaign）が生成されたが、初期candidateには含めない。これらroute検査は抽出routine fileとhash一致するRelease DLLを使うGodot source verifierであり、export EXEへの実GUI入力・戦闘操作とは区別する。
- 旧候補ZIP hashも照合し不変: 8M `B62F02E8D78994D399EAC67C863B27CF28CA63E6B059087707EBAAF65B6F82D6`、8J `D3B6CF514ACC151D34493602DFB3AAD3C6A522143C60F7AC4B78F4D8720B9DE7`、8K `3BC81310A262828D13CB1B55B85B0248A6EDC81090B63FFF7754EC300889AE05`、8L `97671F25E8DB63117743D09FB32D595E3066F7FF8B4445B49855B833A9532E71`、8L hotfix `C2E715D9A6C597EC1B858C8E79813083682A2685AC3712D17C2FBD2FAE1F7244`。通常save/settings/旧packageは未変更。GitHub release/tagなし。
- Windows GUI/OS keyboard/mouse、実renderer FPS、実聴、package GUI save-load-restart、exact Rust 1.94は`NOT_RUN`。候補はreview/playtest用で正式releaseではない。feature `f70f305...`と後続doc-only closeout SHAを記録し、Hのmain統合はChatGPT review後。
