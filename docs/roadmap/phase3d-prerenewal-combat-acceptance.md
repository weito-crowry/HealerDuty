# Phase 3-D 通常攻撃実戦接続 受入証跡

TaskHub #960。実施日: 2026-12-29。作業branch: `phase3d-prerenewal-combat-connection`。開始main: `b0eae1862836d8b44dd9ae9e5ce6c19e32acce05`。

## Rust

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace` | PASS、warningなし |
| `cargo test --workspace --quiet` | PASS、全suite |
| `git diff --check` | PASS、CRLF normalization warningのみ |

## CLI実戦シナリオ

- `cargo run -p healer-duty-cli -- --autonomous-combat`: PASS。supportなしDefeatとhealer supportありVictoryで通常攻撃回数とdamageを出力し、threat handoff、hazard、party orders、AI profilesも維持。
- `cargo run -p healer-duty-cli -- --progression-scenario`: PASS。実通常field rewardから次戦skill/equipment/consumableへ進み、schema v6 save/new-process readまで確認。
- `cargo run -p healer-duty-cli -- --balance-scenario`: PASS、同一fixture replay一致。通常fresh field、natural hunting、guardian progressionを通し、guardian Victoryではcone/circle castsと通常CombatRequest supportを確認。
- `cargo run -p healer-duty-cli -- --boss-scenario`: PASS、support ON/OFF replay一致。支援ありVictory、なしDefeat。cone/circle castとretirementを確認。

## Godot headless

Windows x64 Release GDExtensionを`build-godot.ps1`でbuild/copyし、下記25 verifierがすべてexit 0。

- Core bridge/scene: `verify-godot.ps1`, `verify-field.ps1`, `verify-hud.ps1`, `verify-balance.ps1`, `verify-boss.ps1`, `verify-progression.ps1`, `verify-save.ps1`, `verify-field-roster.ps1`, `verify-camp-recovery.ps1`, `verify-pause.ps1`。
- Regression: `verify-phase8g.ps1`, `verify-phase8h.ps1`, `verify-phase8ia.ps1`, `verify-phase8ib.ps1`, `verify-phase8ic.ps1`, `verify-phase8k.ps1`, `verify-phase8l.ps1`, `verify-phase8l-live-combat-numbers.ps1`, `verify-phase8m-movement.ps1`, `verify-phase8nc-routines.ps1`, `verify-phase8nd-routines.ps1`, `verify-phase8ne-player-routines.ps1`, `verify-phase8nf-party-routines.ps1`, `verify-phase8ng-growth-routines.ps1`, `verify-phase8nh-routine-acceptance.ps1`。

`verify-phase8l-live-combat-numbers`は通常fieldでwolf damage numberとplayer skill damage/healのrender projectionを確認した。これはheadless UI projectionの結果であり、実画面の目視やFPS測定ではない。

## 回帰fixtureの更新

- `verify_camp_recovery.gd`はpartyのnormal attackをtyped stop requestで明示停止する。これで受入対象のwolf normal attacks、KO、Retreat、camp rescueを、party側の通常攻撃balance変化に依存させず確認する。
- `verify_pause.gd`は既に保存済みのplayer routine slot IDを保持する。local user settingsが空とは仮定しない。
- `verify_phase8nc_routines.gd`はLua plain-damage attackからの`normal_attack` eventをactual combat executionとして確認する。
- `verify_phase8nd_routines.gd`のsave期待値を実coreのschema v6に合わせた。normal attack scheduleはactive combat中だけで、保存可能な非戦闘境界ではsession終了時にclearされる。

## 未実施

Windows GUIの目視、実OS mouse/keyboard操作、描画FPSは`NOT_RUN`。headless結果から手動操作受入や実機性能を推定しない。

## scopeとfollow-up

今回のCombatRequest接続はphysical normal attackのみ。full weapon/job database、element/race/size/refine、dual wield、arrow/ammo、special skill、multi-attack/Double Attackは後続範囲。magic resolverは未接続で、hard MDEF >100とmagic extreme/overflow境界はTaskHub #962 Phase 3-Eへ追跡する。
