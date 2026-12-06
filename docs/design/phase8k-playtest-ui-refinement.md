# Phase 8K 試遊後のUI改善

## 対象と境界

8JのWindows試遊で報告された、育成一覧の視認性、頭上表示のサイズ、上部スキル/右側party領域の余白を改善する。既存のcore、PerceptionView、skill presentation、EntityId選択、pause/save/load同期、既存操作を正本として使う。save v1、設定形式、8J配布物は変更しない。

## 確定仕様

- 育成は画面中央の大きな暗色modalにし、viewportのおよそ85%を使う。初期tabはスキルツリー。通常fieldから開く場合は一時停止し、閉じると再開する。pause menuから開いた場合はpauseへ戻す。Escapeはmodalを閉じ、呼び出し元階層へ戻る。
- 既存の能力配分、所持品/装備、商店機能は別tabに維持する。新しい能力配分方式は作らない。小さい画面では既存ScrollContainerで閲覧する。
- ツリーは`player_skill_tree()`投影の全node/ID/前提/系統/Job Lv/ポイントのみ表示する。枝とDAG深度を使って決定的に配置し、前提edgeを描画する。取得可能nodeを左クリックしたときだけ既存`learn_skill_node`へ要求する。取得可否はcore投影の`available`を使い、UIで規則を再判定しない。習得済み・条件不足・practice fixtureでは取得要求を送らない。重複clickはUI側で一要求にまとめる。
- 習得skillは既存14個のSVG iconを再利用し、感知10 nodeは自作SVG iconを使う。hover/選択時の詳細はcore投影と既存skill presentationにある項目だけを表示し、欠損値は追加しない。point/Job Lvは常時表示する。
- 自己/仲間は既存投影値に応じた頭上HP/MP barを表示し、自己は正確な自己情報、仲間は既存HP/MP tierを維持する。HP未習得は投影済み定性状態の色だけで示し、bar塗り幅から割合を推測できないよう全幅を維持する。HP警告は許可された割合が設定閾値未満の場合に限る。MP Noneは非表示、Basicは許可割合、Preciseは既存数値を使う。敵は選択中のみ表示する。bar上の数値/感知文字列/生存文字列、tooltip文字列は表示しない。
- 頭上背景はalpha 0、暗色のbar trackは維持する。名前はbody足元に独立した画面座標Labelで表示し、基準15px・暗い2px outline、system Japanese UI font候補を使う。RoleLabel3Dは常時隠す。overlayと名前はマウス入力を受けず、遮蔽・画面外・reserved HUD rect・近接重複を考慮する。選択対象を優先し、名前は縮小せず、置けない場合は下位優先の表示を抑制する。
- 上部skill panelは習得表示数に合わせた実寸で、1列を優先し左右HUDに当たる場合だけ折り返す。cast/GCD/recoveryを短いstatus行へまとめ、長い感知tier一覧は上部から除く。右party panelは既存3行と公開支援iconに合わせて高さを決める。reserved rectは実寸と同期する。

## 仮設計値

Modal 85%幅/高さ、14〜16pxのfoot label、48〜64px bar幅、HP 5〜6px、MP 4〜5px、skill card寸法/spacingは試遊向け仮値。GUI目視で調整する余地を残す。画面captureやheadlessのControl寸法はフォントの実描画品質を証明しない。

## 自動受入

`verify-phase8k.ps1`は実main sceneを3 viewportで確認する。skill graphの全24 node/前提edge、利用可否/hover/click/連打/タブ/pause/Escape、skill/party領域の実寸、reserved rectを検査する。既存8G verifierのprojection/clear/遮蔽/優先順位検査は新しいbar/name構造へ適合させる。progression verifierは実戦報酬後のcore習得、skill hotbar/感知更新と既存inventory/shopを維持する。

2026-12-07の自動受入では8K/8G/HUD/pause/8H/8I-A/B/C/save/field/roster/boss/camp/progression/balance/GDExtension loadを確認した。1024x640でskill graphは縦718px分をscrollでき、modal boundsは各viewportの82〜88%内だった。

レビュー修正では頭上barの候補位置をactor anchorより上に、足元名をbody foot anchorと同じ高さかそれより下に制限した。viewport端でも反対側へ反転させず、合法な空き位置がない場合は低優先表示を隠す。横方向の配置調整、選択/self優先、遮蔽、HUD reserved rectを維持し、名前は15px固定のままとした。`verify-phase8k.ps1`で3 viewport、密集、各画面端、空き場所がない場合を検査し、barが上側、nameが足元以下に残ることを確認した。

レビュー修正後の実renderer captureを`D:\HealerDuty-MVP-8K-2026-12-07-Captures`に保持する。`startup-1280x720.png`は通常起動frame (217,536 bytes, SHA-256 `B543CE87D2DE9ED87806B28E6B41034F9150FB4D596911BB3155FB9A906CCB9A`)、`skill-tree-modal-1280x720.png`はmodal表示 (190,848 bytes, SHA-256 `72F410C9B4903F4253A4850AD60D5CDA25B7ABC692D67AF97A00BEFC4401E2CD`)、`party-dense-1280x720.png`は撮影用にpartyを密集配置したscene capture (171,756 bytes, SHA-256 `19DE0D9BB09A045A7E8162BD1C0064294B3DE5B9C1ACA945F931D2B713F489EE`)。最後の画像は自動capture用配置であり、通常プレイで密集が発生する証拠ではない。画像はrepo/配布payload外にあり、通常rendererのcaptureは対話受入の代用ではない。

検証では`verify-phase8k.ps1`と関連15 verifierがすべてPASSした。8I-Aとprogression verifierの標準実行後に各1回、Godotから`2 ObjectDB instances were leaked at exit`警告が出て、終了コードは0だった。8I-Aを`--verbose`で1回確認した際は同警告に一致する行がなく、再現しなかった。原因とObjectDB instanceの所有元は未特定であり、ゲーム実行時のleakとは断定しない。範囲を広げた追跡はしていない。

Windows GUI/OS mouse/実描画FPS/対話操作は`NOT_RUN`。通常renderer captureは画面構成を確認できるが、対話時の見え方や全環境でのフォント可読性を保証しない。更新packageの保存/読込GUIと実聴も`NOT_RUN`。

### 8K Windows試遊候補

実装/export source commitは`8e3f0153db831d348bf64dccfb8ce183fc4eede4`。Godot 4.7.2 Standard Windows x86_64 Release templateで作成し、Rust/GDExtension source不変のため8J版DLLをbyte-for-byte再利用した。directory `D:\HealerDuty-MVP-8K-2026-12-07`は48 files / 117,453,556 bytes、起動先は`D:\HealerDuty-MVP-8K-2026-12-07\HealerDuty.exe`。対応ZIP `D:\HealerDuty-MVP-8K-2026-12-07.zip`は41,890,709 bytes、SHA-256 `3BC81310A262828D13CB1B55B85B0248A6EDC81090B63FFF7754EC300889AE05`。

- EXE 109,127,680 bytes / SHA-256 `4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668`。
- PCK 353,484 bytes / SHA-256 `9808B765D98A4DD514AA9FCF81636C85B7E187D97F0603479837718FEC325566`。
- GDExtension 7,551,488 bytes / SHA-256 `6B1C4A1A9368680B80A3BD70F89CF2D430986899CD227F3F6124A529A3BAE469`。VCRUNTIME140.dll version `14.44.35211.0`。
- ZIP展開後は47 checksum entries / 48 filesを確認し、checksum failure 0。隔離APPDATAで展開版EXEのheadless起動はexit 0。隔離先に`godot.log`のみができ、save/settingsは作成されなかった。
- HOW_TO_PLAY、BUILD_INFO、MANIFEST、SHA256SUMS、license noticesを同梱。既存8J directory/ZIPを変更せず、GitHub release/tagは作成しない。
