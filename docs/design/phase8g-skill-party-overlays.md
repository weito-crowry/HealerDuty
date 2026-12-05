# Phase 8G スキルアイコン・仲間表示

## 状態と境界

- 8Gの対象と受入条件は合意済み。8F統合SHA `6edf739d9b2fc7e1f3df67be8feb5a2ef05f0168`を基点とする。
- HP/MP・status・skill利用可否の正本は既存coreと`PerceptionView`。Godotは許可済み投影、content presentation、actor空間位置を描画へ結び付ける。
- save v1、既存CombatRequest、感知tier、EntityId選択、pause/load同期、救援/育成/装備/shop/report等の既存経路を変えない。
- Phase 8Hの下部tab、8Iの3D素材/model、Phase 9は対象外。

## 確定契約

### Skill icons

- 上中央の既存14枠とkey mappingを維持する。`1`〜`0`: `basic_heal`, `quick_heal`, `greater_heal`, `magic_bolt`, `regen`, `barrier`, `blessing`, `protection`, `poison`, `cleanse`。補助枠`U/M/T/R`: `resurrection`, `meditation`, `taunt`, `fade`。`Q`は`basic_heal`の既存alias。
- 通常fieldではcontent presentationの`learned=true`だけを表示し、practice fixtureでは全14枠を表示する。UIから未習得要求を生成しないが、key/requestの最終拒否は既存coreに委ねる。
- 14種の自作SVGをskill ID単位でregistry化し、色とシルエットを変える。素材はrepo内の新規vector artworkで外部取得物を使わない。色以外の形状と既存key表示で識別可能にする。
- slotはiconを主体にしてkeyを小さく表示する。tooltipの名前、説明、対象、MP、射程、詠唱、CD、GCD、recoveryは既存`skill_presentations`から作る。MP不足、skill CD/GCD、詠唱、recoveryは暗転/短いbadge等で見分ける。visual提示でCombatRequestやcoreの拒否を置き換えない。
- `sync_access`やcombat status更新はpause中のdisabled状態を解除しない。pause境界の再開処理だけがpause状態を戻す。

### Party/status/perception

- 右側party rowは名前、role、投影済みlevel、生存/KO、選択状態、effect iconへ絞る。旧HP/MP barと値controlをsceneから除き、隠したUIに値を保持しない。脅威順位は小さなmarkerのhover tooltipと8F対象詳細に残す。
- 頭上overlayはselfを除く3人のcompanionと選択中enemyだけへ表示する。selfは8F左上panelにexact HP/MPを維持し、同じ情報を重ねない。companionはHP/MPを、enemyは簡易name/life/許可HPを表示し、status iconは右party rowへまとめる。他enemyへdetail overlayを増やさない。
- HP `untrained`: projection済みの定性labelのみ。bar、割合による色変化、数値なし。`basic` (`life_sense`を含む): `rounded_percent`をそのままbarへ使い、数値を表示しない。`precise`: projected `current_hp/maximum_hp`の数値とbarを表示する。KOは専用表示にし、HP/MP barと数値を隠してclearする。
- MP `none`: row/barを隠して値をclear。`basic`: projected割合barのみ。`precise`: projected current/maxとbar。
- HP警告閾値は既存settings storeを使い、5〜30%、初期10%。割合tierでは`rounded_percent < threshold`だけ赤、閾値一致とそれ以上は緑。preciseは投影済みexact値から割合を求める。未習得/定性表示に割合色を推測適用しない。設定説明に、tierと丸め値に基づく表示であることを記す。
- status `none`: 種別/分類/数/残量が分からない汎用presence icon。`basic`: projection済み名称/分類だけをtooltipへ。`precise`: 許可済みの残tickを20Hz換算した秒、stack、shield等をtooltipへ含める。status id→skill iconの対応は現行contentのstatus/effect/skill関係からregistryに記録する。不明なIDは汎用iconにする。`poison`はplayerとenemy双方が同じstatusを付与でき、projectionに発生元がないため、発生元を推測せず汎用harmful iconを使う。
- tier低下、status消滅/解除/期限切れ、actor despawn、load/roster交換では古いbar値、icon、tooltipを即時clearする。skill slotとparty status rowで共通icon registryを使い、頭上には重複status iconを置かない。
- threat順位の既存投影は失わず、rowの小さなon-demand表示/tooltipおよび8F対象詳細へ残す。

### World overlay

- `EntityId`単位でControlを再利用する。actorの`ProfessionBody` mesh AABBをglobal transformへ通して頭上anchorを求め、body mesh差替え後も固定のrole別数値へ依存しない。
- 画面座標はactive cameraから描画frameごとに投影する。pause時も`PauseCoordinator`経由のUI更新で位置を追い、paused中にcore tickやHP/MP/status時刻を進めない。
- overlayと子Controlはmouse ignore、focusなし。既存world ray選択・選択ring・KO選択を維持する。
- behind/viewport外/地形遮蔽を隠す。遮蔽rayはworld collision layerへphysics callbackから制限して行い、短い間隔で再利用する。画面端/HUD/panelとの衝突は固定順のbounded offsetで避け、重なる場合は非選択overlayを隠す。selected enemyを優先する。描画frameごとのnode生成/破棄と全actorの毎framerayをしない。

## 実装順

1. `verify_phase8g.gd`へ、main sceneのアイコン枠/設定slider/party row/head overlayの新契約を追加し、実行して旧UIに対する期待どおりのREDを記録する。既存`verify_hud.gd`の14slot・privacy・input試験は維持して新layoutに適合させる。
2. `skill_icon_registry.gd`と自作SVGを追加し、icon slotのlearned/fixture filter、tooltip、CD/MP/cast/recovery表示、pause disabled保持を実装する。
3. shared status icon strip、compact party row、HP warning sliderとlive settings再投影を実装し、全tier/丸めthreshold/clearをmain-scene verifierで受け入れる。
4. EntityId keyed overhead controlsと幾何anchor/画面位置/遮蔽/重複回避を追加し、描画更新をPauseCoordinator経路へ接続する。
5. save/load/roster/boss/recovery等の既存verifierを適合・実行し、roadmap/READMEへ実結果と`NOT_RUN`を記録する。

## 受入チェック

- main sceneを1024x640/1280x720/1920x1080で検証。通常時の習得済み枠、fixtureの14枠、tooltip/content/key一致、MP/CD/GCD/cast/recovery、pause disabled保持。
- HP/MP/statusのNone/Basic/PreciseとHP閾値未満/一致/超過、KO/復帰、付与/解除/期限切れ、tier低下、despawn/loadでのclear。
- EntityId再利用、camera/player移動、zoom、paused callback、近接重なり、遮蔽/behind/viewport外、HUD占有、field click/input伝播を検証。
- 既存field/HUD/save/pause/progression/boss/roster/camp verifier、必要なRust workspace tests/build/format、`git diff --check`を実行する。Windows GUI、OS mouse、描画FPSは実施できない場合`NOT_RUN`。

## 参考値と対象外

- 8F `verify-boss.ps1` headless callback値: median 12.223 ms、p95 24.294 ms、p99 32.068 ms、max 72.196 ms、50 ms超過1回。GUI FPSではない。8Gで同じ診断が使える場合は今回値を併記し、単発spikeへの最適化を行わない。
- 右party HP/MP barの復活、敵全員へのdetail、status発生源API、coreに重複する戦闘規則、追加GDExt API、save schema変更、HUD tab/log統合、3D素材は対象外。

## 実装・自動受入 closeout

- 8F統合SHA `6edf739d9b2fc7e1f3df67be8feb5a2ef05f0168`から`codex/phase8g-skill-party-overlays`で実装した。main統合はChatGPTレビュー後に行う。
- 14 skill icon、習得filter、右party status icon、EntityId keyed overhead、設定連動HP警告閾値を追加した。status iconはparty rowへ集約し、overheadはHP/MPと選択enemyの簡易情報に限定した。save v1/core/GDExtensionは変更していない。
- `verify-phase8g.ps1`の最新結果はPASS: `failures=0`。14 icon/color/silhouette、tier/clear、rounded threshold、KO/revival、EntityId roster差替え、occlusion/behind/offscreen、3 viewport/overlap、pause追従を確認した。Control sizeの厳密float比較による一度の不安定失敗を近似比較へ直し、PowerShell 5.1/7から再実行した。
- headless overlay計測は40 sampleで位置更新平均158 µs、occlusion判定平均84 µs、physics ray 2回。render FPSやGUIの見え方は確認していない。
- Windows GUI目視、OS mouse event、実描画FPSは`NOT_RUN`。自動回帰とRelease build結果は[Phase 8 roadmap](../roadmap/phase8-mvp.md)へ記録する。feature branchのcommit SHA/push先はcloseout報告へ記載し、main統合はChatGPTレビュー後とする。
