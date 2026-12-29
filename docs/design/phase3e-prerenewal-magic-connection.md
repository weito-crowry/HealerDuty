# Phase 3-E: Pre-Renewal魔法攻撃の実戦接続

## 位置づけ

TaskHub #962の確定契約。Phase 3-AのMATK/MDEF pure APIを、既存の通常`CombatRequest::UseSkill`/cast解決へ接続する。数式、HP、MP、status、shield、threat、combat reportの正本はRust coreに置く。Godot/Luaへ式や戦闘状態を複製しない。

参照はTaskHub #955/#958/#959、TaskHub #960 review #2555・統合報告#2557、共有資料#60 rev.1/#63 rev.3、固定rAthena commit `1c3305835acb7387463b9e1395c2b58082bc8a1b`。

## 適用範囲とcontent契約

- `SkillDefinition`に任意の`damage_formula`を追加し、`pre_renewal_magic`を明記したskillだけを魔法計算へ通す。
- 初期適用は、hostile・単体・直接damageである`magic_bolt`と`caster_bolt`。content validatorはこのformula指定をhostileかつ非area、damage effect 1件のskillに限る。
- `EffectDefinition::Damage { amount }`の型・既存一般動作は維持する。未指定skill、practice/physical attack、area skillは現在の固定damage経路を使う。
- 対象2 skillでは既存`Damage.amount`をskill固有のflat加算として残す。rank effectは`floor((rolled MATK + amount) * power_basis_points / 10000) + flat_amount`の順で適用する。現行rank defaultは10000 basis points/flat 0。
- friendly skill、heal、revive、status、cleanse、mana restore、threat effectを魔法damageとして扱わない。`magic_bolt`以外の同じdamage effectも、contentにformula指定がなければ従来動作を保つ。

## 計算順

1. attacker/target、faction、active session、range、LOS、skill/rank、MP、cast、GCD/recovery、cooldownは既存validatorをそのまま使う。cast完了時にも既存の再検証を行う。
2. attacker effective INTからPhase 3-Aのstatus MATK rangeを作る。MATK status式は`min = INT + floor(INT/7)^2`、`max = INT + floor(INT/5)^2`。
3. weapon MATK、flat equipment MATKをrangeの両端へchecked addする。現contentにこれらのfieldがないため実戦では0を渡す。skill effect amountとrank flatは別のskill inputとして後段で扱う。
4. MATK offsetは`0 <= offset < max-min`。width 0はmin固定、roll不要。widthが正なら既存attackと同じ決定的u32 sourceから1値を作り、`offset = roll % width`とする。u32で表せないwidth（`> 2^32`）は近似せずformula errorにする。
5. spell raw damageを`floor((rolled MATK + Damage.amount) * rank.power_basis_points / 10000) + rank.flat_amount`で計算する。積・加算・u64/u32変換はchecked arithmeticとし、共通damage APIへ渡せない値はformula errorにする。
6. target soft MDEFはPhase 3-Aの`effective INT + floor(effective VIT/2)`。hard MDEFはcontent numeric inputをそのまま渡す。contentに値がないため現行実戦値は0。
7. `apply_magic_defense`のhard割合stage（`attack * (100-hard) / 100`、整数除算）を計算し、その後soft MDEFを減算する。hard MDEFを100へcapしない。hard MDEF >100ではsigned intermediateが負になり得る。
8. hard/soft両stageの後にfinal minimum 1を適用し、u32へchecked conversionする。したがって`after_hard`の負値を途中でclampしない。負値または0のfinal結果は1 damage。
9. final valueは`apply_pre_scaled_damage_effect`へ渡す。既存status damage bonus/reduction、shield absorption、HP、threat、report、combat event、perception-gated feedbackをそのまま通し、source progressionを二重適用しない。

## rAthena照合と明示した境界

- 固定commitのPre-RE status MATKは上記INT min/max式で、魔法attack rollは`min + rnd() % (max-min)`、幅0ならminを使う。HealerDutyの決定的rollはこのexclusive rangeを保つ。
- Pre-RE magic defenseはhard percentage reductionを整数切捨てした後、soft MDEFを引く。該当magic attack pathはその後`damage < 1`を1へclampする。HealerDutyにelement/cardfix段階はないため、今回の最小経路ではclamp後の追加element処理を作らない。
- rAthena default status constructionは`magic_defense_type=0`、`max_def=99`からhard MDEFを組み立て、config上限も100に収める。一方、Phase 3-A pure `apply_magic_defense`は受け取ったu64をcapせず計算する。Task #962のhard MDEF >100 testはこのnumeric APIの境界を固定するもので、stock default characterが101 MDEFを得るという主張ではない。
- `apply_magic_defense`のchecked i128 multiply/subtract failure、MATK component u64 addition failure、u32 RNG domain超過、final damage u32超過はいずれも`CombatFormulaOutOfRange`へ写す。formula failureではMP消費とdamage/status effectを行わない。cast開始後に発生した場合のGCD/cast event順は既存cast経路を維持し、`CastCancelled(InvalidAtCompletion(...))`で表す。
- resolverの決定的roll keyはtick、actor ID、target ID、skill ID、rank。global RNGを追加せず、stateful RNGをsaveへ加えない。same-tick cast completion/request順は既存のEntityId順と処理順を維持する。
- Simulation save schema v6は変更しない。formula selectionはcontentから得て、saveは既存どおり戦闘外固定tick境界のみ。

## Godot/Lua境界

既存skill command、cast/cancel event、damage projection、`consume_combat_feedback` payloadを変更しない。Godotは従来と同じ許可済みdamage amountのみを表示し、Luaは既存typed skill requestを返す。hard/soft MDEF、MATK roll、式内部値は通常HUD/feedbackへ追加しない。新しいprojection fieldやLua式計算は設けない。

## Golden vectors

| 入力 | 手計算 | 期待値 |
|---|---|---:|
| effective INT=104、weapon MATK=9、equipment MATK=3 | min=`104+14^2+12`; max=`104+20^2+12` | range 312..=516 |
| 前行のrange、offset=0 / 203 / 204 | exclusive width=`516-312=204` | 312 / 515 / invalid |
| effective INT=104、Damage.amount=20、rank power=10000、flat=0、roll MATK=300 | `(300+20)*10000/10000` | raw 320 |
| effective INT=104/VIT=99、raw=320、hard MDEF=25 | `floor(320*75/100)=240`; soft=`104+49=153`; `240-153` | final 87 |
| raw=101、hard MDEF=25、soft MDEF=6 | `floor(101*75/100)=75`; `75-6` | final 69 |
| raw=100、hard MDEF=101、soft=0 | signed `100*(-1)/100=-1`; minimum after soft | final 1 |
| raw=99、hard MDEF=101、soft=0 | signed `-99/100` truncates toward zero to 0; minimum after soft | final 1 |
| MATK component `weapon=u64::MAX`, equipment=1 | checked add | formula error |
| raw MATK=u64::MAX、hard MDEF=u64::MAX | checked i128 multiplication | formula error |
| MATK width=`2^32` / `2^32+1` | u32 roll domain | valid / formula error |

## 固定source links

- [Pre-RE MATK status range](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L2510-L2515)
- [Pre-RE magic MATK roll, exclusive maximum](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L5968-L5973)
- [Pre-RE hard then soft MDEF order](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L6107-L6115)
- [Final minimum damage after MDEF](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L6209-L6210)
- [Default hard DEF/MDEF status cap](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L4603-L4607) and [battle.conf defaults](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L8411-L8414)

GPLコードやDB行の転記は行わない。上記は式、順序、数値境界の照合記録。
