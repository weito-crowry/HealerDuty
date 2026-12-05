# Phase 8F HUD基盤・ポーズメニュー

## 状態

- Phase 8Fの対象と受入は合意済み。本文は実装契約とcloseoutの記録先とする。
- 既存のcore戦闘・成長・感知・save v1の契約は維持する。
- 画面の最終アイコン、頭上表示、右側支援表示、HUD tab/ログ統合、素材と実機描画品質は後続段階。

## 目的

HUDをGodot Control/Containerでコンパクトな暗色半透明テーマへ組み替え、自己情報・skill・仲間・field・下部操作の領域を分ける。Escapeから操作できるPause menuへ管理機能を集め、scene treeのpause状態で固定tickとworld操作を止める。既存の感知投影、通常skill、選択、party指示、救援、report、log、育成、skill tree、所持品、装備、shopを失わない。

## 確定範囲

- 左上に自己名、Base/Job level、自己HP/MP数値とbar、自己状態、選択案内を置く。自己HP/MPを画面内で重複表示しない。
- 上中央に14枠skill領域、右に仲間欄、中央field、下中央に操作・指示・救援・report/log等の導線を置く。旧常設対象詳細は撤去し、選択中actorの詳細は明示操作で開く。
- 右側party情報は既存PerceptionViewのHP/MP/status投影を使い、許可tierの低下時には旧値をclearする。開発fixture以外から練習/診断を開けない。
- F1-F6、E/Tab、click、WASD、wheel、1-0/U/M/T/R、Q alias、狩り/ボス再戦/救援などの既存操作を保つ。旧Escape詠唱中断をXへ移し、操作説明を更新する。通常fieldのFで感知tierを変更しない。
- Escapeは最前面のdialog、dock/settings、Pause menuの順に戻る。最上位でPause menuから再開する。
- pause中はcombat tick、physics移動、詠唱/CD/status/recovery/respawn、時間依存表示を進めない。pause/再開境界で固定tick accumulatorをclearし、残り時間を持ち越さない。UIとloadの既存Nav/空間同期のみ許可し、同期中もcore tickを止める。通常入力、skill、指示、zoom、world pickを遮断する。
- Pause menuは再開、save、load、backup復元、新規開始、設定、操作案内、育成、skill tree、所持品/装備、shop、終了を提供する。load/backup/new game/exitは確認する。既存coreの可否・非破壊復旧・active combat等の拒否条件を維持する。
- settingsは`user://HealerDuty/settings.cfg`へsave v1と独立して保存する。windowed/fullscreen、FPS上限30/60/120/unlimited、camera follow、zoom sensitivityを実際に適用する。HP警告閾値は10%初期値を表示し、8Gで使用するまで無効・未使用と明記する。音量、key remap、詳細画質、解像度選択は対象外。
- 1024x640、1280x720、1920x1080の実main scene headless検証でUI位置/重なり/旧常設領域の撤去を確認する。GUI/OS mouse/render FPSをheadlessから推定しない。

## 実装方法

1. 既存HUDのprojectionとrequest signalを維持し、Controlの配置・親領域・表示導線を再構成する。ノード名をテストの都合だけで残す隠しUIは作らない。
2. Pauseは`SceneTree.paused`を単一境界にする。game coordinatorとHUDは`PROCESS_MODE_ALWAYS`で入力、管理UI、load空間同期だけを処理する。同期完了後にgame tickへ進まずreturnし、pause中の次tickも必ずreturnする。field body/AI/UI以外の時間進行を別pause booleanで重ねない。
3. `save_allowed`の判定条件を複製せず、既存GDExtension boundary helperから利用不可理由を公開する。menuの表示文言とdisabled状態はこの結果を使う。
4. 新規settings helperは値の許容範囲とdefaultを一箇所で扱い、ConfigFileをsave snapshotへ混ぜない。

## 実装時の選択値（仮設定）

- camera follow速度は1.0〜10.0、初期5.0。zoom感度は0.5〜5.0、初期2.0。FPS上限の選択肢は30/60/120/unlimited（内部値0）。範囲はこのphaseの操作設定に限る。
- fullscreen初期値はOFF。HP警告閾値は10%で表示のみ、8Gまでは編集不可・未使用。
- Pause内の管理画面は既存dockを再利用する。育成/skill treeは既存progression dock、所持品/装備とshopは同じdock内の該当sectionへ移動して表示する。

## 対象ファイルと責務

- `godot/scenes/ui/hud.tscn`, `godot/scripts/ui/game_hud.gd`: HUD領域、target on-demand、下部操作、dock、pause menu接続。
- `godot/scripts/ui/pause_menu.gd`: pause main/settings画面、操作、確認dialog、save状態表示。
- `godot/scripts/game_settings.gd`: 独立ConfigFileのdefault/load/validation/save。
- `godot/scripts/game_demo.gd`: scene-tree pause、Escape/X、gameplay入力遮断、load同期とtick境界、設定適用。
- `crates/godot-extension/src/lib.rs`: 現行save境界からの拒否理由projection。
- `godot/scripts/verify_hud.gd`および既存Godot verifier: 新layoutとpause中管理操作へ適合し、旧回帰を維持する。必要なら専用pause/settings main-scene verifierを追加する。
- `README.md`, `docs/roadmap/phase8-mvp.md`: 利用者操作、PowerShell verifier、8F受入結果とGUI未実施を記録。

## 実装順と検証

1. pause中のtick/physics/状態不変、Escape階層、X cast cancel、ゲーム入力遮断、設定値境界/永続化、save拒否理由の失敗する受入を先に追加する。
2. core boundary APIとsettings storeを実装し、Rust unit/workspace testとConfigFile main-scene verifierで確認する。
3. scene tree pauseとload同期経路をつなぎ、paused load/new game/backup recoveryでtickを止めたまま同期完了・復旧できることを確認する。
4. HUDを4領域へ配置し、自己表示重複、仲間のtier表示、target on-demand、bottom operation routes、練習fixture境界を新layoutで確認する。
5. 1024x640/1280x720/1920x1080、旧selection/save/progression/roster/boss/report回帰、workspace/Godot verifier全般、release build、format、`git diff --check`を実行する。
6. READMEとroadmapに合格した自動受入だけを記録する。未実施GUI/OS mouse/render FPSは`NOT_RUN`。

## 対象外

8Gの頭上HP/MP、最終HUD icons/visual assets、8Hの本格tab/log統合、8I素材、Phase 9、save schema変更、入力key remap、音量・詳細画質・解像度選択。

## 実装結果

- 8Eの統合済みSHA `4291fd3994671e1f5decd9249f0bcbae535d17de`から通常feature branch `codex/phase8f-hud-pause`を作成した。
- main sceneの`PauseCoordinator`を`PROCESS_MODE_ALWAYS`にし、Main本体のGodot callbackを無効化してcoordinatorから単一回delegateする。`SceneTree.paused`をゲーム停止境界にし、HUD/pause menuはpause中も動作する。pause/再開時に固定tick accumulatorをclearする。load/new game/backupのstaged Nav同期はpause中も処理し、同期完了callbackではcore tickへ進まずreturnする。
- save可否理由は既存`save_allowed`の同じ`save_boundary_blocking_reason()`を使うGDExtension APIから提供し、UI側に可否規則を追加しない。新しい文面への写像と設定の検証/defaultはAPI/helperごとに一箇所に置く。
- 3 viewportのmain scene、pause中の状態不変、Esc階層、X詠唱取消、通常field F拒否、設定保存/適用、管理画面到達、save制約と空間同期失敗復旧を`verify-pause.ps1`で確認した。既存HUD/field/roster/boss/progression/save/recovery/GDExtension/balance verifierとRust workspace 260 testsもPASS。
- Windows GUI目視、OS mouse event、実描画FPS、実機fullscreen/window mode切替は`NOT_RUN`。headless証跡を人手受入の代わりにしない。
