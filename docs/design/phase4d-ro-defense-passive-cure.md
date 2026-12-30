# RO準拠改修 Phase 4-D: 防御・パッシブ・状態解除

## 確定契約

- 対象は`AL_DP`、`AL_DEMONBANE`、`AL_ANGELUS`、`AL_CRUCIS`、`AL_CURE`と、それらの実行・投影・save境界に限る。全属性相性表、ground/world技能、新monster rosterは含めない。
- rAthena照合基準はPre-RE commit `1c3305835acb7387463b9e1395c2b58082bc8a1b`。HealerDutyのtickは20 Hz。Pre-RE soft DEFの共通経路を通常攻撃と明示指定した物理skillで使い、魔法・Heal・直接値damageはsoft DEFへ通さない。
- Passive rankはactorのlearned rankを使う。selected rankは要求・表示変更できてもDP/Demon Baneの効果量に影響しない。未習得passiveは効果なしで、CombatRequestから発動できない。
- Lua routineのplayer/NPC skill projectionは`activation_kind`を公開する。passiveは`ready=false`で、player behavior request resolverも拒否する。Godot HUD/hotbarも同じtyped activationを使い、passiveを通常発動できるskillとして扱わない。

### 固定source照合とHealerDuty契約

|技能|固定rAthena Pre-RE|HealerDutyでの適用|
|---|---|---|
|AL_DP|`battle.cpp`はプレイヤー防御側の習得rankを読み、攻撃者が`BL_MOB`かつDemonまたは`battle_check_undead(race, element)`ならsoft DEFへ`int((BaseLv/25.0 + 3.0) * learnedRank + 0.5)`を足す。PC攻撃者には適用しない。|正整数の同値式`((BaseLv + 75) * learnedRank + 12) / 25`を使用。player defenderに限り、hostile non-player Demon/検知Undead攻撃者に加える。追加値はAngelus適用済みsoft DEFと通常soft DEF rollの後に足す。criticalがDEFを無視する既存契約は維持する。|
|AL_DEMONBANE|プレイヤー攻撃側の習得rankを読み、対象が`BL_MOB`かつDemonまたは検知Undeadの時、weapon mastery damageへ`int(learnedRank * (BaseLv/20.0 + 3.0))`を足す。正値の整数castは最後に切り捨てる。player対象には適用せず、weapon attack mastery経路に限る。|同値式`learnedRank * (BaseLv + 60) / 20`を使う。normal attackと明示physical skillへhard/soft DEFより前に加算し、criticalにも加算する。魔法、Heal、直接値の非physical skill、PC対象、NPC attackerには適用しない。|
|AL_ANGELUS|rank 1–10、SP `20+3L`、Cast 500 ms、AfterCastActDelay 3500 ms、duration `30L` seconds。`val2=5L`、Pre-REのsoft defense baseへ`def2 * val2 / 100`を整数除算で足す。`SplashArea=-1`はbattle config `AREA_SIZE`を使い、既定値は14 cells。Self-centeredでcasterと同じpartyのmemberに限る。|14 cellsを暫定14mとし、caster自身を必ず対象にする。soloではselfだけ、非partyは除外。`def2`相当のsoft DEF baseに`floor(base * 5L / 100)`を加え、random rollの後へ加算しない。statusはtarget/status単位でReplace。cast開始時に一度だけSPを払い、ACDはeffect解決後から数える。|
|AL_CRUCIS|rank 1–10、SP 35、Cast 500 ms、AfterCastActDelay 2000 ms、self-centered SplashArea 15。成功率は`25 + 4L + caster BaseLv - target BaseLv` percent。成功対象はplayerでないDemonまたは検知Undead。status `val2=10+4L`、持続はinfinite。rAthena `CalcFlags.Def`は`def -= floor(def * val2 / 100)`。|15 cellsを暫定15mとし、非playerのhostile Demon/検知Undeadをalive・radius内・casterからLOS Clearの条件で選ぶ。成功率は整数percentage pointを0–100へclampして判定し、eligible targetごとのstatus rollを使う。SPはcast当たり一度。statusの効果先は依頼契約に合わせsoft DEFとし、`base - floor(base * (10+4L) / 100)`で扱う。これは固定sourceのhard DEFとの差異で、意図したHealerDuty adaptationとして記録する。statusは期限なしでsnapshot保存し、targetのKO時に除去する。|
|AL_CURE|rank 1、SP 15、range 9 cells、instant、ACD 1000 ms。`Duration2=6000 ms`は確認した解除handlerでは効果持続として使われない。解除対象はSilence、Blind、Confusion、Bite。|range 9m暫定、friendly single target、LOS Clear。Silence/Blind/Confusion/BiteScarの4 statusだけを解除し、他statusは維持する。cast成功時にSPを一度払い、ACD 20 ticksをeffect解決後に置く。未整備statusの行動効果は後続だが、typed identity、status projection、dispellable解除を実装する。|

### 共通実装順

1. Physical hit/critical判定とattack rollを既存Pre-RE経路で行う。
2. Demon Baneのflat mastery bonusをqualifying player attackへ加える。
3. non-critical physical hitにhard DEF percentageを適用する。
4. soft DEF baseへAngelus rateを適用して整数切捨てし、既存soft DEF rollを加える。SignumのHealerDuty soft-defense rateを次に適用して整数切捨てし、qualifying defenderのDP flat bonusを最後に加える。
5. positive damage clamp、status damage reduction/shield、HP、threat、report、feedbackは既存経路を使う。critical hitは既存どおりhard/soft DEFをskipする。

明示的physical skillはcontentでphysicalと指定し、base effect damageへ同じhard/soft defense pathを適用する。telegraphed cone/circleもimpact時にcoreが決めた各targetごとに同じphysical formulaを使う。existing magic formula/MDEF path、Heal formula、nonphysical direct damageは変更しない。

### Area、status、save

- Angelus recipient setはcasterと`party_roster`に属する生存party actorのみ。各recipientはcast resolve時のradiusとLOSで決める。casterはradius/LOS queryの対象とせず必ず含める。
- Signum recipient setは生存hostile non-player actor。race DemonまたはcontentのUndead detection ruleで検知されたUndead、radius内、LOS Clearの全条件を満たすactorだけがsuccess rollを受ける。一般raceやPCにはsuccess rollを行わない。対象順はEntityId昇順で固定する。
- Permanent Signumのstatus expiryは`None`とし、active tick中にexpireしない。通常snapshotはremaining expiryをそのまま保持する。KO/death時はactorのstatusを消す。復帰後にSignumを引き継がない。
- Angelusは有限duration statusとして既存`StatusStore`に保存し、load後もsave時と同じexpiry tickでexpireする。再付与はrank/source/expiryをReplaceする。
- Cureは4 status IDだけへ`remove dispellable status`経路を使う。generic `cleanse`の対象範囲や既存statusの状態規則は広げない。

### source差異・未整備依存

- SignumのrAthena実装はhard DEFを下げる。本段階は依頼に明記されたsoft DEF低下を実装し、この差を互換性上の差異として残す。
- rAthena `AREA_SIZE`はbattle configで変更可能。14m/15m/9mは本作がcell gridを持たないことによる暫定対応であり、正式world scaleではない。
- core contentにmonster BaseLvがなかったため、既存monster定義へ`base_level`を追加し、未指定は1とする。1–99を検証し、Signumの`target BaseLv`に使う。新monster rosterは追加しない。
- Silence、Blind、Confusion、BiteScarの実行中効果は未整備。状態IDと解除経路だけを追加する。
- 行動効果未整備の状態はcontentで`identity_only: true`とし、空modifierのまま投影・解除できる。未整備を既存の別効果へ紐付けない。
- rAthena Cure handlerはstatus-immune targetをrejectする。現coreにtyped status-immunity入力はないため、その判定はこの段階で再現しない。関連contentを増やさずsourceとの差異として記録する。
- passive rankのplayer-only判定、Signumのnon-player対象、Cureのfriendly target境界を保持する。NPCへsourceにないpassive combat bonusは与えない。

## 受入項目

- fixed-source式の端点、整数round/truncate、learned rank 0/1/10、selected rank独立、player/NPC actor/target差を検証する。
- normal attackとphysical skillでDemon Bane bonusとDP/Angelus/Signum soft DEFの順序を検証し、critical、magic/MDEF、Heal、AGIの回帰を確認する。
- Angelus rank 1/10、SP、DEX cast reduction、ACD、duration、solo/self、party内/外、radius/LOS、ReplaceをCombatRequestで確認する。
- Signum rank 1/10、SP一回、cast/DEX/ACD、Demon/検知Undead/一般敵/player、level差成功率、radius/LOS、成功/失敗、永続性、KO cleanup、save roundtripをCombatRequestで確認する。
- CureのSP/range/LOS、4種類だけの解除、他status維持、status identity/projectionをCombatRequestで確認する。
- `cargo test --workspace`、CLI progression、Windows Release GDExtension、関連Godot headless verifierを記録する。Core routine境界ではpassive activation/ready projectionとplayer behavior request拒否を試験する。Windows GUI/OS mouseは自動検証と分ける。

## 固定source

- [`skill_db.yml`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_db.yml)
- [`status.yml`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/status.yml)
- [`battle.cpp`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp)
- [`status.cpp`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp)
- [`skill.cpp`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp)
- [`angelus.cpp`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skills/acolyte/angelus.cpp)
- [`crucis.cpp`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skills/acolyte/crucis.cpp)
- [`cure.cpp`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skills/acolyte/cure.cpp)
