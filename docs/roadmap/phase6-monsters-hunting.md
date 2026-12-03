# Phase 6 — 森林の敵・狩場

Phase 6は既存64m四方の森林fieldでEntityId単位の複数actor、通常敵content、spawn/respawn、敵種AIと自律狩りを整える。coreのworld stateと20Hz tickを正本とし、Godotは描画・Nav・物理・LOS adapter、CLIは明示的な簡易space adapterを担う。[6A/B契約](../design/phase6ab-field-roster-spawn.md)、[6C/D契約](../design/phase6cd-monster-ai-autonomous-hunting.md)と各closeoutを参照する。

## 段階一覧

| 段階 | 内容 | 状態 |
| --- | --- | --- |
| 6A | 複数EntityId、field actor registration、active combat session roster | 実装・自動受入済み |
| 6B | 型付きmonster definition、森林spawn region、有限tick respawn | 実装・自動受入済み |
| 6C | monster固有AIと敵対行動 | 実装・自動受入済み |
| 6D | 自律狩りとparty狩場ループ | 実装・自動受入済み |
| 6E | boss encounter | 後続 |
| 6F | Phase 6統合自動受入とcloseout | 後続 |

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
