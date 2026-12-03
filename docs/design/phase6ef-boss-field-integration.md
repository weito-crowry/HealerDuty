# Phase 6E/F 森林の守護者・統合受入契約

## 目的と範囲

現在の64m森林fieldに明示交戦専用の守護者bossを追加し、Phase 6A〜Fを同じcore・field actor・session・report経路で自動受入する。6A/Bの通常8体、region cap 12、通常respawn cycleと6C/Dの敵AI・自律狩りを維持する。HP/MP/phase/戦闘規則は`healer-duty-core`が所有し、Godotはbody/Nav/LOS/予兆mesh、CLIは簡易space adapterを担う。

対象外はPhase 7の成長/装備/報酬/save、Phase 9の他party並行world simulation、一般的なscript engine、Campの敵を釣って帰還させる本格leash、GUI自動化。Windows GUI目視/OS mouseは別記し、未実施なら`NOT_RUN`とする。

## 方式

- **採用**: typed contentのboss encounter定義と小さな`simulation/boss.rs` runtimeを追加し、通常monster skill/loadout、core戦闘・area cast・field registration、active roster/report、Godot lifecycle eventを再利用する。召喚はboss encounter専用の有限枠とadapter確認済みspawn候補を持つ。
- **不採用**: boss専用戦闘処理や定義IDごとの条件分岐を増やす。通常のskill可否・damage・status・threat・reportと二重管理になる。
- **不採用**: 任意の段階スクリプト/汎用event frameworkを作る。Phase 6の1 bossに不要な仕組みを先行させる。

## 確定する動作

- bossは`forest_guardian` monsterとforest boss encounterとしてcontent定義する。通常regionとは別に1体だけ出し、passiveかつ自然aggro/social link/自律狩り候補から除く。安全なcamp中心と識別可能な北側boss areaを64m field内に置く。F5/Attackの明示選択でbossだけのsessionを始め、通常敵との混成・active sessionへの暗黙joinを拒否する。
- HPは整数の`current_hp * 100 <= maximum_hp * threshold_percent`で判定する。50%以下でPhase 2、20%以下でPhase 3。戦闘中は最大到達phaseを保持し、回復では戻らない。1tickに複数閾値を越えた生存bossはPhase 2、次にPhase 3の順で各entryを一度だけ処理する。HP 0のtickはphase entryと召喚を行わない。
- phase skill/range/priorityはcontentのtyped loadoutで定義し、既存AI request・MP/CD/cast/LOS/range・effect経路で実行する。Phase 1は通常近接と扇形強攻撃、Phase 2は通常近接と浄化可能な毒、entry時の有限増援、Phase 3は攻撃頻度/強度を上げたskillへ切り替え、caster中心円形AoEを使う。激昂はPhase 3用skill loadoutで実現する。phase名通知にHP閾値、exact HP、予兆数値、未公開phase詳細を含めない。
- Circleは`AreaTargetShape::Circle { radius_m }`を追加し、caster中心・cast開始時snapshot・固定impact tickをconeと共有する。中断/KO/LOS/高さと水平距離/MP/CD一度・通常damage/shield/threat/reportも共通経路を維持する。NPC danger/回避/安全距離/Godot shape-only projectionを対応し、opaque IDごとのmeshを再利用する。地面指定や別形状は追加しない。
- Phase 2はpoison spiderを最大2体召喚する。spawn点はcontentに列挙し、Godot adapterがNav到達性/衝突/clear位置を確認したindexだけをcoreへ渡す。重複または既存actorから2m未満の点は使わない。初回枠2体、retry間隔5 tick、開始から40 tickで未成立分をskipする。召喚は通常region cap/cycle/respawnに入れない。成功個体は通常field identity/body/AI/space・同一session/reportに追加し、個別threatを持つ。
- bossと増援は全敵KOまで既存Victory規則を使う。boss/増援のKOは通常40 tick corpse後に正常retireし、report row/identity/factionを保持する。生存中enemyの予期しないdespawnはInterruptedのまま。Retreat/Defeat/Interrupted後はreportをfreezeして増援をdespawnしphase/HP/MP/cast/statusを初期化する。Victory後bossは通常cycleで再spawnせず、明示的な再戦要求で新EntityIdとして再配置する。再戦要求がphase状態や前回召喚を持ち越さない。
- 自然aggroのsession rosterにはKOを含むparty全員とplayerを保持し、索敵/行動対象は生存者に限る。これによりsession中の蘇生とreport attributionを保つ。通常aggro開始・社会link・休憩・連戦の挙動を回帰確認する。

## 初回調整値（設計案、fixtureで確認して変更可）

- boss HP 600 / MP 80、速度3.0m/s。近接: Phase 1/2で18 damage、Phase 3で24 damage、20 tick cooldown。
- Phase 1扇形: 6m、半角50度、32 damage、16 MP、40 tick cast/telegraph、100 tick cooldown。
- Phase 2毒: 4 MP、10 tick cast、100 tick cooldown。既存の浄化可能なpoison statusを使う。entryでpoison spiderを最大2体。
- Phase 3激昂: 近接damage 25、16 tick cooldownへJSON skillを切り替える。円形攻撃: 半径5m、28 base damage、16 MP、40 tick cast/telegraph、100 tick cooldown。
- 各閾値/効果/skill参照/優先度/範囲/最大MP/重複/召喚上限/retryはcontent load時に検証する。最終の仮値はCLI同条件比較で、適切な防護・回復・毒浄化・回避・MP管理・ヘイト維持が有効、支援なしは苦戦または敗北となる範囲へ調整する。

## 受入証跡

6Fは既存200 workspace件とCLI 8 mode（既存6 mode+field+hunting scenario）を維持し、新しいboss scenario/modeを加える。core unit/integration、CLI同core実戦fixture、実Godot main scene finite-frame、release extension/field/HUD/roster/boss、Windows export/smoke、fmt/check/clippy/workspace test、`git diff --check`を記録する。境界unit test用HP操作と実戦勝利fixtureを区別し、phase全遷移、Circle/扇形、毒/浄化、増援/retire、AoE回避/被弾、支援差、shield/heal/MP/threat、victory/defeat/retreat/retry/report freeze、決定性、感知tier privacy、6AB正常retirement/異常despawn、通常狩り/party復帰を確認する。可能な軽量tick計測だけを記録し、最適化基盤は追加しない。

Windows実行はPowerShellの既存`cargo`/`scripts\verify-*.ps1`/`scripts\export-windows.ps1`手順をREADMEへ記録する。GUI目視とOS mouseは自動headless証跡と分ける。6E/Fはfeature branchへcommit・通常pushし、この作業ではmainへ統合しない。
