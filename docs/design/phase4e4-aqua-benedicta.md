# Phase 4-E4: Aqua Benedictaと水場query

## 設計状態

- 対象TaskHub: #1012
- 基点: `main` `79bf0c016fb2ef7a65bc7ac527112fe58414cf0e`
- 参照: TaskHub #970 添付77 rev3、#1002
- 固定原典: rAthena Pre-RE `1c3305835acb7387463b9e1395c2b58082bc8a1b`
- 本書の実装契約はPhase 4-E4で確定。自動受入の実績は`docs/roadmap/phase4-npc-ai.md`に追記する。

## 原典照合

| 項目 | 固定rAthena原典 | HealerDutyでの扱い |
| --- | --- | --- |
| AL_HOLYWATER | Lv1、Self、NoDamage、CastTime 1000ms、AfterCastActDelay 500ms、SP 10、State Water。([skill_db.yml](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_db.yml#L1572-L1586)) | cast 20 tick、recovery 10 tick、GCD 0、cooldown 0。20Hz core固定tickへ変換し、DEX補正後cast tickは既存経路に任せる。 |
| Water条件 | `ST_WATER`はDeluge/Suiton状態、または現在cellがwaterでLand Protector外なら成立する。([skill.cpp](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L8561-L8567)) | 再利用可能なactor/current-position付き`TerrainAttributes` adapter queryを使う。E4のdemoは物理的な水場だけを提供し、Deluge/SuitonやLand Protectorは作らない。cast開始と完了でqueryを取り直す。 |
| Skill tree | AcolyteのAL_HOLYWATER rank1に前提なし。職業skill treeにJobLv requirementはない。([skill_tree.yml](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_tree.yml#L206-L208)) | 既存Healer skill treeへpoint cost 1、skill prerequisiteなしのrank1 nodeを追加する。現行content schemaの`required_job_level`は非0必須のため最小値1を入れる。開始Job Lv1と同値で追加のlevel待ちは発生しない。PriestのAL_ASPERSIOとその前提利用は対象外。 |
| recipe | produce entry 126: output item 523 Holy Water ×1、skill 31 AL_HOLYWATER Lv1、input item 713 Empty Bottle ×1。([produce_db.txt](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/produce_db.txt#L311-L314)) | `empty_bottle`を1消費し、`holy_water`を1生成する。MP 10も同一成功commitで消費する。 |
| DEX | `castrate_dex_scale: 150`でDEX 150をinstant-cast上限にする。([skill.conf](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/conf/battle/skill.conf#L1166-L1169)) | `dex_cast_reduction` metadataから既存Pre-RE `dex_scaled_cast_ticks`を使う。独自式・別丸め経路は追加しない。 |
| resource/itemタイミング | cast完了時にWater条件を検査し、`skill_consume_requirement(..., 1)`がSP等をconsume。その後AL_HOLYWATER handlerが`skill_produce_mix`を呼び、producer内でmaterialを消費してからoutputをinventoryへ加える。満杯時は`skill_drop_items_full`が有効ならfloor dropを試みる。([skill.cpp castend](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L4707-L4713), [skill.cpp requirement](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L9040-L9047), [skill.cpp producer](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L12159-L12181), [output capacity](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L12630-L12636)) | Empty Bottle有無は詠唱開始に検証する。core側の既存cast完了validationで水場・瓶・SP・生成容量を再検証し、MP/Bottle/Waterの3更新を一つの成功結果としてcommitする。失敗、中断、死亡、水場離脱、query欠落、満杯では3つとも変えない。floor dropもしない。これはrAthena producerの個別更新と異なる、TaskHub #1012の原子性契約。 |

## 実装境界

- `healer-duty-core`がskill/content、条件、cast、SP、inventory、生成を管理する。Godotは現在位置の水場属性query、描画、入力を担う。
- `TerrainAttributesQuery`はactor IDと`WorldPosition`を含み、coreは現在位置と完全一致する当tick結果のみを使う。結果未提供とdry groundを別の拒否理由にする。
- Aqua Benedictaは既存Self `CombatRequest`として送る。重複要求は既存`AlreadyCasting`、GCD、recovery、movement cancel、death cancelを使う。
- Forest demoに歩行可能で視認できる水面を置き、`water_terrain` Areaをadapter queryに使う。空き瓶は通常safe-camp shopで購入でき、slime通常dropにも加える。
- HUDの「聖水を作る」は習得時だけ表示し、既存skill request経路から送る。完了と拒否は通常投影feedbackを使い、diagnostic APIへ迂回しない。
- Lua routine projectionには型付き`aqua_benedicta` recipe/terrain情報と既存`use_skill` request kindを出す。routineがcraft専用requestや戦闘規則を複製しない。
- 保存形式は既存schema v7を維持する。inventoryは既存CharacterProgressionに保存し、water queryやUI stateは保存しない。
- 新しいterrain engine、cell map、一般crafting framework、Priest技能/AL_ASPERSIOは追加しない。

## 受入条件

- 水場外、adapter query欠落、Empty Bottle不足、MP不足、product stack満杯は、それぞれ理由を投影して状態を変えない。
- 成功時はcast開始時にMP/Bottle/productを維持し、cast完了時にMPを10減らし、Bottleを1減らし、Holy Waterを1増やし、10 tick recoveryを設定する。
- cast中の移動、死亡、water query dry/欠落は既存cancel経路で終了し、費用を取らない。
- 同tickの重複要求は一度だけcastを開始し、既存AlreadyCastingで拒否する。
- 完了直前にwater、Bottle、MPまたは生成capacity条件が変わっても、再検証後にall-or-noneで終了する。
- schema v7 save/load後もHoly WaterとEmpty Bottle stackが同数で復元され、通常field進行から学習・購入・水場移動・製造できる。
- 既存phase4技能、skill tree/HUD、Lua投影、通常進行、save、ground skill回帰は個別自動受入で確認する。
- Windows GUI目視とOS mouseはheadless受入に含めず、未実施なら`NOT_RUN`と記録する。
