# Phase 6 — 森林の敵・狩場

Phase 6は既存64m四方の森林fieldでEntityId単位の複数actor、通常敵content、spawn/respawnを整える。coreのworld stateと20Hz tickを正本とし、Godotは描画・Nav・物理・LOS adapter、CLIは明示的な簡易space adapterを担う。各段階の契約は[Phase 6A/B設計](../design/phase6ab-field-roster-spawn.md)を参照する。

## 段階一覧

| 段階 | 内容 | 状態 |
| --- | --- | --- |
| 6A | 複数EntityId、field actor registration、active combat session roster | 実装・自動受入済み |
| 6B | 型付きmonster definition、森林spawn region、有限tick respawn | 実装・自動受入済み |
| 6C | monster固有AIと敵対行動 | 後続 |
| 6D | 自律狩りとparty狩場ループ | 後続 |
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

6C以降で敵固有行動/aggro/link、6Dで狩りの継続、6Eでboss、6Fで統合closeoutを行う。Phase 7の成長、装備、報酬、saveとPhase 9の並行party/world simulationはこのroadmapの今回範囲外。

### 6A/B実装・自動受入記録

- **Core/workspace**: `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`が成功。workspace testは188件成功。session外actorの既存status残り時間/周期tickが別session中に維持され、終了後に再開する回帰も確認。
- **CLI**: observer、internal、combat、combat-internal、combat-report、autonomous-combatの既存6 modeと`--field-scenario`が成功。scenarioでは4定義から8体（各2体）を初期配置。EntityId 5/6の複数敵sessionがVictoryし、未参加EntityId 7は不変。休憩後に別のEntityId 8で新session/reportを作成し、3体のKO/despawn後に3つの新EntityIdでrespawn。初期spawn、session、life cycle tickの合計は5ms、region cap 12、adapter候補12点。
- **Godot**: release GDExtension build、`verify-godot.ps1`、`verify-field.ps1`、`verify-hud.ps1`、`verify-field-roster.ps1`が成功。新field scenarioは実main sceneで初期8body/4外見、NavigationAgent、E/Tabとray click、EntityId別target ring、通常F5の無fallback拒否、2体sessionと未参加敵保持、敵AoE telegraphのcore/visual ID一致、敵別report identity、通常skill、同EntityId body上のfloating damage、休憩中HUD状態、KO/despawn後report freeze/選択消失時fallback/新EntityId bodyを確認。
- **Windows export**: Release exportで`HealerDuty.exe` (109,127,680 bytes)を作成し、`--headless --quit-after 8` smokeがexit 0。
- **手動GUI**: Phase 6 GUI目視は`NOT_RUN`。既存Phase 5 GUI目視とOS mouse eventも従来どおり`NOT_RUN`のまま。headless自動受入は手動GUI確認として扱わない。
