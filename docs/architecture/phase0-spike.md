# Phase 0 技術検証

## 目的と範囲

Godot 4 StandardをWindowsネイティブで動かし、純RustのHP状態をCLIとgodot-rust GDExtensionの両方から扱える最小経路を確かめます。これは仮称HealerDutyの技術スパイクであり、本番向け戦闘仕様ではありません。

### 前提

- シングルプレイヤーのMMORPGヒーラー支援体験。
- 見下ろし3Dのボクセル風表現、WASD移動（将来クリック移動）、NPCパーティー、リアルタイム戦闘。
- 感知スキルで味方HPなどのUIを開示する。
- 戦闘、AI、データ駆動ロジックは純Rust、Godotは描画/UI/空間アダプター。

## 採用構成

| 項目 | 固定版・役割 |
| --- | --- |
| Godot | 4.7.2 Standard、Windows x86_64 |
| Rust | 1.100.1 stable、Windows MSVC target |
| godot-rust | `godot` crate 0.5.6、`api-4-7` |
| Linker/SDK | MSVC 14.44.35207 / Windows SDK 10.0.26100.0 |
| core | `crates/game-core`。Godot非依存。HPとfixed tickの唯一の状態 |
| CLI | `crates/healer-cli`。coreの決定的なtickサンプル |
| extension | `crates/godot-extension`。`cdylib` とGodot公開クラス `HealerCore` |
| Godot project | `godot/`。箱モデル、見下ろしカメラ、入力/UI、拡張の呼び出し |

godot crate 0.5.6はMSRV 1.94を宣言し、`api-4-7` featureを提供します。godot-rustの公式ガイドでは、APIレベルをGodot 4のminor版に固定でき、GDExtensionの互換性は指定API版以降のGodot runtimeを対象にします。このspikeは4.7 APIと4.7.2 runtimeを合わせています。

## 状態の流れ

```text
Godot入力/UI ── GDExtension: HealerCore ── healer-duty-core
CLI ──────────────────────────────────── healer-duty-core
```

Godot側はHPを複製せず、coreの現在HP・最大HP・tickを読みます。感知ボタン/Fで味方HPを表示し、回復ボタン/Qと検証用damageボタンからcoreの処理を呼びます。Godotのphysics callbackは固定tickごとにcoreのtickを1進めます。

`Health` は初期値を最大HPでclampし、damageは0まで、healは最大HPまで適用します。`Simulation::advance_fixed_tick` はtickを1進め、damage、healの順で適用してsnapshotを返します。CLIの4 tickサンプルは idle、22 damage、12 heal、80 heal（最大HPでclamp）を同じcoreに渡します。

## 実測した環境と配布物

- Windows 11 Pro x64、build 22631。
- 既存環境にはRust stable 1.97.1、rustup 1.29.0があり、godot crateのMSRVを満たすことを確認しました。Rust 1.100.1 stableの導入時にrustupは1.29.3へ更新され、Cargo 1.100.1が使われています。プロジェクトではRust 1.100.1を固定しました。
- MSVC 14.44.35207、x64 linker、Windows SDK 10.0.26100.0のheader/libraryを確認しました。SDK 10.0.28000.0はversion directoryだけがあり必要なファイルが無かったため使用しません。
- Godot 4.7.2 Standard Windows x86_64を公式配布から取得しました。実行版は `4.7.2.stable.official.ed1daf0bf`、Windows Authenticode署名はValidで、署名者はPrehensile Tales B.V.でした。
- 空き容量はツール導入前に確認し、Godot/Rust toolchain導入に十分でした。公開repoへホスト固有のドライブ容量や絶対パスは記録しません。

## 検証結果

コマンド結果は作業完了時に記録します。失敗・未実行は成功扱いしません。

| 検証 | 結果 |
| --- | --- |
| core TDD RED: `cargo test -p healer-duty-core` | 実装前に `healer_duty_core` import失敗で停止（期待した失敗） |
| core GREEN: `cargo test -p healer-duty-core` | 4 passed |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo check --workspace` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | 警告なし、exit 0 |
| `cargo test --workspace` | exit 0、4 passed、失敗なし |
| `cargo run -p healer-duty-cli` | exit 0、4 tickでidle/damage/heal/上限処理を表示 |
| GDExtension release build/copy | exit 0、`godot/bin/healer_duty_gdextension.dll` を生成 |
| Godot headless extension + Rust calls | load status 2（Editor registryから既ロード）、HP/recovery cap/damage/tickを確認、exit 0 |
| Godot headless main scene | exit 0、stderrなし、GDExtension初期化を確認 |
| Windows x64 export | export template導入後、109,127,680 bytesのexeを生成 |
| Exported exe headless smoke | exit 0、GDExtension初期化ログあり、stderrなし |
| GUI画面の目視確認 | 未実施 |

### 二重loadの検出と修正

Export実行時に、Rust extensionがGodot起動時に初期化された後、GDScriptが同じDLLを絶対パスで再loadし `already initialized` panicを起こすケースを再現しました。原因はEditorが作った `.godot/extension_list.cfg` が `res://healer_duty.gdextension` を起動時に登録する一方、スクリプトが絶対パスだけでロード済みか照会していたことです。ロード済み一覧でresource pathとglobalized pathの両方を確認するよう修正しました。修正後はEditor registryからの既ロード（status 2）でもcore呼び出しを続行し、export済みexeを再度headless起動して初期化を確認しました。

## 制約と未実装

- 味方は1体、モデルは色付きbox、移動はGodot側の直接位置更新で、障害物回避・collision・navigationはありません。
- 戦闘は明示的なdamage/heal呼び出しだけです。敵、AI、NPCパーティー、状態異常、装備、セーブ、データ駆動テーブルは対象外です。
- 感知はUI解放のデモ用フラグです。スキル成長や視界判定はありません。
- CLIとGodotから同じHP状態遷移を使うことを示す構成で、長時間シミュレーション性能や本番運用は評価しません。
- `bevy_ecs` は追加しません。将来のentity数、並列更新、system構成が明らかになった時点で採否を判断します。
- Windows exportはGodot export templateが必要です。検証時に4.7.2用Windows x64 templateをユーザー領域へ導入しました。templateとexport成果物はGit管理対象外です。

## 参照

- [Godot 4.7.2 Windows download](https://godotengine.org/download/windows/)
- [godot-rust releases](https://github.com/godot-rust/gdext/releases)
- [godot crate 0.5.6 metadata](https://crates.io/crates/godot/0.5.6)
- [Rust releases](https://github.com/rust-lang/rust/releases)
- [godot-rust: selecting the API version](https://godot-rust.github.io/book/toolchain/godot-version.html)
- [Godot `.gdextension` file](https://docs.godotengine.org/en/stable/engine_details/engine_api/gdextension/gdextension_file.html)
