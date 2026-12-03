# Phase 5E/F 実装計画

**目標:** 既存combat reportを日本語の戦闘後UIへ投影し、party指示・ログ・入力を一貫させた上でPhase 5全体を自動受入する。

**方式:** 集計はcore `CombatReport`を唯一の正本にし、actor identityはID/factionとsession開始時のGodot metadataで固定する。reportは専用scene/script、party状態/操作とlogは既存HUDへ局所追加し、実main sceneで検証する。

**技術:** Rust 1.100.1、Godot 4.7.2 Standard、godot-rust 0.5.6。追加依存なし。

**契約:** [Phase 5E/F契約](../design/phase5ef-combat-report-ui-integration.md)

## 全体制約

- Windows native、現在checkoutのみ。追加worktree・サブエージェントなし。
- 5A/B・5C/Dのcore/Godot境界と177件、CLI 6 modeを維持する。
- 既存のPhase 5確定範囲を超える安全ゲート、Phase 6/7機能を追加しない。
- GUI目視/OS mouse event未実施は自動受入と区別する。

## 作業

1. [x] `crates/game-core/src/simulation/report.rs` と`crates/game-core/tests/combat_report.rs`でactor factionを終了reportへ追加し、既存identity/凍結/分母0/outcome受入へfaction検証を追加した。
2. [x] `crates/godot-extension/src/lib.rs`でreportへfaction・ID・session開始時display identityを投影した。live hidden fieldは追加せず、`godot/scripts/verify_extension.gd`で実APIを確認した。
3. [x] 専用report scene/scriptへ表示を分離した。終了reportだけからself/party/actor詳細を表示し、実main sceneでreport、0分母、freeze/reset/rebattle、3 viewport、dock重複を確認した。
4. [x] `game_demo.gd`/HUDへparty状態/target/結果通知、core理由feedback、F5 fallback境界を実装し、受理/拒否、KO/invalid target、再戦/resetを検証した。
5. [x] log位置維持、新着復帰、event identity拒否まとめ、実event表示、tier低下時clear、wheel/Escape/input routingを実装し、Godot viewport合成入力で受入した。
6. [x] fmt/check/clippy/workspace test、CLI 6 mode、Godot release build/extension/field/HUD/main scene、Windows export/smokeを完了した。177件pass/0 fail。README/AGENTS/roadmap/本契約に実装境界、手動GUI checklist、NOT_RUN、Phase 6/7引継ぎを記録した。

## 実行結果

- `cargo check --workspace` 12.25秒、clippy 11.92秒、`cargo test --workspace` 177件/0 fail・163.29秒。CLI 6 mode 9.80秒。release GDExtension build 13.73秒、field verify 19.68秒、HUD verify 3.20秒、main scene 0.63秒、Windows export 21.09秒、EXE smoke 3.55秒。`git diff --check` PASS。
- 実画面起動キャプチャ: `C:\Users\weito\AppData\Local\Temp\healer-duty-phase5ef-final-102da8b5a6184fce9ac6e185dc63f349.png` (repo外)。GUI目視・人手操作・OS mouse acceptanceは`NOT_RUN`。
- 実装commit SHA: `e44c01672d622e375e83c4e4594af612faef4e10`。
