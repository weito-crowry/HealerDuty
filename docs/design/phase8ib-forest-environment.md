# Phase 8I-B 森林フィールド・環境・ライティング

## 状態と境界

- この契約はレビュー済みPhase 8I分割の8I-Bだけを扱う。8I-A統合後の`8626b72516f9d0b5c87f04050e54c0d88af5938c`から`codex/phase8ib-forest-environment`で実装する。
- 今回の確定範囲は森林fieldの見た目、低い非衝突装飾、環境光、directional light、影、既存ゾーンの視認性である。キャラクター/モンスター造形は8I-A、歩行・魔法演出・音は8I-Cで扱う。
- fieldは既存64m四方、Ground top y=0、6樹木、3岩cluster、4遺跡wall/pillar、4境界の名前・world position・box collider寸法/local offset、collision layer/mask、Navigation source group、NavigationMesh bake source/agent設定を保つ。狩場/キャンプ位置、敵spawn、LOS、移動/戦闘規則、selection/raycast、save schema v1も変えない。
- 既存の地面/道/草patchの名前、位置、高さ、範囲を保つ。表示meshと非衝突装飾だけを追加・置換し、地形高低差や通路幅を作らない。
- Phase 8J配布、Phase 9/10、balance変更、renderer変更、追加の性能最適化は対象外。既存の受入条件に新しい承認ゲートを足さない。

## 確定した環境構成

- `FieldEnvironmentVisuals`は表示部品を生成する独立factoryであり、`FieldBuilder`は既存collision bodyとNavigation設定を保持したまま呼び出す。
- Ground visualは32×32区画を一つのvertex-color `ArrayMesh`に結合し、既存地面のtop y=0から視覚上0.004mだけ上に置く。緑色の明暗は固定座標hashと滑らかな座標関数で決め、歩行面は平坦なままとする。
- 既存の道と6枚のgrass patchは同じ名前/位置/寸法で表示する。小型草は3方向の簡易面を交差したlow-poly tuft、小石はbox meshを使い、それぞれ固定seedで配置・色・scaleを決めて一つのMultiMeshへまとめる。装飾は衝突せず、Navigation source groupへ入れない。中央の主要path、camp/guardian marker、既存障害物周囲は空ける。
- 6本の樹木は幹・枝・根元の広がりと4段の樹冠で作り、各visual boundsを既存樹木collider内に保つ。colliderが大きい樹木の根元は根張り/低い茂み状の形で視覚化する。
- 3つの岩clusterは同じ凹凸のある自作faceted `ArrayMesh`を使う3個のscaled boulderで構成する。外観は既存box collider内に収め、colliderは追加しない。
- 遺跡wall/pillarは既存box collider全体を覆う目地付き石積みを一つの結合`ArrayMesh`として生成し、cap/edgeと苔色detailを加える。石workと苔detailはcollider bounds内に収める。描画用stone meshをNavigation sourceにしない。
- Camp/guardian zoneは既存中心/14m×14m範囲を維持する。alpha 0.075の控えめなfillと色の異なる輪郭・日本語labelで範囲を示し、Z-fightingを避ける。pathや戦闘telegraphの視認性を優先する。
- 背景色は森林の空色、ambientは寒色寄り、主光は暖色directional lightとする。rendererは既存Windows互換の`gl_compatibility`を維持する。shadow opacity/bias/normal bias/distanceを明示し、低草・小石・path・zone outlineはshadowをcastしない。重いpostprocessや追加renderer依存は使わない。

## 仮設計値と素材出所

- 区画数、緑色palette、草・小石の採取率/seed、boulderのscale、stone course間隔、light color/energy・shadow範囲は初回実装用の暫定値であり、最終art directionやbalance数値ではない。Headless verifierはその値を契約範囲・決定性・既存空間境界に対して検査する。
- 出所はGodot 4.7.2組込みprimitive mesh、コード内で作る`ArrayMesh`、固定seedによるvertex/instance color・transform、`StandardMaterial3D`、`Environment`、`DirectionalLight3D`のみ。外部画像/texture/model/audio、購入素材、Blender projectは含めない。
- 実行中Godot 4.7.2の`DirectionalLight3D` property listに`shadow_color`はなく、影色propertyを前提にしない。寒色ambient fillと影のopacity/biasで明るい地面上の接地感を調整する。

## 自動受入

- `verify-phase8ib.ps1`は実main sceneを有限physics frameで読み、既存全18 StaticBody3Dの名前/transform/BoxShape寸法とoffset/layer/mask/navigation groupを期待値と比較する。NavigationMeshのexplicit static-collider source、agent/bake値も確認する。
- ground meshの一面/vertex color数/色の幅/平面高さ、道/patchの固定transformと寸法を確認する。root decorのMultiMesh instance数は生成layoutと一致させ、同じfactoryを2回実行したtransform/color arrayの一致、path/zone/bounds回避、shadow off、collision object/nav groupなしを検査する。
- tree/root/canopy/rock/stonework geometryと既存collider bounds、light/ambient/renderer、zone中心/寸法/fill/outline/labelを確認する。診断値にはvisual node、unique mesh、material、MultiMesh、static body、Navigation source数を含める。
- `verify-field.ps1`、`verify-field-roster.ps1`、`verify-boss.ps1`、`verify-hud.ps1`、`verify-phase8ia.ps1`、`verify-phase8g.ps1`、`verify-phase8h.ps1`、`verify-pause.ps1`、`verify-save.ps1`、`verify-progression.ps1`、`verify-camp-recovery.ps1`、`verify-balance.ps1`、`verify-godot.ps1`でLOS/selection/movement/path/zone/telegraph、load/new game/roster/camp/boss、HUD/pause/save/progression/extensionを回帰確認する。
- Rust変更がなくても`cargo fmt --all -- --check`と`cargo test --workspace`を実施する。必要なRelease GDExtension buildと`git diff --check`も記録する。
- Headless MultiMesh dummy rendering contextで`set_instance_transform`後のgetterが入力値を返さないことを確認した環境では、verifierは同じruntime factoryがMultiMeshへ渡す生成layout arrayとinstance countを比較し、per-instance getterの値を描画結果の代理にしない。実画面の描画品質やFPSはWindows GUIで別途見る。

## 手動確認と将来

- Windows GUI目視、OS mouse、実描画FPS、実画面captureを行った場合だけロードマップに実施結果を記録する。Headless callback/有限frameは描画FPSや視覚品質を証明しない。
- 8I-Cでは必要なanimation/magic/audioだけを対象にし、8I-Bのfield/collision/Nav/zone契約を保つ。8Jで配布候補を扱う。
