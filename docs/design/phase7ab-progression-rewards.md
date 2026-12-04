# Phase 7A/B 成長・報酬契約

## 範囲

Phase 7A/Bと、その前提になるP0性能改善を対象にする。Phase 7Cのskill tree/正式感知習得、7Dの装備・消耗品運用、7Eのsave/load、7Fの統合調整、Phase 9のNPC社会/自律配分/商取引は後続。既存Phase 0〜6の契約とcloseoutは変更せず、training resetは成長・所持品を初期化しない。

## P0 空間query

- `verify-boss.ps1`の実main sceneを同じ条件で前後計測した。最初のbaseline 3runは各582 tickでVictory、`npc_pairs=7978 / spatial_candidates=345280 / combat LOS rays=10182`、平均CPUは18.549/20.194/22.422ms、最大45.975/96.800/76.749msだった。元scriptには中央値/p95/p99と区間内訳がなく、baselineの分布は未確認。
- Nav到達性と候補LOSは、coreが次tickに実判断/位置選択すると分かったactor-targetだけをfreshに問い合わせる。decision cadence、target変更/消失、session開始/join、危険予兆の反応時点、boss phase切替、KO/respawn、LOS状態変化と整合させる。非判断tickは既存移動intentを維持し、位置候補未提供と実測した空候補を区別する。
- 実skill/cast/area impact/natural aggro/social linkで必要なEntity間LOSは毎tick取得し、古いClearを攻撃許可に使わない。Nav/地形変化後の候補結果を実判断で使わず、到達可能性・LOS・距離帯・危険回避を保つ。
- field/boss spawn点はinitial/respawn dueまたは明示rechallenge時だけ確認する。boss戦では未処理のsummon phaseが残っている間、同じtick内のphase entryと即時召喚にfresh候補を使えるよう確認し、成立しなかったsummonはretry due tickだけ再確認する。
- 目標は平均16.7ms未満、最大50ms未満。headless計測はGUI実FPSではない。単発OS負荷と安定したcore/adapter費用を分けて記録し、未達時は根拠と残作業を記す。

### P0実測

Windows native、Godot 4.7.2、release GDExtension、headless実main sceneの`verify-boss.ps1`を変更後に3runした。各runはVictory、582 combat tick、最大15 actor node。1 tickの手動`_physics_process(1/60)`実行時間から最近順位p50/p95/p99を算出した。GUI FPSは未計測。各runは平均11.582/10.894/11.448ms、p50 10.029/9.934/10.017ms、p95 23.666/21.904/22.653ms、p99 37.870/29.361/32.875ms、最大48.253/44.241/98.786ms。run間中央値は平均11.448ms、p50 10.017ms、p95 22.653ms、p99 32.875ms、最大48.253ms。平均は60Hz予算16.7ms以下、p99は20Hz budget 50ms以下。3run合計1746 sample中253が16.7ms超過、1が50ms超過。98.786ms outlierと同tickに`map_get_path` 69.180ms、candidate-query interval 93.470msを観測したが原因は未確定で、OS負荷とも断定しない。

queryはbaseline→変更後で`npc_pairs=7978→7978`、`spatial_candidates=345280→128592`(62.8%減)、combat LOS ray `10182→10182`。変更後は1runあたりNav closest-point 162672、Nav path 156301、candidate LOS ray 162672、spawn point確認320。3run中央値の区間平均はcandidate query 6.502ms(内部のNav/LOS時間を含む)、actual combat LOS 0.163ms、core advance 0.140ms、spawn query 0.053ms。区間時間は包含関係があるため加算しない。performance diagnosticsはverify-bossからのみ有効化し通常game_demoでは無効。

後続の計測helper変更後にもverify-bossを1run実行しVictory/582 tickを確認した。平均12.589ms、p50 10.662ms、p95 26.083ms、p99 37.366ms、最大71.475msで、同runのcore advance最大42.907ms。これは上記3run集計に含めず、headless測定のrun間変動として別記する。

Phase 7A/B統合後の4run計測、run別p50/p95/p99/max、before/after候補数と残る50ms超過は[Phase 7 roadmap](../roadmap/phase7-progression.md)に記録する。

## 7A キャラクター成長

- core `Simulation`が`EntityId`に結び付くplayer/party memberの成長を保持する。actorのKO/蘇生/休憩/移動/再戦やtraining resetでは維持し、enemy spawnと未登録training fixtureには適用しない。登録しないfixtureのHP/MP/skill値は現在のまま。
- 初期職業はhealer/tank/melee/mage。Base Level上限20、Job Level上限10、level 1開始、Base levelごとにstat point 3、Job levelごとにskill point 1。累積XPの閾値はcontent JSONの昇順配列で定義し、単一grantの複数level up、cap到達時の超過端数、整数overflowを決定的に扱う。skill pointは今回消費せず7Cへ保持。
- 初期HP/MPは現行値を維持: healer 100/100、tank 180/100、melee 110/0、mage 120/100。基礎値(STR/VIT/AGI/INT/MND/DEX/LUK)は職業contentに置く。VITは1点ごと最大HP+12、INT/MNDは各1点ごと最大MP+8、STR/INT/MNDは対応powerを1点ごと+200 basis points。AGI/DEX/LUKは今回戦闘式に接続しない。
- damage/healの基礎値をpowerで四捨五入scaleしてから既存status modifier、reduction、shield、Health/Mana、threat、overheal/report経路へ渡す。Base Level 1の基準statでは係数1.0。HoT/DoTは各pulse時点のsource powerでscaleし、shield/status stack等の既存順序を維持する。派生max HP/MP増加時はcurrent絶対値を保ち上限だけ更新し、KOの0 HPは蘇生しない。成長配分は非戦闘中のみ受理し、統計変更はatomicなtyped requestとしてcoreが検証する。
- 通常UIに自己Base/Job level・XP・未使用point、stat配分操作、partyの公開levelを出す。既存hotbar/感知tier/戦闘情報境界を維持する。

## 7B 戦闘報酬

- monster contentにBase/Job XP、currency、optional loot tableを持たせる。loot entryはitem ID、fixed count、0〜10000 basis pointの独立drop確率。item定義はID/name/stack上限のみ。初期値は数戦内のlevel upを体験できる仮調整とする。
- session sequence、enemy EntityId、monster definition、reward eligibilityはsession開始またはjoin時にcoreがfreezeし、KO/normal retirement後もreport確定まで保持する。Godotの表示名から報酬を推定しない。勝利session終了境界で一度だけgrantし、report再読・再描画では再付与しない。Defeat/Retreat/Interrupted、training fixture/command、boss summonは報酬なし。boss本体は通常monster報酬を持てる。
- 個別報酬recipientはsession ally roster。party内の有効な通常damage、実回復、shield吸収、revive、cleanse、beneficial statusのいずれかをsession内で確認したとき、roster全員へ共有資格を適用する。これによりsupport機会がなかったhealerと、貢献後にKOしたactorも0にならない。自己heal/overhealのみ、無効request、診断raw damageは寄与に含めない。
- 各recipientが同量XP/currencyを受け取り、lootはrecipientごとに独立抽選する。安定した整数mixとseed/session sequence/enemy ID/recipient ID/drop indexでrollし、標準hash実装や実行環境に依存させない。XPはlevel capまでclampし、wallet/item stackの上限超過はそのrecipientのreward全体をatomicに拒否してreportへ理由を残す。
- 7D前の最小walletとitem stackをcharacter stateに置き、後で同じcore正本をinventoryへ拡張する。通常forest fieldは報酬有効、practiceは無報酬。save未実装のため、終了でprogression/itemsが消えることをUI/READMEに表示する。

## 表示・検証

- coreがprogression command/view、victory report内の受領XP/currency/drop/level upを所有する。Godotはprojectionとtyped commandだけを表示し、報酬を生成しない。reportは既存戦闘統計と今回報酬を分ける。
- 対象範囲と具体的な自動受入一覧は[Phase 7 roadmap](../roadmap/phase7-progression.md)に記録する。GUI目視/OS mouseはheadless検証から推定せず、未実施なら`NOT_RUN`。
