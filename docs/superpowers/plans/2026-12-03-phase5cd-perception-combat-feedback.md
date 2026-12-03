# Phase 5C/D Perception and Combat Feedback Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 初期4人PTと訓練敵sceneへ、独立tierの観測投影と許可済み戦闘feedbackを実装する。

**Architecture:** coreがobserver別tier、PerceptionView、event-time projectionを正本として保持する。GDExtensionは型付き投影のみを公開し、Godot HUDはその表示と短い演出を担当する。

**Tech Stack:** Rust workspace / serde_json / godot-rust / Godot 4 GDScript、Windows PowerShell。

**Spec:** `docs/design/phase5cd-perception-combat-feedback.md`

## Global Constraints

- 現在のcheckoutだけで実施し、追加worktree・サブエージェントを使わない。
- HP既存SenseLevelを維持し、MP・状態・敵意・予兆のtierを独立させる。
- 通常gameplay APIにhidden/raw値やdiagnostic fieldを出さない。
- Phase 5E/5F、Phase 6/7は対象外。新しいapproval gateや外部asset/dependencyを足さない。
- Windows GUI目視/OS mouse eventは実施有無を正確に記録する。

## Review Focus

- Basic/None tierのraw MP・status count/source・threat amount・damage予測値の混入。
- TickResultのtier snapshotを使わず、過去eventが後のtier変更で昇格すること。
- SimulationEvent/InternalEffectEventやCleansed/StatusRemovedの二重表示。
- target変更、KO/despawn/reset後に前対象のstatus・log・telegraph visualが残ること。
- 1024x640でログとtier操作が中央field/hotbarを覆うこと。

---

### Task 1: Core typed perception tiers

**Files:** `crates/game-core/src/perception.rs`, `crates/game-core/src/simulation.rs`, `crates/game-core/src/lib.rs`, `crates/game-core/tests/perception.rs`, `crates/game-core/tests/status_effects.rs`, `crates/game-core/tests/threat.rs`

**Interfaces:** Produces `ObservationTier`, `PerceptionAxis`, observer-specific setters/advancers/reset, and redacted PerceptionView fields. Existing `SenseLevel`, `mana()`, `self_statuses()`, and `project_events()` remain compatible.

- [x] Add failing independent-tier tests for two observers, 0-vs-hidden, status deduplication, threat ranking/ties/current target, KO/despawn/reset.
- [x] Run focused tests and confirm failures are missing behavior.
- [x] Implement only the required core projections and observer-state lifecycle.
- [x] Run focused core tests.

### Task 2: Content metadata and telegraph projections

**Files:** `crates/game-core/src/content.rs`, `crates/game-core/src/simulation/hazards.rs`, `crates/game-core/src/simulation.rs`, `crates/game-core/content/demo.json`, `crates/game-core/tests/content.rs`, `crates/game-core/tests/phase4cd.rs`

**Interfaces:** Produces core `PerceivedTelegraph` from the active AreaCastSnapshot and content; visual ID remains stable. Shape is always available; timing/basic and attack/base-damage/precise fields follow the observer tier.

- [x] Add failing optional localized-status metadata and telegraph tier tests (remaining time, cancel, base damage).
- [x] Run focused tests and confirm failures.
- [x] Implement metadata and core projection without Godot timer inference.
- [x] Run focused tests.

### Task 3: Unified event-time combat feedback

**Files:** `crates/game-core/src/simulation.rs`, new focused `crates/game-core/src/simulation/feedback.rs`, `crates/game-core/src/lib.rs`, new `crates/game-core/tests/combat_feedback.rs`

**Interfaces:** Produces observer-specific `PerceivedCombatEvent` entries from one `TickResult`; the result retains tier snapshot and deterministic tick-local sequence. `project_events()` remains unchanged.

- [x] Add failing projection tests for each event family, allowed/hidden values, event-time tiers, stable order, diagnosis exclusion, and duplicate suppression.
- [x] Run focused tests and confirm failures.
- [x] Implement the single projection path using InternalEffectEvent for combat effects and omit raw diagnostics.
- [x] Run focused core tests.

### Task 4: GDExtension API and training controls

**Files:** `crates/godot-extension/src/lib.rs`, `godot/scripts/verify_extension.gd`, `godot/scripts/verify_hud.gd`

- [x] Add failing headless assertions for tier-specific field absence, per-axis set/reset, event projection and diagnostics isolation.
- [x] Run the main-scene verifiers and confirm the new assertions fail first.
- [x] Expose core PerceptionView/feedback dictionaries, individual tier APIs, and event-time result capture; clear projected history on reset/lowered training permissions.
- [x] Run extension and main-scene verifiers.

### Task 5: HUD, combat log, actor feedback, and telegraph reuse

**Files:** `godot/scenes/ui/hud.tscn`, `godot/scripts/ui/game_hud.gd`, `godot/scripts/game_demo.gd`, `godot/scripts/verify_hud.gd`, related actor scene/script files only if required.

- [x] Add failing headless checks for tier settings, target/status clearing, bounded log, no duplicate tick event, numeric display permissions, telegraph ID reuse/removal, effects and 3 viewport layouts.
- [x] Run HUD verifier and confirm missing UI components fail before implementation.
- [x] Implement compact folded practice selectors/log and brief visual feedback from projected data only.
- [x] Run field/HUD/main-scene verifiers; HUD verifies dense Precise-tier layout at all 3 viewports.

### Task 6: Docs, full requested acceptance, commit and push

**Files:** `README.md`, `AGENTS.md`, `docs/roadmap/phase5-combat-ui.md`, `docs/design/phase5cd-perception-combat-feedback.md`.

- [x] Record provisional tier/display rules, operations, completed checks, historical evidence retention, and NOT_RUN GUI/OS mouse status.
- [x] Run fmt, workspace check/clippy/tests, CLI six modes, release extension, extension/field/HUD/main-scene verifiers, Windows export/smoke, and `git diff --check` once at final HEAD.
- [ ] Commit and ordinarily push `codex/phase5cd-perception-combat-feedback`; do not merge to main or create a PR.
