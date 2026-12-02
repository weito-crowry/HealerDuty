# Phase 2 — フィールド移動と空間境界

## 目的と設計状態

Phase 1のHP、content、PerceptionView、CLIを維持しながら、4人パーティーが歩ける小規模な仮森林フィールドを追加する。プレイヤー移動と仲間の追従はGodotの物理・ナビゲーションを使い、確定したentity位置は引き続きGodot非依存の`healer-duty-core`が保持する。

本書の契約と選択値は、Phase 2実装の確定範囲である。数値のうちマップ寸法、速度、追従間隔、カメラズームは初期調整値であり、将来の操作感調整を妨げない。Phase 3以降の戦闘規則を先取りしない。

## 目的・対象外

- 対象: 地面、草地、道、木、岩、遺跡、境界を含むvoxel風3D仮フィールド、CharacterBody3D操作、追従カメラ、仲間3体の基本追従、位置同期、距離と射線の空間query境界。
- 対象外: Blender等の手作業アート、敵と戦闘AI、本格的なパーティー指示、skill cast/射程効果の実装、MP、ヘイト、ECS。
- HP表示はPhase 1EのPerceptionViewだけを使う。物理位置を見せることはHP情報を公開する根拠にせず、raw HP/eventをUIへ戻さない。回復対象は既存デモ同様1人でよい。

## アプローチ

- 手作業アートやBlender asset pipelineを導入せず、scene/scriptでprimitive meshと衝突形状を作る。低コストで色・形の違う職業と森林の地物を揃え、必要になった時にアートへ置き換えられる。
- 平面に手作業で別NavMeshを合わせる方式ではなく、固定地物のcollision geometryからGodot NavigationMeshを再現可能に生成する。起動時に一度だけbakeする負荷はあるが、通路と障害物の定義を衝突形状と共有できる。
- Godot CharacterBody3Dを物理移動の実行主体とし、coreは同じ座標契約で確定位置、距離、query結果を持つ。簡易CLI fixtureは境界を検証し、Godot物理との全結果一致は要求しない。

## 2A — 仮森林フィールド

- 初期寸法は64m×64m。Godot 3D単位はメートルとして扱う。
- 平坦な床だけにせず、草地、色付きの道、箱形の木・岩、遺跡壁、見える境界壁を置く。box等のprimitiveを使い、手作業asset作成は行わない。
- NavMeshは固定scene地物のcollision shapeから生成し、歩行可能域と壁・岩・木の衝突領域を揃える。境界壁と床のcollisionで落下・マップ外移動を止める。
- player healer、tank、melee DPS、magic DPSを職業ごとに異なるprimitive形状・色で表示する。4人すべてをcore EntityIdと対応付ける。敵・戦闘AIは置かない。

## 2B — 入力・物理移動

- プレイヤーはCharacterBody3Dを使い、Godot物理を床・壁との衝突解決の主体にする。WASDはInputMap経由とし、入力取得を移動処理から分けた境界を設ける。クリック移動はこの段階では実装しない。
- 入力方向をカメラの水平forward/rightへ変換して斜め入力を正規化し、physics deltaを使って移動する。HUDが入力を消費している間は移動・ズームとボタン操作を競合させない。
- 移動前の入力意図と`move_and_slide()`後の実位置を区別する。coreへ送るのは衝突解決後の位置だけ。

## 2C — カメラとHUD

- 回転操作のない、明示的なOrthographic斜め見下ろしカメラとする。プレイヤーへ穏やかに追従し、ホイールの拡大・縮小に上下限を設ける。
- タイトルと操作案内をPhase 2へ更新する。感知・HP・回復・検証用damageは既存表示制約と操作を保つ。
- カメラ距離、追従速度、ズーム上下限は調整可能な初期値とする。HUD上のwheel/keyboard操作とフィールド入力は干渉させない。

## 2D — 仲間ナビゲーション

- NavigationRegion3D/NavigationMeshとNavigationAgent3Dで、3人の仲間が壁・地物を避けて異なるformation offsetへ追従する。
- stop distance、target更新閾値、最低更新間隔を設け、目標が動くたびの再探索を避ける。agentのpath進行情報はGodot physics frameごとに更新し、目標の再設定は位置差または更新間隔を満たした時に行う。
- 到達、到達不能、停止を区別する。Tank、Melee、Mageに異なるformation offsetを使い、近い仲間には移動方向と直交する軽い離隔補正を加える。仲間同士のcollision maskは無効にし、環境collisionを維持する。headlessで移動中を含む最小間隔を確認する。敵AIや戦闘指示はPhase 4。
- 初期値は停止距離0.9m、目標位置差0.8m以上かつ最低12 physics frame経過後に経路目標を更新する。path進行は各physics frameで処理する。NavMesh agent radius 0.75m、NavigationAgent radius 0.52m、path desired distance 0.35mとし、box衝突幅とNavMeshセルの丸めで壁角・経路点を擦らない余白を取る。NavMeshのcell size/heightは0.25m/0.1m、max climbは0.2m。
- NavMesh生成経路はscene/scriptと同じcheckout内に置き、headless確認で実際のagent pathが障害物を迂回することを確かめる。検証は上限付きの固定physics frameで行う。

## 2E — core座標と空間query

- coreにengine非依存の`WorldPosition`を追加する。契約は、単位m、Godotと同じX右/Y上/-Z前、キャラクターの足元原点、有限なf32成分。物理衝突後の位置をGodot adapterがentityへ対応付けてcommitする。
- 初期spawn位置も最初のcore tick前に同期する。各physics frameでは全partyの解決後位置を一括commitしてからcore fixed tickを進める。coreは確定した位置を持ち、Godot bodyは物理実行状態であり、Godot側に独立した戦闘用位置を設けない。
- commitはEntityId順に決定的に適用し、batch内の重複ID、不明/削除済みID、不正な非有限値は明示エラーとして拒否する。batch検証に失敗した場合は一部だけを適用しない。同じ初期状態とcommit入力列でcore snapshotと距離結果が一致する範囲を再現性契約とする。
- 射程用距離は3D Euclidean距離（m）とする。同一位置は0、上限と等しい距離は範囲内、上限を超えれば範囲外。Godot物理が生成するcommit値の別環境での完全一致までは約束しない。
- coreの空間query境界は距離計算と`SpaceQuery`の射線結果を組み合わせる。Godot adapterはphysics raycastの結果を渡し、CLI/core testは単純なengine非依存fixtureで遮蔽あり/なしを検証する。Phase 3 skill射程/castには接続しない。
- WorldStateの位置・距離はGodot非依存APIとして扱う。UIのHP表示は引き続きPerceptionViewからだけ取得する。

## 2F — 受入確認

- core: 有限座標、EntityIdとの対応、座標commit、unknown/deleted/duplicate/non-finite、同一/境界/範囲外距離、LOS fixtureの遮蔽有無、同じ入力列のsnapshot再現性を確認する。
- GDExtension: 4人の役割とEntityId、Godot位置との初期・移動後同期、core query境界、Phase 1感知/回復/damage操作をheadlessで確認する。
- 実main sceneのheadless physics: WASD/斜め移動、床・障害物・境界衝突、fall/out-of-bounds防止、NavigationAgent追従と迂回、到達/到達不能、LOS raycastの遮蔽あり/なし、Orthographic/zoom範囲、HUD競合を確認する。
- 既存CLIのdefault/`--internal`シナリオとPhase 1E表示制約を再確認する。test入口は実main sceneと実装済みcore/adapterを駆動し、移動や判定をtest側だけで再実装しない。
- 終了時にfmt/check/clippy/workspace test、CLI、Godot build/既存verify、field headless/main scene、Windows export/exported headless smoke、`git diff --check`の結果と所要時間を記録する。未実施GUI目視はNOT_RUNとし、ブロッカー扱いにしない。

## 完了記録

### 実装境界と選択値（2026-12-02）

- 64m×64mの仮森林を`field_builder.gd`から生成する。地面、草地、色付き通路、木/岩、遺跡壁、境界壁とそれぞれの静的collisionを同じ生成処理に置き、collision geometryを明示groupからNavMeshへbakeする。職業ごとの色/形状を持つ4体を初期配置する。
- PlayerはInputMapのWASDをカメラ水平basisへ変換し、斜めを正規化して`CharacterBody3D.move_and_slide()`を使う。coreへcommitするのは衝突解決後の4体位置。初期位置もcore最初のfixed tickより前に同期し、各physics frameで位置batch commitが成功してからcore tickを進める。
- Tank/Melee/Mageのoffsetはそれぞれ`(-2,0,0)`、`(-1,0,2)`、`(1,0,2)`m。NavAgentの最終追従は停止距離0.9mで扱い、3D距離を併用する。目標が0.8m以上動き、前回更新から12 physics frame以上経過した場合だけ`target_position`を更新する。
- 仲間bodyは地面/障害物とのcollisionを行い、仲間同士は物理的に押し合わない。経路追従の横方向へ1.1m以内の仲間からの離隔補正を足し、検証中は4体の最小中心距離0.70mを確認する。NavMesh経路はGodot物理と同一結果を約束せず、Godot内で経路の迂回とcollisionを一緒に確認する。
- 射程距離はcoreで3D Euclidean距離。Godot raycastは各bodyの足元から1m上を結び、環境collision layer 1だけを調べる。Godotの結果をcoreの`evaluate_target_space`へ渡す。CLI/core fixtureはengine非依存のclear/blockedを検証し、両環境間の完全一致を約束しない。
- 空間位置や可視フィールドはHP観測を変更しない。HP UIは引き続きPerceptionViewを読み、raw current/max HPやraw eventをUIへ出さない。回復対象はtank 1人、damageは既存の検証操作。
- 戦闘AI、敵、スキルcast/射程適用、MP、ヘイト、本格的なパーティー指示、ECS、クリック移動、Blender asset pipelineはこの段階で追加しない。

### 受入証跡

最終のworkspace、CLI、Godot build/bridge、main scene、Windows exportの結果と所要時間をcloseout時に下表へ記録する。未実施のGUI目視は`NOT_RUN`として残し、自動/headless受入と区別する。

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS、exit 0、最終CRLF確認0.57秒 |
| `cargo check --workspace` | PASS、exit 0、7.47秒 |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS、警告なし、exit 0、1.35秒 |
| `cargo test --workspace` | PASS、合計36件（core 34・CLI 2）、失敗なし、50.76秒 |
| `cargo run -p healer-duty-cli` / `-- --internal` | PASS、双方exit 0、2.94秒 / 0.25秒。observer-facing既定出力と明示internal診断を確認 |
| `scripts/build-godot.ps1` | PASS、release GDExtensionをGodotへ配置、exit 0、1.41秒 |
| `scripts/verify-godot.ps1` | PASS、4 role/ID mapping、position roundtrip、距離/LOS query、既存Perception/回復/damage/tick確認、exit 0、0.62秒 |
| field headless（`scripts/verify-field.ps1`） | PASS、実main scene、有限physics frame、3仲間追従/迂回/到達不能、LOS、collision、camera/input、core sync、移動中最小間隔0.70m、exit 0、最終CRLF再確認12.35秒 |
| main scene headless（8 frames） | PASS、exit 0、0.63秒 |
| `scripts/export-windows.ps1` | PASS、`HealerDuty.exe` 109,127,680 bytes、exit 0、22.48秒 |
| exported EXE headless smoke（8 frames） | PASS、exit 0、1.64秒 |
| Windows GUI目視 | NOT_RUN。自動/headless受入のブロッカーではない |
| `git diff --check` | PASS、exit 0、約0.4秒 |

Phase 2は上表のWindows native検証を完了し、指定範囲をcloseoutした。historyとしてPhase 0/1の試験証跡を保持し、Phase 1のID説明だけを現行loaderに合わせて修正した。
