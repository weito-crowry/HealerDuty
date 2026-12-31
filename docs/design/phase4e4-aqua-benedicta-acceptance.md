# Phase 4-E4 Aqua Benedicta 受入記録

## 対象

- TaskHub #1012
- 基点: `main` `79bf0c016fb2ef7a65bc7ac527112fe58414cf0e`
- 実装branch: `taskhub-1012-phase4e4-aqua-benedicta`
- 固定原典: rAthena Pre-RE `1c3305835acb7387463b9e1395c2b58082bc8a1b`
- 設計・原典差分: [Phase 4-E4 design](phase4e4-aqua-benedicta.md)

## 実装と境界

- coreにactor/current-position付き`TerrainAttributesQuery`を追加し、Godot physics adapterが毎tickの水場属性を渡す。coreはcast開始と完了で同じactorの現在位置queryを要求する。query欠落と乾地を別reasonにする。
- `al_holywater`は既存Self `CombatRequest`、DEX cast tick、interrupt-on-movement/death、GCD/recovery判定へ接続した。開始時点ではSP/Empty Bottle/Holy Waterを変更しない。
- 完了時に水場、SP相当のMP10、Empty Bottle1、Holy Water stack容量を再検証する。progression inventory copy上でBottle消費と製品追加が両方成立してからMPを消費し、progressionをcommitする。失敗、中断、死亡、乾地、水query欠落、生成上限では3資源を変えない。
- Forest sceneに歩行可能・視認可能な水面を置き、safe-camp shopのEmpty Bottleとslime通常dropを加えた。HUDの習得後button、通常success/rejection feedback、Lua typed crafting projectionを接続した。
- Save schema v7を維持し、Holy Water/Empty Bottleは既存inventory saveに従う。terrain query自体は保存しない。新しい地形engine、general crafting system、Priest skillは追加していない。

## 固定原典との差分

|原典|HealerDuty|
|---|---|
|AL_HOLYWATER rank1: SP10、1000ms base cast、500ms after-cast action delay、Self、Water|SP10をproject MP10へ写し、20Hz core tickではcast20/recovery10、DEX shortens through existing Pre-RE formula。GCD/cooldownは0|
|Acolyte treeにrank1、前提なし、JobLv gateなし|point cost1、skill prerequisiteなし。現行tree schemaのnon-zero `required_job_level`最小値1は開始JobLv1と同じで、追加level待ちはない|
|Deluge/Suiton、またはwater cellでLand Protector外|現demoではphysics adapterのwater terrainだけを提供。Deluge/Suiton/Land Protectorは範囲外|
|cast-endでSP等を消費、producerはingredientを消費後に生成。inventory満杯なら設定次第でfloor drop|TaskHub契約に従いMP/Bottle/productをall-or-none。capacity failureはfloor dropせず拒否|

## 受入結果

|確認|結果|
|---|---|
|`cargo fmt --all -- --check`|PASS|
|`cargo test --workspace --quiet`|PASS。core、GDExtension、Lua routineを含むworkspace全test groupが0 failure|
|CLI `--progression-scenario` / `--phase3f-integration-scenario`|PASS、両方exit 0|
|VS 2022 x64 `scripts/build-godot.ps1`|PASS。Release GDExtension build/copy|
|Godot bridge / field / HUD / save|PASS。`verify-godot.ps1`、`verify-field.ps1`、`verify-hud.ps1`、`verify-save.ps1`|
|Related skills|PASS。`verify-ground-units.ps1`、`verify-teleport.ps1`|
|通常進行からの聖水製造|PASS。`verify-aqua-benedicta.ps1`で報酬取得後、earned skill pointによる習得、safe-camp shop購入、visible waterへの移動、HUD cast、MP/Bottle/product差分、成功feedback、乾地拒否feedback/無消費を確認|
|既存full `verify-progression.ps1`|PASS、exit 0。通常field victoryでJob Lv8へ到達し、AL_RUWACH/AL_TELEPORT/AL_WARP習得、forest memo登録、portal ground placementまで完了。|
|`git diff --check`|PASS|
|Windows GUI目視 / OS mouse|`NOT_RUN`|

full progression verifierは従来のJob Lv8要件へ戻した上で完走した。TaskHub #1012向けの実際の通常進行と聖水製造も、専用main-scene verifierで別途確認した。
