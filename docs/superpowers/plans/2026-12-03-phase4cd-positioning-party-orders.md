# Phase 4C/D Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 4人PTと訓練敵1体でcore所有の位置取り、扇形危険回避、party order、camp/mobile hunting、休憩を実装して自動受入する。

**Architecture:** Rust coreを唯一の判断・状態正本にする。Godotは汎用候補地点のNavigationServer到達可能性とLOSを返し、coreが役割/距離/危険を評価する。CLIは同じcoreへ決定的な簡易空間結果を渡す。

**Tech Stack:** Rust 1.100.1 workspace、Godot 4.7.2 Standard/GDScript、既存Serde JSON、PowerShell検証scripts。

**Spec:** `docs/roadmap/phase4-npc-ai.md`「4C/D今回の確定契約」

## Global Constraints

- 作業対象は現在のcheckout rootのみ。Windows nativeを基準にし、追加worktree/サブエージェントを使わない。
- `healer-duty-core`はGodot APIへ依存せず、CLIとGDExtensionで同じcoreを使う。
- `Cargo.lock`を維持し、ECS/Phase 4E/4F/Phase 5/6の機能を追加しない。
- 既存125件とPhase 1〜4AB回帰を維持し、既存F1〜F6/WASD/skill操作を保つ。
- 自動受入とGUI目視を区別し、GUI目視は未実施でも受入ブロッカーにしない。

## Review Focus

- blocked LOSでも距離内というだけで停止せず、到達可能かつclear LOSの候補を選ぶ — `phase4cd`のrepositionテストとGodot遮蔽main-scene確認で検証する。
- cast開始後にtargetがKO/移動してもAoEの固定予兆を誤って消さず、発動範囲と通常cast中断だけで結果を決める — hazard lifecycle testsで検証する。
- Restが戦闘中/KOに誤適用されたり、Retreat/reset後にorder/予兆が残らない — party lifecycle testsで検証する。
- Tank KO/target消失でDPSが永久停止せず、敵focusと同tickのorder変更が決定的 — AI/party integration testsで検証する。
- Godotの毎frame処理でpathが振動/再計算されず、NPC表示へ内部HP/MP/threatや予兆damageを漏らさない — bounded headless main-scene verificationで検証する。

---

### Task 1: Typed Area Skill and Telegraph Lifecycle

**Files:**
- Modify: `crates/game-core/src/content.rs`
- Modify: `crates/game-core/content/demo.json`
- Modify: `crates/game-core/src/simulation.rs`
- Create: `crates/game-core/src/simulation/hazards.rs`
- Modify: `crates/game-core/src/simulation/combat.rs`
- Test: `crates/game-core/tests/content.rs`
- Test: `crates/game-core/tests/phase4cd.rs`

**Interfaces:**
- Produces: validated `AreaShape::Cone`, optional skill telegraph definition, public telegraph snapshots without damage/timer detail, fixed cast-start origin/facing/activation tick, and AoE damage through existing damage/status/shield/threat/report processing.
- A cone cast activates at its ordinary cast completion. `telegraph_ticks` must be positive and no greater than `cast_ticks`. It resolves against every living hostile inside the fixed cone with clear impact LOS, regardless of the original target's later position or life state.

- [ ] Write content tests for an accepted cone, zero/invalid angle, telegraph longer than cast, and a non-damage AoE skill.
- [ ] Run `cargo test -p healer-duty-core --test content area_telegraph` and observe the expected JSON rejection.
- [ ] Add typed validation and the `enemy_sweep` demo skill; retain ordinary MP/CD/cast charging.
- [ ] Write core tests for snapshot stability, target KO/movement, cancel/KO/session-end cleanup, multiple targets, shield, threat, and report attribution.
- [ ] Run `cargo test -p healer-duty-core --test phase4cd hazard_` and observe the missing/incorrect behavior.
- [ ] Implement hazard storage/trigger/cancel in `simulation/hazards.rs`; reuse the established damage helper per affected target.
- [ ] Run `cargo test -p healer-duty-core --test phase4cd hazard_` and verify all named cases pass.
- [ ] Commit Task 1.

### Task 2: Role Positioning, Facing, and Hazard Avoidance

**Files:**
- Modify: `crates/game-core/src/ai.rs`
- Create: `crates/game-core/src/simulation/ai.rs`
- Modify: `crates/game-core/src/simulation.rs`
- Modify: `crates/game-core/src/space.rs`
- Test: `crates/game-core/tests/phase4cd.rs`

**Interfaces:**
- Produces: `NpcSpatialQuery`, `NpcSpatialCandidate`, `NpcSpatialSnapshot`, destination/range-band/avoidance in `NpcMovementIntent`, and deterministic core facing.
- Candidate sets contain generic sampled positions with adapter-provided reachability/path length/candidate-to-target LOS. The core scores them; a missing reachable/safe/clear candidate yields an explicit stopped/waiting action. Existing no-space CLI calls retain a deterministic all-reachable adapter.

- [ ] Add tests for tank-front/melee-side-or-rear/mage-range-and-LOS/enemy-threat-target selection, deterministic ties, cast stability, and direct movement facing.
- [ ] Run `cargo test -p healer-duty-core --test phase4cd positioning_` and observe the current missing behavior.
- [ ] Add the core candidate/result types and extract existing NPC orchestration into `simulation/ai.rs` without changing the Phase 4A/B public behavior.
- [ ] Add tests for blocked-in-range reposition, unreachable/no-candidate waiting, tank-KO focus fallback, hazard-first safe movement, and attack resumption.
- [ ] Run `cargo test -p healer-duty-core --test phase4cd positioning_` and verify the cases pass.
- [ ] Commit Task 2.

### Task 3: Party Orders, Hunting Modes, and Rest

**Files:**
- Create: `crates/game-core/src/party.rs`
- Create: `crates/game-core/src/simulation/party.rs`
- Modify: `crates/game-core/src/lib.rs`
- Modify: `crates/game-core/src/simulation.rs`
- Test: `crates/game-core/tests/phase4cd.rs`

**Interfaces:**
- Produces: `PartyOrder::{Follow,Wait,Gather,Attack(EntityId),Retreat,Rest}`, `PartyHuntingMode::{Camp,MoveWithPlayer}`, validated `Simulation::set_party_order`/mode APIs, and a derived roster view backed by existing NPC assignments.
- Rest uses fixed ticks at maximum HP 3%/second and maximum MP 5%/second, only outside combat, never revives KO members, and stops on order change or combat start. Active combat Follow/Wait/Gather keep engagement and danger response; Retreat ends the session.

- [ ] Write tests for each order, invalid/KO/disappeared target rejection, in-combat Follow/Wait/Gather/Attack/Retreat, Camp return, MoveWithPlayer follow, and same-tick precedence.
- [ ] Run `cargo test -p healer-duty-core --test phase4cd party_` and observe the order API/behavior failure.
- [ ] Implement `PartyState` as order/hunting metadata only; derive roster from current NPC assignments and use core positions for Wait/Gather/Follow destinations.
- [ ] Write tests for tick-accumulated rest, order cancellation, combat rejection, KO non-revival, retreat/reset cleanup, and determinism.
- [ ] Run `cargo test -p healer-duty-core --test phase4cd party_` and verify the cases pass.
- [ ] Commit Task 3.

### Task 4: CLI Fixtures and Godot Adapter/UI

**Files:**
- Modify: `crates/healer-cli/src/main.rs`
- Modify: `crates/godot-extension/src/lib.rs`
- Modify: `godot/scripts/game_demo.gd`
- Modify: `godot/scenes/main.tscn`
- Modify: `godot/scripts/verify_field.gd`
- Test: `crates/game-core/tests/phase4cd.rs`

**Interfaces:**
- Godot queries core-generated generic candidate positions, annotates reachability/path distance/LOS using NavigationServer and physics, and passes those facts back. Core returns selected world destinations; Godot follows them with bounded path target updates.
- Godot displays colored cone meshes and concise order/movement/rejection state. F5 starts or changes focus to the selected live enemy (fallback training enemy), F6 retreats, and added buttons/keys avoid WASD/F1-F6/skill bindings.
- CLI `--autonomous-combat` continues to exercise the same core skill/tick path and reports hazard avoidance/hits plus unassisted-vs-support outcome and order/rest fixtures.

- [ ] Add CLI tests/fixtures for telegraph dodge and hit, no-support/support difference, camp/mobile movement, rest, and retreat.
- [ ] Run `cargo test -p healer-duty-cli` and verify the fixture output changes match the declared provisional balance.
- [ ] Serialize the space queries/results, party state/order feedback, facing, and public telegraph geometry through the GDExtension without private combat diagnostics.
- [ ] Implement Godot path/LOS annotation, destination following with throttled target updates, colored ground cone rendering, and order controls.
- [ ] Extend `verify_field.gd` to exercise real main-scene role positioning/LOS recovery, AoE warning/avoidance/impact, order/rest/retreat/reset, and synchronization in bounded frames.
- [ ] Run core/CLI focused suites plus `.\scripts\build-godot.ps1`, `.\scripts\verify-godot.ps1`, and `& .\scripts\verify-field.ps1`.
- [ ] Commit Task 4.

### Task 5: Closeout and Full Verification

**Files:**
- Modify: `docs/roadmap/phase4-npc-ai.md`
- Modify: `README.md`
- Modify: `AGENTS.md`
- Test: full workspace/CLI/Godot acceptance commands

- [ ] Record provisional AoE/rest/movement values, exact order controls, automated results, GUI `NOT_RUN` status, and deferred 4E/4F/5/6 work.
- [ ] Run `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`.
- [ ] Run all CLI modes and `cargo tree -p healer-duty-cli`.
- [ ] Run Godot build, bridge verify, real main-scene field verify, headless main-scene launch, Windows export, and exported headless smoke.
- [ ] Run `git diff --check`; review the complete branch diff and preserve generated-output ignore rules.
- [ ] Commit the closeout; push `codex/phase4cd-positioning-party-orders` with a normal push, leaving main at the Phase 4A/B commit.
