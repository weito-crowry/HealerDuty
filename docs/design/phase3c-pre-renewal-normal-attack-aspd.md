# Phase 3-C: Pre-Renewal通常攻撃・ASPD

## 位置づけ

TaskHub #959の確定範囲。`healer_duty_core::formulas::pre_renewal`に通常の単発物理攻撃resolver、PC/通常monsterの攻撃時間計算、独立した連続攻撃時刻管理を追加する。Phase 3-A/Bのcomponentと判定helperを合成するpure Rust APIで、既存CombatRequestやGodotへ接続しない。

参照資料はTaskHub #60 rev.1、#63 rev.3、先行TaskHub #955/#958とレビュー#2520/#2529。式の固定参照はrAthena commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` のPre-Renewal経路。特定の日本版公式パッチへの完全一致は主張しない。GPL実装コード、weapon/job DB全体、その他DB行の本文は転記しない。

## 入力契約

- Jobとweaponの全組合せ表は保持しない。呼び出し側が選択済み`job_weapon_base_motion_milliseconds`を数値で渡す。代表fixtureとしてNovice/Fist=500msとSwordman/1hSword=550msを使う。
- PC weapon attackはeffective DEX、weapon最大ATK、optional weapon levelから通常の単発範囲を組み立てる。weapon levelなしは裸手のDEX値、ありは`floor(DEX * (80 + 20 * weapon_level) / 100)`。最小値は最大ATKでclipする。
- NonPlayerはcontentのmin/max ATKを直接渡す。minがmaxを超えた入力はmin=maxへ正規化する。DB、職業、武器IDをformula APIへ持ち込まない。
- `NormalAttackInput`はPhase 3-A physical attack componentとtarget hard/soft DEFに、attacker/target区分、HIT/FLEE、target attacker count、CRI、target LUK/critical defense、FLEE2を添える。`NonPlayer`はPhase 3-Bと同じordinary monster相当。
- `target_attacker_count`はsourceのbyte counterに対応する`u8`。0..=255をそのまま処理する。3-Dでparty/world roster人数をこの入力へ変換するときは、256以上の扱いを先に定める。
- CRIは1/1000単位。critical defense percentはu16入力のままrate式へ渡し、100超を無断でclampしない。3-Bのsigned rate規則に従い、対象LUK差引き後の負値とpercent multiplierの積もi64で保持する。
- 攻撃resolverが受け取る乱数列はu32値。global RNGやseed stateは持たない。戻り値に消費数を返し、roll不足は消費済prefixを持つerrorとする。

## 確定式

### ASPD表示、attack motion、再攻撃delay

PCのPre-RE基礎motionはjob×weapon tableの値`base`を使い、`base - floor(base * (4*effective AGI + effective DEX) / 1000)`で計算する。default standard-class capはmotion 95..=4000msで、再攻撃delayは`2 * motion`。標準player ASPD上限190と`MIN_ASPD=8000`を適用する。

表示ASPDは整数`floor((2000 - motion) / 10)`で、範囲は-200..=190。これは表示用bucketであり、実間隔は表示値から復元しない。例えばbase=500, AGI=20, DEX=10ならmotion=455ms、表示ASPD=154、実delay=910ms。一方、表示154を20ms刻みへ戻した参考値は920msになる。

通常monsterはPCのAGI/DEX式・ASPD表示を使わない。contentのAttackMotionとAttackDelayを独立入力とし、motionは100..=8000ms、delayはmotion以上かつ8000ms以下にclampする。未指定時defaultの100msもこの入力契約へ渡す。sourceでは通常monsterのdelayはASPD debuffでmotionと同じように伸びず、各status fieldから攻撃再使用時刻を決める。

attack motionはアニメーション/攻撃動作側の値、attack delayは次の攻撃を許すrecharge側の値で、同一扱いにしない。PCのunit delay処理では`adelay`と`amotion + 最小motion`を別の時刻へ設定する。NonPlayerの通常攻撃は`adelay`を使い、mob固有AI delayも別にある。

### 通常単発攻撃

1. target FLEE2が非0なら`roll % 1000 < FLEE2`を先に行う。成立時はperfect dodgeで終了する。
2. attacker CRIが非0なら、3-Bのtarget区分・target LUK・critical defenseを適用したrateに対し`roll % 1000 < CRI`を行う。成立時は必ずcritical hitで、HIT rollを使わない。
3. criticalでなければ、3-BのPC-only target-count FLEE penalty後に作った5..=100 hit rateへ`roll % 100 < hitrate`を適用する。
4. 通常hit時だけ武器/content damage rangeを抽選する。`min < max`なら`min + roll % (max-min)`で上限exclusive。幅0は固定値で、damage rollを消費しない。
5. raw damageは3-Aのstatus attack + 選択したweapon/content値 + flat equipment bonus。通常hitは3-Aのhard DEF割合軽減→soft DEF減算後にminimum 1を適用する。
6. criticalはweapon/content rangeのmaximumを使い、rAthena Pre-RE通常攻撃と同じくhard/soft DEFを両方無視してminimum 1を適用する。

`resolve_normal_attack`の乱数消費順は、FLEE2 roll（FLEE2>0のときだけ）→CRI roll（attacker CRI>0のときだけ）→非criticalのHIT roll→命中後のweapon/content range roll（幅>0のときだけ）。critical defense後のrateが0以下でも、attacker CRIが非0ならsource順どおりCRI rollを消費する。special/multi-hit選択は入力に含めない。

### 連続攻撃時刻

`AttackCadence`は正の固定intervalと次の絶対攻撃時刻だけを保持する。開始時刻を含めてdueを数え、遅れて呼ばれた場合も予定時刻のphaseを保ったままdue件数を返す。時刻の進行がu64を越える場合は状態を更新しない。実戦側がattack delayをintervalとして渡し、target変更や停止時刻の意味を3-Dで決める。

## 手計算golden vectors

| 入力 | 手計算 | 期待値 |
| --- | --- | --- |
| Player DEX=99、weapon level=4、maximum ATK=180 | `floor(99*160/100)=158` | supplied range 158..=180 |
| Player base motion=500ms、AGI=20、DEX=10 | `500 - floor(500*90/1000)=455`、`2*455=910` | motion 455ms、表示154、delay 910ms |
| PC ASPD cap | `motion=max(95, raw)` | 表示190、delay minimum 190ms |
| NonPlayer base motion=120、base delay=90 | delayをmotion以上へclamp | motion 120ms、delay 120ms |
| hit rate=100、status ATK=10、weapon=5..=10、equipment=2、hard DEF=25、soft DEF=100、rolls 99,4 | `99%100` hit、`5+4=9`、raw=21、`floor(21*75/100)=15`、15-100=-85 | damage 1、roll消費2 |
| CRI=300、target non-PC LUK=0、weapon maximum=10、status=10、equipment=2、CRI roll=0 | `0<300`、raw=22、criticalはDEFを無視 | critical damage 22、CRI rollのみ消費 |
| FLEE2=1000、perfect-dodge roll=999 | `999<1000` | perfect dodge、後続rollを消費しない |
| interval=500ms、first=1000ms、now=2100ms | 1000/1500/2000msがdue | 3回、next=2500ms |

実装assertionは`crates/game-core/tests/pre_renewal_normal_attack.rs`に置く。

## 今回のP2確認と3-Dへの残り

- #2520の極値論点のうち、今回追加するAGI/DEX×base motionはu128中間値で計算し、攻撃component加算はchecked arithmeticにする。既存3-Aのmagic-defense入力境界/MDEF policyは通常物理攻撃resolverの対象外であり、3-Dでcombat接続時に整理する。
- #2529のcritical defenseはu16境界を通してi64演算し、100超も丸めずに扱う。target attacker countはu8の全域を計算する。sourceのunsigned-byte countを256以上のparty rosterからどう作るかは3-Dに残す。
- 乱数列消費順と条件付き消費をunit testで固定する。3-Dではsourceのmulti-attack/Double Attack判定がcriticalより前に入ることを踏まえ、必要な場合はその抽選をresolverの前段へ置く。
- weapon/job全DB、dual wield、arrow/ammo固有damage range/追加roll、weapon refine/size/element/race、特殊skill/追加hit、状態modifier、range/LOS、combat state接続、Godot/Lua/UI/NPC AIは3-DまたはPhase 7へ残す。
- 3-CのCadenceは時間スケジュール部品であり、実戦側のaction delay、tick wraparound、target/session中断時の再開方針は決めない。

## 固定参照リンク

- [Pre-RE PC job/weapon base motionとAGI/DEX補正](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L2201-L2264)
- [Pre-RE PC motion capと`adelay = 2 * amotion`](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L4314-L4339)
- [PC/NonPlayer ASPD recalculation differences](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp#L5954-L6009)
- [ASPD cap/divider/display constants](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.hpp#L37-L62)
- [ASPD display projection from capped motion](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/clif.cpp#L14712-L14717)
- [Standard player max ASPD default](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/conf/battle/player.conf#L71-L74)
- [Representative Pre-RE Novice and Swordman BaseASPD rows](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/job_aspd.yml#L84-L114)
- [Perfect dodge → critical → hit order](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L5053-L5088)
- [Critical target-LUK/critical-defense formula and roll](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L2817-L2945)
- [Player/non-player normal weapon damage bounds and exclusive weapon roll](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L2350-L2404)
- [Critical DEF ignore and Pre-RE hard/soft defense/minimum damage](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L3105-L3115) and [Pre-RE DEF reduction/minimum clamp](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L4541-L4553) and [minimum damage](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/battle.cpp#L4578-L4597)
- [PC/non-PC attack delay and action timing](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/unit.cpp#L1734-L1785)
