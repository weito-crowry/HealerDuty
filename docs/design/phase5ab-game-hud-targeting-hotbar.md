# Phase 5A/B — ゲームHUD・対象選択・スキルバー設計契約

2026-12-03に指定されたPhase 5A/Bの実装契約。対象は初期4人PTと訓練敵1体のGodot画面で、UIをゲーム向けHUDへ置き換え、EntityId主体の対象選択とcontent参照hotbarを加える。

## 目的と採用方式

- 左上に集中している検証用パネルを、party list、対象情報、戦闘/party操作、自己resource・cast・skill hotbarへ分け、中央のフィールドと危険予兆を視認できる画面を作る。
- HUDはcoreの`PerceptionView`、自己`CombatStatus`、許可された戦闘feedbackを表示する投影先とし、戦闘規則・可否・HP/MPをGodot側で再実装しない。
- 方式はGodot標準のControl、Container、anchor、themeを使う再利用scene/script構成とする。現在の単一大パネルを拡張する方式は責務が再集中するため採らない。Godot外のUI framework、画像、font、pluginは追加しない。
- 画面上の唯一の選択状態はEntityIdとし、role文字列との変換は初期4PT/訓練敵を接続するGodot adapterに閉じる。world rosterや敵の可変管理はPhase 6の対象。

## HUD確定範囲（5A）

- 左上party listにplayer、Tank、Melee、Mageを行として出す。行には名前/role、生存またはKO、EntityId選択強調、観測可能なHP、所有者本人に限るMP、状態の有無を表示する。KOした味方も対象選択できる。
- 上部中央に選択対象（味方/敵）の名前/role、生存状態、同じ観測規則に従うHPを表示する。訓練敵を選択したとき、enemyの公開`threat_target`を対象名で示す。threat数値は表示しない。
- 下中央にplayer HP/MP、self cast進捗とhotbarを置く。画面端には戦闘状態、party order、hunting modeと既存開始/撤退/Follow/Wait/Gather/Rest/Camp/MoveWithPlayer操作をまとめる。
- 初期windowは1280x720。1280x720と1920x1080を受入対象とし、Control anchor/containerでresizeへ追従させる。最低実用サイズは1024x640とする。パネルは必要な範囲だけの半透明背景とし、全画面背景や全画面mouse captureを置かない。
- 感知、訓練damage/poison、reset、tick、詳細AI診断などは初期状態で閉じた「練習・開発」パネルへ移す。戦闘終了reportは結果概要パネルから引き続き見られるようにする。
- 長い説明、AI内部理由、raw tick/debug値は通常HUDに常時表示しない。J/K/G/B、C/P、F5/F6、F、F1-F4/E、WASD、wheelは維持する。

## 対象選択確定範囲（5A）

- party行クリック、F1-F4/E、フィールド左クリックは同じ`selected_entity_id`を更新する。空クリックは選択維持。存在しないEntityIdは選択解除し、現在のdemo playerが存在すればplayerへfallbackする。
- フィールド選択はcamera raycastの最初の物理hitを使う。actorより手前の地形hitはactor選択にしない。KO bodyのcollisionは選択可能なままにする。
- 選択Entityにはfield上のring等を表示する。ringは描画専用で、combat/health/status情報を持たない。
- HUDの実ボタン操作はworld pickingへ伝播させない。背景の透明空間はmouse inputを無視する。UI focusはWASDを妨げず、通常のボタン操作の直後にも移動できる。wheel zoomは維持する。クリック移動は追加しない。

## 情報境界

- HP表示は既存`PerceptionView`の3段階をそのまま使う。自己はexact数値、未習得の他者は定性的状態/KOのみ、生命感知は割合barのみ（割合数値なし）、精密感知はexact数値とbarを表示する。
- 他者MPは常に非表示とし、viewにMP fieldがないentityへ空bar/0を作らない。statusは他者について存在の有無だけを示し、詳細、残時間、shield残量を出さない。自己resource/cast詳細は自己用`CombatStatus`から表示する。
- HP tierはMP/status/threat/予兆認識の拡張に流用しない。F感知は既存訓練操作を維持し、5Cの独立感知設計は今回追加しない。
- GDExtensionの通常`combat_events()`はKO/reviveとcastの開始/終了を最小限に投影し、他actorの`completes_at_tick`、cast詳細、cancel reasonを返さない。`combat_rejections()`はplayer自身のrequestのみを返す。全actor診断がverifyに必要な場合は`diagnostic_*`と明記したAPIだけを使う。
- `npc_actions()`等のphysics adapter APIは移動/検証に必要なら維持するが、通常HUDへreason/utilityを渡さない。party list、対象panel、world marker、tooltip、feedbackは同じ観測済みviewに基づく。

## Hotbar確定範囲（5B）

- 明示的なplayer向け表示metadataを持つJSON skill定義から、ID、表示名、説明、target rule、MP、cast/CD/GCD/recovery tick、range、LOS要件を取得する。表示名/説明はoptional metadataとし、既存JSON fixtureはmetadataなしでも読み込める。presentation APIはNPC/練習専用の未掲載技能定義をGodot UIへ返さない。未知IDと不正metadataはloaderまたはHUD割当検査で検出する。
- 1〜0の10枠は順に`basic_heal`、`quick_heal`、`greater_heal`、`magic_bolt`、`regen`、`barrier`、`blessing`、`protection`、`poison`、`cleanse`。補助枠U/M/T/Rは`resurrection`、`meditation`、`taunt`、`fade`。Qは`basic_heal` alias。全14 skillをbuttonと同じrequest経路で起動し、Escでself castをcancelする。
- self-only skillはplayer自身をtargetにする。他skillは選択EntityIdをtargetにする。未選択/失効時は理由を表示する。MP不足、CD、GCD等のUI表示はself `CombatStatus`とcontent定義だけから作るヒントで、slotをdisableせず最終可否はcoreへ送る。
- skill tooltipはJSONの短い説明と公開定義（target、MP、cast、CD、GCD/recovery、range、LOS）を表示する。CD残時間、GCD、recovery、cast名/進捗/残秒/self cast targetを示す。CD/GCD表示を使ってrequestを阻止しない。
- 新規外部iconを使わず、識別可能な簡易icon/短い日本語名とkey表示を使う。複数viewportでoverflowしない配置にする。

## 対象外と暫定仕様

- 5Cの感知能力拡張、5Dの戦闘演出/log、5Eの本格report・party操作UI、5Fの統合操作性検証は後続段階。Phase 6のworld roster/可変敵、Phase 7以降の成長/永続IDも今回追加しない。
- 短縮表示名、slot配置、色、minimum practical sizeは初回実装値であり、GUI目視結果をもって調整可能とする。headless試験だけで視認性を保証した扱いにしない。

## 受入契約

- 既存Rust workspace 163件とCLI全modeを維持し、skill metadataの後方互換、通常/diagnostic GDExtension投影の境界を検証する。
- Godot build/verify、実main sceneの有限frame検証で、HUD配置、4 party rows、全14 skill、EntityId選択と遮蔽、HUD click非伝播、KO選択、各HP感知tier、他者MP/status/eventの非公開、self resource/cast/CD、戦闘/危険回避/party order/retreat/report/resetを検証する。
- 1280x720、1920x1080、1024x640で矩形のviewport内配置、重なり、中央field視認余白、hotbar overflowを検証する。Windows GUI目視/操作は自動検証と分けて結果記録し、未実施は`NOT_RUN`とする。

## 実装・自動受入結果

2026-12-03に5A/Bを実装し、自動受入を完了した。HUD部品はgame_hud、party_member_row、skill_slot scene/scriptへ分け、demo actorとのEntityId adapterはgame_demoへ置いた。skill presentationと通常event/rejectionのplayer-safe projectionはcore/GDExtension APIへ加えた。

- Rust workspace testは166件pass、workspace check/clippy/fmtもpass。CLI 6 mode、Godot extension/field/HUD/main-scene、Windows export/smokeもpass。詳しい実行結果は[Phase 5ロードマップ](../roadmap/phase5-combat-ui.md)に記録する。
- HUD headless verifyはHP 3 tier、他者MP/status非公開、選択・地形遮蔽・invalid fallback・KO選択、14 skill request/target、tooltip、cast/CD、3 viewportのlayoutを検証した。
- headlessでOS mouse eventは注入していない。HUD全画面rootのmouse IGNORE、party row Buttonのmouse STOP、focus none、party row signalは確認した。実GUI clickと画面視認はNOT_RUN。headless結果で視認性を保証しない。
