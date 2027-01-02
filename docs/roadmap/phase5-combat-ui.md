# Phase 5 — 戦闘UI

Phase 5はcoreの戦闘状態・観測境界を変えずに、Godot画面の戦闘操作と情報表示を段階的に整える。数値や一部文言は初回実装時の暫定値。後続段階へ安全ゲートや追加承認段階を設けない。

## 段階一覧

| 段階 | 内容 | 状態 |
| --- | --- | --- |
| 5A | ゲームHUD、party list、対象選択 | 実装・自動受入済み。GUI目視はNOT_RUN |
| 5B | content参照hotbar、cast/CD表示 | 実装・自動受入済み。GUI目視はNOT_RUN |
| 5B2 | Priest転職UI・既存core bridge | 実装・自動受入済み。GUI目視/OS mouseはNOT_RUN |
| 5C1 | Priest passive/基本支援技能のruntime接続 | 実装・自動受入済み。Windows GUI目視/OS mouseはNOT_RUN |
| 5C | HP tierと独立した感知能力・観測拡張 | 実装・自動受入済み。GUI目視/OS mouse eventはNOT_RUN |
| 5D | 戦闘演出、combat log | 実装・自動受入済み。GUI目視/OS mouse eventはNOT_RUN |
| 5E | 戦闘後report、party操作UI | 実装・自動受入済み。Windows GUI目視/OS mouse eventはNOT_RUN |
| 5F | 統合操作性検証 | 実装・自動受入済み。viewport合成入力はPASS、Windows GUI目視/OS mouse eventはNOT_RUN |

## 5C1受入記録 — 2027-01-02

- [Phase 5-C1設計・検証記録](../design/phase5c1-priest-runtime.md)の範囲でMG_SRECOVERY/PR_MACEMASTERY/PR_IMPOSITIO/PR_MAGNIFICAT/PR_GLORIAを全rank runtimeへ接続した。Suffragium/Kyrieは`not_implemented`を維持。sourceとの差異、対象範囲、natural SP tick、武器型は設計記録に明示した。
- `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace`（538件/0 fail）、CLI progression/Phase 3-F、release GDExtension build/copy、`verify-godot.ps1`とprogression/HUD/save/field/balance/boss verifierは全てPASS。実時間は設計記録に一覧化した。
- Windows GUI目視とOS mouse eventは`NOT_RUN`。headless受入から手動受入を推定しない。

## 5A/B確定範囲

詳細契約は[Phase 5A/B設計](../design/phase5ab-game-hud-targeting-hotbar.md)。Godot標準Control/Container/anchorでparty list、選択対象、self HP/MP/cast、hotbar、戦闘/指示パネルを分割し、中央のフィールド/予兆表示領域を確保する。標準UI機能を使い外部asset/pluginは追加しない。

EntityIdを唯一の選択正本とし、party row click、F1-F4/E、地形遮蔽を尊重するworld raycastで同じ選択を更新する。UIは投影済みPerceptionViewとplayerだけのCombatStatusを受け取り、core規則を複製しない。選択が消えた場合はplayerへfallback、空クリックは選択維持。KO actorは選択可能とし、クリック移動は実装しない。

HP tierは自己exact/未習得他者qualitative/生命感知percentage barのみ/精密exact+barを維持する。他者MPは表示しない。他者statusは存在有無だけ。通常feedbackからNPC内部拒否理由とexact cast tickを除き、必要なテスト診断APIは明示的に区別する。npc_actionsは物理adapter用にとどめ、通常HUDへAI理由を流さない。

skill slotは1〜0の10枠とU/M/T/R、Q alias。playerの既存14 demo skillをJSON presentation metadataから表示し、自己専用skillはself target、他は選択EntityIdへ同じcore requestを送る。CD/GCD/MPは選択可否のhintのみで、coreによる最終判定を保つ。Esc cancel、F5/F6、F、J/K/G/B/C/P、WASD、wheelを維持する。

画面は1280x720を基準とし、1024x640、1920x1080もlayout検証する。通常状態では詳細AI、raw tick、訓練damage/poison/resetを出さず、練習・開発panelへ折り畳む。戦闘終了reportは簡潔な結果表示で引き続き参照できる。

## 5C/D確定範囲と操作

詳細契約は[Phase 5C/D設計](../design/phase5cd-perception-combat-feedback.md)。HPは既存SenseLevel、MP/状態/敵意/予兆はobserverごとの独立tierを使う。selfはexact/detailを保ち、他者MP/状態/敵意/予兆は各軸の権限に従ってPerceptionViewとcombat feedbackを投影する。通常HUDへhidden値を渡して後から隠さない。

練習・開発panelにはHP、MP、状態、敵意、予兆の個別tier選択・次段階・個別初期化を置く。Fは従来のHP advanceを維持する。hotbarに現在tierを簡潔に表示する。party row/選択対象ではMP Basicを丸め割合bar、Preciseをcurrent/maxで表示し、状態Basicは許可名/ID/分類を同ID一行にまとめ、Preciseは許可された残りtick/stack/盾残量をtooltipへ出す。敵意表示は現在の注意対象とthreat順位を分け、Basicは順位、Preciseは順位と値を表示する。

通常gameplay UIはGDExtensionの投影済み`consume_combat_feedback`を一回だけ消費する。日本語ログは折り畳み/scroll可能で150件を暫定上限とし、連続する同一player拒否をまとめる。数値のないeventは定性表示、`amount` fieldがある場合だけ数値を表示し、値0を非公開と区別する。actor色の短時間演出と同時6件までのfloating numberは結果表現のみ。予兆はopaque TelegraphIdのMeshInstance3Dを再利用し、消失時に除去する。ログ/tier練習panelはhotbarより上の右dockで開閉する。

## 5A/B受入記録 — 2026-12-03

- Rust fmt、workspace check、workspace clippyはpass。workspace testは166件pass、0 fail（約15秒）。
- CLI default、internal、combat、combat internal、combat report、autonomous combatの6 modeはすべてexit 0（合計約54秒）。
- Godot release GDExtension build、extension verify、field verify、HUD verify、main scene有限frame起動はすべてpass。field verifyは既存の戦闘/回避/指示/撤退/KO/蘇生/report/resetを含む。
- HUD verifyは4 party row、EntityId選択とinvalid fallback、camera ray pick、terrain occlusion、空クリック維持、KO選択、HP 3 tier、他者MP/status非公開、player向け14 skill request、self-only target、tooltip、cast/CD、Q alias、1024x640/1280x720/1920x1080のpanel boundsと中央field領域を確認した。presentation APIは未掲載の敵/練習skill定義をGodot UIへ返さない。headlessではHUD rootのIGNORE、操作ButtonのSTOP、FOCUS_NONEとrow signalを確認し、OS mouse eventの実GUI伝播は未実施。
- Windows exportはHealerDuty.exeを作成し、書き出しexeのheadless起動smokeもpass。
- Windows GUIの目視と人手操作はNOT_RUN。Computer Use経路は必要Node.js 22.22以上に対し、環境のNode.jsが22.14で初期化できなかった。headless結果は実画面の視認性を保証しない。

## 5C/D受入記録 — 2026-12-03

- 実装は独立したHP/MP/状態/敵意/予兆tier、observer別projection、tier snapshotを使う一回限りのcombat feedback、実main sceneの個別tier操作、許可済み情報のHUD/log/簡易演出、ID別予兆Mesh再利用を含む。tier低下と練習resetは通常event履歴をclearする。phase5C/D設計契約と本記録に暫定値を保持する。
- `verify-hud.ps1`はBasic/PreciseのMP/status/threat/telegraph表示、数値0とhiddenの区別、status同ID集約、attentionとrankの分離、tier低下時のlog clear、150件保持/scroll、拒否連続まとめ、数値表示権限、number cap 6、予兆ID再利用/除去、結果panelを含むdock bounds、1024x640/1280x720/1920x1080を確認する。
- 最終`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`はPASS。最終`cargo test --workspace`は177件PASS、0 fail（0.59秒、増分build）。最初の依存再buildを含む実行は146.57秒。
- CLI default、`--internal`、`--combat`、`--combat --internal`、`--combat-report`、`--autonomous-combat`の6 modeは全てexit 0（最終実行合計約3.4秒）。autonomous結果は従来のDefeat/Victory/撤退/敵意移動/扇形回避/party order fixtureを維持した。
- `scripts/build-godot.ps1` release build/copyは最終実行PASS（VS開発shell起動を含み7.5秒）。report panelをscroll可能なright dockへ整理した後、`verify-godot.ps1`、`verify-field.ps1`、`verify-hud.ps1`、Godot main scene finite-frame起動を再実行し全てexit 0（合計26.3秒）。HUD受入は結果panel boundsも含め3 viewportを確認する。Rest fixtureはresetがtierを初期化する契約に従い、本番handlerでHP Preciseを設定してから回復量を確認する。
- 最新scene/scriptsで`scripts/export-windows.ps1`を再実行し、HealerDuty.exe 109,127,680 bytesを作成。exported EXEのheadless smokeはexit 0（export/smoke合計19.9秒）。`git diff --check`もPASS。
- Windows GUI目視とOS mouse eventはNOT_RUN。Node.js環境は変更していない。headless結果は実画面の視認性を保証しない。

## 5E/F実装契約・受入記録 — 2026-12-03

- [Phase 5E/F実装契約](../design/phase5ef-combat-report-ui-integration.md)の範囲で実装した。`ActorCombatReport`はsession roster由来のfactionをIDと一緒に保持し、GDExtensionは終了reportにID/faction/display name/player識別を追加する。通常のlive PerceptionView、combat feedback、診断APIの境界は変えていない。
- `combat_report_panel.tscn` / `combat_report_panel.gd`へ表示を分離し、終了済みcore reportから日本語のoutcome/時間/self概要/味方aggregate/actor詳細を描画する。味方aggregateは終了reportのally rowsだけを表示用に合算し、0分母は「対象なし」。有効回復とoverhealは同一尺度bar、盾は実吸収量。未知のuptimeや点数/順位は追加していない。最新reportは1戦分で、休憩では固定され、新session/resetでclearする。
- 通常HUDにFollow/Wait/Gather/Rest、Camp/MoveWithPlayer、F5開始/F6撤退を置いた。受理後はcoreのorder/hunting mode/target名と公開状態、拒否はcore理由をfeedbackへ出す。生存party actor選択のF5は既存訓練敵fallbackを維持し、明示選択KO/不正IDを別敵へ置き換えない。勝利後spawnは未実装。人手の再戦練習は明示resetを使う。
- 5Fはlog末尾付近の自動追従、過去行位置/150件eviction補正、新着から最新へ戻る操作、source/skill/target/reason event identityでの拒否集約を含む。MP消費/回復は投影eventのactor/target/amountを使う。tier低下時はlog・floating number・tooltip・tier依存の予兆表示を更新/clearする。ScrollContainerのrangeは`max_value-page`を使って位置を判定する。
- 1024x640/1280x720/1920x1080のmain sceneでreport/log/練習dockのbounds・scroll・同時表示なしを確認した。`Viewport.push_input`合成eventでWait buttonクリック、log/report wheel、field zoom、Escapeのreport closeを検証した。OS mouseおよびGodot GUIの人手目視は`NOT_RUN`。手動確認項目はREADME「Godot GUI起動と操作」に記載。Node.js環境は変更していない。
- Core report testは勝利/敗北/撤退/中断、roster、freeze、回復/overheal、盾吸収、浄化、MP、蘇生/KO等を維持し、faction検証を追加した。GDExtension verificationはlive境界、終了後ID/陣営/名前、撤退report、練習敵fallbackとinvalid target拒否を確認する。HUD verificationは実main sceneの撤退後report、終了前非公開、休憩後freeze、report開閉/reset/rebattle、KO選択F5拒否、0分母、ally totals、log、tier低下、dock入力/scrollを確認する。
- 完了時の全workspace/CLI/Godot/export受入結果・時間、test件数、commit/push SHA、GUI未実施はcloseout追記に記録する。Phase 6への引継ぎは、複数敵/world roster/spawn/狩場/ボスと、despawnをまたぐreport identity/assignment維持。Phase 7は育成、正式感知習得、装備、save、report履歴を扱う。5E/Fではこれらを実装しない。

### 5E/F自動受入closeout

- `cargo fmt --all -- --check` PASS、`cargo check --workspace` PASS (12.25秒)、`cargo clippy --workspace --all-targets -- -D warnings` PASS (11.92秒)。`cargo test --workspace` は177件PASS/0 fail (163.29秒)。既存177件とCLI profile/支援比較fixtureを維持した。
- CLI default、`--internal`、`--combat`、`--combat --internal`、`--combat-report`、`--autonomous-combat`の6 modeは全てexit 0 (合計9.80秒)。
- `scripts/build-godot.ps1` release GDExtension build/copy PASS (13.73秒)、`verify-godot.ps1` extension PASS、`verify-field.ps1` PASS (19.68秒)、`verify-hud.ps1` PASS (3.20秒)、Godot実main scene finite-frame PASS (0.63秒)。report metadata、情報境界、Retreat、freeze/reset/rebattle、report/log/practice panel layout、GUI合成入力routingを確認した。
- `scripts/export-windows.ps1` PASS (21.09秒)、HealerDuty.exe 109,127,680 bytes。exported EXE headless smoke PASS (3.55秒)。最終`git diff --check` PASS。
- Windows実画面キャプチャをrepo外の一時領域`C:\Users\weito\AppData\Local\Temp\healer-duty-phase5ef-final-102da8b5a6184fce9ac6e185dc63f349.png`へ保存し、main sceneの描画を確認した。これは起動画面の記録でありGUI目視/人手操作/OS mouse acceptanceではない。Windows GUI目視とOS mouse eventは`NOT_RUN`。READMEに手動確認チェックリストあり。Node.js環境は変更していない。
- Phase 5E/F実装commit: `e44c01672d622e375e83c4e4594af612faef4e10`。Phase 6引継ぎ: 複数敵/world roster、spawn、狩場、ボス、despawnをまたぐreport identity/assignment管理。Phase 7引継ぎ: 育成、正式感知習得、装備、save、永続report履歴。これらはPhase 5E/Fに含めない。

## 後続段階

- Phase 5A〜5Fの実装・自動受入とPhase 5B2補完は完了。実機GUIとOS mouseの手動確認はREADMEのチェックリストに沿って後続実施する。
- Phase 4の未参加敵assignment課題はPhase 6の複数敵移行へ維持する。Phase 5でworld rosterを追加しない。
