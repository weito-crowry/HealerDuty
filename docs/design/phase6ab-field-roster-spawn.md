# Phase 6A/B フィールド登録・敵spawn契約

## 読み方と対象

この文書はPhase 6A/Bで確定した実装境界と、初回バランス用の仮値を記録する。6Aは複数EntityIdのfield登録とactive combat session roster、6Bは森林の通常敵定義・出現・再出現を対象にする。6Cの敵種固有AI、6Dの自律狩り、6Eのボス、6Fの統合closeout、Phase 7の成長/装備/報酬/save、Phase 9の複数party/world simulationは対象外。

## 6A 確定契約

- `Simulation::world`と単調採番の`EntityId`を生きたentityの正本として維持する。field actorの登録情報（identityとNPC assignment）をactive session rosterと分離し、登録/解除は`EntityId`単位で行う。role文字列やmonster定義IDを個体keyにしない。同じrole/定義の複数個体を同時に保持できる。
- party order rosterは味方NPCの所属と指示対象だけを表す。field actor registrationはフィールド内の存在を表す。戦闘開始/終了時にruntime、focus、action、threat等を初期化する対象はそのsessionのactorだけとし、未参加actorのassignment、identity、position、HP/MP、statusを保持する。
- active combat sessionは当面ひとつ。開始APIは複数`EntityId`からなるenemy rosterを受け、参加対象を明示する。6A/BのF5操作は選択中の有効な敵1体を開始対象にする。複数敵sessionはcore/CLI/Godotの自動受入で明示的に開始する。未選択時に旧training enemyへ暗黙fallbackしない。
- active session中、通常の敵対skill、AoE適用先、status pulse対象はsession roster内に制約する。外のfield actorへ効果を適用して、戦闘開始やreport参加を暗黙に発生させない。明示的なdiagnostic/training経路と既存の単一敵fixtureは引き続き利用できる。
- threat、focus、target、移動指示、KO/revive/cast/status cleanupをEntityIdで追跡する。KOを含むsession終端判定とreport確定をdespawnより先に行う。終了済reportはactor ID/factionと開始時に取得したidentity metadataを保持する。despawnはcombatant、perception、status、threat、AI、position、party order/target、adapter visual等の生参照を整理する。EntityIdは再利用しない。

## 6B 確定契約と仮値

- `ContentPack`に型付きmonster定義とspawn regionを追加し、既存fixtureでは省略可能にする。monster定義はID、日本語表示名、正の最大HP、最大MP、既存enemy role/loadout参照、初期personality profile、外見key、移動速度を持つ。スライム、森林狼、毒蜘蛛、術師を定義する。外見keyと戦闘数値を別fieldにする。敵種固有毒/遠隔魔法とbossは追加しない。
- 森林regionは既存64m四方fieldを使う。Godot main sceneの地形/Nav/物理で事前確認するspawn点をcontentに列挙し、player/party/他actorから離れた点だけをcoreへ候補として渡す。coreは有効候補とregion capを使って有限にspawnを試み、候補不足時は後続tickへ延期する。wall、水没、field外、actorとの重複位置を使わない。
- 初回は4種を各2体、8体spawnし、region capは12体とする。KO bodyは40 game tick表示した後despawnし、そこから200 game tick後に再spawnを試す。数値は初回受入用の仮値で、固定20Hzのgame tickだけで進む。offline経過は扱わない。
- monster選択とspawn点選択はJSONに記録した固定順を使い、外部乱数や非seed乱数を使わない。respawnは新EntityIdと初期状態/assignmentを持ち、旧threat/status/target/reportを継承しない。KO/despawn中の個体はsession終端計算と終了済reportへ残り、respawn個体は既存sessionへ参加しない。
- 既存training fixtureは明示的な練習構成として残し、通常森林fieldのresetで全敵を復元する仕様にしない。通常の敵出現/狩りは新規sessionで始める。

## Adapterと情報境界

- Godotはentity IDをkeyにbody、NavAgent、selection ring、target、telegraph、floating number、perception/status/threat表示、report metadataを対応づける。4人partyのF1-F4はparty slotを保ち、Eは敵選択を順送りする。world raycastは遮蔽を尊重し、選択消失時はplayerへ戻す。KO actorは選択可能。
- `game_demo.gd`は物理移動、LOS、NavMesh到達可能性、spawn候補の可否を提供し、coreはgame stateとcombat規則を所有する。通常HUD/NPCへ未投影のfield actor内部状態や全world rosterを渡さない。現在の基本観測範囲は暫定で、視界/観測距離は6C以降に扱う。
- HUDは既存4人party、14 skill、5軸perception、combat log、party orders、reportを維持する。戦闘結果通知を休憩等の現在HUD状態へ混ぜず、別通知として保つ。

## 自動受入

core/CLIでfield registration、roster分離、複数敵別threat/target/AI、session再戦、未参加敵保持、敵対AoE/周期効果境界、勝利/撤退/敗北/despawn後report freeze、ContentPack参照/範囲検証、region cap、game tick、blocked point延期、決定的順序、新ID、resetとrespawnを確認する。CLIに4種と複数敵、未参加敵維持、KO/despawn/respawn、休憩後の別敵、再戦を含むfield scenarioを追加する。

Godot実main sceneの有限frame自動受入で複数body、Nav/LOS、target ring/click、skill target、floating number/telegraph、report名/ID、選択消失、respawn位置、複数敵sessionと未参加敵の非参加を確認する。既存training fixtureは同じcore経路を使う。GUI人手受入は自動受入と分けてroadmapへ記録し、今回未実施のPhase 5 GUI/OS mouse確認は`NOT_RUN`のまま保持する。
