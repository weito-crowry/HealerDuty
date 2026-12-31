# Phase 4-E3-A Teleport / world transfer 受入記録

## 対象と契約

- TaskHub #996。基点 `main` / `200016fbc89259603aba1dba3776572f635dc1e4`。
- 確定設計と固定source照合: [Phase 4-E3-A設計](../design/phase4e3a-teleport-world-transfer.md)。
- rAthena Pre-RE固定commit: `1c3305835acb7387463b9e1395c2b58082bc8a1b`。
- 現行forest demo map内のrank 1 Random / rank 2 Random・Save Pointだけを実装。外部map移動、memo登録/portal、Holy Water、quest技能取得は含めない。

## 実装

- coreにrank付きtyped Teleport request、map identity/flags/save point、adapter承認済みplacement、決定的Random選択、reject-before-SPを追加。
- `no_teleport`をAL_TELEPORT拒否に使う。`no_return`、`no_warp_to`等を追加ゲートにしない。
- `no_save`は新規save point登録を拒否し、既存save pointの利用は許可する。Randomに固定距離の最低移動量は設けず、通行可能で衝突しないNavMesh位置を扱う。
- Godot utility buttonからrank別optionを表示し、forest NavMesh候補をphysics shape queryで確認後にtyped requestする。成功後はplayer body/NavAgentを同期し、同map roster/session/report/targetを保つ。
- save schema v7でmap identity/save pointを保持し、v6以前はenvelope mapとロード済みplayer positionから移行する。
- core回帰はrank1/2 destinationとSP cost、no_teleport/no_return/no_save、map mismatch、空/遮蔽物候補、reject-before-SP、active combatのparty/target/ground/perceptionとreport state境界、cast/save拒否、v6→v7 migrationを確認する。

## 自動受入

|確認|結果|証跡|
|---|---|---|
|Windows `cargo fmt --all -- --check`|PASS|変更後workspace検証|
|Windows `cargo test --workspace`|PASS|core Teleport tests、v6/v7 save、legacy content migration、Lua projectionを含む全workspace|
|CLI `--progression-scenario`|PASS|通常8体報酬、学習/次戦、装備/薬、guardian、v7 save/new-process read|
|CLI `--phase3f-integration-scenario`|PASS|existing balance/save composite、v7 save roundtrip|
|Windows release GDExtension build|PASS|`scripts/build-godot.ps1`、DLLを`godot/bin/healer_duty_gdextension.dll`へ配置|
|Godot headless `verify-godot.ps1`|PASS|Godot 4.7.2 extension bridge and projection|
|Godot headless `verify-field.ps1`|PASS|実main sceneのfield / combat / Nav / AI regression|
|Godot headless `verify-hud.ps1`|PASS|実main sceneのHUD / selection / hotbar / viewport regression|
|Godot headless `verify-save.ps1`|PASS|通常field, backup, load guard, restore, next battle|
|Godot headless `verify-teleport.ps1`|PASS|rank menu, NavMesh random, shape collision rejection, savepoint, SP, no_teleport|
|GUI目視 / OS mouse|`NOT_RUN`|手動確認なし|
