# HealerDuty（仮称）— Phase 0

Windowsネイティブ環境で Godot 4 Standard、Rust、godot-rust（GDExtension）の最小構成を確かめる技術スパイクです。

## ゲームの構想

シングルプレイヤーでMMORPGのヒーラー支援体験を目指します。見下ろし3Dのボクセル風世界で、WASD移動から始め、将来はクリック移動も検討します。NPCパーティーとのリアルタイム戦闘を想定し、感知スキルで味方HPなどのUIが開示されます。戦闘、AI、データ駆動ロジックは純Rustに置き、Godotは描画、UI、入力と空間アダプターを担う方針です。

Phase 0ではHP、damage、heal、上限処理、固定tickだけを実装します。デモには床、箱型の操作キャラクターと味方、WASD移動、感知、回復、検証用damageを含みます。`bevy_ecs` の採否や本番用の戦闘・AI仕様は後続判断です。

## 固定バージョン

| 要素 | 固定版 |
| --- | --- |
| Godot | 4.7.2 Standard（Windows x86_64） |
| Rust | 1.100.1 stable（`rust-toolchain.toml`） |
| Cargo | 1.100.1 |
| godot-rust | `godot` crate 0.5.6、`api-4-7` |
| Rust target | `x86_64-pc-windows-msvc` |
| Windows linker | Visual Studio 2022 MSVC v14.44 |
| Windows SDK | 10.0.26100.0 |

Rust crate 0.5.6の宣言MSRVは1.94です。依存crateはCargo.lockで固定します。Godot 4.7.2 Standardは公式ダウンロードから取得し、`tools/godot/Godot_v4.7.2-stable_win64.exe` に置きます。このフォルダーはGit管理対象外です。

公式配布元: [Godot for Windows](https://godotengine.org/download/windows/)、[godot-rust releases](https://github.com/godot-rust/gdext/releases)、[godot crate 0.5.6](https://crates.io/crates/godot/0.5.6)、[Rust releases](https://github.com/rust-lang/rust/releases)。

## 準備

1. Rust 1.100.1と必要なコンポーネントをユーザー領域にインストールします（未導入の場合）。

   ```powershell
   rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy --target x86_64-pc-windows-msvc
   ```

2. 公式サイトからGodot 4.7.2 Standard Windows x86_64版をダウンロードし、上記の `tools/godot/` パスに展開します。
3. ビルドとテストはVisual Studio 2022の **x64 Native Tools Command Prompt/PowerShell** から実行します。MSVC linkerとWindows SDKがPATH/環境変数に設定されます。

## ビルド・テスト

```powershell
cargo fmt --all
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p healer-duty-cli
.\scripts\build-godot.ps1
.\scripts\verify-godot.ps1
.\scripts\export-windows.ps1
```

GUIデモを起動するには次を実行します。

```powershell
& .\tools\godot\Godot_v4.7.2-stable_win64.exe --path .\godot
```

デモ操作: WASDで移動、Fまたは「感知」で味方HP表示を解放、Qまたは「回復」で25回復、「被弾 +15」は動作確認用です。画面のfixed tickはRust coreの状態です。

Windows x64 exportにはGodot 4.7.2 export templateが必要です。`godot/export_presets.cfg` の `Windows Desktop` presetを使い、`scripts/export-windows.ps1` が `godot/export/HealerDuty.exe` に出力します。

CLIとGDExtensionは同じ `healer-duty-core` を使います。Godotから見える `HealerCore` がHPを保持し、GDScriptは入力と表示を行います。生成物とローカルツールは `.gitignore` で除外し、`Cargo.lock` は追跡します。
