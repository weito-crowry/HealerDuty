# TaskHub #958 — Phase 3-B Pre-Renewal命中・回避・クリティカル

## 位置づけ

`healer_duty_core::formulas::pre_renewal`に、HIT/FLEE、通常攻撃命中率、通常攻撃クリティカル、完全回避のstandalone pure Rust APIを追加する。Phase 3-Aの`EffectiveCombatStats`を使い、装備等で99を越えるeffective statを保持する。既存`base_hit`、`base_flee`、`default_normal_attack_hit_rate_percent`の公開名・引数・意味は維持する。

式はrAthena固定commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` の`RENEWAL`未定義Pre-Renewal経路を参照する。TaskHub共有資料#60 rev.1（pure formula module方針）と#63 rev.3（Phase 0差分調査）を踏まえる。ここに書くのは該当commitとdefault configにある式であり、特定の日本版公式パッチとの完全一致を確定したものではない。

## 入力とactor区分

- Base Levelは1..=99。base statも既存APIどおり1..=99。`EffectiveCombatStats`のDEX/AGI/LUKは装備等の数値bonus合成後の値で、99を上限にしない。
- `effective_base_hit(level, stats)`は`level + effective DEX`、`effective_base_flee(level, stats)`は`level + effective AGI`。rAthena status fieldと同じ1..=32767へ収める。これらは基礎stat成分で、別のstatus/equipment bonusは重ねない。
- `CombatantKind::Player`はrAthena PC、`NonPlayer`は今回のordinary monster相当（BL_MOB）を表す。rAthenaのMercenary、Homunculus、Pet等を個別に扱う型ではない。
- 命中関数の`attacker_hit`は攻撃者のstatus HIT、`target_flee`は対象のstatus FLEE。いずれもそれぞれのstatus/equipment補正を合成した後、target-count penalty適用前の整数値として渡す。skill/weapon固有補正は別入力にせず今回の通常攻撃対象から除く。
- Critical計算の`attacker_critical_per_thousand`は攻撃者側のstatus CRIを1/1000単位で渡す。既定player helperはLUK由来の成分だけを作り、将来status bonusを組み合わせる場合は解決済みCRIをcritical resolverへ渡せる。
- `target_luck`は対象のeffective LUK。`critical_defense_percent`は対象PCの`bonus.critical_def`相当の数値入力。非PC対象には適用しない。
- Perfect dodgeの`prior_flee2_per_thousand`はLUK加算前のstatus FLEE2。通常のHealerDuty actorには追加値がないため0を渡す。

## 確定した計算式と順序

### HIT/FLEEと通常攻撃

1. status HIT=`BaseLevel + effective DEX`、status FLEE=`BaseLevel + effective AGI`。式中の加算は整数。
2. default battle.confのagi penaltyは`type=1`（percent）、`target=1`（PC）、`count=3`、`num=10`。PC対象でtargeting actor countが3以上なら、`steps = count - (3 - 1)`として`FLEE = FLEE * (100 - steps*10) / 100`を整数除算で計算し、1未満を1にする。non-PC対象、count<3では変更しない。
3. 通常攻撃の未補正率=`80 + attacker HIT - adjusted target FLEE`。
4. default `min_hitrate=5`、`max_hitrate=100`へinclusive clampする。追加skill modifierはこの対象外。
5. 発生抽選はrAthenaの`rnd() % 100 < hitrate`。乱数値域は0..=99、比較の上端はexclusive。rate 100なら常に成功する。

既存`default_normal_attack_hit_rate_percent(attacker_hit, target_flee)`はtarget-count penaltyなしのstep 3〜4を維持する。新しい`normal_attack_hit_rate_percent`がstep 2も含む。

### Critical

- default battle.confの`enable_critical=17`はPCとMercenaryのbit。今回のordinary non-player monsterにはcriticalを有効化しない。`critical_rate=100`と`mob_critical_rate=100`は倍率defaultで、enable maskを越えて無効actorへcriticalを有効化する値ではない。
- Player status CRIのLUK成分は`10 + floor(effective LUK * 10 / 3)`。rate単位は1/1000（10=1%）。Base LevelはPre-RE式に含まれない。status fieldは32767でcapする。
- 発生判定では攻撃者側status CRIから対象LUKを引く。通常は`2 * target LUK`、non-PC attackerからPC targetへの攻撃のみ`3 * target LUK`。ここでattackerとtargetのPC/non-PC区分を両方見る。
- 対象がPCの場合のみ、上記の差引後に`CRI = CRI * (100 - critical_defense_percent) / 100`を整数除算で適用する。負値もC++/Rustの整数除算どおり0方向へ切り捨てる。100%を超える入力は負値となり抽選不成立に相当する。
- 抽選は`rnd() % 1000 < CRI`、乱数値域は0..=999、比較上端はexclusive。CRIが1000以上なら全rollで成立、CRIが0以下なら成立しない。
- rAthenaの順序はLucky Dodge→multi-attack決定→critical抽選→通常HIT抽選。critical成立時は通常HIT rollを行わず命中扱い。

### 完全回避 / Lucky Dodge

- default `enable_perfect_flee=1`はPC targetのみ有効。status FLEE2=`prior FLEE2 + effective LUK + 10`、整数加算後32767でcapする。ここでも1/1000単位で10=1%。default non-PC targetのFLEE2は0。
- Lucky Dodgeは`rnd() % 1000 < FLEE2`。値域0..=999、上端exclusive。通常attackおよびSacrifice経路で、critical/hit判定より先に評価される。

## 対象外

このAPIは、通常attack用の基礎rateと抽選結果を計算する。rAthena内のskill命中修正、必中skill/property、PC perfect-hit bonus、Fogwall、arrow hit、weapon research、状態異常/装備のHIT/FLEE/CRI modifier、range/LOS、属性・種族・サイズ補正、damage計算は含めない。critical helperのCRI入力はそれら攻撃者側CRI修正を必要とする呼び出し元が合成済みの値を渡す契約とする。

Phase 3-Bでは関数へroll値を渡し、API内で乱数を生成しない。現行combat実行への接続はPhase 3-C通常攻撃/ASPD、Phase 3-D実戦接続に残す。

rAthenaの小整数status fieldのoverflow挙動を再現せず、入力statからの加算・critical shieldは幅広いsigned integerで計算する。通常のstatus値域と式の整数切捨てを保つ。これはPhase 3-Aの中間値方針と同じ。

## 手計算golden vectors

| 入力 | 手計算 | 期待値 |
| --- | --- | ---: |
| Base Lv=50, DEX=30 | `50+30` | HIT 80 |
| Base Lv=50, AGI=40 | `50+40` | FLEE 90 |
| Base Lv=50, effective DEX/AGI=109 | `50+109` | HIT/FLEE 159 |
| attacker HIT=80, target FLEE=90, non-PC target | `80+80-90` | 70% |
| 同じ数値、PC target、targeting count=3 | penalty FLEE=`90*90/100=81`、`80+80-81` | 79% |
| target FLEE=90、PC target、count=4 | `90*80/100` | adjusted FLEE 72 |
| raw hitrateが0未満/100超 | clamp `[5,100]` | 5% / 100% |
| player LUK=99 | `10 + floor(99*10/3)` | CRI 340/1000 |
| attacker CRI=340, player target LUK=30, defense=25% | `(340-30*2)*75/100` | CRI 210/1000 |
| 同じ入力、non-PC attacker | `(340-30*3)*75/100` | CRI 187/1000 |
| attacker CRI=340, non-PC target LUK=30 | `340-30*2`（PC-only defense無視） | CRI 280/1000 |
| player target LUK=30, prior FLEE2=0 | `30+10` | FLEE2 40/1000 |
| hitrate=70, roll=69 / 70 | `roll < 70` | hit / miss |
| CRI=210, roll=209 / 210 | `roll < 210` | critical / non-critical |

## 固定参照

- [Pre-RE status HIT/FLEE, CRI, FLEE2](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L2700-L2740)
- [Pre-RE critical shield and thousandth roll](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L3017-L3153)
- [Lucky Dodge → critical → HIT order; target-count FLEE and percent hit roll](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L3228-L3317) and [Lucky Dodge check before critical](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L5420-L5445)
- [battle.conf critical/perfect-flee and hitrate defaults](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/conf/battle/battle.conf#L16-L25) and [hitrate/FLEE penalty defaults](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/conf/battle/battle.conf#L77-L95)
