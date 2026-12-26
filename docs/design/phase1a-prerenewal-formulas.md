# Phase 1-A: Pre-Renewal共通式API

## 範囲と状態

`healer_duty_core::formulas::pre_renewal` に、rAthenaの固定revisionから照合した純粋計算を追加した。現時点ではstandalone/experimental APIであり、進行、戦闘、save、Lua、Godotへ接続していない。ここにあるstat ATKや命中率の部品を完全な攻撃・命中仕様として扱わない。

この段階では既存のMND、成長、戦闘、保存データを変更しない。次の段階でゲーム動作へ接続するときは、このAPIを共通の式正本として呼び出し、同じ式を別言語や別モジュールへ複製しない。

## 固定参照とPre-RE設定

- rAthena revision: [`1c3305835acb7387463b9e1395c2b58082bc8a1b`](https://github.com/rathena/rathena/tree/1c3305835acb7387463b9e1395c2b58082bc8a1b)
- `src/config/renewal.hpp` の `PRERE` を定義する。`#ifndef PRERE` 節を無効にし、`RENEWAL`、`RENEWAL_CAST`、`RENEWAL_DROP`、`RENEWAL_EXP`、`RENEWAL_LVDMG`、`RENEWAL_ASPD`、`RENEWAL_STAT` を定義しない。
- 対象はPre-RE側のstatus、skill、config defaultである。日本版の特定パッチ日付と完全一致する根拠は未確認。

参照ソースのコードやDB行は転記せず、式と数値だけを独自Rust実装にした。

## 採用式と実装API

| API | 式・境界 | 範囲上の意味 |
| --- | --- | --- |
| `stat_point_cost_to_raise(S,T)` | 各段階 `s -> s+1` の費用 `1 + floor((s+9)/10)` を合計。1→99は628点。 | classic base stat 1..=99の配分費用。クラス別上限や配分許可は判定しない。 |
| `base_level_stat_points_to_gain(B)` | Base Lv `B -> B+1`: `3 + floor(B/5)`、B=1..=98。 | rAthena `statpoint.yml` の累積点差と一致。 |
| `total_base_stat_points_at_level(B)` | 初期48点 + Lv1からB-1までのlevel-up加算。Lv99で1273点。 | 初期48点と獲得1225点を区別して含む。 |
| `stat_attack_component(kind, STR, DEX, LUK)` | 近接: `STR + floor(STR/10)^2 + floor(DEX/5) + floor(LUK/5)`。遠隔はSTR/DEXの主曲線を交換。 | status由来のbase ATK componentのみ。武器値、精錬、variance、属性、種族、サイズ、skill補正なし。 |
| `base_matk_range(INT)` | min `INT + floor(INT/7)^2`; max `INT + floor(INT/5)^2`。 | status由来の基礎MATKのみ。武器・bonus・skill補正なし。 |
| `base_hit(BaseLv, DEX)`, `base_flee(BaseLv, AGI)` | HIT=`BaseLv+DEX`; FLEE=`BaseLv+AGI`。 | status由来の基礎値のみ。equipment/status bonusや囲まれ補正なし。 |
| `default_normal_attack_hit_rate_percent(HIT,FLEE)` | `clamp(80 + HIT - FLEE, 5, 100)`。 | Pre-RE通常攻撃の無修正基準。対象数FLEE penaltyやweapon/skill/status modifiersを含めない。 |
| `al_heal(BaseLv, INT, castLv)` | `floor((BaseLv+INT)/8) × (4+8×castLv)`。SP=`10+3×castLv` (13..40)。 | `AL_HEAL`のPre-RE基礎回復量とSP。後段係数は付けない。 |
| `highness_heal(BaseLv, INT, learnedHealLv, castLv)` | `floor((BaseLv+INT)/8) × (4+8×learnedHealLv) × (17+3×castLv) / 10`。整数除算。SPはcastLv1..5で70,100,130,160,190。 | `AB_HIGHNESSHEAL`のPre-RE分岐。習得AL_HEAL rankと使用Highness rankは別入力。 |
| `classic_aspd_interval_milliseconds(ASPD)` | `(200-ASPD) × 20 ms`。参照域 -200..=190。 | #62のclassic表示ASPD→interval変換だけ。rAthena Pre-REはjob/weapon/statから`amotion`を直接計算するため、実戦delay式ではない。 |

Level、stat、healの入力はBase Lv 1..=99、base stat 1..=99、各skillの習得rank/使用rankに限定する。範囲外入力は`None`を返す。この範囲は職別capやskill前提を表さない。

## Healのソース照合訂正

Phase 0資料 #63 rev2は、後段係数 `(17 + 3*skill_lv)/10` を通常Heal式の一部として記していたが、固定revisionの `src/map/skill.cpp` ではこの式は `case AB_HIGHNESSHEAL` のPre-RE分岐にある (L545-L555)。通常 `AL_HEAL` は後段係数なしでdefault skill formula (L577-L588) を使う。したがってAPIを二つに分けた。

- `AL_HEAL` は使用skill rankを使い、skill DBのSP表は13,16,...,40。Rangeは9、AfterCastActDelayは1000ms。
- `AB_HIGHNESSHEAL` は習得済みAL_HEAL rankを基礎量へ使い、使用中Highness rankを後段係数とSP costへ使う。整数除算の順序をsourceどおり維持する。
- `skill.conf` defaultは `max_heal_lv=11`, `max_heal=9999`。AL_HEAL最大rank10はこのレベルcapより低いので、通常AL_HEAL基礎量にcapが割り込まない。
- どちらのAPIもMeditatio、partner bonus、status/equipment/global modifiers、対象側処理、undeadへのdamage経路を適用しない。結果は最終実回復量ではない。

## コンパイル設定とconfig defaults

| 設定 | 採用値 | 出典・扱い |
| --- | ---: | --- |
| `PRERE` | 定義 | `src/config/renewal.hpp` L7-L10 |
| Renewal formula macros | すべて未定義 | 同L20-L75の `#ifndef PRERE` 節全体を無効化 |
| `enable_baseatk` | `0x9` | `conf/battle/battle.conf` L13-L14。base ATK component計算の有効対象設定 |
| `min_hitrate`, `max_hitrate` | 5, 100 | 同L77-L79。通常攻撃hit rate clamp |
| `agi_penalty_type`, `agi_penalty_target`, `agi_penalty_count`, `agi_penalty_num` | 1, 1, 3, 10 | 同L81-L95。既知のFLEE penalty default。本APIの基準hit rateには適用しない |
| standard `max_aspd` | 190 | `conf/battle/player.conf` L79-L89。third/extended/summonerのdefaultは193で、職別処理が必要 |
| `max_heal`, `max_heal_lv` | 9999, 11 | `conf/battle/skill.conf` L248-L249 |

## 未実装・未確定

- jobごとのHP/SP/EXP/ASPD table、全job cap、全weapon delayと装備条件。
- 完全なATK/MATK assembly、weapon variance/refine、属性/size/race、skill modifiers、critical。
- 命中判定の全経路、囲まれFLEE penalty、回避・命中の全bonusとrandom roll。
- DEF/MDEFのHard/Soft合成、SP regenerationとINT例外。
- 完全なheal target pathと全modifier。`AL_HEAL`射程やdelayを利用可否判定へ接続する処理。
- rAthena固有の全skill/job DBをゲームへ移すこと、および日本公式の特定時点との完全一致。

## 固定revisionの出典コード

すべて上記SHAの固定ファイルを実際に確認した。

- [compile switch](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/config/renewal.hpp#L7-L75)
- [Stat point level table](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/statpoint.yml#L25-L42), [Base Lv99 cumulative total](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/statpoint.yml#L218-L232), [level-up point delta](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/pc.cpp#L8252-L8260)
- [Stat point cost and range summation](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/pc.cpp#L8798-L8830)
- [Base ATK stat components](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L2424-L2495), [Pre-RE MATK range](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L2510-L2515), [Pre-RE HIT/FLEE](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L2700-L2711)
- [Base hit rate, penalties/modifiers, clamp](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L3258-L3317), [battle config defaults](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/conf/battle/battle.conf#L13-L14)
- [ASPD delay constants](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.hpp#L40-L67), [Pre-RE job/weapon `amotion`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L2400-L2414), [renewal-only ASPD conversion and final `adelay`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L4610-L4637), [standard ASPD cap](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/conf/battle/player.conf#L79-L89)
- [AL_HEAL and Highness Heal source branches](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L545-L588), [AL_HEAL rank, range, delay, SP](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_db.yml#L1414-L1455), [Highness Heal rank and SP](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_db.yml#L19668-L19697), [heal cap defaults](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/conf/battle/skill.conf#L248-L249)
