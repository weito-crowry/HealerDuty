# Phase 8L 試遊後の戦闘フィードバックUI

## 対象と境界

8K試遊後の追加要望として、actorの頭上HP/MPバーを画面上のanchor位置へ固定し、pause menuに「ゲームに戻る」ボタンを追加し、許可された回復/ダメージ実量を短い浮動数値で表示する。coreの戦闘規則、PerceptionView/feedback投影、save v1、既存FX/SE/log、8J/8K packageは変更しない。

## 確定仕様

- 自己・味方全員・選択中敵のbarはHeadAnchorの画面投影中央から固定pixel間隔で真上に置く。actor/camera/zoom/KO復帰へ追従する。他actor/bar/name/HUDとの重複回避では移動・非表示にせず、画面端では同じanchor位置のまま必要に応じclipする。behind/地形遮蔽/画面外、仲間HP/MPの感知tier、敵は選択時だけbar表示という既存境界を保つ。HUDは前面に描画する。名前は足元の既存表示を使い、名前側の重複回避は維持する。
- Escとpause menuの最上段に置く全幅「ゲームに戻る」buttonは同じ`resume_requested`経路を使う。最小解像度でもbuttonと既存menu操作が見え、button inputをfieldへ伝播しない。同期中/同期失敗では既存world復旧境界を越えてresumeしない。subpage Escは従来どおり階層を戻す。
- 投影済み`consume_combat_feedback`のtarget IDと、HP観測規則で許可された`amount`だけから表示する。coreの`effective`は実際に適用された回復/ダメージで、overhealは別field。要求量、overheal合算、HP差分からの推定は使わない。amountが非公開/欠落/0、target IDが不正なら表示しない。heal/reviveは`+実量`の緑、damageは`−実量`の赤。継続heal/damageも同じ公開feedback経路を使う。既存の盾吸収表示は維持する。
- 浮動値は固定barの上に画面座標Labelで即時表示し、20px太字・暗色outline、開始alpha 1、1秒で上へ約36px移動してalpha 0となる。actorがいる間はHeadAnchorに追従し、開始からの上昇offsetを加える。各投影eventを独立したslotに入れ、同額eventもまとめず上書きせず待たせない。小さなsequence横offset以外の大きな重複回避を行わず、自然な時間差による重なりを許容する。
- 画面外/behind/遮蔽/公開外targetの表示を抑える。最終打撃でKOしたtargetは、最後に確認したHeadAnchorを使い現在の数値を残り寿命だけ表示できる。その他のtarget消失ではそのtargetの表示をclearする。load/new game/camp救援/training reset/知覚tier低下/scene終了では既存clear境界で数値を消す。pause/sync中は寿命とalphaを進めない。UIはマウス入力を受けない。
- 浮動値poolは同時128件までを上限とする。上限に達した場合は既存表示を消さず新しい表示を拒否し、件数を診断値として記録する。通常想定の負荷内では全件を独立表示する。

## 実装判断

core `PerceivedCombatEvent`は既にvisible target IDとtier許可済み`amount`を持つ。`InternalEffectEvent::Damage/Heal`の`effective`が投影され、heal overhealは独立しているためRust/GDExtension APIの変更は加えず、既存単一consumption経路を再利用する。world overlayに固定barとbounded 2D floating-number layerをまとめ、既存`game_demo.gd` clear境界から管理する。pause resume buttonは既存PauseMenu→GameHUD→game_demoのsignal経路へ接続する。

## 自動受入

`verify-phase8l.ps1`は実main sceneで、3 viewportの固定bar位置、同一anchor密集、選択変更/移動/zoom/遮蔽、pause buttonの寸法/click/再pause/階層/sync復旧、実feedback投影との接続、heal/damage/DoT/HoT表示、連続3件と同額別event、0/overheal/KO/actor消失、alpha/寿命/pause/clear、pool上限、入力透過を確認する。save・救援 verifierは実commit/reset経路でfloating number clearも確認する。既存8K/8G/HUD/pause/progression/8I-C/save/field/roster/boss/camp/balance/GDExtension verifierの契約を維持する。

画面表示の自動検査とWindows GUI/OS mouse/実描画FPSの人手受入は分け、未実施は`NOT_RUN`と記録する。

## 対象外

8J/8K配布物とユーザーsave/settingsの変更、save schema、HP/MP/perception規則、戦闘balance、既存FX/SE/logの置換、Phase 9/10は対象外。

## 実装・検証結果（2026-12-08）

- `codex/phase8l-combat-feedback-ui`はmain `15de4a72bf03ebe5460f2542a18785fc03ff3603`から作成。固定bar、resume button、bounded floating-number poolを実装し、8L headless verifierをPASSした。Windows GUI/OS mouse/実描画FPS/実renderer captureは`NOT_RUN`。
- 8G/K/HUD/pause/8I-A/B/C/progression/save/field/field-roster/boss/camp/balance/GDExtension load verifierをPASS。8Gの旧重複bar回避条件は8L固定位置契約へ更新してPASS。save verifierでは実load commit/new-game commit、camp verifierでは実救援経路でfloating number clearを確認した。
- Rust/GDExtension変更なし。Rust fmt/workspace tests/Release rebuildは今回実行していない。`verify-godot.ps1`は既存Release extensionのloadとAPI projectionをPASS。
- progression verifier終了時に既知の`2 ObjectDB instances were leaked at exit`警告が一回出た。原因調査は対象外とし、ゲームruntime leakとは断定しない。
- 8J/8K配布物と通常user save/settingsは変更せず、再exportもしない。自動検査は実画面/人手操作の代替にしない。

## レビュー確認：致死hitとdespawnの順序（2026-12-08）

- Rust coreの通常field tickはcombat effectを解決した後に`advance_field_lifecycle`を呼ぶ。`advance_field_despawns`はKO actorで`knocked_out_at`を現在tickに設定し、regionの`corpse_ticks`経過後にのみretire/despawnする。実contentの通常fieldとbossはともに40 tickで、同tickでは差が0のためdespawn条件に届かない。
- Godotはtick後にfield lifecycle eventを反映し、その後`consume_combat_feedback`を一度消費する。したがって通常coreの致死hitは、KO tickでactor bodyがまだあり、投影済みeffective damageの浮動数値を生成できる。今回の同tick競合指摘に対する製品コード変更は不要と判断した。
- `verify-field-roster.ps1`を実行し、通常fieldの選択targetへ`magic_bolt`を送る実core戦闘でKO transitionを観測した。新規pool labelの`−20`が同じKO tickに生成され、PerceptionViewのHP減少と一致し、bodyがそのtickに残ることを追加検証した。その後の40 corpse tickでbodyが退場し、既存report/respawn検査もPASSした。synthetic visual eventではなく実combat feedbackからの確認である。
- 同tickに新actorをspawnして旧targetの数値へ誤接続しない点は、EntityIdごとのpool記録と通常の40 tick corpse windowで保たれる。最終hit用orphan表示はKO feedbackにだけ許可し、その他のactor消失時clearは変更していない。
- この確認はheadless main-scene受入であり、画面上の実renderer表示や人手GUI受入を証明しない。
