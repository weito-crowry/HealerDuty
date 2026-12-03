# Phase 6C/D 敵種AI・自律狩り契約

この契約は現在checkoutの初期森林field、4種の通常敵、単一player party、単一active combat sessionを対象とする。coreがcontent解釈、敵対判断、参加roster、戦闘、休憩状態を正本として持つ。Godotはbody/Nav/LOS/到達可能候補を返し、CLIは明示した簡易adapterを使う。Phase 6A/Bの既存契約とcloseoutは[6A/B設計](phase6ab-field-roster-spawn.md)および[Phase 6 roadmap](../roadmap/phase6-monsters-hunting.md)に残す。

## 敵loadoutとfield行動

- `MonsterDefinition`の任意`combat_loadout`はprimary hostile damage skill、任意secondary skill/優先度/条件、primary skill内の距離帯を持つ。任意`behavior`はpassive/proactive/social、視界距離、social link距離、leash、固定候補の巡回半径/間隔を持つ。未指定monsterは既存Enemy role skill/profileへfallbackする。roleを種別ごとに分岐させない。
- content検証は敵faction/target/effect参照、スキル射程、距離帯、secondary条件/priority/重複、最大MPで実行不能なloadout、速度上限20m/s、視界/social/leash/patrolの範囲と組み合わせを検査する。
- 初回仮設定: スライムはpassive、2.5m/s、近接1〜2m・7 damage/40tick cooldown。森林狼はproactive、4m/s、近接1〜2m・15 damage/16tick、10m内の同種をlink。毒蜘蛛はproactive、3.2m/s、近接biteと条件付き`spider_venom`（2 MP、10 tick詠唱、100 tick CD）を使い、毒は浄化できる周期damageのみで回復阻害を付けない。術師はproactive、2.8m/s、6〜10mで5 MP/20 tick詠唱のboltを使い、primary MP不足時は2m以内の無料staffへ切り替えて接近する。各種のsight/leash/patrol値はJSONを参照し、暫定調整値とする。
- skill実行、状態効果、MP/CD、詠唱中移動停止、range/LOS/reposition、脅威更新は既存core戦闘経路を通す。種別固有damageの直接適用やAI専用効果処理を追加しない。player向けhotbar metadataには敵skillを追加しない。
- proactiveは当tickの敵→生存party actor LOSがClearで、視界内の場合だけ新sessionを開始する。social linkは同種・明示link範囲・当tick clear LOSの交戦仲間がいる場合だけ参加する。passiveは自然aggroしない。参加候補はEntityId順。新規敵参加時にreport identity/actor rowとthreat targetを追加するが、既存actorのHP/MP/status/cast/threat/assignmentを再初期化しない。非参加敵は通常hostile skill/periodic effectの対象外。respawnは新EntityIdで、可視aggroか明示Attackが起きるまで参加しない。
- 戦闘tick順はtick/休憩、status時間とpulse、autonomous hunt、natural aggro/join、leash、詠唱完了/取消、NPC判断、diagnostic/training、player/NPC要求、report finish、field corpse/despawn/respawn、actor/action refresh。新規開始/途中join/死亡/撤退/終了はこのcore順とEntityId順で決定する。
- KO敵は40 tick corpse表示後にretireをactive sessionへ記録してbodyをdespawnする。reportのidentity/faction/actor rowとKO/各集計は保持する。全敵がKOまたは正常retireならVictory。KO前の生存actorを外部からdespawnした場合はInterruptedを維持する。dead IDはfocus/移動/索敵/link/LOS/spatial候補から外し、despawn時にstatus/threat/runtimeをcleanupする。
- 敵の通常status残時間/周期はworld tickで進む。field monsterに関係するharmful pulseは参加中の同一sessionでのみ適用し、戦闘外は適用しない（周期予定はcatch-upせず再開）。友好的HoT/buffは時間経過し、別session中のoff-roster pulseはreportへ混入させない。
- leash超過は最小方針としてactive session全体をRetreatにする。敵HP/MPは保持しhomeへ戻る。F6/自律hunt停止後は80 tickのaggro graceを置き、partyが検知域を一度離れるまで再索敵しない。既存Retreat/Interrupted reportは後から書き換えない。

## 自律狩りと操作

- 自律狩りは初期OFF。通常HUDの「自律狩り開始/停止 H」またはHで切り替える。C/PでCamp/MoveWithPlayerを選ぶ。F5/F6、skill、WASD、wheel、選択操作は維持する。playerの移動/skill/healは自動化しない。
- 公開状態はIdle/Search/Pull/Fight/Recover/Return。Campは固定anchorから12m、MoveWithPlayerはplayerから16m内の敵を候補にする。索敵主体は生存tank（不在なら最初の生存party actor）。距離/敵群数/EntityIdで決定的に選び、当tick clear LOSとadapterの到達可能・候補LOSを要する。候補なし/失敗時は20 tick待って再試行する。
- 選択した敵へ既存sessionを開始し、party combat AIと明示Attackを継続する。Wait/Rest/Retreatは自律狩りを停止し新pullを止める。Follow/Gatherはparty移動を反映しながら探索する。Victory後はKO actor有無とtank自身のexact HP/MP、tank視点PerceptionViewの味方HPでRecoverまたはSearchする。Defeatは停止、Retreat/Interruptedは停止/Return。KO味方は自動蘇生せず新規pullを止め、playerの蘇生を待つ。
- entry閾値はtank caution `3500 + 20*caution` basis pointのHP、resource management `3000 + 30*resource` basis pointのMP。終了閾値はそれぞれ`8500 + 5*caution`、`8000 + 10*resource` basis point。味方HPは許可された正確/割合/定性PerceptionViewだけを使い、WoundedをRecover対象にするのはcaution 65以上。仲間の非公開MPは参照しない。20Hz world tickで休憩は最大HP 3%/秒・最大MP 5%/秒。終了閾値まで回復してから次pullへ進む。
- Camp中のFollow/休憩/撤退後はpartyがanchorへ戻る。MoveWithPlayerはplayerの現在位置へ移動する。敵全体をキャンプへ連れ戻す仕様ではなく、通常敵のleashとsession全体Retreatで追跡範囲を制限する。

## 自動受入と後続

- coreテストはcontent validation、slime passive、wolf proactive/LOS/social join、spider poison/cleanse、caster range/LOS/MP fallback、determinism、corpse despawn中のVictoryと異常生存despawnのInterrupted、dead target cleanup、grace/leash、Camp/MoveWithPlayer、回復と別敵再戦、tier境界を確認する。
- CLIは既存6 modeと`--field-scenario`を保ち、新`--hunting-scenario`で二連戦/休憩/別EntityId/report/明示player Barrier fixtureを確認する。Godotのfield roster検証は通常main sceneでLOS/Nav/body/自律pull/toggle/Retreatを有限physics frame実行する。GUI目視とOS mouseは自動受入から推定しない。
- 仮HP/MP/damage/cooldown/距離/AI頻度/見た目は今後調整する。6E boss、6F総合closeout、Phase 7成長/装備/報酬/save、Phase 9他party並行encounterは本契約に追加しない。

## 実装・自動受入記録

- workspace 200 tests、content 37、6A/B回帰13、6C/D 7が成功。`fmt --check`、workspace check/clippy、`git diff --check`も成功。
- CLI既存6 modeとfield/hunting scenarioが成功。field scenarioはinitial spawn/session/lifecycle 11ms、region cap 12・adapter候補12。hunting scenarioは別EntityIdのVictoryをtick 17/369で記録し、Recoverを含む計371tick・27ms、明示player Barrierと両report行を確認。
- Godot release extension、extension/HUD/field/field-roster headless検証とWindows export/smokeが成功。通常main sceneではidle patrol移動、wolf自然aggro/social join、spider poison/Cleanse、caster 8m LOS/詠唱/effect、selected skill、KO corpse/despawn/report freeze/respawn、Camp pull/toggle/Retreatを確認。
- GUI目視とOS mouse eventは`NOT_RUN`。Godot runtime query数とtick負荷のprofilingは未計測。数値/見た目は初回調整値。後続は6E boss、6F統合closeout、Phase 7成長/装備/報酬/save、Phase 9並行party encounter。
