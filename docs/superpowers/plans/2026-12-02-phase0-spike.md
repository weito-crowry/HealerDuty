# HealerDuty Phase 0 実装計画

## 固定する前提

- 対象: `codexapp/HealerDuty` のみ。既存の兄弟ディレクトリと親には変更を加えない。
- Windows x64 ネイティブ。Godot 4.7.2 Standard、godot-rust 0.5.6（`api-4-7`）、Rust 1.100.1、MSVC ABIを使う。
- `game-core` はGodot非依存で、HP状態と固定tickを所有する。
- Godotは描画、UI、移動入力、固定tick呼び出しを担う。CLIも同じ `game-core` を使う。
- `Cargo.lock` は追跡し、target、Godotバイナリ、エディタキャッシュ、エクスポート結果は追跡しない。

## ファイル構成

- `Cargo.toml` と `rust-toolchain.toml`: workspace、共通MSRV、固定ツールチェーン。
- `crates/game-core`: Godot非依存のHPと固定tickの状態遷移、ユニットテスト。
- `crates/healer-cli`: 同じコアを決定的な短いシナリオで実行するCLI。
- `crates/godot-extension`: `cdylib` と `HealerCore` Godotクラス。
- `godot`: Godotプロジェクト、見下ろし3Dシーン、GDScriptアダプター、headless検証スクリプト。
- `scripts/build-godot.ps1`: GDExtensionをビルドしてGodotプロジェクトへ配置。
- `README.md`, `AGENTS.md`, `docs/architecture/phase0-spike.md`, `.gitignore`: 利用手順、境界、実測証跡、追跡対象の規約。

## 作業順

1. workspaceと `game-core` のテストを先に用意する。初期HPの上限、damageの0下限、healの最大HP上限、同一tick入力からの同一結果を検証し、実装前にテストが失敗することを確認する。
2. `Health` と `Simulation` を最小実装し、`cargo fmt` と `cargo test -p healer-duty-core` を通す。
3. coreを使うCLIと、coreを所有してHP・damage・heal・tickを公開するgodot-rust `cdylib` を実装する。
4. Godot 4.7.2 Standard用の床・箱型キャラクター・カメラ・WASD移動・感知で表示する味方HP・回復/検証用damage UIを作り、`.gdextension` 経由で同じcoreを呼ぶ。
5. headless検証スクリプトでextensionを明示ロードし、Rust側の初期HP、回復上限、damage、tickを確認する。
6. READMEとarchitecture noteに起動・ビルド・テスト手順、実測環境、採用判断、未確認事項を記録する。秘密、ユーザー名、絶対パス、ホスト固有容量は記録しない。
7. `cargo fmt --check`, `cargo check`, `cargo clippy`, `cargo test` とGodot headless確認を実行する。export templateが準備できる場合のみWindows exportも試す。結果を区別し、未確認を成功扱いしない。
8. `git status` とステージ対象を確認し、このrepoのソース・設定・文書だけを `main` にローカルcommitする。pushはしない。

## 完了条件

- coreにGodot依存がなく、CLIとGDExtensionが同じcore crateを参照する。
- HPはRust coreを唯一の正本とし、表示上限とdamage/heal上限のテストがある。
- Godotから `HealerCore` を生成し、状態参照と回復操作がheadlessで確認できる。
- 固定バージョン、コマンド結果、制約、未確認事項が文書化される。
- Cargo.lockはcommitされ、生成物・ツール・キャッシュはcommitされない。
- ローカルcommitがあり、remoteへのpushは行われない。
