# Phase 5 — 戦闘UI

Phase 5はcoreの戦闘状態・観測境界を変えずに、Godot画面の戦闘操作と情報表示を段階的に整える。数値や一部文言は初回実装時の暫定値。後続段階へ安全ゲートや追加承認段階を設けない。

## 段階一覧

| 段階 | 内容 | 状態 |
| --- | --- | --- |
| 5A | ゲームHUD、party list、対象選択 | 実装・自動受入済み。GUI目視はNOT_RUN |
| 5B | content参照hotbar、cast/CD表示 | 実装・自動受入済み。GUI目視はNOT_RUN |
| 5C | HP tierと独立した感知能力・観測拡張 | 将来設計 |
| 5D | 戦闘演出、combat log | 将来設計 |
| 5E | 戦闘後report、party操作UI | 将来設計。5A/Bでは現行reportへの簡潔なアクセスを保つ |
| 5F | 統合操作性検証 | 将来設計 |

## 5A/B確定範囲

詳細契約は[Phase 5A/B設計](../design/phase5ab-game-hud-targeting-hotbar.md)。Godot標準Control/Container/anchorでparty list、選択対象、self HP/MP/cast、hotbar、戦闘/指示パネルを分割し、中央のフィールド/予兆表示領域を確保する。標準UI機能を使い外部asset/pluginは追加しない。

EntityIdを唯一の選択正本とし、party row click、F1-F4/E、地形遮蔽を尊重するworld raycastで同じ選択を更新する。UIは投影済みPerceptionViewとplayerだけのCombatStatusを受け取り、core規則を複製しない。選択が消えた場合はplayerへfallback、空クリックは選択維持。KO actorは選択可能とし、クリック移動は実装しない。

HP tierは自己exact/未習得他者qualitative/生命感知percentage barのみ/精密exact+barを維持する。他者MPは表示しない。他者statusは存在有無だけ。通常feedbackからNPC内部拒否理由とexact cast tickを除き、必要なテスト診断APIは明示的に区別する。npc_actionsは物理adapter用にとどめ、通常HUDへAI理由を流さない。

skill slotは1〜0の10枠とU/M/T/R、Q alias。playerの既存14 demo skillをJSON presentation metadataから表示し、自己専用skillはself target、他は選択EntityIdへ同じcore requestを送る。CD/GCD/MPは選択可否のhintのみで、coreによる最終判定を保つ。Esc cancel、F5/F6、F、J/K/G/B/C/P、WASD、wheelを維持する。

画面は1280x720を基準とし、1024x640、1920x1080もlayout検証する。通常状態では詳細AI、raw tick、訓練damage/poison/resetを出さず、練習・開発panelへ折り畳む。戦闘終了reportは簡潔な結果表示で引き続き参照できる。

## 受入記録 — 2026-12-03

- Rust fmt、workspace check、workspace clippyはpass。workspace testは166件pass、0 fail（約15秒）。
- CLI default、internal、combat、combat internal、combat report、autonomous combatの6 modeはすべてexit 0（合計約54秒）。
- Godot release GDExtension build、extension verify、field verify、HUD verify、main scene有限frame起動はすべてpass。field verifyは既存の戦闘/回避/指示/撤退/KO/蘇生/report/resetを含む。
- HUD verifyは4 party row、EntityId選択とinvalid fallback、camera ray pick、terrain occlusion、空クリック維持、KO選択、HP 3 tier、他者MP/status非公開、player向け14 skill request、self-only target、tooltip、cast/CD、Q alias、1024x640/1280x720/1920x1080のpanel boundsと中央field領域を確認した。presentation APIは未掲載の敵/練習skill定義をGodot UIへ返さない。headlessではHUD rootのIGNORE、操作ButtonのSTOP、FOCUS_NONEとrow signalを確認し、OS mouse eventの実GUI伝播は未実施。
- Windows exportはHealerDuty.exeを作成し、書き出しexeのheadless起動smokeもpass。
- Windows GUIの目視と人手操作はNOT_RUN。Computer Use経路は必要Node.js 22.22以上に対し、環境のNode.jsが22.14で初期化できなかった。headless結果は実画面の視認性を保証しない。

## 後続段階

- 5CはHP tierと独立した感知能力/観測境界を設計する。
- 5Dは戦闘演出とcombat logを扱う。
- 5Eはreportとparty操作UIを拡張する。
- 5Fは統合操作性を検証する。
- Phase 4の未参加敵assignment課題はPhase 6の複数敵移行へ維持する。Phase 5でworld rosterを追加しない。
