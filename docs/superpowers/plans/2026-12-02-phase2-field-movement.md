# Phase 2 フィールド移動 実装計画

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rust coreを位置の正本として保ちながら、4人PTが衝突とNavMeshを使って仮森林を移動できるPhase 2を実装・検証する。

**Architecture:** `healer-duty-core`に有限なengine非依存座標、atomicな位置commit、距離/SpaceQuery境界を追加する。GDExtensionがEntityIdとGodot bodyの位置・LOS結果を橋渡しし、実main sceneがprimitive field、CharacterBody3D、NavigationAgent3D、カメラ、HUDを実行する。

**Tech Stack:** Rust 1.100.1、Godot 4.7.2 Standard、godot-rust 0.5.6/api-4-7、PowerShell、既存Cargo workspace。

**Spec:** `docs/roadmap/phase2-field-movement.md` と既存 `docs/roadmap/phase1a-design-foundation.md`、`README.md`、`docs/design/technical-architecture.md`。

## Global Constraints

- 変更対象は現在のcheckout rootのみ。worktreeを追加せず、sub-agentへ委任しない。
- coreはHP・simulation状態・確定位置の唯一の正本であり、Godot crateやengine APIへ依存させない。
- Rust 1.100.1、godot crate 0.5.6/api-4-7、追跡済みCargo.lockを維持する。
- 既存のPhase 1 HP/content/perception/CLI操作とUI情報境界を保つ。
- 64m×64mの仮森林、Godot X右/Y上/-Z前、1 unit=1m、足元原点、有限f32座標、3D Euclidean距離を使う。
- 衝突解決後のparty位置をまとめてcoreへcommitし、その後にcore fixed tickを進める。
- クリック移動、敵/戦闘AI、Phase 3 skill cast、Phase 4 party指示、ECS導入を行わない。
- headless navigation検証は実main sceneを使い、有限数のphysics frameで終了する。
- Windows native PowerShell利用手順をREADMEへ記録し、生成物・ローカル絶対パスをcommitしない。

## Review Focus

- NaN/Infinity、unknown/deleted/duplicate EntityIdを含むposition batchは全件拒否し、worldを部分更新しない（Task 1 core tests）。
- 3D距離の同一位置、上限と等しい距離、上限超過、LOS clear/blockedを区別する（Task 1 `spatial_query` tests）。
- 4役のEntityIdとGodot bodyの対応が安定し、位置同期でHP投影にraw HPが混入しない（Task 2 extension verification）。
- 移動中にNavigationAgentが毎tick targetを再設定せず、到達不能時に停止し、NavMesh経路が壁を迂回する（Task 4 field verification）。
- HUD操作がWASD/zoomと競合せず、境界・地物との物理衝突で場外へ抜けない（Task 4 field verification）。

---

### Task 1: Core WorldPosition、commit、距離とquery境界

**Files:**
- Create: `crates/game-core/src/space.rs`
- Create: `crates/game-core/tests/spatial_query.rs`
- Modify: `crates/game-core/src/world.rs`
- Modify: `crates/game-core/src/simulation.rs`
- Modify: `crates/game-core/src/lib.rs`

**Interfaces:**
- `WorldPosition::try_new(x: f32, y: f32, z: f32) -> Result<WorldPosition, WorldPositionError>`、`ZERO`、`x/y/z()`、`distance_to(other) -> f64`。
- `EntitySnapshot::position() -> WorldPosition`。
- `Simulation::spawn_entity_at(health, position)`。既存`spawn_entity(health)`はoriginでの挙動を維持する。
- `Simulation::commit_space_positions(&[(EntityId, WorldPosition)]) -> Result<(), PositionCommitError>`。unknown、duplicateを全件検証後にEntityId昇順でatomic適用する。
- `SpaceQuery::line_of_sight(from, to) -> bool`、`Simulation::evaluate_target_space(source, target, max_distance_m, query) -> Result<SpatialQueryResult, SpatialQueryError>`。有限・非負rangeのみ受け入れ、距離は3D、range境界はinclusive、範囲外ならLOSはNotQueried。

- [x] **Step 1: 座標、commit、距離/queryの失敗テストを追加する。**
  - `world_position_rejects_non_finite_components`: finite値を保存し、NaN/+Inf/-Infを拒否する。
  - `position_commit_rejects_invalid_batches_atomically`: unknown/deleted/duplicate IDを含むcommitで一部だけが更新されない。
  - `target_space_uses_three_dimensional_inclusive_range`: 同一位置距離0、3D距離、rangeと等しい値はwithin、少し超えればoutsideを確認する。
  - `fixture_space_query_distinguishes_clear_and_blocked_rays`: fixtureでLOSを分け、同じ入力列のsnapshot再現性も確認する。
- [x] **Step 2: coreの空間testを実行して未実装API由来の失敗を確認する。**

Run: `cargo test -p healer-duty-core --test spatial_query`

Expected: 新API未実装によりcompile/test failure。

- [x] **Step 3: `space.rs`とWorldState/Simulationを実装する。**
  - snapshot entityにWorldPositionを追加する。
  - commit前にbatch全件を検証し、成功時だけID順に位置を反映する。
  - query resultにdistance、within-range、LOS Clear/Blocked/NotQueriedを含める。
- [x] **Step 4: coreの既存・追加testを実行する。**

Run: `cargo test -p healer-duty-core`

Expected: core全test PASS。旧entity/HP/tick契約は維持される。

### Task 2: GDExtension roster/position/space bridge

**Files:**
- Modify: `crates/godot-extension/src/lib.rs`
- Modify: `godot/scripts/verify_extension.gd`

**Interfaces:**
- `HealerCore::party_entities() -> VarArray`は`player/tank/melee_dps/magic_dps`と一意なcore IDを返す。
- `HealerCore::commit_party_positions(PackedVector3Array) -> bool`はroster順に座標を変換しcore batch commitする。
- `HealerCore::party_positions() -> PackedVector3Array`はcore canonical positionをroster順に返す。
- `HealerCore::evaluate_target_space(source_id, target_id, range_m, line_of_sight_clear) -> VarDictionary`はGodot raycast adapter結果をcoreのSpaceQueryへ渡す。
- `perception_view`, `observed_events`, `queue_heal`, `queue_damage`, `advance_fixed_tick`の公開契約は維持する。recovery targetはtank。

- [x] **Step 1: extension verifierへ4役mapping、位置同期、LOS/range境界、Phase 1 privacy回帰assertionを追加する。**
- [x] **Step 2: verifierを実行し、新API未実装による失敗を確認する。**

Run: `.\scripts\build-godot.ps1` then `.\scripts\verify-godot.ps1`

Expected: build succeeds; verifier reports the new bridge contract failure before implementation.

- [x] **Step 3: HealerCoreへ4 entity rosterとspace adapter bridgeを実装する。**
- [x] **Step 4: extension verifierを実行してPhase 1と新bridgeの両方を確認する。**

Run: `.\scripts\build-godot.ps1` then `.\scripts\verify-godot.ps1`

Expected: `GODOT_EXTENSION_OK`、4 IDs unique、position commit/readback、clear/blocked/range tests PASS、HP tier/event privacy PASS。

### Task 3: Primitive field、CharacterBody3D、InputMap、カメラとHUD

**Files:**
- Create: `godot/scripts/field_builder.gd`
- Create: `godot/scripts/verify_field.gd`
- Create: `scripts/verify-field.ps1`
- Modify: `godot/scripts/game_demo.gd`
- Modify: `godot/scenes/main.tscn`
- Modify: `godot/project.godot`

**Interfaces:**
- `FieldBuilder.build(root: Node3D) -> NavigationRegion3D`は地面/草地/道/木/岩/遺跡/境界のscene nodesとcollisionを生成し、同じstatic geometryからNavigationMeshを一度bakeする。
- `game_demo.gd`は`_movement_input_direction() -> Vector3`でInputMap WASDを取得し、カメラ水平basisへ変換・正規化する。
- Playerは足元原点のCharacterBody3D、collision後に`move_and_slide()`を行う。
- カメラはorthogonal斜め視点、playerへ平滑追従、ホイールzoomを初期値12〜36でclampする。
- HUDはPhase 2タイトル/案内を表示し、F/Q/検証damageとPerceptionView表示を保つ。

- [x] **Step 1: 実main sceneをinstantiateするfield verifierと有限実行PowerShell scriptを作り、Player型、camera projection、InputMap action、Phase 2 titleの失敗assertionを追加する。**
  - verifierは`main.tscn`をロードし、複製実装を持たない。
- [x] **Step 2: `verify-field.ps1`を実行し、現行flat sceneの不足条件で失敗することを確認する。**

Run: `.\scripts\verify-field.ps1`

Expected: fixed frame limit内で終了し、Player/Camera/InputMap/title assertionのいずれかが失敗する。

- [x] **Step 3: field generator、InputMap、CharacterBody3D移動、HUD/カメラを実装する。**
  - 初期マップは64m×64mのprimitive scene generation。
  - physics collision shapeをNavMesh bake sourceとしてgroup登録する。
  - movement target/intentと衝突後positionを別々に扱う。
  - HUD hover/focus中にfield inputが発火しない境界を守る。
- [x] **Step 4: Godot headlessでmain sceneを短時間起動し、scene parse/load errorがないことを確認する。**

Run: `& .\tools\godot\Godot_v4.7.2-stable_win64.exe --headless --path .\godot --quit-after 8`

Expected: exit 0、GDExtension load後にscene initialization errorなし。

### Task 4: 3仲間のNavigationAgent、position commit、実main scene受入

**Files:**
- Modify: `godot/scripts/game_demo.gd`
- Modify: `godot/scripts/field_builder.gd`
- Modify: `godot/scripts/verify_field.gd`

**Interfaces:**
- `game_demo.gd`はplayer/tank/melee/magicをそれぞれCharacterBody3Dとして保持し、EntityId rosterとNodeをroleで対応付ける。
- 仲間は異なるfollow offset、stop distance、更新位置差、最低target update間隔を持ち、path進行は毎physics frame進める。
- 移動解決後に4 bodyの位置を`commit_party_positions`で一括同期し、成功後だけ`advance_fixed_tick`する。
- `verify_field.gd`は実`main.tscn`をinstantiateしてfixed physics framesとInputMap操作を使う。`verify-field.ps1`はGodotをheadlessで有限実行する。

- [x] **Step 1: `verify_field.gd`を作成し、main sceneからNavMesh obstacle path、LOS raycast、camera/input/physics boundaryを観測するassertionを書く。**
  - NavMesh上でruinの反対側へ向くagentのpathが障害物外側へ迂回する。
  - collision付きbodyを地物とマップ境界へ動かしても内部にとどまる。
  - 実physics raycastが遮蔽物ありではblocked、なしではclearをcore adapterへ渡す。
  - orthographic設定とzoom下限/上限、4人のHP privacyを検査する。
- [x] **Step 2: verifierを実行し、未実装のparty/nav/field条件で失敗することを確認する。**

Run: `.\scripts\verify-field.ps1`

Expected: finite physics-frame timeout; missing party/follow/nav assertions fail with named output.

- [x] **Step 3: 3仲間をNavigationAgent3DとCharacterBody3Dで生成し、Godot raycast/position bridgeを実sceneから呼ぶ。**
  - target更新は目標移動差または最低更新間隔に限定し、毎tick再targetしない。
  - 到達、到達不能、停止距離を区別し、異なるformation offset/avoidanceを設定する。
  - 初期位置同期と、全body physics解決後・core tick前の位置batch commitを行う。
- [x] **Step 4: `verify-field.ps1`を再実行し、field movement/nav/LOS/headless acceptanceを確認する。**

実測: 2026-12-02、`FIELD_VERIFY_OK`、exit 0、最終CRLF再確認12.35秒。実main sceneの固定physics frameでparty 4体、field collision、壁を迂回するNavMesh path、3仲間の別offset追従と到達不能停止、LOS clear/blocked、camera/input、core位置同期、移動中min spacing 0.70mを確認した。未実装queryによるGDScriptエラーでprocessが残ったREDを受け、verifierに1200 physics-frame watchdogとPowerShellの90秒process timeoutを追加した。

Run: `.\scripts\verify-field.ps1`

Expected: exit 0、`FIELD_VERIFY_OK`、遮蔽あり/なし・迂回path・collision・境界・camera/zoom・4体位置sync assertions PASS。

### Task 5: Phase 1 closeout、Phase 2 evidence、workspace/CLI/export verification

**Files:**
- Modify: `AGENTS.md`
- Modify: `README.md`
- Modify: `docs/roadmap/phase1a-design-foundation.md`
- Modify: `docs/roadmap/phase2-field-movement.md`
- Modify: `docs/design/technical-architecture.md`
- Modify: `godot/project.godot`

- [x] **Step 1: Phase 1 ID説明を`validate_id`に一致させ、Phase 1A〜F closeoutを記録する。**
  - 空/空白のみのIDを拒否すると記録し、小文字ASCII制限を事実として残さない。
  - 既存のPhase 0/1 test/evidenceは歴史的記録として維持する。
  - READMEとAGENTSの現在段階をPhase 2へ更新する。
- [x] **Step 2: READMEにGodot GUI起動コマンドとWASD/F/Q/zoom操作、field verifyコマンドを記録する。**
- [x] **Step 3: Phase 2実装範囲・決定点・実測時間・test件数・未実施GUI目視をroadmapへ記録する。**
- [x] **Step 4: 最終Windows native検証を一巡する。**

Run in order:

```powershell
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p healer-duty-cli
cargo run -p healer-duty-cli -- --internal
.\scripts\build-godot.ps1
.\scripts\verify-godot.ps1
.\scripts\verify-field.ps1
& .\tools\godot\Godot_v4.7.2-stable_win64.exe --headless --path .\godot --quit-after 8
.\scripts\export-windows.ps1
& .\godot\export\HealerDuty.exe --headless --quit-after 8
git diff --check
```

Expected: all commands exit 0; report actual test counts and elapsed time; GUI目視はNOT_RUN if not performed.

最終測定（2026-12-02）: `cargo fmt --all -- --check` 0.57s、`git diff --check` 約0.4s、`cargo check` 7.47s、clippy 1.35s、workspace test 50.76s（36件）、CLI default/internal 2.94s/0.25s、Godot build/extension verifier/field verifier 1.41s/0.62s/11.67s、main scene 0.63s、Windows export 22.48s、exported smoke 1.64s。各検証の累計は約101.9s（CRLF変換後の最終field再確認12.35sは別途）。clippyがtest fixtureのunit-struct Default構築を検出したため直接構築へ修正し、clippyとworkspace testをPASSさせた。

- [x] **Step 5: current checkout diff/generated-file statusを確認し、Phase2をcommitして通常pushする。**
  - Commitは`codex/phase2-field-movement`上に作る。
  - mainへPhase2をmergeしない。PRは作成しない。
