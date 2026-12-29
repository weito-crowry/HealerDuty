# Phase 3-E 受入証跡

TaskHub #962。設計契約は[`phase3e-prerenewal-magic-connection.md`](../design/phase3e-prerenewal-magic-connection.md)。実装と検証の結果を追記する。

## 受入条件

- [x] `magic_bolt`と`caster_bolt`だけを明示指定し、content validationでhostile単体Damage以外への誤指定を拒否する。未指定Damage、回復、支援、area、物理攻撃の既存意味を保つ。
- [x] MATK status range、weapon/equipment加算、exclusive roll、skill amount/rank scaling、hard→soft MDEF、minimum 1をgolden vectorsで固定する。
- [x] hard MDEF >100の負intermediate、u64 component overflow、i128 defense overflow、RNG widthの2^32境界、u32 final damage境界を検証する。実戦formula errorは`CombatFormulaOutOfRange` cast cancelになり、MP/effectを部分適用しない。
- [x] ordinary `UseSkill`からcore formulaを通し、共通damage/report/event経路とGodot live feedbackを確認する。決定的roll入力の再現性をunit testで確認する。
- [x] actor/target/faction/range/LOS/MP/cast/cooldown validation、cast movement/target cancel、同tick順序を既存core/Godot regressionで確認する。
- [x] save schema v6を維持し、既存Godot projectionとLua typed skill requestを保つ。
- [x] 既存4 CLI scenario、Rust workspace、Windows GDExtension、Godot headless verifier一式を実行して結果を記録する。GUI目視/OS mouseは自動結果と分ける。

## 実行結果

| 確認 | 結果 |
|---|---|
| formula/content/combat golden tests | PASS。magic unit 6件、content適用規則、通常Damage/report統合、overflow cast completion/no-partial-effectを確認 |
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace` | PASS、警告なし |
| `cargo test --workspace --quiet` | PASS、全test binary、失敗0 |
| CLI `--autonomous-combat` | PASS、支援なしDefeat/支援Victory、normal damage、repeatable profiles |
| CLI `--progression-scenario` | PASS、INT+3でmagic_bolt 20→23、schema v6 roundtrip |
| CLI `--balance-scenario` | PASS、scenario/replay一致、guardian HP deficit/healer MP spent=243/154 |
| CLI `--boss-scenario` | PASS、支援OFF/ON replay一致 |
| Windows x64 GDExtension build | PASS、Visual Studio 2022 x64 DevCmd、release DLL配置 |
| Godot headless verifier suite | PASS、25/25。extension、field、HUD、balance、boss、progression、save、field-roster、camp-recovery、pause、8G/H/I-A/I-B/I-C/K/L/L-live/M/N-C/N-D/N-E/N-F/N-G/N-H |
| `git diff --check` | PASS。Gitは一部LFをCRLFへ正規化するnoticeのみ |
| Windows GUI/OS mouse/render FPS | NOT_RUN |

## 結果

Pre-Renewal魔法formulaを既存通常skill/castへ接続した。MDEF内容fieldは未導入なので、実戦combatのhard MDEF入力は契約どおり0。pure APIはhard MDEFをcapせず、101でsigned負値を保ってsoft stage後にminimum 1へ進む。u64 MATK/MDEF、i128 checked defense、u32 RNG width/final damageの境界をpure testで固定し、final damageがcore u32 pathへ入らないcastを`CombatFormulaOutOfRange`でcancelしてMP/HPを変えないintegration testを追加した。

`magic_bolt`/`caster_bolt`だけがformula指定を持つ。Healerの回復/支援、practice/physical attack、area damage、ほかの未指定skillは従来のfixed damage/effect semanticsを通る。hard MDEF/weapon MATK/equipment MATKのcontent fieldは未導入のため、実戦入力は0。既存effective statsからsoft MDEFとstatus MATKを得る。save schema v6に変更なし。Godot/Lua projection fieldを追加せず、Godot phase8L live-combat headless testで未習得感知のtargetへmagic bolt damage feedbackを確認した。

Godot headless 25 verifierのうち25件すべてがexit 0。Windows GUI、OS mouse、実機render FPSは未実施。
