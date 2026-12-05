# Phase 8H 下部タブ式操作・メッセージ・戦闘ログ

## 状態と境界

- 8Hの範囲はレビュー済みの契約に沿う。基点は8G統合後の`5c581f0e23f45e161df99f76d8d3df8a9642c1b0`。
- 戦闘可否、救援条件、報酬、save可否、perception許可は既存coreと投影APIを正本とし、Godot UIへ規則を複製しない。save v1、skill/request経路、pause境界、8Gの投影境界を維持する。
- 8Iの3D素材、8Jの配布、Phase 9は対象外。Windows GUI/OS mouse/実描画FPSはheadless自動受入から推定しない。

## 確定契約

### 下部command領域

- 既存CommandPanelを下部中央の暗色半透明領域として使い、`操作`、`メッセージ`、`戦闘ログ`のheaderと単一contentを置く。初期表示は`操作`。選択中ページだけを表示し、tab切替や折畳みはgameplay pauseを起こさない。
- 折畳み中もtab headerと未読状態を表示し、tab切替・再展開できる。panelの高さはviewportに合わせ、1280x720では約15〜22%を目安にする。頭上overlay予約矩形は可視CommandPanelの実rectを使う。
- 独立CombatLogPanelとlog開閉buttonは撤去し、既存150件combat log、rejection連続集約、past scroll位置保持、eviction、latest復帰を`戦闘ログ`へ移す。終了reportはcore reportを正本とする最新1戦表示を維持し、結果導線は操作tabに残す。
- 操作tabはF5/F6、J/K/G/B、C/P/H、常時表示の救援buttonとcore由来理由、boss再挑戦、combat/order/hunt状態、結果、育成、pauseへの既存導線を保持する。練習UIは通常fieldで隠し、fixture専用操作を維持する。pause/load/newgame後の救援可否は最新core状態から再描画する。
- 既存shortcutはtab選択に依存せず、UI focusはTab/E等を奪わない。panel上のmouse inputをfield raycast/zoomへ伝播させず、scroll領域のwheelだけがscrollする。

### 通知とcombat log

- messageの最小型はspeaker/category/message。通常の公開操作結果とsystem通知のみを保存し、架空NPC会話、内部AI理由、生combat event、raw entity値、不要なfile pathを蓄積しない。
- message履歴はcombat logと独立した最大150件。最新追従、過去閲覧位置保持、eviction、最新復帰、tab外/折畳み中の未読件数を持つ。messageが最新表示中でも非表示tabで増えた分は未読に数える。
- `set_feedback`由来の公開通知をmessageへ一度追加する。combat feedbackは`consume_combat_feedback`を一度だけ消費してcombat logへ一度登録し、同じcombat eventをmessageに複製しない。
- perception tier低下、field load、new game、明示resetなど既存log clear境界ではmessageもclearし、旧world通知を残さない。失敗したloadは現在field維持契約に合わせ履歴も保持する。

### 8Gレビュー軽微修正

- 頭上表示の配置順は敵だけでなく、self以外の任意のselected EntityIdを優先する。
- 頭上anchorは明示`HeadAnchor`を優先し、なければ`ProfessionBody`の上端を使い、武器・ringなどの兄弟meshによる横ずれを避ける。既存body構造を維持し、将来model差替え可能な小さなanchor契約とする。

## 自動受入

- 実main sceneのheadless finite-frame verifierで3viewport、tab/collapse/unread、150件上限、scroll/eviction/latest、messageとcombat logの非重複、clear境界、操作導線、救援disabled理由、result/progression/shop、pause/shortcut、wheel/click境界、overlay選択優先/anchor/reserved rectを検証する。
- 既存field/HUD/8G/pause/save/progression/roster/boss/camp/balance/GDExtension verifierの対象を維持する。GUI目視、OS mouse、実描画FPSは実施していなければ`NOT_RUN`。
