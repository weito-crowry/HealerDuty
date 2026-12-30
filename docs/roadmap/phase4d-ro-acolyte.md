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
