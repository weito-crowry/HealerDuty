# Phase 4-B3: Race/Element判定とAL_HEAL Undead例外

## 位置づけ

- TaskHub #974で確定した範囲の実装設計と検証記録。
- 根拠となる外部実装はrAthena Pre-Renewalの固定revision `1c3305835acb7387463b9e1395c2b58082bc8a1b`。別revisionの挙動は根拠に含めない。
- 全属性相性表、追加Acolyte skillの効果、状態異常耐性のrace展開は本段階に含めない。全属性相性表はPhase 7で扱う。

## 固定ソースで確認した規則

### Undead判定とAL_HEAL

- `battle.conf`の既定`undead_detect_type: 0`はElementがUndeadかで判定する。設定1はRace Undead、2はRaceまたはElementのいずれか、3はElement UndeadだがRace Undeadのfreeze/stone耐性を外す設定である。[battle.conf L59-L67](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/conf/battle/battle.conf#L59-L67)
- `battle_check_undead`は0/3でElement、1でRace、その他で両方を確認する。[battle.cpp L7240-L7254](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L7240-L7254)
- AL_HEALはsupport/no-damage skillだが、プレイヤーがUndead判定対象へ詠唱した場合だけ攻撃経路へ切替わる。敵陣営以外への攻撃変換は拒否されるため、味方Undeadへのプレイヤー詠唱は拒否される。プレイヤー以外のNPCはこの攻撃変換を行わず、味方Undeadを通常回復する。[skill.cpp L4142-L4155](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L4142-L4155)
- AL_HEALのPre-RE skill DBは最大rank 10、Support、NoDamage、IgnoreDefense、range 9、単体、Holy属性。[skill_db.yml L1412-L1425](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_db.yml#L1412-L1425)
- 攻撃経路は通常のHeal式をdamage baseとして使い、その後の攻撃計算へ渡す。IgnoreDefenseに従いtarget DEFを追加適用せず、属性damage計算は実行する。[battle.cpp L5483-L5488](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L5483-L5488) [battle.cpp L4532-L4553](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L4532-L4553) [battle.cpp L5228-L5252](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L5228-L5252)

### Holy属性

`attr_fix.yml`のHoly attacker rowを必要部分だけ移植した。各値は%で、Damageは整数切り捨て。`attribute_recover: no`なので負倍率は0へclampする。[attr_fix.yml L99-L109](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/attr_fix.yml#L99-L109) [attr_fix.yml L210-L220](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/attr_fix.yml#L210-L220) [attr_fix.yml L321-L331](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/attr_fix.yml#L321-L331) [attr_fix.yml L432-L442](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/attr_fix.yml#L432-L442) [battle.cpp L664-L674](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L664-L674)

| Defense Element | Lv.1 | Lv.2 | Lv.3 | Lv.4 |
| --- | ---: | ---: | ---: | ---: |
| Neutral | 100% | 100% | 100% | 100% |
| Water | 100% | 100% | 100% | 75% |
| Earth | 100% | 100% | 100% | 75% |
| Fire | 100% | 100% | 100% | 75% |
| Wind | 100% | 100% | 100% | 75% |
| Poison | 100% | 100% | 125% | 125% |
| Holy | 0% | 0% | 0% | 0% |
| Dark | 125% | 150% | 175% | 200% |
| Ghost | 100% | 100% | 100% | 100% |
| Undead | 150% | 175% | 200% | 200% |

これはAL_HEALのHoly攻撃量だけを決める表であり、他属性の攻撃処理や全相性APIを先行実装するものではない。

### Blessing

- BL_PC対象はrank分を加算する。NPC等は`battle_check_undead`対象またはDemon Raceならhalf-stat分岐を使う。[status.cpp L10903-L10908](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L10903-L10908)
- half-statはSTR/INT/DEXそれぞれで、該当stat値から`stat / 2`を引く整数計算。既存coreのCurseとStoneはPC対象でCurseを先に解除し、1状態だけ解除してstat buffを付けない規則を維持する。[status.cpp L6334-L6339](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L6334-L6339) [status.cpp L6528-L6533](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L6528-L6533) [status.cpp L6607-L6612](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L6607-L6612) [status.cpp L10074-L10083](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L10074-L10083)
- half-statは負のsigned stat modifierで表現し、通常の加算Blessingと他のstatus/equipment bonusを同じeffective-stat計算へ合成する。`al_blessing`だけを除外した値から半減分を作るのでrank加算を二重適用しない。legacyの`custom_damage_blessing`は別skill/statusなので対象外。

#### AL_BLESSINGのtarget eligibilityと実装差

- 固定Pre-RE skill DBではAL_BLESSINGは`TargetType: Support`。同じrevisionのskill DB説明はSupportをfriendly castとして定義するため、rAthenaの通常eligibilityは味方対象である。[skill_db.yml L1662-L1674](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_db.yml#L1662-L1674) [skill_db.txt L36-L42](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/doc/skill_db.txt#L36-L42)
- rAthenaのno-damage AL_BLESSING実装にあるdamage変換は、対象がPCで`SC_CHANGEUNDEAD`中の場合だけ`skill_attack`を呼ぶ特例である。NPC Demon/Undeadへ通常のAL_BLESSINGを敵向けdamageに変換する規則はない。[blessing.cpp L12-L25](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skills/acolyte/blessing.cpp#L12-L25)
- HealerDutyでは#974の確定要件に合わせて`FriendlyOrDemonOrUndeadHostile`を追加した。通常friendは既存どおりrank加算、hostileのDemon Raceまたは既定`ElementOnly`検知でUndeadとなる対象は通常のAL_BLESSING statusを受けてSTR/INT/DEXが半減する。他のhostileは`InvalidTarget`で拒否される。このhostile eligibilityはrAthenaのSupport targetをそのまま写したものではなく、half-stat分岐をCombatRequestから使えるようにするHealerDuty側の限定拡張である。damage化せずHP/threat/reportは通常のstatus経路を維持する。
- PC Curse/Stoneの優先解除、rank/MP/range/LOS/recovery検査、friendly partyへの通常buff、`custom_damage_blessing`はそれぞれ既存経路を維持する。

## Content/runtime正本

- `Race`, `Element`, `element_level`はcore contentの型付き情報。Monsterはmonster definition、PartyMemberはNPC role definitionを正本とし、runtime actorは現在のmonster definition IDまたはNPC assignment roleから参照する。Saveへruntime分類値を複製しない。
- 既存content互換: Race/Element/levelを持たないMonsterは`Formless/Neutral/1`、NPC roleは`DemiHuman/Neutral/1`として読み込む。element levelは1〜4をvalidationする。demo.jsonでは互換defaultに依存せず初期値を明示する。
- demo分類はHealerDuty固有のcontent分類。既存の同名field archetypeを表す意図を根拠とし、特定rAthena Mob IDと同一だとは主張しない。

| Demo definition | Race / Element | content上の根拠 |
| --- | --- | --- |
| `slime` | Formless / Water 1 | 水系slime archetypeとして既存のHP/MP・AIを設定。 |
| `forest_wolf` | Brute / Earth 1 | wolf型の近接enemyとして定義。 |
| `poison_spider` | Insect / Poison 1 | spider archetypeと既存poison bite/status loadoutに整合。 |
| `forest_caster` | DemiHuman / Neutral 1 | 人型casterの遠隔loadoutで、固有属性は付与されていない。 |
| `forest_guardian` | Plant / Earth 2 | forest guardian archetype。既存のboss設定値に合わせEarth 2。 |

既存NPC roleのdefaultはDemiHuman/Neutral/1。初期Tank/Melee/Mageはdemo contentに同値を明記する。新しい種族/属性の意味を追加する段階では対応definitionを更新する。

## AL_HEAL統合

- `TargetRule::FriendlyOrUndeadHostile`を導入し、coreの最終eligibilityは次の通り。
  - Player: friendかつUndeadでない対象、またはhostileかつUndeadの対象。
  - non-player/NPC: friendly対象。friendly Undeadも通常回復する。hostile対象は拒否する。
- Undead predicateはRace/Element両方を受け取り、defaultはElementOnly。RaceOnly/RaceOrElementを指定できる純関数を用意する。Demon含むpredicateも公開し、将来のDP/DB/Signum/Blessing判定から再利用できる。
- AL_HEALは通常回復とhostile Undead damageで、content rank、request、readiness、LOS、range、MP/recoveryの既存検証を共通利用する。ダメージ化は既存共有damage経路へ渡し、HP、status reduction/shield、threat、report、feedbackを維持する。MDEF/DEFを別途追加適用しない。Undead以外の敵とLOS不成立はMPを消費せずrejectする。
- Holy倍率をformula damageへ一度適用してから共有damage処理を呼ぶ。回復/Quick Heal/AGI requestとは別のbranchで、既存Heal rank式やskill IDを変更しない。
- Pre-RE Heal formula用progressionがないactorはBaseLv 1とruntime effective INTを使う。従来の固定INT 1 fallbackがBlessing込みで0回復となるケースを修正。demoには healer role/loadoutがなく、通常demo AIがHealを使う機能は本作業で追加しない。coreのNPC request pathをテストする。
- AL_HEAL contentはrank 1〜10が連続し、各rankが単一直接Heal effect、単体、areaなしをvalidationする。formula APIはrank 11以上を返さない。

## Projectionと互換

- Lua routine contextとGodot bridgeはAL_HEALの`friendly_or_undead_hostile`とAL_BLESSINGの`friendly_or_demon_or_undead_hostile`を投影する。Godotのskill tree/slot、HUD validatorはそれぞれ「味方 / 不死の敵」「味方 / 悪魔・不死の敵」と表示し、通常target ID選択を維持する。
- target validityの最終決定はcore。routine adapterは双方のfaction候補を伝達できるようにするが、未適合targetを承認しない。
- Save schemaは変更しない。Race/Elementはcontentのdefinitionから復元する。旧Monster/NPC role contentは互換defaultでロードする。既存`custom_damage_blessing`と通常Blessingを区別したままにする。

## 検証

- 自動: undead detection mode、old content defaults、friendly undeadのplayer拒否/NPC回復、hostile non-undead拒否、hostile undead damage、Holy倍率、LOS/MP、feedback/report/threat、NPC fallback heal、rank上限/content validation、Blessing signed half、existing Quick Heal/AGI、workspace/CLI、Windows GDExtension、Godot finite-frame verifier、save schema tests。
- GUI目視とOS mouse操作はheadless自動受入から推定せず、未実施の場合は`NOT_RUN`としてTaskHubへ記録する。

### 実施結果

- review #6551467053の指摘に対し、`al_blessing.target`を`friendly_or_demon_or_undead_hostile`へ変更し、Lua projection / GDExtension / Godot HUDとskill tooltipへ反映した。hostile eligibilityとhalf-statは同じ既定Undead検知を使い、target selectionは既存EntityId選択を使う。
- `cargo test -p healer-duty-core --test phase4b3_undead_heal`: 12/12 PASS。通常CombatRequestのDemon/Element Undead/friendly/other hostile、rank、range、LOS、MP、feedbackを確認。
- `cargo test -p healer-duty-core --test phase4c1_blessing`: 6/6 PASS。既存rank/duration、PC Curse→Stone優先解除、`custom_damage_blessing`分離を確認。
- coreのsigned half-stat CombatRequest unit test: 1/1 PASS。DemonとElement Undeadはrequestからstatusを付けて半減し、既定検知外のRace Undeadは半減しないことを確認。
- Lua target rule projection unit testと既存player Lua provider test: PASS。AL_BLESSING専用target文字列と既存routine動作を確認。
- `cargo test --workspace`: PASS。core、routines、CLI、GDExtensionの全workspace test targetを実行。
- `cargo run -p healer-duty-cli -- --progression-scenario`: PASS。通常Heal、AGI全rank・既存request経路、成長/装備/薬/guardian/saveのCLI scenarioを確認。
- Visual Studio 2022 x64 Native Tools (`VsDevCmd` v17.14.47)環境で`./scripts/build-godot.ps1`: PASS。release GDExtensionをビルドして`godot/bin/healer_duty_gdextension.dll`へ配置。
- `./scripts/verify-godot.ps1`: PASS。AL_HEALとAL_BLESSINGのtarget rule projectionを確認。
- `./scripts/verify-hud.ps1`: PASS。EntityId選択、terrain occlusion、14枠UI、既存inputとmain sceneを確認。
- `./scripts/verify-progression.ps1`: PASS。actual main scene上の成長/skill-tree/次戦使用を確認。
- `./scripts/verify-save.ps1`: PASS。save/backup restore、失敗load時のworld保持、次戦継続を確認。
- `git diff --check`: PASS。
- Windows GUI目視とOS mouse: `NOT_RUN`。headless verifier結果から推定していない。
