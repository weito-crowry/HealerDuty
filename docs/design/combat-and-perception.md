# 戦闘・データ・感知設計

## 中心となる設計

最大の独自要素は、ヒーラーが味方や敵の状態をどの程度正確に知っているかを、感知スキルや装備で段階的に変えること。戦闘の完全な内部状態と、各主体が使える情報を分離する。

## WorldStateとPerceptionView

### 確定

- 戦闘の正本となるWorldStateと、プレイヤーやNPCが認識できるPerceptionViewを分ける。
- UIもNPC AIも、原則として自分のPerceptionViewで得た情報を使う。
- 戦闘中に隠した正確な数値が、イベント表示やログを通じて漏れないようにする。
- 感知未習得時も見た目、動作、発言などから判断する余地を残す。

### 設計案

情報の段階例:

| 情報 | 低い認識段階 | 高い認識段階 |
| --- | --- | --- |
| 味方HP | 健康状態の見た目・割合 | 正確な現在値／最大値 |
| 味方MP | 消耗の様子 | 残量、必要なら回復可能量 |
| 状態異常 | 動作・外見・発言 | 状態名と残り時間 |
| バフ | 効果の兆候 | 効果名と残り時間 |
| 敵意・ヘイト | 敵の向き・攻撃対象 | 敵意水準や順位 |
| 攻撃予兆 | モーションや音 | 対象・範囲・発動までの目安 |

具体的な段階数や各スキルの解放項目は未確定。感知スキル以外に装備などの代替手段を設ける案がある。イベントの内部データを描画側にそのまま渡さず、PerceptionViewで公開範囲を整える。

## Phase 1E 初期実装記録（2026-12-02）

### 確定した実装挙動

- coreはobserverごとに `Untrained`、`LifeSense`、`Precise` を保持する。段階は仮実装で、全entityへ共通に適用する。
- `PerceptionView` はlive entityとHP観測だけを含む。未習得は `Critical`（現在HPが最大HPの1/3以下）、`Wounded`（1/3超〜2/3以下）、`Healthy`（2/3超）の区分を返す。
- 生命感知は `(current_hp * 100 + maximum_hp / 2) / maximum_hp` の整数四捨五入割合だけを返し、current/maxは含めない。最大HPが0なら割合0、未習得時の区分はCriticalとする。
- 精密感知はcurrent/maxを返す。observer自身はどの段階でも正確なHPを得る。
- observerまたはtargetの不在は `PerceptionError` として扱う。entity削除時はobserver段階も削除し、後続viewからentityを除く。
- event投影はobserver向け `PerceivedEvent` を作る。精密段階または自分自身がtargetのときだけ実適用量を含み、それ以外は量を含めない。内部 `SimulationEvent` はcore診断用で、ゲームUIへ直接渡さない。
- Godot UIはGDExtensionの `perception_view()` と投影済み `observed_events()` を使う。正確なHP getterと生のstatus文字列APIは公開しない。回復・検証用damageは感知未習得でもqueueできる。

### Phase 1E時点で後続へ残した範囲

- HP以外のMP、状態異常、バフ、ヘイト、攻撃予兆は未実装で、PerceptionViewにも実体を作らない。
- NPC AIは未実装だが、observer IDを受け取る同じcore観測APIを利用できる。
- 段階解放とHP区分の閾値は暫定。target別の感知、装備・スキルによる解放表は固定していない。
- このゲーム内情報境界はシングルプレイヤー向けであり、チート耐性や推測可能性の完全排除を目的にしない。

## Phase 3C/D 実装記録（2026-12-02）

- 状態情報はHP感知段階を流用せず、observer本人にだけ状態名・classification・残りtick・stack数・盾残量を返す。他entityは状態の有無だけを返す。状態の有無は定性的な見た目相当情報として許可し、詳細はGodotへ渡さない。
- `PerceptionView`は敵ごとのthreat数値や内部effect eventを含まない。Godotにはcoreが選んだ敵のtarget actorだけを投影し、CLIの完全な脅威表は`--combat --internal`で明示的に要求したときだけ出す。
- 通常skill eventは投影済み`PerceivedEvent`を経由する。GDExtensionにraw HP getter、WorldState snapshot、内部effect event、threat tableのAPIを追加していない。Phase 1EのHP tierは従来どおり維持する。
- 感知skill tree、他人の状態名・残り時間表示、戦闘AIは未実装。3EのKO/reviveとcombat reportは3E、総合受入は3Fで扱う。
- tick順、Refresh/Stack、整数倍率、盾順序、source attribution、engagement/threat閾値と仮デモ値の詳細は[Phase 3C/D実装契約](phase3cd-status-threat-contract.md)を参照する。

## 時間と更新

### 設計案

- 戦闘シミュレーションは固定tickを使う。
- 戦闘更新20Hz、移動60Hz、NPC AI 5〜10Hzを暫定値とする。これは将来の設計目安であり、Phase 0のtickがこの周波数で動いていることを意味しない。
- 長期的な再現性は固定tick、乱数seed、明示的な更新順で支える。
- Godotの物理処理とcore内の簡易空間アダプターが完全に同じ結果になる保証は設けない。

## スキルと効果

### 設計案

職業、スキル、ステータス、アイテム、敵、マップ、AIの設定をJSONデータ駆動にする。効果の初期候補は次の汎用操作:

- `Damage`
- `Heal`
- `ApplyStatus`
- `RemoveStatus`
- `Shield`
- `RestoreResource`
- `Revive`
- `ModifyThreat`

まずはこれらの効果をデータから参照・検証できる形を目指し、任意コードを実行するDSLやプラグイン基盤は作らない。キャスト、硬直、再使用待ち時間、global cooldown、バフ／デバフ、射程、射線、範囲効果は共通の戦闘規則として扱う案。各スキルの数値や対象選択の例外は後続で定める。

ヒーラーの初期候補には、標準回復、高速回復、大回復、継続回復、範囲回復、バリア、攻撃／防御バフ、浄化、蘇生、MP回復、ヘイト低下を含める。

## 戦闘計算の候補

### 設計案 — 未確定式

逓減防御の式候補:

```text
damage = A * S * K / (K + DEF) * M
```

回復式候補:

```text
healing = (B + P * S) * M
```

記号の意味、係数、整数丸め、軽減の適用順は未確定であり、この式を確定バランス仕様として扱わない。

回復では要求量と実際に回復した量を分け、上限を超えた部分をoverhealとして記録する。回復由来のヘイトは実回復量を基準にする案。バリア、蘇生、継続回復などへの適用は後続で整える。

状態の重複・更新方法の候補はRefresh、Stack、Replace、Strongest、Independent、Reject。状態ごとのどれを採用するかは未決定。

## NPC戦闘判断

### 確定

- NPC戦闘判断にLLMを使わない。
- 状態機械とUtility AIを組み合わせる方針。

### 設計案

追従、索敵、交戦、位置調整、回復・支援、回避、復帰などを役割と状況に応じて選ぶ。NPCごとに個性、熟練度、反応時間を持たせる。判断材料はNPC本人のPerceptionViewとする。パーティー指示はAIの選択に入力できるが、プレイヤーの操作で毎フレーム全行動を直接制御する設計を前提にしない。

## 戦闘後レポート

### 設計案

与ダメージだけでなく、実回復とoverheal、防護、バフ、浄化、蘇生、MP消費、敵意調整など支援行動を記録し、戦闘後に振り返れるようにする。レポートが戦闘中の隠し情報を露出しないよう、表示時点と情報の扱いを分ける。
