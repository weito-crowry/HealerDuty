# Phase 6 — 森林の敵・狩場

Phase 6は既存64m四方の森林fieldでEntityId単位の複数actor、通常敵content、spawn/respawn、敵種AIと自律狩りを整える。coreのworld stateと20Hz tickを正本とし、Godotは描画・Nav・物理・LOS adapter、CLIは明示的な簡易space adapterを担う。[6A/B契約](../design/phase6ab-field-roster-spawn.md)、[6C/D契約](../design/phase6cd-monster-ai-autonomous-hunting.md)と各closeoutを参照する。

## 段階一覧

| 段階 | 内容 | 状態 |
| --- | --- | --- |
| 6A | 複数EntityId、field actor registration、active combat session roster | 実装・自動受入済み |
| 6B | 型付きmonster definition、森林spawn region、有限tick respawn | 実装・自動受入済み |
| 6C | monster固有AIと敵対行動 | 実装・自動受入済み |
| 6D | 自律狩りとparty狩場ループ | 実装・自動受入済み |
| 6E | boss encounter | 実装・自動受入済み |
| 6F | Phase 6統合自動受入とcloseout | 実装・自動受入済み |

## 6A — 複数EntityIdとroster境界

- `Simulation::world`/`EntityId`を生きた実体の正本として保ち、field actorのidentity/assignmentをsession参加者一覧から分離する。actor登録/解除、session開始/終了時のruntime reset/despawn cleanupはID単位で扱う。同一role/monster definitionの複数個体を許す。
- 単一player party、単一active sessionを維持し、sessionには複数敵を明示参加させる。6A/Bの通常操作は選択敵1体の手動交戦。未参加敵のassignment/identity/位置/HP/MPとreport identity freezeを自動受入で確認する。
- 通常の敵対skill/AoE/periodic effectはactive session対象へ制限する。別の敵を暗黙に交戦へ加えない。既存fixture/diagnostic経路の互換を保つ。
- CLI/core/実Godot検証で複数敵sessionを実行し、enemy別threat/target/movement、session再戦、勝利/撤退/敗北/途中KO/despawn/report、未参加敵への非影響を記録する。

## 6B — monster contentとspawn

- ContentPackに型付きmonster definition/spawn regionを追加し、既存fixtureの省略可能性を保つ。初期4種はスライム、森林狼、毒蜘蛛、術師。同じ種の個体は別EntityIdで識別する。skillは既存enemy共通loadoutを使い、毒や敵種固有AIは6Cへ残す。
- 初回仮値は8体（各2）、region cap 12、死体40 game tick、despawn後respawn 200 game tick。座標候補とmonster順は固定content順とし、乱数seed機構を導入しない。Nav/physicsでspawn可能点を確認できない場合は有限な候補走査後に次tickへ延期する。
- KO後に報告集計/勝敗判定を完了してからlife cycleを進める。respawnは新EntityId/初期HP/MP/assignmentを持ち、旧状態を継承せず、active sessionへ参加しない。region capはKO表示中も維持する。
- F5の選択敵、E順送り、raycast/selection、skill target、body/NavigationAgent、LOS/spatial query、予兆/feedback/reportをEntityIdで接続する。結果通知は現在のparty order/休憩表示を上書きしない。

## 今回の受入と後続境界

6A/B受入では対象crate test、workspace fmt/check/clippy/test、CLI既存6 modeとfield scenario、Godot release extension/field/HUD検証、実main scene有限frame、Windows export/smoke、`git diff --check`を記録する。時間/件数/敵配置・再出現/複数敵sessionの結果とGUI未実施をcloseoutへ追記する。5A〜5Fの既存受入結果を保持し、Windows GUI/OS mouse `NOT_RUN`を変更しない。

6Eはboss、6FはPhase 6統合closeoutを後続段階で行う。Phase 7の成長、装備、報酬、saveとPhase 9の並行party/world simulationはこのroadmapの今回範囲外。

### 6A/B実装・自動受入記録

- **Core/workspace**: `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`が成功。workspace testは188件成功。session外actorの既存status残り時間/周期tickが別session中に維持され、終了後に再開する回帰も確認。
- **CLI**: observer、internal、combat、combat-internal、combat-report、autonomous-combatの既存6 modeと`--field-scenario`が成功。scenarioでは4定義から8体（各2体）を初期配置。EntityId 5/6の複数敵sessionがVictoryし、未参加EntityId 7は不変。休憩後に別のEntityId 8で新session/reportを作成し、3体のKO/despawn後に3つの新EntityIdでrespawn。初期spawn、session、life cycle tickの合計は5ms、region cap 12、adapter候補12点。
- **Godot**: release GDExtension build、`verify-godot.ps1`、`verify-field.ps1`、`verify-hud.ps1`、`verify-field-roster.ps1`が成功。新field scenarioは実main sceneで初期8body/4外見、NavigationAgent、E/Tabとray click、EntityId別target ring、通常F5の無fallback拒否、2体sessionと未参加敵保持、敵AoE telegraphのcore/visual ID一致、敵別report identity、通常skill、同EntityId body上のfloating damage、休憩中HUD状態、KO/despawn後report freeze/選択消失時fallback/新EntityId bodyを確認。
- **Windows export**: Release exportで`HealerDuty.exe` (109,127,680 bytes)を作成し、`--headless --quit-after 8` smokeがexit 0。
- **手動GUI**: Phase 6 GUI目視は`NOT_RUN`。既存Phase 5 GUI目視とOS mouse eventも従来どおり`NOT_RUN`のまま。headless自動受入は手動GUI確認として扱わない。

### 6C/D 敵種AI・自律狩りの実装と自動受入

- **変更範囲**: `MonsterDefinition`へ省略可能な型付きcombat loadout/field behaviorを追加。既存Enemy role fallbackを維持。敵固有行動は共通NPC判断・CombatRequest・通常effect/skill経路を使用し、毒蜘蛛の状態は既存Cleanse対象の周期damageのみ。術師はMP不足時に近接staffへ切り替える。スライムはpassive、狼/蜘蛛/術師はproactive、狼は当tick clear LOS付き同種social linkを行う。
- **敵対/roster**: proactive自然aggroは視界内の生存party actorとの当tick clear LOSを必須とする。参加敵のreport identity/actor rowを追加し、既存stateを維持。新respawn IDは自然aggroまたは明示選択以外ではsessionへ入らない。死体40 tick後の正常retire IDはactive reportに記録し、別敵が残るsessionをInterruptedにしない。正常retireと生存actor異常despawnを分け、後者はInterruptedを維持する。死亡actorは移動/索敵/交戦候補から外し、despawnで状態cleanupする。
- **世界時間**: status duration/pulse scheduleは戦闘外もworld tickで進む。field monster由来を含むharmful pulseはoff-sessionに適用せず、active sessionでは参加中の同一roster間だけ適用。friendly HoT/buffは時間を進め、別sessionのreportへ混ぜない。KO corpse/report identityは分離して保持する。
- **狩り**: 自律狩りは初期OFF、`H`/HUD buttonで開始・停止、`C`/`P`でCamp/MoveWithPlayer。Camp 12m、MoveWithPlayer 16m内からtank主体で決定的に選ぶ。候補は当tick LOSとNav到達可能/候補LOSを要求し、敵群数・距離・EntityId順。Wait/Rest/Retreatは停止、KO味方がいればpullを止めてplayer蘇生待ち。Victory後はtank exact HP/MPとpartyの許可済みPerceptionView HPで休憩/次戦を選ぶ。入口HP `3500+20*caution` bp、MP `3000+30*resource_management` bp、再開はHP `8500+5*caution` bp、MP `8000+10*resource_management` bp。休憩値は既存最大HP3%/最大MP5%毎秒。Defeatは停止、Retreat/Interruptedは停止/帰還する。leash超過は単一session全体Retreat、HP/MPは保持し、再索敵は80 tick graceと一度の検知域clear後に可能。
- **敵の暫定値**: スライム passive/slow melee、狼 proactive/近距離・短CD/social link、毒蜘蛛 bite+poison、術師遠距離詠唱+free staff fallback。速度は2.5/4.0/3.2/2.8m/s。各skill damage/MP/cast/CD、sight/leash/patrol距離・頻度は[6C/D契約](../design/phase6cd-monster-ai-autonomous-hunting.md)とcontent JSONに記録し、初回バランス用の仮値とする。
- **Core/workspace**: `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`が成功。workspace 200件成功。content validation 37件、6A/B回帰13件、6C/D新規7件も含む。6A/B退役回帰は40tick corpse despawn後も別敵の撃破でVictoryし、actor identity/faction/KO/damage集計を保つ。生存actorの異常despawnはInterruptedを維持し、dead IDはspatial/movement/threat/runtime候補から消える。
- **CLI**: 既存6 mode、`--field-scenario`、`--hunting-scenario`が全て終了コード0。field scenarioはEntityId 5/6のVictory、未参加7不変、別IDで再戦、3体のdespawn/新ID respawnを確認（初期spawn/session/lifecycle 11ms、region cap 12、space候補12）。hunting scenarioはEntityId 5がtick 17でVictory、Recover後のEntityId 6がtick 369でVictory、計371tick/27ms、両report行と明示player Barrier支援を確認し、end stateはSearch。
- **Godot**: release GDExtension buildと`verify-godot.ps1`、`verify-hud.ps1`、`verify-field.ps1`、`verify-field-roster.ps1`が成功。通常main scene有限frame検証で、初期8body/4種/cap12、reachable patrolの実移動、狼proactive LOS開始と同種social join/report identity、毒蜘蛛のpoisonと通常Cleanse、術師8m LOS/caster_bolt cast-complete/effect、manual selected skill/floating number、multi-enemy未参加target拒否、40tick corpse/despawn/report freeze/新EntityId respawn、自律Camp passive pull、H start/stopと進行中session維持、Retreatを確認。GUI確認では内部NPC skill ID/MPを通常APIやHUDへ出さず、test-only diagnostic APIを使う。
- **Windows export**: `HealerDuty.exe`をrelease export（109,127,680 bytes）し、exported executableの`--headless --quit-after 8` smokeが終了コード0。`git diff --check`も成功。
- **未実施/後続**: Windows GUI目視とOS mouse eventは`NOT_RUN`。Godot runtime query数/tick負荷の詳細profilingも未計測。boss、Phase 6総合closeout、成長/装備/報酬/save、他party並行encounter、複雑な逃走と敵個別leash離脱は6E/F・7・9以降。

### 6E/F 森林の守護者・Phase 6統合closeout

6E/Fの実装契約は[森林の守護者・統合受入契約](../design/phase6ef-boss-field-integration.md)。この記録は6A/B・6C/Dの既存closeoutを履歴として保ち、6E/Fで追加・再確認した結果を追記する。

- **変更範囲**: `forest_guardian` をtyped boss encounter/monster contentに追加し、`simulation/boss.rs`にactorごとのphase・召喚・retirement runtimeを置いた。既存field registration、EntityId body、NavigationAgent/LOS adapter、monster AI/loadout、CombatRequest、通常skill/effect/status/threat、session/reportに接続する。初期森林は通常4種8体/cap12のまま、guardianは北側専用areaに別枠1体で配置。安全camp（中央14m四方）とguardian area（北側14m四方）は視認できるground markerで区別する。
- **phase/AoE**: 初期調整値はguardian HP 600/MP 80。整数比較`current_hp*100 <= maximum_hp*threshold_percent`で50%以下を毒気phase、20%以下を激昂phaseとする。phaseは戦闘中に後戻りせず、同tickに両方を越えれば毒気→激昂を各1回通知/entryし、KO tickではphase/召喚を起こさない。攻撃/範囲/頻度はcontentのphase loadout/skillに置く。`Circle { radius_m }`をcaster中心・cast開始時snapshotで追加し、既存coneとimpact tick、水平距離/高さ、LOS、中断、MP/CD、shield/damage/threat/report経路を共有する。円周/範囲外、impact前に退避したactor、遮蔽actor、盾、感知tierのshape-only投影とcone回帰を検証した。
- **増援/lifecycle**: phase 2でpoison spiderを最大2体。spawn候補はGodot側のNavigation/physicsで到達可能かつ空いているindexのみcoreへ渡す。未成立時は5 tick間隔、開始から40 tickまでretryし、期限後はskipを通知する。region cap/通常respawnとは別管理とし、増援は通常field identity/body/AI/space/session/reportと個別threatへ参加する。正常KO後40 tickのretireは勝利report rowを保持し、生存actorの予期しないdespawnはInterruptedになる。Victory後bossは勝手に再spawnせず、report freeze後の墓標退役・adapter確認を経たHUDの「守護者に再挑戦」で新EntityId/初期HP・MP/phaseから始める。Retreat/Defeat/Interrupted時は報告freeze後に増援/body/phaseをcleanupする。
- **操作/情報境界**: 通常E順送り/field click/party選択/target ring/F5/F6/skill/feedback/report経路を使用する。guardianは通常の自然aggro/social link/自律狩りから除外し、明示選択後のF5だけで単独sessionを開始する。増援中も通常region enemyをboss sessionへ暗黙joinさせない。phase表示は公開名だけ、exact HP/thresholdはphase notification/logへ出さない。AoEはshape表示を維持し、残りtick/skill/damage詳細は既存感知tierのまま。GUIの通常rosterでは他者内部HP/MP/threatを見せない。
- **party roster**: 6C/D自然aggro開始時にKO味方を除外すると後の蘇生/報告帰属が欠けるため、session rosterに全party actorを保持し、索敵/行動は生存者だけに制限した。実core testではKO Tank保持、player蘇生後のTank report rowと蘇生帰属を確認した。通常の狼social join、休憩/連戦/Retreatは6C/D test/CLI/Godot regressionで維持。
- **core/workspace**: `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`が成功。workspace全217件成功、test command 54.01s（CLI 5、core lib 13、integration 199、GDExtension 0）。6E/F test 12件、6C/D 7件、既存6A/B 13件、content validation 39件。既存6A/Bの通常KO-retirement後も他敵撃破でVictory/report identity維持と生存actor異常despawnのInterruptedを再確認。Circleの境界、shield/LOS/impact、MP16消費とCD一度、投影privacy、cone regression、phase閾値/飛び越し/単調/KO、spawn候補retry/上限、report cleanup/rechallenge、boss自然pull除外、KO party蘇生/帰属を確認した。通常fieldのVictory/Retreatでは未交戦guardianが残ることも回帰testした。
- **CLI**: 既存8 mode（default/internal/combat/combat-internal/combat-report/autonomous-combat/field/hunting）と新`--boss-scenario`の計9 modeがexit 0。boss modeは実core 20Hz tick、同一入力でOFF/ON双方の再実行結果一致を確認。手動支援OFFは473 tick/.092sでDefeat、毒気/激昂到達、増援2、poison 7、扇形2/circle1、damage hitはcone1/circle3、KO event 4。支援ONは1065 tick/.386sでVictory、同phase/増援2、poison 11/cleanse 4、扇形2/circle1、cone/circle hit 0/2、player evade cast 2/1、NPC evade 27 tick、増援正常retire 2、party threat actor 4、shield実吸収116/heal実効30/player MP消費128、KO event 4。両方で終了report時に生存enemy 0、boss HP 0を確認。支援ONは防護/回復/毒浄化/資源利用/範囲外移動を通常skill requestで行い、fixture勝利用HP操作/kill commandを使わない。KO値はbattle event数であり、永続的に4人全員が倒れた意味ではない。
- **Godot**: release extension build成功。`verify-godot.ps1`、`verify-field.ps1`、`verify-hud.ps1`、`verify-field-roster.ps1`、`verify-boss.ps1`は全てexit 0。main scene finite-frame `--quit-after 8`もexit 0。field-rosterは通常8体/4種/cap12とguardian別枠1体、E/Tab・ray選択、EntityId ring/skill/feedback/report、通常狩り/retire/respawnを確認。boss verifierはguardian body/nav/target/F5、公開phase通知、poison/Cleanse、spawn spider body/nav、cone/circle予兆のmesh再利用、Victory/report freeze、F6 cleanup、再challengeを確認し、実sceneで582 core tick後Victory、phase毒気/激昂、増援2、poison=true/cleanse 3、Retreat PASS/fresh rechallenge PASS。physics 60Hz/combat 20Hz。Windows GUI目視/OS mouseとは区別する。
- **Windows/export**: `HealerDuty.exe` Release exportは109,127,680 bytes、exported executable `--headless --quit-after 8` smoke exit 0。`git diff --check`成功。Rust release buildは55.47s。CLIのelapsedは同じマシンでの簡易adapter実測値で、性能保証ではない。
- **計測/後続**: `process_field_aggro`のproactive candidate走査はsession tickにつき一度だけにし、候補ごとの再走査を除いた。`verify-boss`のheadless sceneでphysics 60Hz/core 20Hz/NPC cadence 5Hz、party込み最大15 actor、582 boss combat tickを採取。NPC actor-target pair 7,978、space candidate 345,280（平均593/tick）、combat LOS ray 10,182（平均17.5/tick）。`game_demo._physics_process`のうちcore tickを進めたframe処理は今回の最終runで平均25.551ms/最大111.587ms。平均は20Hzの50ms間隔より小さいが最大値は超える。単一headless runのframe処理時間で、Godot/OS全体の正式性能評価・保証ではない。通常敵/HUD queryやNavServer内部処理時間の内訳は未分離。actor同士の総当たりqueryは行わない。Campの近傍敵へ接近して交戦後にCampへ戻る本格pull/leashは未実装のまま後続課題。Phase 7成長/装備/報酬/saveとPhase 9他party並行world simulationは対象外。Windows GUI目視/OS mouseは`NOT_RUN`。
