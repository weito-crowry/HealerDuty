# Phase 4-E3-B AL_WARP / memo / Warp Portal 受入記録

## 対象

- TaskHub #1002、基点 `main` / `1191a9c58dbfabbfcb9f4ace78d3120c8451c127`。
- 確定契約とrAthena Pre-RE固定source照合は[Phase 4-E3-B設計](../design/phase4e3b-warp-portal.md)を参照。
- 固定source: `1c3305835acb7387463b9e1395c2b58082bc8a1b`。
- 現行forest map内のsavepoint/memo portal、Blue Gemstone通常入手、same-map actor transferを実装した。map loader未実装のため異mapdestinationは拒否する。

## 実装結果

- `AL_WARP` rank 1〜4、前提、SP 35/32/29/26、DEX cast、9-cell placement、Blue Gemstone 1個、5/10/15/20秒、casterごとの同時portal上限3、rank+6 entry上限をcoreへ実装。
- Actorごとのmemo登録を追加。rank 2/3/4で容量1/2/3、`no_memo` / `no_warp_to`を登録時に確認し、同一mapの再登録は1 slotを更新する。
- forest HUDからmemo登録、rank/destination選択、ground location指定、cast、waiting/active表示、playerとparty actorの接触転送を操作可能にした。詠唱中は保存したtarget地点のground/LOSを毎tick更新し、完了時にもcoreで再検証する。
- SPとBlue Gemstoneはcast effect成立時に原子的に消費する。失敗・中断・移動・invalid ground/LOSではportalを生成せず消費しない。core stateはsave schema v7で復元する。
- Blue Gemstoneはsafe-camp shop購入とslime通常dropで既存inventoryへ入る。

## 自動受入

|確認|結果|証跡|
|---|---|---|
| AL_WARP content/ranks/skill tree、SP、DEX、duration、cast後のGemstone消費 | PASS | `cargo test --workspace` (`simulation::world_transfer` tests) |
| `no_warp`、`no_warp_to`、`no_memo`、`no_save`、memo rank/capacity、再登録、unsupported map拒否 | PASS | `cargo test --workspace` (`simulation::world_transfer` tests) |
| portal placement/overlap、waiting→active、entry上限、expiry、stay/duplicate抑制、leave/recross、複数actor、session/party/threat/perception維持 | PASS | `cargo test --workspace` (`simulation::world_transfer` tests) |
| save v7でmemo/portal/entry occupancy復元、旧ground unit・通常skills・Teleport回帰 | PASS | `cargo test --workspace`; `scripts/verify-save.ps1`; `scripts/verify-ground-units.ps1`; `scripts/verify-teleport.ps1` |
| normal field reward→skill prerequisite→Blue Gemstone shop→forest memo→rank 2 cast→SP 32/Gemstone 1消費→portal entry/body sync | PASS | `scripts/verify-progression.ps1` |
| Lua typed Warp request/projection、既存CLI progression/Phase 3-F | PASS | `cargo test --workspace`; `cargo run -p healer-duty-cli -- --progression-scenario`; `cargo run -p healer-duty-cli -- --phase3f-integration-scenario` |
| Windows release GDExtension | PASS | `scripts/build-godot.ps1` |
| Godot bridge/field/HUD/save/ground/Teleport/Warp headless | PASS | `verify-godot.ps1`, `verify-field.ps1`, `verify-hud.ps1`, `verify-save.ps1`, `verify-ground-units.ps1`, `verify-teleport.ps1`, `verify-progression.ps1` |
| `cargo fmt --all -- --check` / `git diff --check` | PASS | 2026-12-31 |
| Windows GUI目視 / OS mouse受入 | NOT_RUN | headless結果から人手受入を推定しない |

## 引き継ぎ

- GUIのmemo/portal操作感、portal meshの見やすさ、OS mouse入力はWindows実機で確認する。
- 異map scene loading、外部map転送、正式タイトル、rAthenaのmap-instance identity連携は後続範囲。
