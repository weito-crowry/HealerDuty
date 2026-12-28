# TaskHub #955 — Phase 3-A Pre-Renewal戦闘式基盤

## 位置づけ

TaskHub #955で追加するstandalone pure Rust API。正本は`healer_duty_core::formulas::pre_renewal`で、既存のPhase 1-A関数を維持しながら、effective stat由来のATK/MATKとhard/soft DEF/MDEF componentを公開する。現行のCombatRequest、damage/heal、報告、Godot、Lua、saveには接続しない。

参照したTaskHub共有資料は#60 rev.1（計算式の一元管理方針）と#63 rev.3（Phase 0調査・Pre-RE差分）。式の根拠はrAthenaの固定commit `1c3305835acb7387463b9e1395c2b58082bc8a1b`。GPLコード/DB本文や行データは転記せず、式・数値・順序を独自Rustへ表現する。

## 固定条件

- `PRERE`を有効にし、`RENEWAL`系formula macroを無効にした経路を対象にする。
- rAthena defaultの`enable_baseatk: 0x9`、`weapon_defense_type: 0`、`magic_defense_type: 0`を前提とする。
- 基礎statは1..=99。既存`BaseStats`をbase値として受け、同型の非負bonusを加算して`EffectiveCombatStats`を作る。effective値は99で切らず、base 99 + bonus 10を109として計算する。
- bonusはPhase 7のitem/weapon DBを参照せず、数値入力として受け取る。base statの範囲検査とeffective statの計算は別にする。

## APIと計算順

### Physical ATK

Player status ATKはeffective statを使う。近接は`STR + floor(STR/10)^2 + floor(DEX/5) + floor(LUK/5)`、遠隔はSTRとDEXの主曲線を交換する。各除算を先に整数切り捨てし、そのstatus成分へ入力済みweapon rangeとflat equipment ATKを加算する。

`PhysicalAttackSource::NonPlayer`はordinary non-player用のcontent attack rangeを直接受け、player status ATK curveを加えない。rAthena defaultのbase-ATK enable maskはPC/Homunculusを対象にし、mobなどの通常non-playerはそのstatus ATK加算対象外。HealerDuty側のenemy ATK値とweapon dataは後続段階で定義する。

ここでのweapon rangeは呼び出し側が用意する数値契約。武器種、weapon level、refine、weapon variance、二刀、サイズ補正、属性/種族補正、critical、skill/rate modifierは実装しない。通常攻撃そのものはPhase 3-C、実戦接続はPhase 3-D。

### MATK

effective INTからstatus rangeを`min = INT + floor(INT/7)^2`、`max = INT + floor(INT/5)^2`で計算し、入力されたweapon MATKとflat equipment MATKを両端へ加える。MATK roll offsetは固定sourceの`rnd() % (max - min)`と同じく上限exclusiveで、`0 <= offset < max-min`。幅0ならoffset 0のみ有効。

このPre-RE経路では通常playerとordinary non-playerのstatus MATK式は同じ。special actor固有式は対象外。

### DEF

hard DEFはequipmentまたはcontentの数値入力として保持する。soft DEFはeffective VITから計算し、playerとnon-playerのrandom経路を明示する。

| actor | soft DEF | random roll境界 |
| --- | --- | --- |
| player | `floor(3*VIT/10) + roll + floor(VIT/2)` | `roll`は`0..=max(0, floor(VIT^2/150)-floor(3*VIT/10)-1)` |
| ordinary non-player | `VIT + roll` | 幅`floor(VIT/20)^2`の`0..width`。上限exclusive。width=0ならroll 0のみでsoft DEFはVIT |

`physical_defense_components`は乱数値を引数で受け、範囲外を拒否する。呼び出し側は既存の決定的RNGから値を渡せる。API自身はseed/stateを持たない。`apply_physical_defense`はhard DEFによるpercentage reductionを先に整数切り捨てし、その後soft DEFを減算する。hard DEFはsource defaultに従い100で上限処理する。

### MDEF

hard MDEFはequipment/contentからの数値入力。soft MDEFは`effective INT + floor(effective VIT/2)`。`apply_magic_defense`はhard MDEF percentage reductionを整数切り捨てしてからsoft MDEFを減算する。両apply helperは後段minimum damage clampやskill/element等を含まず、既存combat経路では使わない。

## 暫定の対象範囲

現在の6 stat、非負stat bonus、ordinary player/ordinary non-playerのPre-RE componentを対象とする。status effect、class固有例外、weapon/item database、attribute/race/size、HIT/FLEEの追加penalty/roll、ASPD、skill attack、final damage clamp、Godot/Lua投影は後続段階。rAthena internal field overflowを再現せず、中間計算をu64へ拡張して扱う。対象とするのは明示した通常値式と整数切り捨て・乱数境界である。

## 手計算golden vectors

| 入力 | 手計算 | 期待値 |
| --- | --- | ---: |
| base STR=99, DEX=20, LUK=15; STR bonus=10; melee | effective STR=109; `109 + 10^2 + 20/5 + 15/5` | status ATK 216 |
| 同じeffective stats; weapon ATK 12..=18; equipment ATK +7 | `216 + [12..=18] + 7` | ATK range 235..=241 |
| 同じeffective stats; weapon MATK +9; equipment MATK +3; INT effective=104 | min=`104+14^2+12`; max=`104+20^2+12` | MATK range 312..=516 |
| player VIT=99 | `floor(29.7)+floor(9801/150)-29-1=35`; soft=`29+roll+49` | roll 0..=35、soft DEF 78..=113 |
| non-player VIT=99 | width=`floor(99/20)^2=16`; soft=`99+roll` | roll 0..15、soft DEF 99..=114 |
| effective INT=104, VIT=99; hard MDEF=42 | `104+floor(99/2)` | hard 42、soft MDEF 153 |
| physical raw=1001; hard DEF=25; soft DEF=18 | `floor(1001*75/100)-18` | after hard 750、after soft 732 |
| magic raw=101; hard MDEF=25; soft MDEF=6 | `floor(101*75/100)-6` | after hard 75、after soft 69 |

## 固定参照リンク

- [Pre-RE compile switch](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/config/renewal.hpp#L7-L75)
- [base ATK stat curve and actor branch](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L2424-L2495)
- [Pre-RE MATK min/max](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L2510-L2515)
- [Pre-RE soft DEF/MDEF status components](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L2700-L2719)
- [player/non-player attack range input split](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L2515-L2546)
- [player VIT soft defense and inclusive random maximum](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L4805-L4815)
- [non-player VIT soft defense and exclusive random width](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L4825-L4835)
- [Pre-RE physical defense order](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L4871-L4884)
- [Pre-RE magic defense order](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L6107-L6115)
- [default base ATK and defense settings](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/conf/battle/battle.conf#L13-L14) and [defense mode defaults](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/conf/battle/battle.conf#L117-L120)
