# HealerDuty（仮称）

シングルプレイヤーで、一般的なMMORPGのヒーラー／支援職とNPCパーティーの冒険を体験するゲームを目指します。ROを参考にしつつ、3Dボクセルアート風の連続空間と、仲間の状態を読み取り支援する遊びを中心に設計します。正式タイトルは将来、コミカルで短く記憶に残る日本語名を検討します。

## 現在の段階

| 段階 | 状態 |
| --- | --- |
| Phase 0 技術スパイク | 受入済み。Rust core、CLI、Godot GDExtensionの接続を確認 |
| Phase 1A〜F | closeout済み。content、PerceptionView、CLIを含む実装と受入証跡を記録 |
| Phase 2 | closeout済み。仮森林、物理移動、追従、空間queryを実装し、workspace/Godot/exportを自動受入 |
| Phase 3A/B | 実装済み。HP/MP、陣営、skill cast、固定tick戦闘、Godot/CLI接続を自動受入 |
| Phase 3C以降 | Phase 3ロードマップに沿って段階的に進める |

Phase 0の実測記録と技術検証結果は[技術記録](docs/architecture/phase0-spike.md)に保持しています。GUI画面の目視確認は未実施です。各Phaseの自動/headless確認とGUI目視の実施状況は[ロードマップ](docs/roadmap/phase1a-design-foundation.md)に記録します。

Phase 1A〜F、Phase 2、Phase 3A/Bの契約範囲はcloseout済みです。Phase 3A/BではHP/MP、陣営、生存状態、型付きskill content、20Hz固定tickのcast/CD/GCD/recovery、移動中断、距離/LOS再検証をcoreに実装し、CLIとGodot bridgeから同じ規則を呼び出します。状態異常・buff/DoT/HoT/shield、threat、KO/reviveの完全仕様、統合仕上げは後続段階です。

## 設計の入口

- [ゲーム体験とコンテンツ方針](docs/design/game-concept.md)
- [戦闘・データ・感知設計](docs/design/combat-and-perception.md)
- [技術アーキテクチャ](docs/design/technical-architecture.md)
- [ロードマップとPhase 1B〜Fの実装契約](docs/roadmap/phase1a-design-foundation.md)
- [Phase 2 フィールド移動と空間境界](docs/roadmap/phase2-field-movement.md)
- [Phase 3 戦闘・スキル実行](docs/roadmap/phase3-combat.md)

文書では、合意済み方針、設計案、将来検討を区別します。数式の係数、状態重複、性能目標などの未確定事項は、後続の設計・実装で根拠を見ながら決めます。

## 技術構成

| 要素 | 現在の固定値 |
| --- | --- |
| Godot | 4.7.2 Standard（Windows x86_64） |
| Rust | 1.100.1 stable（`rust-toolchain.toml`） |
| Cargo | 1.100.1 |
| godot-rust | `godot` crate 0.5.6、`api-4-7` |
| Rust target | `x86_64-pc-windows-msvc` |
| core | `crates/game-core`。Godot非依存のゲーム状態・規則 |
| CLI | `crates/healer-cli`。coreを直接呼び出す |
| GDExtension | `crates/godot-extension`。Godotとの境界 |

Rust依存は `Cargo.lock` で固定します。Rust crate 0.5.6の宣言MSRVは1.94です。Godot実行ファイルやexport templateはローカルの `tools/godot/` に置き、リポジトリには含めません。

## Windows nativeでの確認

ビルドと検証はVisual Studio 2022の **x64 Native Tools PowerShell** を基準にします。

```powershell
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p healer-duty-cli
cargo run -p healer-duty-cli -- --internal
cargo run -p healer-duty-cli -- --combat
cargo tree -p healer-duty-cli
.\scripts\build-godot.ps1
.\scripts\verify-godot.ps1
& .\scripts\verify-field.ps1
& .\tools\godot\Godot_v4.7.2-stable_win64.exe --headless --path .\godot --quit-after 8
.\scripts\export-windows.ps1
& .\godot\export\HealerDuty.exe --headless --quit-after 8
```

Godot実行とWindows exportにはGodot 4.7.2 Standard、exportには対応templateが必要です。GUI確認は自動検証と区別して実施状況を[ロードマップ](docs/roadmap/phase1a-design-foundation.md)に記録します。ビルド、Godot cache、DLL、export成果物は追跡しません。

## Godot GUI起動と操作

Visual Studio 2022のx64 Native Tools PowerShellで、まずGDExtensionをビルドします。

```powershell
.\scripts\build-godot.ps1
& .\tools\godot\Godot_v4.7.2-stable_win64.exe --path .\godot
```

- **WASD**: ヒーラーを移動。斜め移動は正規化され、カメラの向きに沿います。
- **マウスホイール**: Orthographicカメラをズーム。範囲は12〜36です。
- **F** / 感知ボタン: 感知段階を切り替えます。
- **F1〜F4 / E**: 自分、Tank、Melee、Mage、訓練用敵を対象に選択します。
- **1 / Q**: Basic Heal、**2**: Quick Heal、**3**: Greater Heal、**4**: Magic Boltを要求します。対象と距離/LOS/MP/cast状態はcoreが判定します。
- **Esc**: castを中断します。HUDに対象HP観測、自己MP、cast進行、GCD/recovery/CD、発動/拒否理由を表示します。
- **debug damage**: 診断用damageを適用します。**練習リセット**はHP/MPとcombat timerを初期化します。
- フィールドとcombatの受入確認: `& .\scripts\verify-field.ps1`（実main sceneをGodot headlessで固定physics frame実行）
