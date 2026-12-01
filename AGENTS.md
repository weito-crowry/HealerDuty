# HealerDuty 開発ルール

- Phase 0 の技術検証に範囲を限定する。既存の兄弟ディレクトリや親ディレクトリは変更しない。
- 利用者向けの説明とプロジェクト文書は日本語で書く。
- HPの正本は `healer-duty-core` に置く。Godot側にHP値や別の戦闘状態を複製しない。
- `healer-duty-core` はGodot crateやエンジンAPIに依存させない。CLIとGDExtensionの両方から同じcrateを呼ぶ。
- Godotは描画、UI、入力、空間アダプターを担う。移動入力はPhase 0ではGodot側に置いてよい。
- `rust-toolchain.toml` のRust版とgodot-rustのcrate版を維持し、`Cargo.lock` をcommitする。
- `target/`、`tools/godot/`、`godot/.godot/`、`godot/bin/`、エクスポート出力を追跡しない。
- `bevy_ecs` はPhase 0の必須依存にしない。採否は後続の設計判断に残す。
- 既存の構成を広げるフレームワークや、本番向けの戦闘仕様を追加しない。
