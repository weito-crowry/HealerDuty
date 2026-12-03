# Phase 5E/F — 戦闘結果・party操作・操作性契約

2026-12-03に指定されたPhase 5E/Fの実装契約。対象は現行の4人partyと訓練敵sceneであり、5A/B・5C/Dの情報境界とcore/Godot責務を維持する。

## 5E — 戦闘終了report

- 終了済み`CombatReport`/`ActorCombatReport`を戦闘統計の正本とする。core reportへactor IDとfactionを保持し、Godot adapterは戦闘開始時のactor identityからID、faction、表示名、player識別を結果metadataへ固定する。UIは現在の選択やworld rosterで過去のactorを推測しない。
- 勝利/敗北/撤退/中断、経過時間、self概要、味方全体概要、陣営別actor詳細を日本語で表示する。self概要と味方概要は、有効回復・過剰回復を同じ尺度のbarで比較し、盾吸収、浄化、蘇生、強化付与回数、MP消費/回復、与damage、KOを含む。actor詳細も既存report値だけを使う。集計分母が0なら「対象なし」とし、shield付与量/uptimeなど未集計値は表示しない。
- report表示を専用scene/scriptへ分け、終了後だけ参照可能にする。最新1戦を保持し、新session/resetで前回分をclearする。結果通知は通常HUDに残し、手動で開閉・再表示できる。結果panel、log、練習panelは同時に複数開かず、開閉状態とbutton文言を揃える。3 viewportでscrollと配置を確認する。
- reportの新しい表示面は合意済みの終了後集計公開である。感知tierは変更せず、現在/過去のhidden HP/MP、正確なthreat、未知skill数値、内部AI情報を追加しない。

## 5E — party操作

- 既存Follow/Wait/Gather/Attack(target)/Retreat/Rest/Camp/MoveWithPlayerを練習panelなしに使えるようにし、coreが受理した指示・hunting mode・target名・戦闘/休憩/待機状態を表示する。受理は変更後の状態、拒否はcoreの日本語理由で知らせ、Godot側で規則を複製しない。
- F5は生存中の選択敵を優先し、敵を選択していない場合は現行仕様の訓練敵fallbackを使う。明示選択されたKO/不正IDは同じIDでcoreへ送り、無関係な敵へfallbackしない。F6撤退、J/K/G/B/C/P、既存skill・移動・選択・感知入力を維持する。練習resetと通常の再戦/休憩を別操作として残す。
- 簡潔なactor行動表示は公開projectionだけで実現できる範囲に限る。AI reason/profile/utility、候補経路、他者のhidden MP/CD等は通常HUDへ出さない。world roster、複数敵、despawn管理は追加しない。

## 5F — 統合操作性

- logは末尾近くの閲覧中だけ自動追従し、過去閲覧中は位置を保つ。先頭150件を削除する時も閲覧位置を補正し、新着件数から最新へ戻せる。拒否の連続まとめはeventの同一性を比較し、表示文のprefix一致を使わない。
- 表示文は実際の投影event fieldだけを使う。MP消費者/amount、回復、shield吸収、KOのevent schemaを確認し、推測値は足さない。tier低下時はlog、floating number、tooltip、予兆詳細を即座にclearする。
- wheelはScrollContainer上ならUI scroll、field上ならcamera zoomとする。通常buttonのfocusはnone。Escapeは開いたpanelを先に閉じ、閉じた状態でcastを中断する。HUD操作からworld picking/WASDを妨げない。
- Godot実main sceneのheadless有限frame検査で合成mouse/key eventをviewport経由で投入できる場合、実際のGUI consumptionとscroll/zoom/castを確認する。これはOSの実マウス受入とは別扱いとする。Windows GUI目視と人手playはユーザー実機で後続確認し、未実施は`NOT_RUN`と記録する。スクリーンショットは既存環境で無理なく取得できた場合のみrepo外へ保存する。

## 対象外・受入記録

- Phase 6の複数敵/world roster/spawn/狩場/ボス、Phase 7の育成/正式感知習得/装備/save、永続report履歴は対象外。
- 既存workspace 177件、CLI 6 mode、profile/支援fixture、GDExtension情報境界、field/HUD/main scene、Windows export/smokeを維持する。勝利/敗北/撤退/中断の到達不能なscene結果はcore fixtureで明示し、実main sceneの自動受入とGUI目視を分けて記録する。
- 利用者向けGUI起動/手動確認チェックリストはREADMEへ、詳細な受入結果とPhase 6引継ぎはPhase 5 roadmapへ記録する。
