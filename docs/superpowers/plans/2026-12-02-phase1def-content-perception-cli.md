# Phase 1D/E/F Implementation Plan

> **For agentic workers:** This plan is executed inline in the current Windows checkout. No worktree or sub-agent is used. Steps use checkbox syntax for tracking.

**Goal:** Add a small validated JSON content pack, observer-scoped HP perception and event projection, and a deterministic CLI scenario shared with the Godot demo.

**Architecture:** `healer-duty-core` owns the embedded content loader, skill-to-command mapping, per-observer sense stage, `PerceptionView`, and event projection. The CLI and GDExtension use that same core and embedded JSON. The Godot script renders only dictionaries translated from `PerceptionView` and projected events.

**Tech Stack:** Rust 1.100.1, serde/serde_json/serde_path_to_error, godot-rust 0.5.6, Godot 4.7.2 Standard, PowerShell.

**Spec:** `docs/roadmap/phase1a-design-foundation.md`, `docs/design/combat-and-perception.md`, `docs/design/technical-architecture.md`, and the accepted Phase 1D/E/F requirements supplied for this implementation.

## Global Constraints

- Work only in the current checkout; do not create a worktree or delegate to sub-agents.
- Keep `healer-duty-core` independent of Godot and keep it as the sole HP and simulation-state authority.
- Keep the existing Rust toolchain, godot-rust API level, and tracked `Cargo.lock`.
- Use JSON type and semantic validation; do not add a JSON Schema framework, arbitrary DSL, unsupported effects, or empty profession implementations.
- Do not expose raw exact HP or raw internal events to the Godot UI.
- Keep Phase 2 movement/collision/navigation and Phase 3 full skill casting/cooldown/cost/target rules out of scope.
- Record Phase 0 history and distinguish implemented behavior from unimplemented follow-up work.

## Review Focus

- Malformed JSON, wrong field types, missing fields, zero/out-of-range amounts, unknown effects, duplicate IDs, and missing references must return file and actionable path/location errors.
- An observer must never receive exact HP for another entity before precision unlock; percentage observations must not contain current/max values.
- Self HP remains exact, and unknown/deleted observers or targets must produce explicit errors; despawn must remove observer state and the entity from views.
- Non-precise event projections must omit actual damage/healing amounts; precise projections may include them.
- Godot's public API must have no exact-HP/status snapshot getter, while healing, damaging, queue/tick/clamp behavior, and old WASD movement remain operational.

---

### Task 1: Typed JSON content and command mapping

**Files:**
- Create: `crates/game-core/content/demo.json`
- Create: `crates/game-core/src/content.rs`
- Create: `crates/game-core/tests/content.rs`
- Modify: `crates/game-core/Cargo.toml`, `crates/game-core/src/lib.rs`

**Interfaces:**
- Produces `ContentPack::load_json(file, source)`, `ContentPack::embedded_demo()`, `ContentPack::command_for(skill_id, target)`, and path/location-bearing `ContentError`.
- The initial content defines `basic_heal -> heal_small (25)` and `practice_damage -> damage_small (15)`.

- [x] Write tests for the valid pack, skill command mapping, and each malformed/semantic validation class.
- [x] Run the content tests and confirm they fail because the API is missing.
- [x] Implement the typed loader, embedded demo, duplicate/reference checks, and Damage/Heal-only lowering.
- [x] Run `cargo test -p healer-duty-core` and confirm the new and existing core tests pass.

### Task 2: Perception views and event projections

**Files:**
- Create: `crates/game-core/src/perception.rs`
- Create: `crates/game-core/tests/perception.rs`
- Modify: `crates/game-core/src/lib.rs`, `crates/game-core/src/simulation.rs`

**Interfaces:**
- Produces `SenseLevel::{Untrained, LifeSense, Precise}`, `PerceptionView`, typed HP observations, and `Simulation::{set_sense_level, advance_sense_level, perception_view, project_events}`.
- LifeSense rounds HP percentage to nearest integer; self observations remain exact at every stage. Observer state is removed on despawn.
- Projected damage/heal events include the amount only when the observer is precise or the target is the observer.

- [x] Write tests for per-observer isolation, all three levels, self, unknown/deleted IDs, despawn cleanup, rounded percentages, and hidden/visible projected amounts.
- [x] Run the perception tests and confirm they fail because the API is missing.
- [x] Implement the smallest typed projection over the current HP and Damage/Heal events.
- [x] Run `cargo test -p healer-duty-core` and confirm all core tests pass.

### Task 3: Godot adapter and headless acceptance

**Files:**
- Modify: `crates/godot-extension/src/lib.rs`
- Modify: `godot/scripts/game_demo.gd`, `godot/scripts/verify_extension.gd`

**Interfaces:**
- The adapter loads `ContentPack::embedded_demo`, exposes a `PerceptionView` dictionary and projected events, and queues JSON-defined heal/damage commands.
- Remove `current_hp`, `maximum_hp`, and raw `status_text` methods. Retain current tick and queue/tick control.
- The demo starts untrained; button/F advances Untrained → LifeSense → Precise. Q/heal and verification damage work before unlock; WASD movement stays unchanged.

- [x] Update headless verification to check missing exact-value keys at each tier, self exact values, hidden/visible projected event amounts, command queue timing, and HP clamps.
- [x] Run the Godot verification script to capture the expected missing-method/view checks before adapter changes.
- [x] Implement the adapter and GDScript view renderer; remove legacy getters and gating flags.
- [x] Build and run `scripts/verify-godot.ps1`; confirm all tier and command assertions pass.

### Task 4: Deterministic Phase 1F CLI scenario

**Files:**
- Modify: `crates/healer-cli/src/main.rs`

**Interfaces:**
- The default CLI scenario uses embedded content and core `Simulation`/`PerceptionView` for multiple entities, observers, levels, commands, ticks, and projected events.
- `--internal` is the explicit diagnostic mode for raw core snapshots/events; default output is observer-facing only.

- [x] Add a scenario result and test repeat equality, progression through all levels, content-driven commands, and projected event privacy.
- [x] Run CLI tests and confirm the new scenario contract fails before implementation.
- [x] Implement deterministic player-facing output and explicit internal diagnostic output.
- [x] Run `cargo test -p healer-duty-cli`, `cargo tree -p healer-duty-cli`, and `cargo run -p healer-duty-cli`.

### Task 5: Contract records and full Windows verification

**Files:**
- Modify: `README.md`, `docs/roadmap/phase1a-design-foundation.md`, `docs/design/combat-and-perception.md`

- [x] Record Phase 1D/E/F implemented behavior, thresholds, JSON Schema decision, unimplemented data domains, and Phase 2/3 exclusions.
- [x] Run formatting, workspace check, workspace clippy, workspace tests, CLI, Godot build/verification, main-scene headless smoke, Windows export, and exported headless smoke; record duration, counts, and failures.
- [x] Run `git diff --check`, review the diff and generated-file status, commit on this feature branch, then perform a normal push. Do not merge the feature branch to main.
