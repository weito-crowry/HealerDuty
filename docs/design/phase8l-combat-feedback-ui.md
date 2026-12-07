# Phase 8L 試遊後の戦闘フィードバックUI

## 対象と境界

8K試遊後の追加要望として、actorの頭上HP/MPバーを画面上のanchor位置へ固定し、pause menuに「ゲームに戻る」ボタンを追加し、回復/ダメージ実量を短い浮動数値で表示する。coreの戦闘規則、PerceptionView、save v1、既存FX/SE/log、8J/8K packageは変更しない。combat feedback projectionは#196 hotfixで表示専用の実適用量fieldを追加する。

## 確定仕様

- 自己・味方全員・選択中敵のbarはHeadAnchorの画面投影中央から固定pixel間隔で真上に置く。actor/camera/zoom/KO復帰へ追従する。他actor/bar/name/HUDとの重複回避では移動・非表示にせず、画面端では同じanchor位置のまま必要に応じclipする。behind/地形遮蔽/画面外、仲間HP/MPの感知tier、敵は選択時だけbar表示という既存境界を保つ。HUDは前面に描画する。名前は足元の既存表示を使い、名前側の重複回避は維持する。
- Escとpause menuの最上段に置く全幅「ゲームに戻る」buttonは同じ`resume_requested`経路を使う。最小解像度でもbuttonと既存menu操作が見え、button inputをfieldへ伝播しない。同期中/同期失敗では既存world復旧境界を越えてresumeしない。subpage Escは従来どおり階層を戻す。
- 投影済み`consume_combat_feedback`のtarget IDとHP変化の実適用量を使う。戦闘eventの`effective_hp_amount`はDamage/Heal/Revivedの実適用量を表示用に公開し、HP感知tierに依存しない。既存`amount`は従来どおりHP観測tierに従い、HP現在値/最大値/割合、overheal、MP等の投影規則は変えない。要求量、overheal合算、HP差分からの推定は使わない。target ID不正、数値なし/0は表示しない。heal/reviveは`+実量`の緑、damageは`−実量`の赤。継続heal/damageも同じ公開feedback経路を使う。盾吸収は従来`amount`を使う。
- 浮動値は固定barの上に画面座標Labelで即時表示し、20px太字・暗色outline、開始alpha 1、1秒で上へ約36px移動してalpha 0となる。actorがいる間はHeadAnchorに追従し、開始からの上昇offsetを加える。各投影eventを独立したslotに入れ、同額eventもまとめず上書きせず待たせない。小さなsequence横offset以外の大きな重複回避を行わず、自然な時間差による重なりを許容する。
- 画面外/behind/遮蔽/公開外targetの表示を抑える。最終打撃でKOしたtargetは、最後に確認したHeadAnchorを使い現在の数値を残り寿命だけ表示できる。その他のtarget消失ではそのtargetの表示をclearする。load/new game/camp救援/training reset/知覚tier低下/scene終了では既存clear境界で数値を消す。pause/sync中は寿命とalphaを進めない。UIはマウス入力を受けない。
- 浮動値poolは同時128件までを上限とする。上限に達した場合は既存表示を消さず新しい表示を拒否し、件数を診断値として記録する。通常想定の負荷内では全件を独立表示する。

## 実装判断

初回8L版では`PerceivedCombatEvent.amount`のtier境界をそのまま使った。#196再open hotfixでは別の`effective_hp_amount`を`PerceivedCombatEvent`とGDExtension dictionaryへ追加し、通常の単一feedback consumption経路から数値Labelへ渡す。world overlayは固定barとbounded 2D floating-number layerを管理する。pause resume buttonは既存PauseMenu→GameHUD→game_demoのsignal経路を使う。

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

## レビューcloseout・Windows試遊パッケージ (2026-12-08)

- レビュー済み`codex/phase8l-combat-feedback-ui`を`main`へfast-forward統合した。統合・export元commitは`e5ed349eef83a0633349359e206eafaf62e7a9af`。致死hitの指摘には製品修正不要と判断した。coreはKO tickを40 tickのcorpse期間より先に記録し、実field-roster verifierでKO tickに実効値`−20`が生成され、actor bodyが残ることを確認した。
- Windows x64 Release候補は`D:\HealerDuty-MVP-8L-2026-12-08`、実行ファイルは`D:\HealerDuty-MVP-8L-2026-12-08\HealerDuty.exe`。48 files、合計117,460,544 bytes。ZIPは`D:\HealerDuty-MVP-8L-2026-12-08.zip`、41,897,497 bytes、SHA-256 `97671F25E8DB63117743D09FB32D595E3066F7FF8B4445B49855B833A9532E71`。
- EXEは109,127,680 bytes / SHA-256 `4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668`、PCKは360,092 bytes / `B9F4EA8AC534C2742F8A069E70D8B42149EAC1229763CF018753A49D6C74F1A2`、GDExtension DLLは7,551,488 bytes / `6B1C4A1A9368680B80A3BD70F89CF2D430986899CD227F3F6124A529A3BAE469`、`vcruntime140.dll`は124,544 bytes / `D5E4D9A3E835FA679450145D6A7D94E36573A509317111904D9B3712C30D9066`。8K以降Rust/GDExtension sourceに変更がないためextensionは同一bytesを再利用した。`BUILD_INFO.txt`、manifest、47件のSHA256SUMS、日本語操作説明、license noticesを同梱した。
- ZIP展開後のchecksum 47件はすべて一致した。隔離`APPDATA`でEXEを`--headless --quit-after 120`起動しexit 0を確認した。隔離先に`save.json`/`settings.cfg`は作られていない。既存8J ZIP SHA-256 `D3B6CF514ACC151D34493602DFB3AAD3C6A522143C60F7AC4B78F4D8720B9DE7`と8K ZIP SHA-256 `3BC81310A262828D13CB1B55B85B0248A6EDC81090B63FFF7754EC300889AE05`は記録と一致した。通常user save/settingsと過去packageは変更していない。GitHub release/tagは作っていない。
- Godot 4.7.2 Standard/OpenGL Compatibilityで`D:\HealerDuty-MVP-8L-2026-12-08-Captures`へ1280x720画像を取得した。`dense-bars-1280x720.png`は撮影用にpartyを密集させた画面、`pause-menu-1280x720.png`は通常pause経路の画面、`combat-numbers-verifier-fixture-1280x720.png`は既存feedback表示経路を使った表示専用fixtureである。数値はfixtureで設定したため、実戦中の画面を示すものではない。core feedback投影の実戦回帰は`verify-phase8l.ps1`と`verify-field-roster.ps1`で別途確認した。画像と撮影メモはpackage payload外にある。
- 対話的Windows GUI、OS mouse、実描画FPS測定、実聴、配布版GUI save/load/restartは`NOT_RUN`。この候補はローカル試遊版であり正式releaseではない。Phase 9/10は開始していない。

## #196 再open：通常fieldで戦闘数値が表示されない（2026-12-08）

- 試遊報告は「攻撃しても数値でない、回復も出ない」。当初版packageのexport sourceは`e5ed349eef83a0633349359e206eafaf62e7a9af`で、このpackageは更新していない。
- 根本原因を通常main sceneで再現した。fresh ordinary fieldはHP sense `untrained`、training/practice fixtureではない。実coreの狼damageは通常combat logへ届き、target actor mapとocclusion resultもvisibleだったが、floating-number poolは空だった。`feedback.rs`でDamage/Healの既存`amount`は`can_observe_hp(observer,target)`（自己、またはPrecise）時だけ設定され、self以外の初期/Basic tierではnumber UIに値が届かなかった。初回仕様に準拠した動作だったが、ユーザーが意図する可視戦闘の実適用量feedbackと異なる。
- UX契約を変更し、`PerceivedCombatEvent.effective_hp_amount`をDamage/Heal/Revivedの実際のcore適用量から設定する。追加のeventやtarget IDは作らず、target IDは従来のtick snapshotに存在する対象だけを使う。架空の要求量、HP差分、diagnostic APIは使わない。既存`amount`とoverhealのtier規則、HP current/max/percentage、MP・shield・他PerceptionAxisの公開境界は維持する。通常renderer側ではactor map、camera前面、viewport内、既存遮蔽判定とイベントtarget IDを通る場合だけ表示する。浮動数値は選択中かどうかではなく、既存公開combat eventのtargetに対して可視条件が成立した場合に表示する。敵のHP/MP/status overlay barは従来どおり選択敵だけ。視界外/地形遮蔽対象、古いEntityIdへの付着、0値の表示は追加しない。
- `game_demo.gd`はdamage/heal/revivedで新fieldを、shield_absorbedでは旧`amount`を使う。符号/色、独立slot、1秒上昇fade、pause/clear、pool上限は維持する。同tickの同額別eventもevent sequenceごとに別Labelとなる。
- `combat_feedback.rs`のtier matrixはUntrained/LifeSense/Preciseとself/ally/enemyを確認する。既存`amount`、overheal、HP観測、DoT/HoT、revive、KO/overkill、0値、同一tickの同額別eventも検査し、feedback以外のeventに新fieldを付けない。
- `verify_phase8l_live_combat_numbers.gd`はGodot通常main sceneをfresh untrainedで起動し、通常field wolfのcore attack→ally damage、通常`quick_heal`→effective recovery、player `magic_bolt`→enemy damageを実投影から検証する。各eventでLabelのtarget/text/visible-in-tree/rectを検査し、ally damageとhealの独立同時表示も確認する。これはheadlessのmain-scene受入で、OS mouseや人手プレイを意味しない。
- Godot 4.7.2 Standard/OpenGL Compatibilityの通常renderer captureを取得し、画面を目視した。`%TEMP%\HealerDuty-Phase8L-Live-Combat-Numbers\live-damage-untrained-1280x720.png`に初期untrained時の実field damage、`live-damage-and-heal-untrained-1280x720.png`に同じtargetへの独立damage/heal、`live-enemy-damage-untrained-1280x720.png`にplayer castからのenemy damageを保存した。3画像はsynthetic visual fixtureではなく、通常fieldの実core eventである。数値は20px前後で読み取れ、頭上表示を確認した。撮影用test harnessは通常packageへ含めない。
- 初回回帰の隔離`APPDATA`では8I-C verifierがlegacy settings fixtureの親directory不足で失敗した。Godot user-data directoryが日本語project名`HealerDuty (仮称)`であることを確認し、隔離環境に正しい`HealerDuty` subdirectoryを作った再実行は`PHASE8IC_VERIFY_PASS`/exit 0。fixture・製品コード変更は行っていない。
- 最終確認は`cargo fmt --all -- --check` PASS、`cargo test --workspace -- --quiet` 263 passed/0 failed、Visual Studio 2022 x64 Release GDExtension build/copy PASS、`verify-godot.ps1` PASS、Godot regression 18 verifier PASS（live ordinary field verifier/8L/8K/8G/8H/8I-A/B/C/HUD/pause/field/roster/progression/save/camp/boss/balance）。`verify-balance.ps1`の通常progression/guardian/deterministic replayもPASS。`git diff --check`と`git diff --cached --check`はいずれもcommit前にPASS。
- `verify-phase8l-live-combat-numbers.ps1`は独立した一時`APPDATA`/`LOCALAPPDATA`を使い、ユーザーsave/settingsへ接続しない。hotfix実装と8L hotfix package作成後も、通常user save/settings、8J/8K/旧8L packageは変更していない。
- Windows interactive GUI/OS mouse/実描画FPS/配布版GUI save-load-restartは引き続き`NOT_RUN`。通常renderer captureは実画面の描画確認であり、人手操作受入とは区別する。既知の終了時`2 ObjectDB instances were leaked`警告は今回原因追跡しておらず、runtime leakと断定しない。

## #196 hotfix main統合・Windows試遊候補（2026-12-08）

- ChatGPT review承認後、`codex/phase8l-combat-number-hotfix`をbase `46a6e2b57a7267fa41890e80681f0f1b636223f9`から`main`へfast-forwardし、`615ed358f086cdda29df2d1d75b1a4a923beb644`をlocal/origin/mainへpushした。feature branchとcommit証跡はGitに保持。TaskHubはChatGPT担当。
- 新candidateは`D:\HealerDuty-MVP-8L-Hotfix-2026-12-08`、EXE `D:\HealerDuty-MVP-8L-Hotfix-2026-12-08\HealerDuty.exe`、対応ZIP `D:\HealerDuty-MVP-8L-Hotfix-2026-12-08.zip`。48 files / 117,460,803 bytes。ZIP 41,898,160 bytes、SHA-256 `C2E715D9A6C597EC1B858C8E79813083682A2685AC3712D17C2FBD2FAE1F7244`。
- packageはmain source commit `615ed358f086cdda29df2d1d75b1a4a923beb644`からGodot 4.7.2 Standard Windows x86_64 Release templateでexportした。EXE 109,127,680 bytes / SHA-256 `4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668`。PCK 360,092 bytes / SHA-256 `0890F60E0516C8BAE671CF949B2062A6A0B5C093466EF178622E8565DACFFC18`。
- 同梱GDExtension DLLは7,551,488 bytes / SHA-256 `E900CA12E1358DDA75FDA76EEA917E6D6F069D63EA6B99FD1AEA77015AE407FF`で、`target/release`・`godot/bin`・candidate各binaryのhash一致を確認した。旧8L DLL `6B1C4A1A9368680B80A3BD70F89CF2D430986899CD227F3F6124A529A3BAE469`とは異なり、VS 2022 x64 Release build後のDLLである。VCRUNTIME140.dll 124,544 bytes / SHA-256 `D5E4D9A3E835FA679450145D6A7D94E36573A509317111904D9B3712C30D9066`。
- `BUILD_INFO.txt`、`MANIFEST.txt`、47件の`SHA256SUMS.txt`、更新した日本語`HOW_TO_PLAY.txt`、HealerDuty/Godot/Rustのlicense noticesを同梱。ZIPを一時directoryへ展開し47 checksumを全照合してPASS。展開後EXEの`--headless --quit-after 120`は隔離APPDATAでexit 0、隔離領域にsave/settingsを作らなかった。
- 旧8L ZIP `D:\HealerDuty-MVP-8L-2026-12-08.zip`は既存hash `97671F25E8DB63117743D09FB32D595E3066F7FF8B4445B49855B833A9532E71`と一致した。旧8L packageは変更していない。
- hotfixの通常field実core renderer capture3枚を`D:\HealerDuty-MVP-8L-Hotfix-2026-12-08-Captures`へ保存した。内容は初期untrained時の味方damage、同一targetへのdamage+heal、player castによるenemy damage。各copyのhashを一時captureと照合した。通常rendererでの表示確認であり、対話GUIやOS mouse受入ではない。
- 対話GUI/OS mouse/実描画FPS/実聴/配布版GUI save-load-restartは`NOT_RUN`。packageはローカル試遊候補で正式releaseではない。GitHub release/tagを作らず、通常save/settingsや既存packageも変更していない。
