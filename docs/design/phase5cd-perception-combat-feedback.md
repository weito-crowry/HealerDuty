# Phase 5C/D — 感知拡張・戦闘feedback契約

2026-12-03に合意した5C/Dの実装契約。対象は初期4人PTと訓練敵1体の現在scene。5A/Bの選択正本、HUD、core/Godot境界を維持し、5E以降の範囲を先取りしない。

## 5C — 独立した観測権限

- observerごとにHPの既存`SenseLevel`を後方互換で維持し、MP・状態・敵意・予兆は独立した型付き`None/Basic/Precise` tierで持つ。初期値は各軸None。自己HP/MP/状態は従来どおり詳細を返す。NPCの判断は既存profileとobserver別PerceptionViewを使い、内部exact値の新規経路を設けない。
- MPはNone=他者値なし、Basic=四捨五入した割合barのみ、Precise=current/max。状態はNone=有無、Basic=状態ID/日本語短縮名/分類（同じIDはsourceを問わず一行に統合）、Precise=残りtick/stack/必要な盾残量。IDが一致する複数sourceの個数・source・期限・shield残量はBasicへ含めない。自己状態の詳細は維持する。
- 敵意はtierにかかわらず現在の注目対象を視覚情報として出す。Basicは選択敵の生存・敵対候補をthreat降順、同点はEntityId昇順の順位だけで示し、現在の注目対象と順位先頭を別フィールドにする。Preciseのみ実数値を加える。
- 予兆形状は全tierで表示する。BasicはcoreのAreaCastSnapshot由来の残りtick/発動tick、Preciseは形状・攻撃特性・該当contentの基礎damageを示す。基礎damageは軽減、盾、発動時位置、LOSを含む最終被害ではない。存在しない属性やボス情報を追加しない。
- content状態定義へ任意の日本語短縮名/説明を加え、未設定時は既存IDを使う。Fは既存のHP感知advanceのまま。折り畳み練習panelにHPと独立4軸の個別設定・advance/resetを置き、tierの昇降を検証できるようにする。通常HUDのtier表示は簡潔にする。party rowと選択対象はBasic MPを丸めbar、Precise MPをcurrent/max、許可された状態名/分類/detail tooltip、敵意順位を表示する。ターゲット変更やtier低下では旧tooltipとhidden bar値をclearする。
- observer/entityのspawn・despawn・KO・resetと権限消失を追従し、存在する0と未公開fieldを分ける。hidden値をprojectionへ格納しない。

## 5D — 観測済みfeedback

- `TickResult`の通常Combat/InternalEffectイベントをcoreでobserver別に一回投影し、GDExtensionの通常gameplay APIは投影結果だけを返す。旧`project_events`/`combat_events`互換は残す。diagnostic APIは別経路とし、raw diagnostic HP変更は通常ログへ流さない。`SimulationEvent`と`InternalEffectEvent`が表す同一HP効果は内部効果側だけから数え、Cleansed/StatusRemoved等の重複も統合する。
- HP数値は自己またはHP Preciseのみ、MP/status/shield/threat値は対応する独立tierのみ。HP割合ではdamage/heal量を出さない。overhealはHP exactが許す場合だけ。未知の他者skill名、NPCの正確cast完了tick・cancel理由・拒否理由・内部数値は通常投影しない。自己requestの拒否は理由を表示できる。projectionはtick結果の権限snapshotで確定し、後のtier変更で過去へ遡及しない。権限を下げる訓練操作では画面ログをclearする。
- 決定的なtick内順序/sequence、単一のbridge消費点、有限履歴150件を暫定値とし、reset/scene終了でclearする。通常投影には内部tickを含めず、bridgeはTickResultごとに一度だけ消費して再読表示を防ぐ。同tick複数actor・複数効果を保ち、非数値イベントは定性的に表現する。
- HUDに右dockで折り畳み/scroll可能な日本語時系列ログを加え、damage/heal/status/盾/threat/KO/revive/cast/self拒否/MPを表示する。上限は暫定150件、同一player拒否の連続表示をまとめる。対象bodyの短いdamage flash/回復色/盾/状態/KO・復帰表示と、同時6件までのfloating numberを加える。`amount`がないeventは定性的にし、許可された数値だけ表示する。表示はcore結果の表現に限り、戦闘状態を変更しない。予兆meshはopaque TelegraphIdで再利用し、終了/取消/KO/reset/scene終了時に除去する。練習panelとログはhotbarより上に収め、3 viewportで中央fieldを保つ。

## 対象外と受入

正式なskill習得・装備・消費・経験値・本格report/party操作UI（5E）・統合GUI（5F）・複数敵/world roster/狩場（6）・成長/装備/永続化（7）は対象外。core権限組合せと漏洩、status/threat/telegraph、event順序・重複・履歴の自動受入、GDExtension通常/diagnostic境界、実main scene headless、CLI 6 mode、build/export/smokeを検証する。Windows GUI目視とOS mouse eventは自動受入と分け、未実施ならNOT_RUNと記録する。
