# 技術アーキテクチャ

## 確定方針

- Godot Standard + Rust + godot-rust GDExtensionを使う。
- pure Rustの `healer-duty-core` をゲーム状態と規則の正本にし、Godot crateやエンジンAPIへ依存させない。
- CLIとGodot GDExtensionは同じcoreを利用する。
- Godotは描画、UI、入力、音声、空間アダプターを担う。移動入力は初期段階ではGodot側でもよいが、入力と移動の責務を混ぜない。
- `Cargo.lock` を追跡する。Rust toolchainとgodot-rust crate/API版を不用意に変えない。
- `bevy_ecs` をPhase 0/1の必須依存にしない。採否は必要性が分かる段階で判断する。

## 現在のworkspaceと境界

```text
Godot project (godot/)
       │ input, rendering, UI, audio, space adapter
       ▼
GDExtension adapter (crates/godot-extension)
       │ translate commands / expose observations
       ▼
Rust core (crates/game-core)
       ▲
       │ same public core behavior
CLI (crates/healer-cli)
```

Phase 0ではcoreの `Simulation` がHPとtickを所有し、extensionの `HealerCore` はcoreを呼び出して値をGodotに公開する。Phase 1以降もGodot側に戦闘HPや独立した戦闘状態を複製しない。Phase 2ではWorldPositionをcoreの正本として追加し、Godot bodyは物理実行中の位置だけを持つ。衝突解決後の位置batchをcoreへcommitした後にtickを進める。

### Phase 1D〜Fで確定した実装境界

- `healer-duty-core` は `ContentPack` で小さなJSON定義を読み、skill/effect ID、Damage/Heal kind、正のu32量、重複、参照を検証して既存commandへ変換する。
- CLIとGDExtensionは同じ `crates/game-core/content/demo.json` を `include_str!` で組み込み、同じcore loaderを使う。Godotのexport実行時にJSONファイルの外部配置を要求しない。
- JSON Schema基盤は追加しない。現在の対象は小さく閉じた実行時contentで、Serdeの型検査と意味検証が必要なエラーpathを返せるため。外部editorや複数実装間でschema共有が必要になった段階で再検討する。
- CLIの通常出力はobserverごとのPerceptionViewと投影eventを表示する。`--internal` は検証者向けのraw snapshot/event診断であり、プレイヤー観測モードから明確に分ける。
- Phase 1D〜F時点では職業、一般DSL、未実行効果、hot reload、save用content版管理は対象外だった。save用content互換性はPhase 7E/Fで実装した。

### Phase 7E/Fで追加した保存境界

- coreがSimulation全体のversion付きJSON snapshotをserialize/validateし、CLI/GDExtensionで同じ形式を使う。content versionはembedded ContentPackとの一致を確認する。v1以前のsaveデータがないため過去migrationは作らない。
- Windows user dataへのfile I/Oとatomic replaceはGDExtension adapterに置く。1slotと直前backupを使い、DBや汎用schema frameworkは追加しない。SQLiteは複数slot・検索・履歴が必要になった場合の候補として[7E/F契約](phase7ef-save-load-progression-integration.md)に記録する。

workspaceは当面、既存のcore、CLI、GDExtensionの最小crate構成を維持する。機能ごとにcrateを増やすことや、汎用エンジン層を先回りして作ることは要求しない。

### Phase 2で追加した空間境界

- `WorldPosition`はGodot crate非依存で、単位m、Godotと同じX右/Y上/-Z前、足元原点、有限f32成分を扱う。coreのsnapshotとEntityIdに位置を保持し、距離と`SpaceQuery`結果はGodotを起動せず検証できる。
- GDExtensionはrole順にEntityIdを公開し、座標batchをcoreへcommitする。GodotのCharacterBody3Dは物理collisionを解決し、runtime側は移動後位置をcoreへ送る。coreはsimulation/戦闘座標の正本であり、Godot側に別の戦闘用座標を保持しない。
- Godot raycastは`PhysicsRayQueryParameters3D`で環境を調べ、clear/blockedをcore queryへ渡す。Godot physicsとCLI fixtureの完全一致は前提にしない。Godot実行で確認できない空間は単純なcore fixtureで境界を検証する。
- HP、event、positionの公開経路を分ける。fieldと移動bodyは位置を視覚化するが、HP表示はPerceptionViewのみを使い、raw HP/eventを復活させない。

## ECSの採否

`bevy_ecs` は候補の一つだが、Phase 0〜2の必須依存ではない。entity数、並列更新、system構成などの要求が見えてから、既存のRust設計で足りるかを比較して採否を決める。

## コア内の責務案

### 設計案

- **状態**: entity、party、戦闘、資源、効果、位置などゲームの正本。
- **command**: CLIやGodotから来るプレイヤー意図・外部操作をcoreが理解する形式。
- **simulation**: 固定tickでcommandを適用し、AIや戦闘規則を進める。
- **event / observation**: 状態変化を伝え、PerceptionViewを通して観測可能情報を公開する。
- **content**: JSON定義を読み、参照や値の整合性を検証する。

この分割は理解しやすさを保つための責務整理である。Phase 1では既存core内で必要な範囲から作り、汎用サブシステムや拡張フレームワークに先行投資しない。

## 再現性と空間

### 設計案

同じ初期状態、乱数seed、command列を与えたとき、coreの状態遷移と出力が再現することを目指す。entityやcommandの処理順を明示する。保存形式や乱数実装の詳細は該当段階で決める。

Godotの物理エンジンと、CLI/テスト用の簡易空間アダプターがすべての衝突・移動結果まで一致することは前提にしない。両者が共有する座標・query境界と各実行環境で確認する範囲は[Phase 2ロードマップ](../roadmap/phase2-field-movement.md)に記録する。

## コンテンツとアセット

### 設計案

職業、スキル、ステータス、アイテム、敵、マップ、AIをJSONで駆動する。初期の実装対象は必要なデータを読んで検証する小さな仕組みとし、スクリプト言語やデータ編集フレームワークは追加しない。

3DアセットはBlenderからglTFを利用する案がある。共通素体と部位差分、自動生成を用いて、冒険者や敵の種類を増やしやすくする。これは後続の制作方針であり、Phase 1Aではアセットパイプラインを作らない。

## 検証の考え方

### 設計案

- Rust core: unit test、統合test、seed固定のシナリオ検証。
- CLI: coreと同じ入力から同じ主要結果を確認する。
- Godot/GDExtension: Windows nativeでの起動、ロード、入力・表示を確認する。
- GUIの目視確認は人間が行う。自動headless検証と実画面の受入を区別する。

Phase 0のGUI目視は未実施だが、技術スパイクの受入とPhase 1Aの開始を止めない。必要なGUI確認は、画面や操作が実装された段階で行う。

## 性能

戦闘20Hz、移動60Hz、AI 5〜10Hzは暫定設計値。性能目標も仮置きとし、対象NPC数や狩場規模のサンプルができてから計測条件と目標を定める。
