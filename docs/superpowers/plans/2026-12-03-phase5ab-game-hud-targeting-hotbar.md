# Phase 5A/B ゲームHUD・対象選択・hotbar 実装計画と実績

> **実行ルール:** `superpowers:executing-plans`の手順に沿って、この計画をタスク単位で順に実装する。各タスクはチェックボックスで記録する。

**目的:** 巨大な検証パネルを日本語ゲームHUDへ置き換え、観測境界を保つEntityId対象選択と、content連動の14 skill hotbarを実装する。

**構成:** coreはskill presentation metadataと戦闘状態を所有する。GDExtensionは`PerceptionView`/自己`CombatStatus`を通常表示の正本にし、player用feedbackと明示診断APIを分ける。Godot main sceneはworld/keyboard/UI入力とsimulation adapterを担当し、再利用HUD/party row/skill slot sceneが投影済み辞書を表示する。

**技術:** Rust workspace、Godot 4.7.2 Standard GDScript/Control/Container、Windows PowerShell。

**仕様:** `docs/design/phase5ab-game-hud-targeting-hotbar.md`

## 共通制約

- 現在のcheckout内だけで作業し、追加worktreeを作らず、サブエージェントへ委任しない。
- HP、戦闘状態、skill可否、simulation規則は`healer-duty-core`に置く。
- `PerceptionView`のHP tierを維持し、他actorのMPや隠れたstatus詳細を出さない。
- Godot標準UIを使い、外部asset、font、pluginを必須にしない。
- このbranchは5A/Bに限定し、Phase 6 world rosterと5C-Fを含めない。
- Windows PowerShell手順を記録し、F5/F6、F1-F4/E、1-0/U/M/T/R/Q/Esc、J/K/G/B/C/P、WASD、wheelを維持する。

## 重点レビュー項目

- party rowは`PerceptionView`にMPがなければMP barを作らない。field欠落時にbarが存在しないことを検証する。
- LifeSenseは数値labelのない割合barをparty row/対象panel双方に描画し、exact HPを表示しない。
- actorより手前に地形hitがあれば対象を選択しない。実physics ray経路で検証する。
- HUD操作がworld選択を変えず、button後も移動入力を受ける。実main sceneで両方を確認する。
- self-only skillはplayer EntityId、それ以外は選択EntityIdを使う。queueされたrequestとcore拒否feedbackを検証する。

---

### Task 1: Skill presentation metadataと戦闘feedback投影

**ファイル:**
- 変更: `crates/game-core/src/content.rs`
- 変更: `crates/game-core/content/demo.json`
- テスト: `crates/game-core/tests/content.rs`
- 変更: `crates/godot-extension/src/lib.rs`
- テスト/変更: `godot/scripts/verify_extension.gd`
- テスト/変更: `godot/scripts/verify_field.gd`

**接続仕様:**
- `ContentPack::skills() -> Iterator<(&str, &SkillDefinition)>`を追加し、JSONのoptional `display_name`/`description`は既存fixture向けにID/空文字へfallbackする。
- `HealerCore.skill_presentations() -> Array`は明示的なplayer向け表示metadataを持つskillだけについて、ID、表示情報、target rule、MP、cast/CD/GCD/recovery tick、range、LOSを返す。
- `combat_events()`/`combat_rejections()`はplayer向け安全投影にする。全件の試験診断は`diagnostic_combat_events()`/`diagnostic_combat_rejections()`へ移す。

- [x] metadata値、不正な空metadata、旧JSON fallbackのRustテストを追加し、新API/metadata未実装による想定どおりの失敗を確認する。
- [x] 表示API、player自身のみの拒否feedback、NPC cast/rejectionからexact completion tick/reasonが漏れないGodot bridge検証を追加し、実装前の失敗を確認する。
- [x] `RawSkill`/`SkillDefinition`にoptional metadataとvalidationを追加し、playerが使う14 skillへ日本語名と効果説明を設定する。
- [x] presentation APIと安全なevents/rejections投影を実装し、全件確認を`diagnostic_*`へ分離してverification scriptsを移行する。
- [x] `cargo test -p healer-duty-core`（161 tests）、`cargo test -p healer-duty-gdextension`（0 tests）、`scripts/verify-godot.ps1`を実行し、passを確認する。

### Task 2: Responsive HUDとEntityId対象選択

**ファイル:**
- 作成: `godot/scenes/ui/hud.tscn`、`godot/scenes/ui/party_member_row.tscn`
- 作成: `godot/scripts/ui/game_hud.gd`、`godot/scripts/ui/party_member_row.gd`
- 変更: `godot/scenes/main.tscn`、`godot/scripts/game_demo.gd`、`godot/scripts/field_builder.gd`
- 作成: `godot/scripts/verify_hud.gd`、`scripts/verify-hud.ps1`
- 変更: `godot/scripts/verify_field.gd`

**接続仕様:**
- `GameHud.apply_view(view, selected_entity_id, session_summary, report, party_state, player_combat_status, current_tick)`が投影済み状態を描画する。
- `GameHud.configure_skills(presentations)`がskill表示定義とslot割当を検証し、skill requestやparty row等の操作signalを発行する。HUDはcore規則を呼ばない。
- main sceneの唯一の選択正本は`selected_entity_id`とし、role変換はdemo adapterが行う。

- [x] 実main sceneにHUD、party 4行、対象panel、閉じたpractice panelを組み込み、3 viewportの矩形と中央field領域を検証する。
- [x] anchored panel、半透明背景、HUD rootのmouse IGNORE、操作Buttonのmouse STOP、focus noneを持つ再利用HUD/party row sceneを作る。
- [x] `PerceptionView`からparty rowsと対象panelを投影し、self MPと他actorのstatus有無だけを表示する。
- [x] party row/F1-F4/E/world ray pickを同じEntityIdへ集約する。terrain occlusion、空クリック維持、失効時player fallback、描画専用selection ring、KO選択を実physics経路で検証する。
- [x] 既存field verificationをHUD経由へ移行し、実main sceneでの有限frame受入を完了する。GUIの実クリック伝播とボタン直後の人手移動は`NOT_RUN`。
- [x] `scripts/verify-hud.ps1`と`scripts/verify-field.ps1`がpassすることを確認する。

### Task 3: Skill bar、self状態、practice panel、report参照

**ファイル:**
- 作成: `godot/scenes/ui/skill_slot.tscn`
- 作成: `godot/scripts/ui/skill_slot.gd`
- 変更: `godot/scenes/ui/hud.tscn`、`godot/scripts/ui/game_hud.gd`、`godot/scripts/game_demo.gd`
- 変更: `godot/scripts/verify_hud.gd`、`godot/scripts/verify_field.gd`

**接続仕様:**
- `GameHud.configure_skills(presentations: Array)`は必要なIDとtarget ruleを検証し、`skill_requested(skill_id: String)`を発行する。
- button/keyboard aliasは同じmain sceneの`_submit_skill`経路を通り、self-only targetはpresentation metadataから決める。
- cast/CD表示はplayer `combat_status`とcontent presentationだけを使う。

- [x] 14 slot/key、tooltip、self-only/選択target、CD/GCD/MP hint、cast進捗/cancel、Q aliasの実main scene確認を加える。
- [x] 1-0 primaryとU/M/T/R auxiliaryを`skill_presentations`から構成し、日本語短名/keyを表示する。
- [x] self HP/MP、cast進捗/残秒/target、skill別CD overlay、GCD/recovery/MP不足hintを表示する。requestはdisableしない。
- [x] 訓練damage/poison/resetと詳細AI/tick診断を初期閉状態のpractice/development panelへ移し、F5/F6とJ/K/G/B/C/Pを保つ。
- [x] 戦闘終了reportを簡易panelで参照可能にし、既存field assertionを移行する。
- [x] `scripts/verify-hud.ps1`、`scripts/verify-field.ps1`、core content/extension verificationがpassすることを確認する。

### Task 4: 統合受入、文書、配布

**ファイル:**
- 変更: `README.md`、`AGENTS.md`、`docs/roadmap/phase5-combat-ui.md`、`docs/design/phase5ab-game-hud-targeting-hotbar.md`
- 必要なら変更: `scripts/verify-hud.ps1`、`godot/scripts/verify_hud.gd`

- [x] Rust fmt/check/clippy/workspace tests、CLI 6 mode、Godot build/extension/field/HUD/main scene、Windows export/smokeを実行する。
- [x] test件数/所要時間、3 viewport結果、GUI `NOT_RUN`の理由、起動方法、key map、暫定layout、Phase 5/6の残作業をREADME、roadmap、設計契約に記録する。
- [x] `git diff --check`と最終diff reviewを完了し、変更は現在のfeature branchへ通常commit/pushできる状態にした。

## 実行記録

- 作業はproject `AGENTS.md`の指定どおり現在checkout内で行う。最終reviewもサブエージェントを使わず自己reviewで記録する。
- ユーザーはfeature branchのcommit/pushを明示しているため、配布先は`codex/phase5ab-game-hud-targeting-hotbar`。mainにはmergeしない。

## 受入記録

- Rust workspace: fmt/check/clippy pass、166 tests pass。CLI default/internal/combat/combat-internal/combat-report/autonomous-combatの6 mode pass。
- Godot: release build、extension verify、field verify、HUD verify、main scene有限frame、Windows exportおよびexport smoke pass。今回のAPI境界修正後もfmt/check、release build、extension verify、HUD verify pass。HUD verifyは1024x640/1280x720/1920x1080、player presentation 14技能、NPC/練習skill非公開、情報境界、targetingを確認。
- Windows GUI視認と人手操作、OS mouse event注入は`NOT_RUN`。Computer Use APIの初期化でNode.js 22.14が要件の22.22以上を満たさなかった。mouse filterとsignal配線はheadlessで検査したが、実画面の視認性やクリック後の移動操作を保証しない。
