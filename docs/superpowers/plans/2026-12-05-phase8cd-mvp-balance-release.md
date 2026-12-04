# Phase 8C/D MVPバランス・配布 実装計画

> 実装は現在checkoutのWindows native環境でCodexが行う。追加worktree/サブエージェント/追加承認段階を使わない。

**Goal:** 通常fresh startからguardianまでのplayabilityを計測し、save/load回帰を閉じ、Windows MVP release候補を作って自動受入と人手未確認を分離する。

**Architecture:** coreと既存Godot adapterを維持する。CLIに通常CombatRequestを送るbalance scenarioを足し、Godot側は現在Simulationのsave可否を直接確認してからstaged loadを行う。

**Tech Stack:** Rust workspace、Godot 4.7.2 Standard/GDScript、PowerShell、既存Windows export preset。

**Spec:** `docs/design/phase8cd-mvp-balance-release.md`

## Global Constraints

- practice accessは無効、開始時は初期5技能/Base 1/Job 1/感知なし/装備なし/初期walletとする。
- combat、reward、skill、item、progressionの正本は既存core経路を使う。HP/XP/敵数の試験fixture直書きをしない。
- save schema v1、Phase 7/8A計測履歴、通常HUD入力・privacy境界を維持する。
- Windows GUI/OS mouse/render FPSを未実施のままPASS扱いしない。Computer Use起動拒否を回避しない。
- `main`は8ABのまま。作業branch `codex/phase8cd-mvp-balance-release` をcommit/pushし、PR/release/tagは作らない。

## Review Focus

- active combat/cast/request/practice中のload/backup/new gameが既存world/saveを置換しない。`verify-save.ps1`の直接signal/API回帰で固定する。
- backupの読込候補とscene stageが同一snapshotであり、precommit失敗がprimary/backupを壊さない。save storage単体とmain scene verifierで固定する。
- fresh progressionの結果が通常CombatRequest/rewardだけで進み、test-only policyが隠しHPや診断値を通常ゲーム機能へ持ち込まない。`--balance-scenario`で証明する。
- 勝敗比較を独立seed/fixture数とともに報告し、同一replayを独立試行または統計的勝率と扱わない。
- 配布物に必要runtime/PCKとlicenseを含め、新規APPDATAでheadless起動する。保存/再読込は実main scene verifierで確認し、export exe内からGDScript verifierを呼ぶ試みは未成立なら人手GUIへ正確に引き継ぐ。

---

### Task 1: 通常progression balance scenario

**Files:** Extend `crates/healer-cli/src/progression.rs`; modify `crates/healer-cli/src/main.rs`。シナリオ専用PowerShell verifierを`scripts/verify-balance.ps1`に追加する。

**Ruling:** The existing progression module already owns the real field, rewards, item, save and CombatRequest helpers used by this scenario. Keeping the balance runner there avoids extracting and moving that established path while the scenario remains isolated behind `--balance-scenario` and its own test.

- [x] balance scenarioの統合testで初期content状態、4種各solo/pair、通常rewardからlevel/skill/shop/item/equipment/sense、自然respawn後の進行済み支援比較、通常progression後guardian勝利をassertする。
- [x] testを先に追加して旧実装で失敗することを確認した。
- [x] 実field spawn rosterとnormal CombatRequestだけでscenarioを実装し、seed/fixtureと指定集計を出力する。
- [x] `cargo test -p healer-duty-cli`と`--balance-scenario`/PowerShell verifierを実行し、同一fixture replayの決定性を確認した。
- [x] 既存11 CLI modeを変更せず全mode受入を行った。

### Task 2: save/load境界回帰と必要な局所修正

**Files:** Modify `godot/scripts/game_demo.gd`、`godot/scripts/verify_save.gd`、`crates/godot-extension/src/lib.rs`、`crates/godot-extension/src/save_storage.rs`。

- [x] active combat中に通常load/backup signal、直接load API/new game APIを呼ぶ`verify_save.gd` regressionを追加した。
- [x] `_load_from_slot`入口で現coreの`save_allowed`を確認し、postcommit spatial sync recoveryのloadを維持した。
- [x] backup候補のraw snapshotを一度loadし、scene stage後に同じbytesをatomic反映するstorage/APIを追加した。
- [x] normal load、backup restore、precommit failure、postcommit pause/recovery、active combat direct entryの`verify-save.ps1`を通した。

### Task 3: バランス仮値の判断と敗北復帰

**Files:** `crates/game-core/content/demo.json`、必要ならcore/Godotの最小復帰経路、`balance.rs` tests。

- [x] fixtureで4種solo/pair、reward/progression、retreatを計測した。content tuningが必要な再現問題は見つからず、敵/報酬値は変更しなかった。
- [x] 通常敗北からの進行維持にcamp救援が必要なことを確認し、戦闘外救援の報酬/report/progression/inventory/HPMP/KO/Rest境界をtestした。
- [x] save schema v1/content versionを保ち、既存fixture/全workspace testsを回帰確認した。

### Task 4: MVP closeoutとWindows配布

**Files:** Modify `README.md`、`AGENTS.md`、`docs/roadmap/phase8-mvp.md`、本契約、`scripts/verify-balance.ps1`。

- [x] Phase 0〜8 acceptance matrix、自動/headless/syntheticと人手GUI/OS mouse/render FPSの境界、初回プレイ手順、GUI手動check、既知課題/性能/Phase 9+引継ぎを記録した。
- [x] fmt/check/clippy/workspace tests、CLI 11 existing mode + balance、既存7 verifier + balance、release extension/main scene、Windows export、隔離APPDATA headless smokeを実行した。save/loadは実main scene verifier PASS、export exe内のscript verifierは起動後終了しないため`NOT_RUN`とする。
- [x] repo外の`D:\HealerDuty-MVP-8CD-2026-12-05`（47 files / 117,254,112 bytes）と同名ZIP（41,721,881 bytes）を作成。EXE SHA-256 `4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668`、ZIP SHA-256 `63293FCAAF2DE36E7696E2FE81082A6D43F2F95696E3522F052B083A09EF66EA`。必要sidecar/license/source noticesを確認し、展開ZIP headless smoke/隔離APPDATAをPASS、巨大binaryはGitへ入れない。
- [x] `git diff --check`と全差分/acceptance matrixを確認し、`codex/phase8cd-mvp-balance-release`へcommit・通常pushする。main merge/PR/release/tag公開は行わない。
