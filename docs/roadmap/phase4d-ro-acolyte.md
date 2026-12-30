# TaskHub #988 — RO Phase 4-D 防御・パッシブ・状態解除

実装対象はRO Acolyte技能のTaskHub段階であり、既存のNPC AI Phase 4-Dとは別管理。開始mainは`c3b1f487df7be48a136b54c08ad7e9f4d5d4beae`、branchは`taskhub-988-phase4d-defense-passive-cleanse`。設計照合にはTaskHub #970 attachment #77 rev.3、#974 review #2700 / close #2701、#978 review #2674を参照した。固定sourceはrAthena Pre-RE `1c3305835acb7387463b9e1395c2b58082bc8a1b`。

詳細な式、source上のrank/timing/対象、HealerDutyでの整数順、暫定cell-to-meter対応、意図した差異は[設計記録](../design/phase4d-ro-defense-passive-cure.md)を参照。

## 実装内容

- AL_DPとAL_DEMONBANEをpassive/learned-rankとして実装。selected rankは効果へ影響せず、active `CombatRequest`からの要求は拒否する。
- AL_DPのsoft DEF加算、AL_DEMONBANEのplayer physical attack加算を通常攻撃とcontent指定physical skillへ接続。Demon Baneは防御計算前、Angelus/Signum/DPは記録したsoft DEF段階へ適用し、criticalのDEF無視、magic/MDEF、Heal/AGI経路は維持。
- AL_ANGELUSはself/party範囲、rank別SP・DEX cast reduction・ACD・30秒/rank duration、status replaceを実装。
- AL_CRUCISはDemon/検知Undeadのself AoE、rank/level差成功率、失敗・成功、permanent status、KO cleanupとsave/loadを実装。rAthenaがhard DEFを下げる一方、依頼範囲に従いHealerDutyではsoft DEFを下げる。
- AL_CUREはSilence/Blind/Confusion/BiteScarのみ解除する。未整備の4 statusはidentity/projectionと解除を実装し、他statusは維持。
- Godot skill projection/HUDとLua routine projectionでactive/passiveとlearned rankを表示。passiveはhotbarからrequestを発行せず、Lua skill contextでも`ready=false`とし、player behavior resolverがrequestを拒否する。save schemaは変更しない。

## 自動受入

2026-12-30に現在branchで実行。

| 実行 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace` | PASS、全workspace suite |
| `cargo test -p healer-duty-core phase4d -- --nocapture` | PASS、Phase4-D 3件 |
| `cargo run -p healer-duty-cli -- --progression-scenario` | PASS |
| `scripts/build-godot.ps1`（Visual Studio 2022 x64 native environment） | PASS、Windows Release GDExtension build/copy |
| `scripts/verify-godot.ps1` | PASS |
| `scripts/verify-hud.ps1` | PASS、passive rank表示・request非発行を含む |
| `scripts/verify-progression.ps1` | PASS |
| `scripts/verify-save.ps1` | PASS |
| `git diff --check` | PASS |
| Windows GUI目視 / OS mouse | NOT_RUN |

Core Phase4-D testsはformula round/truncate、Demon/Undead・ordinary・player/NPC境界、passive未習得/習得/selected rank独立、rank1/10通常hit/critical、physical skill、Angelus rank/timing/SP/area/LOS/replace、Signum rank/timing/SP/rate/eligible target/LOS/fail/success/permanence/KO/save、Cureの対象status限定解除と他status維持、routine passive projection/ready/request境界を確認する。自動検査からGUI目視やOS mouse受入を推定しない。

## 提出状態

PRは`main`向けにopenで提出する。自己mergeは行わない。TaskHub #988には設計/受入証跡、実装概要、検証結果、review依頼を記録して`review_pending`へ進める。

## TaskHub #990 — Phase 4-E1 Holy Light / Ruwach

開始点はclean `main` `ccd8727c5392f80be12670709a1cd6e3729e9181`。既存checkout上のbranch `taskhub-990-phase4e1-holy-light-ruwach`で実装。設計は[#970 attachment 77 rev3](../design/phase4e1-holy-light-ruwach.md)とTaskHub #974、#988 review #2743 / closeout #2744を参照。sourceはrAthena Pre-RE `1c3305835acb7387463b9e1395c2b58082bc8a1b`。

### 実装

- `AL_HOLYLIGHT` rank1はSP15、base cast 2,000ms、既存DEX短縮、ACD/GCD/recovery 0。range 9 cell→9mは仮mapping。共通Pre-Renewal magicのMATK range、stat-derived MDEF、Holy attacker attribute rowへ125% rank powerを通す。
- pinned `core.hpp`で`OFFICIAL_WALKPATH`が既定有効なため、damage castの一般cast-end checkに従いrequest時と完了時にfresh clear LOSを要求する。完了直前にLOSが遮られればcancelしてeffectを出さない。
- Holy Lightのskill-tree nodeは`acquisition=quest` / `point_cost=0`のまま。通常skill-point学習をcoreで拒否する。正式quest award APIは未整備。
- `AL_RUWACH` rank1はSP10、instant、cast/ACD/GCD/recovery 0、10秒self aura。2 cell→2mは仮mapping。coreの50ms tickごとに水平XZ squareを走査し、typed concealment markerのある生存actorの該当marker全てを解除。敵は解除時に一度145% Holy magic、味方は解除のみ。visible enemyはdamageなし。source同様LOSなし。
- Ruwach再使用は同じstatusをrefreshしてstack 1を維持。KO、duration expiry、save/loadは既存core status lifecycleへ接続する。
- Godot skill tree/hotbarへSP、cast、rank、Holy、Ruwach duration/LOS/lockを投影し、独自iconを追加。Luaは既存のcore発行skill/target候補とrequest検証を維持し、通常AIへsource未設定の新skillを追加しない。special formulaやhidden scanをLuaへ複製しない。

### 原典との差と境界

- Hiding/Cloaking/Camouflage/New Moon/Cloaking Exceedは検知/解除対象のtyped status markerだけで、隠密そのもの（visibility、AI、attack/movement効果）は未実装。
- Ruwach sourceは20ms polling、HealerDutyはfixed 50ms tickで走査する。source map-cell splashを1 cell=1mへ暫定写像し、box判定を採用。全map/3D/Nav挙動は再現しない。
- Holy Lightのquest award、Priest Spirit倍率、全属性攻撃側相性表と関連skillは未実装。MDEFにrAthena hard MDEF statはない。完全なrAthena互換とは扱わない。
- Pneuma、Teleport、Warp Portal、Aqua Benedictaは後続。

### 自動受入

| 実行 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace -- --quiet` | PASS。CLI 8、core unit 54、全core integration、GDExtension 7、routines suite 60、doc tests |
| `cargo test -p healer-duty-core --test phase4e1_holy_light_ruwach -- --nocapture` | PASS 4/4。HOLYLIGHT formula/DEX/LOS、RUWACH reveal/damage condition/refresh/save/expiry/KO |
| `cargo run -p healer-duty-cli -- --progression-scenario` | PASS |
| `scripts/build-godot.ps1`（VS x64 native environment） | PASS。Windows Release GDExtension build/copy |
| `scripts/verify-godot.ps1` | PASS。Holy Light quest lock/LOS/rank projection、Ruwach instant aura/SP/status |
| `scripts/verify-progression.ps1` | PASS |
| `scripts/verify-hud.ps1` | PASS。14-slot and existing HUD regression |
| `scripts/verify-save.ps1` | PASS。save/restore/ordinary combat regression |
| `git diff --check` | PASS |
| Windows GUI目視 / OS mouse | NOT_RUN |

### 提出状態

PRは`main`向けに1件だけopenで提出する。自己mergeしない。TaskHub #990へ設計添付、検証添付とreportを追加し`review_pending`へ移す。CodexBridge Thread ID: `01a2c723-8df1-71f0-a547-76b86c24c53d`。
