# HealerDuty 開発ルール

## 作業範囲と進め方

- 作業対象は現在のcheckout rootのみとする。親・兄弟ディレクトリへ変更を加えない。
- Windows native環境を基準とし、Windowsで実行できるPowerShell手順を利用者向けに記録する。
- 追加worktreeを作成せず、サブエージェントへ委任しない。
- ChatGPTで設計レビューを先に行い、合意した段階の範囲でCodexが実装・試験する。ロードマップの段階を飛ばして本番相当の全機能を一度に作らない。
- 既に設計・合意された内容に、計画にない安全ゲートや承認段階を追加しない。実装上の矛盾や未決定点は該当段階の文書で明示する。
- Phase 1A〜F、Phase 2、Phase 3A/B、Phase 3C/Dは実装・自動受入済みで、各closeoutをロードマップに記録した。後続作業は`docs/roadmap/phase3-combat.md`の3E以降を基に設計・合意し、対象段階の契約と受入条件に沿って進める。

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

## 生成物

- `target/`、`tools/godot/`、`godot/.godot/`、`godot/bin/`、`godot/export/`、その他のビルド・export出力を追跡しない。
- `Cargo.lock`、ソース、必要なGodotリソース識別メタデータは追跡対象とする。
