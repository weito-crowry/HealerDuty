# Phase 4-E2: Pneuma 地面設置

## 範囲と参照

本段階では`AL_PNEUMA`と、地面指定・投影・期限切れ・保存・攻撃遮断に必要な最小ground unit基盤を実装する。Safety Wall、Sanctuary、Warpの効果実装は対象外とする。基点はmain commit `7dec9c17e1c03cf03b4eb87f616baa9dd499001c`、skill契約はTaskHub #970 attachment 77 revision 3および#990 close comment 2759、既存の共通physical damage経路は#988 physical path参照。

原典はrAthena Pre-REの固定commit `1c3305835acb7387463b9e1395c2b58082bc8a1b`。

- [`db/pre-re/skill_db.yml`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_db.yml#L1315-L1336)
- [`src/map/skill.cpp`の配置競合・layout判定](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L3158-L3223)
- [`src/map/skills/acolyte/pneuma.cpp`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skills/acolyte/pneuma.cpp#L5-L13)
- [`src/map/battle.cpp`のPneuma判定](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L1384-L1398)
- [`src/map/skill.cpp`のunit進入・離脱処理](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L5972-L6077)
- [`src/map/status.cpp`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp)

照合結果:

- `skill_db.yml`のAL_PNEUMAはrank 1、SP 10、cast instant、ACD 0、効果10,000ms、地面指定range 9 cell、`Layout: 1`、`NoDamage`、`NoEnemy`、`NoReiteration`、`RangedSingleUnit`である。
- `skill.cpp`の通常square layout幅は`2 * layout + 1`。Layout 1は中心を含む3×3 cell footprintとなる。Pneumaの状態はunit areaへの進入で付与し、離脱で終了する。位置とfootprintの正本はground unitである。
- 配置時、Land ProtectorはPneumaと重複できない。さらにSafety Wall、Steinwand、Pneuma、Maelstrom間の競合groupがある。`NoReiteration`による重複禁止は設置者をまたぐ。SanctuaryとWarpはこのPneuma競合groupに含まれない。
- `NoEnemy`の対象判定はunit ownerの敵対関係を使う。味方側が置いたunitはownerと非敵対actorを守り、敵側が置いたunitもownerと同陣営を守る。敵対する攻撃者は、味方側Pneumaのfootprint内に立っていても守られない。
- `RangedSingleUnit`はgroup処理の中心cell指定に関係し、配置unitのlayout全体を1 cellへ縮小しない。
- `status.cpp`にPneumaを汎用damage軽減statusとして処理する規則はない。unit area進入・離脱処理で状態を与え、攻撃flag判定は別経路である。
- `battle.cpp`の遮断条件は`(flag & (BF_MAGIC | BF_LONG)) == BF_LONG`。したがって遠距離かつ非魔法の攻撃を遮断し、遠距離`BF_WEAPON`と`BF_MISC`を含む。近距離攻撃は遮断しない。`BF_MAGIC`を持つ攻撃は近距離・遠距離とも遮断しない。
- `pneuma.cpp`のskill handlerは共有unit setting経路へ配置を委譲する。

## HealerDutyで確定した契約

- `CombatRequest::UseSkillAtGround`はactor、型付き`WorldPosition`、skill ID、任意rankを運ぶ。既存entity targetの`UseSkill`は変更せず、ground skillを誤ってentity指定で使えない。
- Godot/CLI空間adapterはtickごとのvalid-ground結果とactorから指定位置までのLOSを返す。coreがactor・skill・rank・readiness、水平9m range、ground validity、LOS、footprint重複、次unit IDを検証し、全て通った後でMPを消費する。位置や距離だけからvalid groundまたは攻撃種別を推測しない。
- coreは単調増加する`GroundUnitId`、owner EntityId、設置時faction、skill ID、中心位置、layout、絶対expiry tickを所有する。cell-to-meterは暫定1 cell=1mとしgridへの丸めをしない。Layout 1 footprintはクリック位置を中心とする3m四方で、水平各軸の差が3m未満なら重複する。
- Pneumaはownerおよびownerに非敵対のactorを守る。faction snapshotにより設置後も陣営関係を安定させる。`NoReiteration`とcontent記載の競合skillはownerによらず配置拒否とする。
- 遮断時は観測可能なblock feedbackを返し、HP、threat、damage report contribution、shield量を変えない。攻撃が通る場合は既存の共通damage pipelineを使う。遮断はskill SPや通常攻撃の時間・recoveryを返却しない。
- 通常攻撃の遠近分類は装備weaponの明示range-class metadataを使う。現行contentのfist、dagger、one-hand sword、staffはPre-RE close weaponとしてshortを既定にする。将来ranged weaponを追加する時は`attack_range_class: long`をcontentに明記し、`range_m`から遠距離判定を導かない。
- physical skillはskill contentの`attack_range_class`を使い、未指定の既存physical skillはshort扱いとする。これにより近距離既存skillを保持し、将来の遠距離physical skillは明示できる。source条件どおりlongかつnon-magicなら`BF_WEAPON`と`BF_MISC`を遮断し、shortまたはmagicなら遮断しない。現行HealerDutyに`BF_MISC`相当のattack familyはない。
- magic damageとDoT pulseはPneuma遮断判定に入れない。DoTはdirect attackではなくstatus damage経路である。Healingとshield/recoveryもground unit存在中に通常処理を続ける。

## lifecycleとsave互換

ground unitはcore fixed tickで200 tick後に期限切れとなる。KOとRetreatでは消去せず、設置後は期限までfield objectとして残る。map変更時は消去する。現行demoには1 fieldしかなくin-place map transfer APIはない。save loadは既存`map_id`一致条件を維持する。

unitとID sequenceをsave snapshotへ追加する。save schemaはv6のまま。追加fieldを持たない旧v6 snapshotはground unitなし、次ID 1として読み込む。新規開始時はemptyである。別のreport/session rosterは追加しない。

Godotはskill button/hotbarから地面target modeへ入り、9m rangeと3×3 footprintを可視化し、field上のclickで位置requestを送る。Escapeは既存panel/pause処理より先にtarget modeを解除する。Lua routine projectionはtyped ground skill metadataと`use_skill_at_ground` requestを公開し、座標のrange/LOS/ground/overlap最終判定はcoreへ委ねる。

## 受入範囲

専用core integrationでrequest互換、拒否時のMP非消費順、設置/競合/期限/save round-trip、ownerと陣営、通常攻撃およびphysical skillの遠距離遮断、magic/melee/DoT境界、block feedback、HP/threat/reportへの影響を確認する。workspace format/test、CLI progression、Windows release GDExtension、実main sceneのground placement verifierも受入対象。Windows GUI目視とOS mouse操作は人手確認として`NOT_RUN`と記録する。
