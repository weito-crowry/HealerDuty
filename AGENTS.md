# HealerDuty 開発ルール

## 作業範囲と進め方

- 作業対象は現在のcheckout rootのみとする。親・兄弟ディレクトリへ変更を加えない。
- Windows native環境を基準とし、Windowsで実行できるPowerShell手順を利用者向けに記録する。
- 追加worktreeを作成せず、サブエージェントへ委任しない。
- ChatGPTで設計レビューを先に行い、合意した段階の範囲でCodexが実装・試験する。ロードマップの段階を飛ばして本番相当の全機能を一度に作らない。
- 既に設計・合意された内容に、計画にない安全ゲートや承認段階を追加しない。実装上の矛盾や未決定点は該当段階の文書で明示する。
- Phase 1A〜F、Phase 2、Phase 3A/B、Phase 3C/D、Phase 3E/F、Phase 4A/Bは実装・自動受入済みで、各closeoutをロードマップに記録する。後続作業は`docs/roadmap/phase4-npc-ai.md`の4C以降を基に設計・合意し、対象段階の契約と受入条件に沿って進める。

## 言語と設計の扱い

- 利用者向けの説明とプロジェクト文書は日本語で書く。
- 文書では「確定」「設計案」「将来検討」を区別する。案を無断で確定仕様として扱わない。
- 仮称はHealerDuty。正式タイトルは、将来コミカルで短く記憶に残る日本語名を検討する。
- 既存の構成を広げる目的だけのフレームワークや、本番向け細部仕様を先回りして追加しない。

## アーキテクチャ

- HPおよび戦闘シミュレーション状態の正本は `healer-duty-core` に置き、Godot側に複製しない。
- `healer-duty-core` はGodot crateやエンジンAPIへ依存させず、CLIとGDExtensionが同じcoreを呼び出す。
- Godot Standardは描画、UI、入力、音声、空間アダプターを担う。coreはゲーム状態、規則、シミュレーションを担う。
- `rust-toolchain.toml` のRust版とgodot-rustのcrate/API版を維持し、`Cargo.lock` を追跡・commitする。
- 最小の既存Cargo workspaceを基点にする。`bevy_ecs` は必須依存とせず、必要性が明らかになった段階で採否を判断する。
- 固定tick、乱数seed、更新順による再現性を設計目標とする。Godot物理と簡易空間アダプターの完全一致は前提にしない。

## Phase 4A/B実装範囲

- NPC判断は`crates/game-core/src/ai.rs`の純Rust moduleで行い、`PerceptionView`、自己`CombatStatus`、公開位置/生存、同一session roster、敵自身の`threat_target`を入力とする。内部HP/MP/threat診断値をAIやGodot HUDへ出さない。
- AIは決定的な行動と理由、`CombatRequest`、移動意図を返す。HP/MP/状態変更とskill可否の最終判定は既存core戦闘経路に委ねる。role skill設定は`crates/game-core/content/demo.json`で共通skill IDを参照する。
- 4A/Bの実装対象は既存forest 4PTと訓練敵1体だった。4C/Dは後続段階として`docs/design/phase4cd-positioning-party-orders.md`の契約で実装・自動受入済み。4Eの個性/熟練度、4Fの総合プレイテストは先行実装しない。Phase4契約と受入結果は`docs/roadmap/phase4-npc-ai.md`を参照する。
- Godot操作: F5で開始、F6で撤退、練習リセットで位置/HP/MP/AI/path/reportを初期化する。GUI起動と全操作はREADMEの「Godot GUI起動と操作」に記録する。

## Phase 4C/D実装範囲

- 位置候補の規則、facing、危険予兆、PartyOrder/休憩回復はcoreに置く。Godotは到達可能性・候補LOSのadapter、描画、入力を担う。AIの情報入力はobserver view/自己状態/公開情報の境界を保つ。
- 4CはTankの敵前面位置、Melee側背面、Mageのcontent距離帯/LOS、敵のthreat target接近、射線再取得、通常敵の予兆扇形とNPC回避を含む。暫定candidate距離許容は0.55m。扇形発動はcast開始時の中心/向きを固定し、範囲内かつcasterからLOSの通る生存敵対者へ通常damage処理を行う。
- 4DはFollow/Wait/Gather/Attack(target)/Retreat/RestとCamp/MoveWithPlayerを対象とし、既存assignmentsをroster正本として使う。Restは戦闘外で最大HP 3%/秒・最大MP 5%/秒、KOは蘇生しない。戦闘中のFollow/Wait/Gatherは交戦を継続し、撤退にRetreatを使う。
- GUI操作はJ/K/G/BでFollow/Wait/Gather/Rest、C/PでCamp/MoveWithPlayer、F5/F6でAttack/Retreat。形状予兆だけを表示し、4E/4F/Phase5/Phase6の範囲は`docs/design/phase4cd-positioning-party-orders.md`とroadmapに従う。

## 生成物

- `target/`、`tools/godot/`、`godot/.godot/`、`godot/bin/`、`godot/export/`、その他のビルド・export出力を追跡しない。
- `Cargo.lock`、ソース、必要なGodotリソース識別メタデータは追跡対象とする。
