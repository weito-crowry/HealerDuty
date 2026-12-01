# HealerDuty（仮称）

シングルプレイヤーで、一般的なMMORPGのヒーラー／支援職とNPCパーティーの冒険を体験するゲームを目指します。ROを参考にしつつ、3Dボクセルアート風の連続空間と、仲間の状態を読み取り支援する遊びを中心に設計します。正式タイトルは将来、コミカルで短く記憶に残る日本語名を検討します。

## 現在の段階

| 段階 | 状態 |
| --- | --- |
| Phase 0 技術スパイク | 受入済み。Rust core、CLI、Godot GDExtensionの接続を確認 |
| Phase 1A 設計基盤 | 設計文書とPhase 1B〜Fの実装契約を整備 |
| 後続実装 | ロードマップに沿って段階的に進める |

Phase 0の実測記録と技術検証結果は[技術記録](docs/architecture/phase0-spike.md)に保持しています。GUI画面の目視確認は未実施です。この未実施項目はPhase 0受入とPhase 1A設計作業のブロッカーではありません。

## 設計の入口

- [ゲーム体験とコンテンツ方針](docs/design/game-concept.md)
- [戦闘・データ・感知設計](docs/design/combat-and-perception.md)
- [技術アーキテクチャ](docs/design/technical-architecture.md)
- [ロードマップとPhase 1B〜Fの実装契約](docs/roadmap/phase1a-design-foundation.md)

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
.\scripts\build-godot.ps1
.\scripts\verify-godot.ps1
.\scripts\export-windows.ps1
```

GUI実行とWindows exportの手順・依存はPhase 0技術記録を参照してください。ビルド、Godot cache、DLL、export成果物は追跡しません。
