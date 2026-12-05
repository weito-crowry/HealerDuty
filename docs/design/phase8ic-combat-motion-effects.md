# Phase 8I-C モーション・戦闘エフェクト・効果音

## 目的と境界

Phase 8I-Cは、8I-Aの`ProfessionBody/ModelPose`、明示anchor、`ActorVisualAdapter`と8I-Bのfieldを使って、キャラクターの軽い動きと投影済み戦闘feedbackの短い演出を追加する。表示と音だけを変更し、`CharacterBody3D`、collision/Nav、core tick、skill/request規則、`PerceptionView`、save v1、field配置、renderer、カメラ、8F〜8HのHUDを維持する。

外部モデル、音源、Blender projectは導入しない。キャラクターの部位は既存primitive meshを動かし、効果はGodot primitive meshの固定pool、効果音は短い合成PCMを使う。Phase 8J、Phase 9/10、戦闘balance変更、高度な骨格/モーション、BGM/voiceは対象外。

## 確定契約

- 歩行は水平velocityから決め、humanoidは腕/脚、wolfは四肢、spiderは脚、slimeはModelPoseの伸縮を動かす。停止時は小さな胴/尾/頭の揺れを使う。Weapon/Offhand anchorは既存階層のままposeに追従する。
- `ModelPose`と部位の初期transformをactorごとに記録し、各frameのtransformはその基準から計算する。物理actor rootやLOS/Nav/collisionは動かさない。向きは既存の水平velocityをvisual rootへ適用する。KO中は全身poseとvisual yawを固定し、復帰時に基準transformへ戻す。
- 表示優先順位はKO、投影済み短時間motion、移動、待機。詠唱開始・完了・取消、damageの許可済みfeedback kindからのみmotionを開始し、取消/KO/clear境界で終了する。効果時間や未投影cast詳細を姿勢で表さない。生存状態を同じ値で同期してもactive poseを初期化しない。
- 戦闘演出は`_route_combat_feedback_event`の単一消費経路から`CombatPresentation`へ渡す。利用するのは投影済み`kind`、actor ID、存在する公開amountのみ。効果分類・duration・stacks・source等の非表示fieldを読む/保持しない。status付与/解除は一律の汎用表示とし、class/量/時間で変化させない。新しいlog/message登録は行わない。
- healは緑のringと小粒、障壁吸収は青いring、浄化/蘇生は淡い光、被弾/KOは暖色ring、詠唱は淡青ring、status付与/解除は低刺激の中立色を使う。効果は一時表示で、同一primitive/materialを再利用する10枠pool、shadow/collision/Nav sourceなしとする。既存telegraph、floating number、選択ring、HP/MP overlayは維持する。
- 効果音は公開されたheal/障壁/被弾・KO/詠唱完了/浄化・蘇生kindだけに対応する短い単音。内部combat event、画面外に未許可の事象、statusの分類・残量・stackから音を作らない。3 voice、kind別0.12秒の再要求抑制とし、効果poolと同様に固定上限を保つ。pause時は再生中音を停止し、resume時に再生し直さない。
- pause中はmotion、effect、既存flash/浮動数値の時間を進めない。load/new game/backup restore/reset/camp rescue/tier低下/actor退役/空間同期開始・失敗・scene終了で該当する一時表示をclearする。load空間同期中のgameplay更新はしない。
- `settings.cfg`に効果音音量0〜100%、muteを保存する。初期値は50%、mute=false。既存設定ファイルに項目がなくても初期値を使い、型/範囲外の値は無視する。save schema v1には追加しない。

## 実装上の仮値

- humanoid歩行は約0.2〜0.3rad、idle上下動は約0.01m、slimeの高さ変化は最大約4.5%とし、役割・外観に合わせた控えめな値を使う。
- cast/hitのvisual motionは0.18〜0.34秒、効果表示は0.48秒を目安とする。これは視覚演出だけの暫定値で、coreの詠唱/CD/skill timingではない。
- 効果音は22.05kHz mono 16-bit PCMでコード生成する。音域/長さ/音量は操作性確認待ちの暫定値。
- 上記の見た目・音量・長さは文章の参考画像だけから置いた値で、最終art/audio directionではない。実際の描画/聴取で調整する余地を残す。

## 8I-Bメッシュ向き確認

Godot 4.7の[ArrayMesh資料](https://docs.godotengine.org/en/4.7/classes/class_arraymesh.html)はtriangle front faceを時計回りとする。Groundは三角形の幾何法線が+Y、配列normalも+Yであることを各面で数値検査する。初回検査ではrock底面の頂点順と頂点normalの外向きが一致しなかった。底面2三角形の順序とrock/stoneworkの`generate_normals(true)`を修正し、rockは面の外向き、stoneworkは各box面の外向き、全頂点normalとの整合をheadless検査する。これは数値上の向き確認で、実画面で欠けていたと断定しない。

## 自動受入

- `scripts/verify-phase8ic.ps1`は通常main sceneの4職/敵appearanceを調べ、training enemyだけ既存の明示fixtureへ切替えて動作を確認する。水平移動/idle motion、actor root/collision/Nav非変更、alive setterの再呼出し、cast/cancel/KO/recovery優先順位、head anchor、投影済みeventの効果/音、重複routeなし、status汎用化、固定pool/寿命、pause/sync/clear、旧設定default/範囲検証/設定反映を確認する。
- `scripts/verify-phase8ib.ps1`はground/rock/stoneworkのtriangle windingとnormal向きを数値検査し、既存field collider/Nav/layout/decoration/lightingの検査を維持する。
- 既存8I-A/G/H/HUD/pause/save/field/roster/boss/camp/progression/balance/GDExtension verifier、Rust format/workspace test、Release build/load、`git diff --check`を再実行する。
- GUIの見た目、OS mouse、実描画FPS、実際の聴取はheadless受入に含めず、未実施なら`NOT_RUN`とする。
