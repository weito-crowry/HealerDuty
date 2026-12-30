# Phase 4-E1: Holy Light / Ruwach

## 状態

- 確定: TaskHub #990の今回範囲。既存のskill request、Pre-Renewal magic、status、save、KO、Godot projectionを使う。
- 仮定: rAthenaのセルをHealerDutyのmeterへ1:1で写像する。Holy Lightの9 cellは9m、Ruwachの2 cellは2mとする。
- 未実装: 隠密行動そのもの、Holy Lightのquest award、Priest Spirit、全属性攻撃側テーブルとその残りのskill、Pneuma、Teleport、Warp Portal、Aqua Benedicta。

参照した既存契約: TaskHub #970 attachment 77 rev 3、#974、#988 review #2743 / closeout #2744。固定原典はrAthena Pre-RE commit `1c3305835acb7387463b9e1395c2b58082bc8a1b`。

## 原典の読み取りと今回の決定

|項目|固定source|HealerDutyでの決定|
|---|---|---|
|Holy Light|`skill_db.yml`: rank 1、quest flag、hostile単体、range 9、Holy、2,000ms cast、SP 15。`holylight.cpp`: 通常magic attackへskill ratio +25。|rank 1、SP 15、base 40 tick、DEX cast shortening、GCD/ACD/recovery 0。range 9mは暫定。既存MATK/MDEF式のskill power 12,500bpへ接続し、その後既存Holy attribute関数を通す。通常skill request以外にダメージ経路を作らない。|
|Holy LightのLOS|`holylight.cpp`は単体`BF_MAGIC` attackへ渡す。固定checkoutの`core.hpp`は`OFFICIAL_WALKPATH`を有効にし、`skill.cpp`のdamage cast完了経路がtargetまでのclear pathを要求する。|request時とcast完了時にadapterのfresh LOSを要求する。cast中に壁で遮られれば完了時にcancelし、effectを適用しない。|
|Ruwach|`skill_db.yml`: self、SP 10、cast/ACDなし、10,000ms、Holy、SplashArea 2。`ruwach.cpp`: skill statusをselfへ100%付与。|rank 1、SP 10、instant、GCD/ACD/recovery 0。statusは200 core ticks。再使用は同じstatus entryをrefreshし、stackしない。2 cellを暫定2mへ写す。|
|Ruwach周期・対象|`status.cpp`: status timerを20msごとに走らせ、SplashAreaでcharを列挙。Ruwach対象のHiding/Cloaking/Camouflage/New Moon/Cloaking Exceedをまとめて解除し、敵targetにだけAL_RUWACH magic attackを一度呼ぶ。|core tickは50msなので各tickで一回走査する。水平X/Zのaxis-aligned square内の生存actorを対象にし、LOSは要求しない。対応markerのどれかを持つactorだけを処理し、全markerを解除する。敵なら解除時に一度145% Holy magic、味方は解除のみ。可視targetにはdamageしない。|
|Ruwach再付与|`status_change_start`は既存status timerを破棄して同一status entryを更新する。|typed status stacking `refresh`で一つのstatusを維持し、durationを更新する。再付与によるstackや周期damageは発生しない。|
|Holy magic順序|`holylight.cpp` / `battle.cpp`: `BF_MAGIC` pathで通常magic damageを計算した後、element matchupを適用する。Holy Light skill ratioは100%基準に25%を加える。Ruwachは45%を加える。|共通helperでMATK range/決定的offset、既存MDEF components、rank倍率を処理した後、既存のHoly attacker attribute rowを適用する。倍率計算と属性倍率はいずれも既存integer truncationを使う。|

固定source:

- [Pre-RE skill_db.yml](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_db.yml)
- [Holy Light handler](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skills/acolyte/holylight.cpp)
- [OFFICIAL_WALKPATH default](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/config/core.hpp)
- [Generic cast completion and wall path check](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp)
- [Ruwach handler](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skills/acolyte/ruwach.cpp)
- [Status timer and reveal handler](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp)
- [Magic battle calculation](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp)

## Core契約

- `SkillDefinition.damage_element` はtyped `Element`を保持する。現時点ではHoly elementのみを許し、直接`pre_renewal_magic` skillまたはtyped Ruwach auraへ接続する。
- formula-only direct damageはamount 0の`Damage` effectで表す。zero damage effectはPre-Renewal magic formulaに使われる場合だけcontent parserが受理する。
- `Concealment`と`RuwachAura { radius_m }`をtyped `StatusModifier`として追加する。隠密marker IDは `hiding`, `cloaking`, `camouflage`, `new_moon`, `cloaking_exceed`。
- Ruwach scanは`advance_status_effects`内でstatus expiry/pulsesの後に動く。status idとsource/targetはcoreが所有し、damageは既存`apply_pre_scaled_damage_effect`へ返す。shield, reduction, threat, report, defeat transitionは既存経路を使う。
- auraはowner自身に付与されたstatus entryだけが発動し、ownerがKOなら発動しない。targetは生存actorのみ。水平X/Z squareの境界を含み、Y差とLOSは判定しない。
- Holy Lightのquest skill tree nodeは`acquisition=quest`, `point_cost=0`を維持する。`learn_skill_node`から通常pointで取得させない。正式quest award APIはこのtaskでは追加しない。
- 既存saveはtyped status id/rank/expiryを保存するためschema変更なし。load後にRuwach残durationを継続し、status expiry/actor KO cleanupは既存status lifecycleに従う。

## Projection

- Godotのskill presentationへHoly element、rank effect、SP/cast/timingを出す。Holy Lightはquest-unlearnedの状態を維持し、Ruwachはskill treeから通常取得後に使える。
- Holy LightではLOS要件をskill presentationへ投影する。既存Lua routineはcoreから渡されたskill/target候補を選ぶだけで、魔法式や属性、隠密解除を再実装しない。新しいplayer skillはNPC role loadoutへ追加せず、workspaceの既存Lua projection/runtime regressionで境界を確認する。
- 1〜0とU/M/T/Rの14枠、既存routine/Lua APIと自動判断は変更しない。Ruwachは新しいhotbar keyを作らず、既存skill-tree click requestからcoreへ送る。
- Holy LightとRuwachには独自iconを割り当てる。Ruwach aura statusは同じskill iconで表示する。

## 未整備の互換境界

- Hiding等は検知・解除用のtyped status markerに限る。視覚/AIからの不可視、攻撃解除、移動、速度、攻撃制限など本来の隠密行動効果はありません。
- Holy Lightのquest取得とPriest Spiritの5倍効果は未実装です。
- rAthena全属性表は未実装です。Holy attacker rowだけを既存実装で通し、Holy vs Holy level 1の0倍率など既存rowの範囲だけを適用します。残るtarget elementレベルは既存定義に従います。
- HealerDutyの魔法targetにrAthenaのhard MDEF statはありません。MATK range、現行stat-derived MDEF、status/reduction/shield/report pathを利用し、hard MDEFがある完全互換とは扱いません。
- rAthenaの20ms status pollingはHealerDutyの50ms fixed tickへ丸めます。damage timingは同一sub-frameにはなりません。
- cell-to-meterの1:1写像、X/Z plane、square boundaryは暫定adaptor policyであり、全map cellとGodot Nav/LOSを完全再現しません。

## 自動受入

- Core testでHoly LightのDEX cast shortening、fresh clear LOSでのcast completion、壁越しcancel、SP15、125% power、MDEF path、Holy matchupを確認する。
- Ruwach testで重複status解除・単発damage、non-hidden enemyへの無damage、friendly clear-only、2m square外、LOS不問、再付与refresh、save/expiry/KO cleanupを確認する。
- workspace testとCLI progression mode、Windows release GDExtension build/bridge、main sceneの関連headless verifierを実行する。Windows GUI目視/OS mouseは別枠として結果を記録する。
