# TaskHub #934 — Phase 2-C skill system closeout

## Scope and outcome

TaskHub #934, parent #911. Shared design #67 rev.1, #933 integration evidence comment #2462, and review #2411 were consulted. Main base was `c85f0d309486102dca8dad44e7e75a27318b1fbd`; implementation branch starts from that commit.

Implemented typed job/rank skill records, class/job skill trees and inheritance, rank/node prerequisites, owner-job JobLv checks, shared skill point balance with per-job earned/spent history, learned versus selected use rank, core-side atomic learning/use validation, Godot/Lua projections, and save schema v6 migration from v1-v5. The stale Phase 2-B job-level check now uses each node's owner job. Previous-job nodes are retained as IDs and are not re-priced using current content.

The fixed reference was rAthena `1c3305835acb7387463b9e1395c2b58082bc8a1b`; only spec structure/numeric facts were consulted. No GPL code or DB text was copied. Existing demo skill/perception content remains intact. Perception grants carry a separate `perception_extension` domain for future tree layout.

## Automated evidence

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| rank learning/selection and combat use fixture | PASS |
| Acolyte/Priest owner-job level, inheritance, and job ledger fixture | PASS |
| save schema v5 to v6 point/rank migration fixture | PASS |
| content rank 1-10, rank prerequisites, inheritance, and perception-domain fixture | PASS |
| `cargo test --workspace -- --quiet` | PASS, 388 passed / 0 failed |
| Existing CLI mode regression | PASS, 12: default, `--internal`, `--combat`, `--combat --internal`, `--combat-report`, `--autonomous-combat`, `--field-scenario`, `--hunting-scenario`, `--boss-scenario`, `--progression-scenario`, `--save-scenario`, `--balance-scenario` |
| Windows release GDExtension build | PASS, `scripts/build-godot.ps1` from the VS 2022 x64 developer environment; DLL copied to ignored `godot/bin` |
| `scripts/verify-godot.ps1` | PASS, extension loaded and current player skill presentations projected |
| `scripts/verify-progression.ps1` | PASS, actual main scene field reward, learned skill request, progression and report fixture |
| `scripts/verify-save.ps1` | PASS, save/backup/restore and restored battle; tick 31, party 4, field actors 13 |
| `scripts/verify-hud.ps1` | PASS, hotbar/privacy/selection and 1024x640, 1280x720, 1920x1080 layout fixtures |
| Windows GUI目視 / OS mouse | NOT_RUN |

The release verifier set checks packaged code through the working tree's ignored Godot binary output, but no Windows export was produced. GUI目視/OS mouse acceptance remains separate.

## Deliberate follow-up

The default `demo.json` still contains existing temporary gameplay skills; it does not claim to reproduce the full RO Acolyte/Priest skill catalogue. The `AL_HEAL` rank-10 content fixture validates the common contract and is not a production balance fixture. Full Acolyte skill definitions/effects, full Priest skill definitions/effects, final numeric audit for individually uncertain ranks, and player-facing job change UI remain in their planned later phases. No user save file was modified.
