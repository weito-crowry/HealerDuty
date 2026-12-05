# Phase 8E：カメラ・救援帰還の改善

## 状態

- **確定**：Phase 8Eはカメラ追従と救援帰還UIの改善に限定する。通常field、save schema v1、core/Godotの戦闘境界、報酬と育成の扱いを変えない。
- **確定**：作業は現在checkoutのWindows native環境で行う。通常feature branchへcommit/pushし、main統合はレビュー後とする。
- **確定**：Phase 8F〜8JのHUD再設計、pause、visual改善、配布作業を先行しない。救援buttonは既存CommandPanel内に保つ。
- **仮設計**：人手GUIで確認できていないカメラの揺れ報告は自動受入で解消したと扱わない。描画FPS、OS mouse、GUI操作感は別の手動確認として記録する。

## #172 カメラ

- `field_builder.gd`、初期化・load/new game後の同期、通常追従は共通target高さ0.75mとworld offset `(0, 24, 24)` を使う。
- 既存の固定俯瞰basis、Orthographic projection、zoom範囲とwheel操作を保つ。描画フレームごとの指数補間はカメラ位置にだけ適用し、向きは補間済みカメラ位置からoffsetを戻したanchorへ向ける。プレイヤーの未補間位置へ毎描画frameで向き直さない。
- 物理60Hz位置を描画側で追加補間しない。既存の描画frame位置追従を唯一の補間とし、二重補間による遅れを避ける。
- load/new gameはfield actorの空間同期が成功した後、救援帰還はcore roster/body同期が成功した後にcamera位置をsnapする。失敗時は既存の同期停止・復旧動線を保つ。
- roster/body再同期時に既存の非party field actor mappingを維持する。party selection ringは旧role/EntityId対応から保持して現在のEntityIdで再indexし、raycast選択とringの対応を救援帰還後も維持する。
- camera raycast、地形遮蔽、EntityId選択、選択ring、Orthographic zoomの挙動を維持する。

## #174 救援帰還

- coreの既存可否が唯一のルール正本。field外、practice、未処理request/training command、active session、cast、party roster、安全camp、KO actorの条件と順序を変えない。
- `camp_recovery_available` と実行APIは同じboundary/error判定を使う。UI向け拒否理由もその判定結果から取得し、Godotへ可否条件を複製しない。space synchronization中/失敗中は既存のGodot側停止条件を維持し、その状態を理由として表示する。
- 救援buttonはCommandPanelの既存範囲で常時表示する。不可時はdisabledとし、同panelの可視labelに理由を表示する。利用可能なときだけ押せる。詳細な下部tabへの移設はPhase 8Hまで行わない。
- 通常救援の効果は現行仕様のまま：KO actorを1 HP/0 MPで復帰し、生存actorのHP/MP、report、成長、装備、wallet、itemsを保ち、partyをsafe campへ移動してRest、自律狩り停止。
- 一時的なpractice fixtureと通常field受入を分ける。自動テストはcore公開状態、通常CombatRequest/session経路、Godot実main sceneを使い、製品用のHP直書きや新しいdiagnostic APIを追加しない。

## 自動受入

- `verify-field.ps1`：初期camera target/offset、左右・前後・斜め・停止を含む追従中basis、固定俯瞰、追従、zoom、snapを確認する。
- `verify-hud.ps1`：KOなし、practice、active combat、通常fieldのKO後に撤退完了してから救援buttonを押す流れと、拒否理由の表示を実main sceneで確認する。field raycast/地形遮蔽・選択の既存確認も保つ。
- `verify-save.ps1`、`verify-field-roster.ps1`、`verify-boss.ps1`、その他関連verifierとRust workspace testsは、変更影響に応じて再実行する。
- Rust/Godot headless結果は描画体感や人手GUI受入の証明にしない。未実施は`NOT_RUN`とする。

## 実装結果

- 確定値はtarget高さ0.75m、offset `(0, 24, 24)`。補間は描画frameのcamera位置だけに適用し、向きは固定俯瞰basisを保つ。追加の物理位置補間は実装していない。
- 救援buttonはCommandPanelに常時表示し、disabled時はcore/GDExtensionの同一可否判定から得た理由を可視labelへ表示する。空間同期中・失敗中は既存停止状態を維持して理由を表示する。
- 実main sceneの通常wolf KO→撤退→救援帰還検証中に、roster再同期がfield actor mappingを消去し、EntityId別選択ringをrole名で引いていた不整合を確認した。非party actorを維持し、同期前のrole/EntityId対応からparty ringを保持して再indexするよう修正した。verifierは帰還後のfield enemy body/role/ring対応も検証する。
- `verify-field.ps1`、`verify-hud.ps1`、`verify-camp-recovery.ps1`、`verify-save.ps1`、`verify-field-roster.ps1`、`verify-boss.ps1`はPASS。`cargo test --workspace --quiet`は260 passed / 0 failed、`cargo fmt --all -- --check`と`git diff --check`はPASS。
- `phase8cd` core integrationではKO memberのHP1/MP0、同じpartyに残る生存memberのHP/MP、playerの全progression/inventory/equipment/wallet、敗北reportを救援前後で比較する。
- Windows GUI目視、OS mouse、実機render FPSは`NOT_RUN`。ユーザー報告された実機症状を再現したとは扱わない。
