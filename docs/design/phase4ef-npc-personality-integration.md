# Phase 4E/F — NPC個性・熟練度と統合自動受入

2026-12-03に指定されたPhase 4E/F実装契約。既存のcore戦闘規則・観測境界・Godot adapterを基礎に、個人profileによる決定的な判断差を加え、Phase 4全体を自動受入する。

## 目的・採用方針

- role（tank/melee/mage/enemy）と分離した型付き個人profileをcontent JSONで定義し、各actorの`NpcAssignment`から参照する。同roleの複数actorが別profileを使える。既存assignmentは4C/D互換の明示`default`へ解決する。
- 候補値をassignmentへ複製する方式と、JSON profile ID参照方式を比較し、参照方式を採用する。値の正本をcontentに一つ置き、未知IDとJSON重複をvalidationする。個人差は現在のruntime actor IDとsession runtime内に限り、永続ID・成長・セーブは後続段階。
- 全7軸は整数0〜100。未指定時は明示default（mastery 50、reaction_speed 100、他5軸50）とし、mastery 50の4tick判断周期、reaction_speed 100の即時危険反応、他軸の中立値で4C/D互換を保つ。

## 7軸の行動上の意味

| 軸 | 判断への反映 |
| --- | --- |
| mastery | 判断周期を6/4/2tick（0/50/100）へ変え、位置候補評価のrole適合度を0.5〜1.5倍する。 |
| reaction_speed | 最初に観測した敵予兆IDから回避開始までの遅延を`ceil((100-value)*20/100)`tickとする。通常urgent判定はこの遅延を飛び越えない。 |
| aggression | 攻撃utilityを`70 + (value-50)/5`、接近utilityを`50 + (value-50)/10`、tank防御utilityを`100 - (value-50)/2`とする。 |
| caution | Tank防御開始HP閾値を50〜80%（50値で既存65%）とし、予兆回避先では危険形状からの安全余裕を増す。全profileが危険形状内への候補進入を避ける。 |
| coordination | 明示Attack orderは常に優先する。明示Attack以外ではtank focusを基本とする。値が50未満なら、最近敵の距離に`(50-value)*0.05m`を足してもtank focus対象より近い場合に個別対象へ切替える。 |
| resource_management | Mage瞑想開始MP閾値をattack costの0.5〜1.5倍（50値で既存閾値）にする。skill可否と消費は既存combat経路が判定する。 |
| threat_management | Tankの挑発utilityを`65 + value/2`とし、70以上のnon-tankは敵の公開threat targetが自分のとき設定済みfade skillを選べる。内部threat値は参照しない。 |

個性は意思決定の優先度と遅延だけに表し、ランダム失敗、命令の無意味な無視、能力値成長、HP/MP/skill規則の変更を加えない。utility値とprofile数値は通常HUDへ出さず、行動理由とprofile IDは比較fixture/自動検証で確認する。

## 予兆・位置取り・休憩の契約修正

- 敵casterがactorとhostileで、actorが扇形の有効範囲内にいる予兆だけを危険として扱う。形状包含は発動・AI・候補安全確認で同じcore関数を使う。
- 予兆IDごとの最初の観測tick、反応可能tick、退避済み状態をactor別に保持する。予兆再観測やurgent処理で時刻を更新/短縮しない。予兆消滅・KO・撤退/session終了/reset・actor削除で状態を整理する。cast中断は既存cancel経路を使う。
- 予兆への反応が遅れている間も、通常位置取り候補は敵の有効予兆の危険範囲とprofile安全余裕内へ入らない。候補がすべて危険・未到達・未提供なら理由を分けて停止し、未提供をreachable/clearと推測しない。未提供時の生成候補fallbackは明示opt-inされたCLI fixtureに限る。Godot adapterは観測済み候補だけを使う。
- Restは生存actorだけを回復する。KO中はHP/MPの端数を加算せず、既存の小数remainderも破棄する。蘇生はRestで行わない。
- 現在のsession開始がnpc assignment mapを再構成するため、未参加敵assignmentが失われ得る。Phase 6の複数敵移行課題としてroadmapへ残し、今回はworld rosterを追加しない。

## Phase 4F自動受入

- 既存`--autonomous-combat`の無支援敗北、支援勝利、threat handoff/reacquire、AoE、party order fixtureと4A/B・4C/Dの既定profile比較を維持する。
- 同role・同HP/MP/位置・同一tick要求/予兆条件のprofile比較で、reaction/mastery、caution/defense、aggression、resource、coordination/threat managementの判断差と同条件再現性をcore sessionで検証する。
- 実core sessionでVictory/Defeat/Retreat、支援skill、複数交戦の休憩→再戦、MP枯渇を自動確認する。GUI目視をプレイテストと呼ばない。
- Godot実main sceneの有限physics frame自動検証にprofile割当、reaction/evasion、movement/LOS、order/rest、KO/revive、combat result、reset/rebattle、retreat、navigation停滞なしを加える。GUI目視は別途`NOT_RUN`と記録してよい。
- README、AGENTS、roadmapへprofile値・操作・試験件数/結果・Phase 4 closeout・未実施GUI・Phase 5/6/7/9課題を記録する。

## 比較profileと4E/F実測結果

軸値の順は`mastery / reaction_speed / aggression / caution / coordination / resource_management / threat_management`。

| profile | 明示値 | 用途・比較理由 |
| --- | --- | --- |
| `default` | 50 / 100 / 50 / 50 / 50 / 50 / 50 | role定義/profile省略時の4C/D互換値。 |
| `steadfast_veteran` | 90 / 90 / 55 / 70 / 90 / 75 / 90 | デモTank。熟練・協調・ヘイト管理を高め、前衛維持を確認する。 |
| `aggressive_striker` | 70 / 80 / 95 / 25 / 65 / 40 / 45 | デモMelee。攻撃寄りの役割位置・回避判断を確認する。 |
| `disciplined_mage` | 80 / 85 / 35 / 85 / 88 / 90 / 95 | デモMage。慎重さ・資源管理・協調を強める。 |
| `careful_novice` | 20 / 20 / 30 / 90 / 70 / 80 / 65 | 低熟練・遅い反応・慎重な初心者比較。 |
| `focused_veteran` | 90 / 100 / 50 / 50 / 50 / 50 / 50 | 他軸を中立にして熟練度の候補選択を比較する。 |
| `fast_reactor` / `slow_reactor` | 50 / 90 / 50 / 50 / 50 / 50 / 50; 50 / 0 / 50 / 50 / 50 / 50 / 50 | 他軸を揃え、同じ20tick扇形予兆への反応遅延を比較する。 |
| `aggressive_low_threat` / `cautious_low_threat` | 50 / 100 / 95 / 50 / 50 / 50 / 0; 50 / 100 / 50 / 90 / 50 / 50 / 0 | ヘイト軸を揃え、攻撃性と慎重さだけでTank攻撃/防御の選択差を比較する。 |
| `resource_saver` | 50 / 100 / 50 / 50 / 50 / 90 / 50 | 同じ6 MP条件で通常Mageは攻撃、資源温存型は瞑想を選ぶ。 |
| `lone_hunter` | 50 / 100 / 50 / 50 / 10 / 50 / 50 | tank focusとの距離差が大きいと個別targetへ移るが、明示Attackは優先する。 |
| `threat_aware` / `low_threat_manager` | 50 / 100 / 50 / 50 / 50 / 50 / 95; 50 / 100 / 50 / 50 / 50 / 50 / 0 | Tank挑発utilityと、敵の公開targetが自分の時だけのFade判断を比較する。 |

4E/F自動fixtureの実測は、`careful_novice`が前面、`focused_veteran`が背面候補を選択。`fast_reactor`はtick 4に回避要求を出してHP110を維持し、`slow_reactor`は20tick予兆中に回避せずAoEでHP86となった。同一fast入力の結果は再現した。Tank比較はaggressiveがtank_strike、同条件neutralがtank_guard、caution 90はHP70%でもtank_guard、neutralはtank_strike。Mageはdefaultがmagic_bolt、resource_saverがmeditation。coordinationはdefaultがtank focus、lone_hunterが近い敵、明示Attackはlone_hunterでもfocus。threat_awareは挑発とFadeを選び、low_threat_managerは通常攻撃・Fadeなしだった。

デモ操作は既存のF5開始/F6撤退、J/K/G/BのFollow/Wait/Gather/Rest、C/PのCamp/MoveWithPlayerを維持する。Windows GUI目視は`NOT_RUN`。CLI `--autonomous-combat`の実測は無支援Defeat 537tick/26.9秒（Tank KO、敵HP198残）、healer支援Victory 461tick/23.1秒（有効回復109、Tank KOなし）、threat handoff後445tickでTankが再確保した。Godot実main scene自動検証はprofile別反応遅延、回避NPCのAoE回避と露出対象の被弾を確認した。

## 対象外

Phase 5の本格UI/report、Phase 6の敵種/spawn/respawn/複数群/ボス/狩場とworld roster、Phase 7の成長/装備/永続ID、Phase 9の持続NPC社会・募集・相性、save/load、ECS、外部LLM、Godot GUI目視を今回の実装完了条件に含めない。
