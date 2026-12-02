# HealerDuty（仮称）

シングルプレイヤーで、一般的なMMORPGのヒーラー／支援職とNPCパーティーの冒険を体験するゲームを目指します。ROを参考にしつつ、3Dボクセルアート風の連続空間と、仲間の状態を読み取り支援する遊びを中心に設計します。正式タイトルは将来、コミカルで短く記憶に残る日本語名を検討します。

## 現在の段階

| 段階 | 状態 |
| --- | --- |
| Phase 0 技術スパイク | 受入済み。Rust core、CLI、Godot GDExtensionの接続を確認 |
| Phase 1A〜F | closeout済み。content、PerceptionView、CLIを含む実装と受入証跡を記録 |
| Phase 2 | closeout済み。仮森林、物理移動、追従、空間queryを実装し、workspace/Godot/exportを自動受入 |
| Phase 3A/B | closeout済み。HP/MP、陣営、skill cast、固定tick戦闘、Godot/CLI接続を自動受入 |
| Phase 3C/D | 状態効果、脅威表、投影境界、CLI/Godot訓練経路を実装・自動受入 |
| Phase 3E/F | KO/revive、単一combat session/report、CLI/Godot操作を実装・自動受入済み |
| Phase 4 | 戦闘AIは後続段階 |

Phase 0の実測記録と技術検証結果は[技術記録](docs/architecture/phase0-spike.md)に保持しています。GUI画面の目視確認は未実施です。各Phaseの自動/headless確認とGUI目視の実施状況は[ロードマップ](docs/roadmap/phase1a-design-foundation.md)に記録します。

Phase 1A〜F、Phase 2、Phase 3A/B、Phase 3C/D、Phase 3E/Fの合意範囲はcloseout済みです。Phase 3はGodot非依存coreを正本に、状態効果/threat、KO/revive、単一combat sessionと終了後reportまでを実装・自動受入しました。数値は調整可能な仮値です。NPC戦闘AIはPhase 4、本格report UIはPhase 5に残しています。詳細な契約と受入結果は[Phase 3ロードマップ](docs/roadmap/phase3-combat.md)、[3C/D実装契約](docs/design/phase3cd-status-threat-contract.md)、[3E/F実装契約](docs/design/phase3ef-ko-revive-report-contract.md)を参照してください。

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
cargo run -p healer-duty-cli -- --combat --internal
cargo run -p healer-duty-cli -- --combat-report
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
- **F1〜F4 / E**: 自分、Tank、Melee、Mage、訓練用敵を対象に選択します。KO中の味方も蘇生対象として選択できます。
- **1 / Q**: Basic Heal、**2**: Quick Heal、**3**: Greater Heal、**4**: Magic Bolt、**5**: Regen、**6**: Barrier、**7**: Blessing、**8**: Protection、**9**: Poison、**0**: Cleanse、**U**: Resurrectionを要求します。**M**はMeditation、**T**はTaunt、**R**はFadeです。対象と距離/LOS/MP/cast状態はcoreが判定します。
- **Esc**: castを中断します。HUDに対象HP観測、自己MP、cast進行、GCD/recovery/CD、発動/拒否理由を表示します。
- **訓練: 敵のdamage / 毒付与**: 通常skill要求とは別の訓練commandでTankへ敵のdamage/poisonを適用し、coreの通常damage・status・threat処理を進めます。HUDは自分の状態名・残りtick・盾残量と、敵の脅威選択先を表示します。他entityの状態は有無だけを示します。
- **練習リセット**: HP/MP、状態、脅威表、castを初期化します。
- **戦闘開始 / 撤退**: 単一の練習sessionを開始し、撤退は次のcore tickで終了します。進行中は経過tickだけを表示し、結果/actor別reportはsession終了後に表示します。KO bodyは床上で区別して描画し、移動/followを止めます。
- CLI `--combat-report`: 複数enemyを使ったKO→蘇生→撤退fixtureを実行し、終了後reportを表示します。詳細は進行中に出しません。
- フィールドとcombatの受入確認: `& .\scripts\verify-field.ps1`（実main sceneをGodot headlessで固定physics frame実行）
