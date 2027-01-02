# HealerDuty（仮称）

シングルプレイヤーで、一般的なMMORPGのヒーラー／支援職とNPCパーティーの冒険を体験するゲームを目指します。ROを参考にしつつ、3Dボクセルアート風の連続空間と、仲間の状態を読み取り支援する遊びを中心に設計します。正式タイトルは将来、コミカルで短く記憶に残る日本語名を検討します。

## 現在の段階

| 段階 | 状態 |
| --- | --- |
| Phase 0 技術スパイク | 受入済み。Rust core、CLI、Godot GDExtensionの接続を確認 |
| Phase 1A〜F | closeout済み。content、PerceptionView、CLIを含む実装と受入証跡を記録 |
| Phase 1-B 6能力移行 | 実装・自動受入済み。旧save schema v1/v2のMND配分を移行する。GUI目視/OS mouse/render FPSはNOT_RUN |
| Phase 2-A Base育成 | Base・能力の上限99、初期未配分48点、段階別の配分費用。詳細は[Phase 2-A契約](docs/design/phase2a-prerenewal-progression.md) |
| Phase 2 | closeout済み。仮森林、物理移動、追従、空間queryを実装し、workspace/Godot/exportを自動受入 |
| Phase 3A/B | closeout済み。HP/MP、陣営、skill cast、固定tick戦闘、Godot/CLI接続を自動受入 |
| Phase 3C/D | 状態効果、脅威表、投影境界、CLI/Godot訓練経路を実装・自動受入 |
| Phase 3E/F | KO/revive、単一combat session/report、CLI/Godot操作を実装・自動受入済み |
| Phase 4A/B | NPC自律戦闘とプレイヤーヒーラーの最小ループを実装・自動受入済み |
| Phase 4C | Tank/Melee/Mageの位置取り、射線再取得、扇形予兆と回避を実装・自動受入済み |
| Phase 4D | Follow/Wait/Gather/Attack/Retreat/Rest、Camp/MoveWithPlayerを実装・自動受入済み |
| Phase 4E/F | actor別NPC個性profileとPhase 4全体の統合自動受入を実装・自動受入済み |
| Phase 4E2 | AL_PNEUMAのground placement、物理攻撃遮断、ground unit lifecycleを実装・自動受入済み |
| Phase 4E3-B | AL_WARP、memo、通過回数付きportalを実装・自動受入済み。Windows GUI/OS mouseはNOT_RUN |
| Phase 4E4 | 水場条件付きAL_HOLYWATERと原子的な聖水製造を実装・自動受入済み。Windows GUI/OS mouseはNOT_RUN |
| Phase 5A/B | ゲームHUD、対象選択、content参照hotbarを実装・自動受入済み |
| Phase 5C/D | 独立感知tier、許可済み戦闘feedback、予兆再利用を実装・自動受入済み。GUI目視/OS mouse eventはNOT_RUN |
| Phase 5E/F | 戦闘後report、通常party操作、HUD統合操作性を実装・自動受入済み。Windows GUI目視/OS mouse eventはNOT_RUN |
| Phase 6A/B | 複数EntityId field roster、monster content、有限spawn/respawnを実装・自動受入済み |
| Phase 6C/D | 敵種別AI/自然aggro/social link、自律狩り・休憩再戦を実装・自動受入済み。GUI目視はNOT_RUN |
| Phase 6E/F | 森林の守護者boss、有限増援、Phase 6統合自動受入を実装・自動受入済み。GUI目視/OS mouseはNOT_RUN |
| Phase 7A/B | Base/Job成長、能力配分、森林勝利報酬と個別drop、成長/report UIを実装・自動受入済み。GUI目視/OS mouseはNOT_RUN |
| Phase 7C/D | Job skill tree、5軸感知習得、消耗品、equipment、safe-camp shopを実装・自動受入済み。GUI目視/OS mouseはNOT_RUN |
| Phase 7E/F | version付きsave/load、永続CharacterId、成長から継続戦闘までの統合自動受入済み。GUI目視/OS mouseはNOT_RUN |
| Phase 8A/B | 性能・初回案内・save/load操作性の実装と自動受入済み。Windows GUI目視/OS mouseはNOT_RUN |
| Phase 8C/D | 通常progressionのbalance自動受入、敗北復帰、MVP Windows local配布を完了。実機GUI/OS mouse/render FPSはNOT_RUN |
| Phase 8E | カメラ追従と救援帰還UIを改善し、通常fieldの自動受入済み。Windows GUI/OS mouse/render FPSはNOT_RUN |
| Phase 8F | HUD領域とpause menu、独立操作設定を実装し、既存Godot/Rust自動受入済み。Windows GUI/OS mouse/render FPSはNOT_RUN |
| Phase 8G | 14skill icon、右側status支援、EntityId頭上HP/MPを自動受入済み。Windows GUI/OS mouse/render FPSはNOT_RUN |
| Phase 8H | 下部操作/メッセージ/戦闘ログtab、通知履歴、既存combat log統合を自動受入済み。Windows GUI/OS mouse/render FPSはNOT_RUN |
| Phase 8I-A | primitive meshでrole別party/monster visual、KO/flash/head anchor、移動yaw、feedback previewを実装。GUI capture/OS mouse/render FPSはNOT_RUN |
| Phase 8I-B | 森林field/環境/lightingを実装・headless自動受入済み。Windows GUI/capture/OS mouse/render FPSはNOT_RUN |
| Phase 8I-C | 外観別motion、投影feedback演出、合成SEと個別音量/muteを実装。実GUI/render FPS/実聴はNOT_RUN |
| Phase 8J | winding/culling verifierと環境meshを修正し、改善版Windows試遊候補を作成。通常GUI/OS mouse/render FPS/実聴はNOT_RUN |
| Phase 8K | 試遊指摘に基づく育成modal/中央skill tree、頭上表示、上部skill/右party領域の改善を実装。GUI/OS mouse/render FPSはNOT_RUN |
| Phase 8L | 頭上HP/MP固定、pause最上段のゲームに戻るbutton、公開実量の独立float数値を実装。GUI/OS mouse/render FPSはNOT_RUN |
| Phase 8M | player/partyの移動応答性を改善しWindows試遊候補を作成。GUI/OS keyboard/mouse/render FPSはNOT_RUN |
| Phase 8N-A | 型付きRust routine provider/DTOとbuiltin接続を限定review修正後mainへ統合済み |
| Phase 8N-B | Lua 5.4 runtime/managerとsandboxの限定review修正後mainへ統合済み |
| Phase 8N-C | 通常field/bossの5 monster definitionをLua routineへrouteし、限定修正後main `d0e33cd`へ統合済み |
| Phase 8N-D | NPC個体ID/campaignと個体Lua routine・SOUL/MEMORYを通常fieldへ接続し、限定review修正後mainへ統合済み |
| Phase 8N-E | player行動slot/手動優先/pause管理を実装し、`7b9d2090`でmainへ統合済み |
| Phase 8N-F | party自律狩りのCamp/Mobile方針をLuaへ接続し、`176bf2b0`でmainへ統合済み |
| Phase 8N-G | NPC個体の自動ステ配分とplayer育成slotを通常fieldへ接続し`c28bf76d`でmainへ統合済み |

TaskHub #934のPhase 2-Cでは、RO Pre-Renewalを参照したskill rank、job別tree、職別point履歴、save移行の共通基盤を追加しました。個別技能の完全な数値・効果は後続のAcolyte/Priest段階で確定します。[Phase 2-C契約](docs/design/phase2c-skill-system.md)と[closeout](docs/roadmap/phase2c-skill-system.md)を参照してください。

Phase 4-B1ではAcolyte 15技能と対象Novice継承3技能のID、rank上限、前提、skill point cost、quest境界をcontent/treeへ登録します。AL_HEAL rank 1/2は既存basic/greater heal互換で、他rank/新技能は効果を実装するまで使用できません。schema v6の旧`demo-v3` saveはnode・learned/selected rank・point ledgerを保ったまま移行します。[Phase 4-B1契約](docs/design/phase4b1-acolyte-skill-catalog-and-save-migration.md)を参照してください。

Phase 5-B1では固定rAthena Pre-RE sourceからPriest通常18技能とRedemptio quest技能の全rank metadata、前提、触媒、Acolyte/Novice継承treeを`demo-v5` contentへ登録します。全rankは`not_implemented`で、戦闘効果や触媒消費は行いません。save schema v7を維持し、demo-v4/v3のcontent migrationと職別point ledger roundtripを確認します。[Phase 5-B1契約](docs/design/phase5b1-priest-skill-catalog-and-save-compat.md)を参照してください。

TaskHub #1035 Phase 5-C1では、固定rAthena Pre-RE commit `1c3305835acb7387463b9e1395c2b58082bc8a1b`を照合元としてMG_SRECOVERY/PR_MACEMASTERYのpassive rank効果とPR_IMPOSITIO/PR_MAGNIFICAT/PR_GLORIAをcore通常runtimeへ接続します。party auraは現行party rosterへ投影し、Mace masteryは装備weapon typeから再計算します。contentは`demo-v6`、save schema v7を維持します。Godot HUD/typed bridgeに加えLua behavior contextにもrank別execution state/effect IDとeffect scopeを投影し、未実装rankはreadyにしません。数値と自然SP tick/party範囲/weapon typeのsource差異は[Phase 5-C1契約](docs/design/phase5c1-priest-runtime.md)に記録します。Suffragium/Kyrieは未実装を維持します。

Phase 4-B3ではRace/Element/element levelをcontent正本へ追加し、AL_HEALのrank 1〜10、Undead対象可否、Holy属性damageを共通戦闘経路へ接続します。プレイヤーは敵UndeadへAL_HEALをdamageとして使えますが、味方Undeadは対象にできません。NPCは味方Undeadを通常回復できます。既存save schema v6は変更しません。[Phase 4-B3設計・受入](docs/design/phase4b3-race-element-undead-heal.md)を参照してください。

TaskHub #988のRO技能 Phase 4-Dでは、固定rAthena Pre-RE commit `1c3305835acb7387463b9e1395c2b58082bc8a1b`を照合元としてAL_DP/AL_DEMONBANEのpassive learned-rank効果、AL_ANGELUS/AL_CRUCISの防御status、AL_CUREの限定解除をcoreの通常combat経路へ接続します。物理skillと範囲攻撃にも通常攻撃と同じsoft DEF順を使い、未整備statusは識別と解除を行えます。数値、sourceとの差異は[設計記録](docs/design/phase4d-ro-defense-passive-cure.md)、自動受入結果は[TaskHub #988 roadmap](docs/roadmap/phase4d-ro-acolyte.md)に記録します。

Phase 4-E4では固定rAthena Pre-RE原典を照合し、AL_HOLYWATERの水場判定、DEX短縮詠唱、MP/Empty Bottle/Holy Waterの一括確定を既存core cast経路へ接続します。森林demoのshopで空き瓶を購入し、通常field報酬で得たskill pointから技能を習得して、水場へ移動しHUD操作で実際に製造するheadless verifierは `& .\scripts\verify-aqua-benedicta.ps1` です。境界条件とsave schema v7は[Phase 4-E4設計・原典照合](docs/design/phase4e4-aqua-benedicta.md)と[Phase 4ロードマップ](docs/roadmap/phase4-npc-ai.md)に記録します。Windows GUI目視/OS mouseは`NOT_RUN`です。

Phase 6E/Fではforest guardianを通常8体/cap12のregion cycleと分離し、明示交戦、3段階phase、最大2体のadapter確認済み増援、円形/扇形範囲攻撃、明示再戦を追加しました。CLI実戦比較は支援なし473 tickでDefeat、通常skillによる手動支援fixtureは1065 tickでVictoryでした。操作・暫定値・自動受入証跡・Phase 7への引継ぎは[Phase 6ロードマップ](docs/roadmap/phase6-monsters-hunting.md)、[6E/F契約](docs/design/phase6ef-boss-field-integration.md)を参照してください。Windows GUI目視とOS mouse eventは`NOT_RUN`です。

Phase 7A/Bでは通常森林fieldの勝利からplayerと味方NPCへBase/Job XP、currency、個別抽選itemを付与し、成長と受領報酬をcore正本で保持します。当初の7A/B上限はBase/Jobとも20/10、開始Levelは1、Base levelごと能力point+3、Job levelごとskill point+1でした。7CでJob capを20へ延長し、既存のLevel 1〜10 XP閾値を保ちました。slime 1体はBase XP 25/Job XP 15を与えるため、2体撃破で最初のBase/Job level upに届きます。能力pointをINTに3配るとmax MPが24増え、現在MPを変えず、通常skill効果へ反映します。P0空間query改善ではverify-bossのcandidate数を345,280から128,592へ62.8%減らし、同じ582 tick勝利を維持しました。詳細な仮値、性能前後、検証は[Phase 7ロードマップ](docs/roadmap/phase7-progression.md)と[7A/B契約](docs/design/phase7ab-progression-rewards.md)を参照してください。7E/Fでは通常fieldの進行をversion付きJSONで保存し、Windows user dataの`user://HealerDuty/save.json`と直前backupを使います。GUI目視とOS mouse eventは`NOT_RUN`です。

Phase 7C/Dでは6系統のhealer skill treeから獲得pointで技能・独立したHP/MP/status/threat/telegraph感知を習得します。playerの未習得skillはcoreの通常CombatRequestで拒否し、practice fixtureだけ全skill/free tierを使います。所持品dockで薬を使い、weapon/armor/accessory instanceを装備・解除し、中央safe campの半径6m内で購入・素材売却できます。杖/護符の補正と薬効果もcore経路へ適用します。14slot hotbarとキーは維持します。Phase 7E/Fは[save/load契約](docs/design/phase7ef-save-load-progression-integration.md)に従い、戦闘外のtick完了境界でfield全体と進行を保存し、新しいSimulationへ復元して次戦まで自動受入しました。7Fの本格バランス調整と実機性能/GUI受入はPhase 8、NPC社会はPhase 9、動的市場・製作・精錬はPhase 10で扱います。受入結果は[Phase 7ロードマップ](docs/roadmap/phase7-progression.md)に記録します。Windows GUI目視/OS mouseは`NOT_RUN`です。

Phase 0の実測記録と技術検証結果は[技術記録](docs/architecture/phase0-spike.md)に保持しています。GUI画面の目視確認は未実施です。各Phaseの自動/headless確認とGUI目視の実施状況は[ロードマップ](docs/roadmap/phase1a-design-foundation.md)に記録します。

Phase 1A〜F、Phase 2、Phase 3A/B、Phase 3C/D、Phase 3E/F、Phase 4A/B〜4F、Phase 5A/B、Phase 5C/D、Phase 5E/Fの合意範囲は自動受入済みです。Phase 4はcore内の決定的なNPC行動と7軸の個性、通常skill経路を通る4人PT対訓練敵1体の戦闘、Godot実移動、位置取り/射線再取得、扇形危険回避、パーティー指示と休憩を含みます。Phase 5A/Bでは基本HUD、対象選択、hotbarと現行reportの簡潔な参照を追加しました。5CではHPと独立したMP/状態/敵意/予兆tierを持ち、5Dでは投影済み戦闘ログ、短時間演出、ID別に再利用する予兆表示を追加しました。5E/Fでは終了report専用panel、通常party指示/状態表示、logの閲覧保持と入力統合を追加しました。数値や一部UI文言は調整可能な仮値です。敵種/spawn/ボス/狩場はPhase 6、成長/装備/saveはPhase 7で自動受入済み、持続的なNPC社会はPhase 9に残しています。詳細と受入結果は[Phase 4ロードマップ](docs/roadmap/phase4-npc-ai.md)、[4C/D設計契約](docs/design/phase4cd-positioning-party-orders.md)、[4E/F設計契約](docs/design/phase4ef-npc-personality-integration.md)、[Phase 5ロードマップ](docs/roadmap/phase5-combat-ui.md)、[5C/D実装契約](docs/design/phase5cd-perception-combat-feedback.md)、[5E/F実装契約](docs/design/phase5ef-combat-report-ui-integration.md)、[Phase 3ロードマップ](docs/roadmap/phase3-combat.md)、[3C/D実装契約](docs/design/phase3cd-status-threat-contract.md)、[3E/F実装契約](docs/design/phase3ef-ko-revive-report-contract.md)を参照してください。

## 設計の入口

- [ゲーム体験とコンテンツ方針](docs/design/game-concept.md)
- [戦闘・データ・感知設計](docs/design/combat-and-perception.md)
- [技術アーキテクチャ](docs/design/technical-architecture.md)
- [ロードマップとPhase 1B〜Fの実装契約](docs/roadmap/phase1a-design-foundation.md)
- [Phase 1-B 6能力体系・旧save移行契約](docs/design/phase1b-six-attributes-mnd-migration.md)
- [Phase 2 フィールド移動と空間境界](docs/roadmap/phase2-field-movement.md)
- [TaskHub #934 Phase 2-C skill system契約](docs/design/phase2c-skill-system.md)
- [TaskHub #934 Phase 2-C closeout](docs/roadmap/phase2c-skill-system.md)
- [Phase 3 戦闘・スキル実行](docs/roadmap/phase3-combat.md)
- [TaskHub #955 Phase 3-A Pre-Renewal戦闘式基盤](docs/design/phase3a-combat-formulas.md)
- [Phase 4 NPC自律戦闘](docs/roadmap/phase4-npc-ai.md)
- [TaskHub #1002 Phase 4-E3-B Warp Portal/memo設計](docs/design/phase4e3b-warp-portal.md)
- [TaskHub #1002 Phase 4-E3-B受入結果](docs/roadmap/phase4e3b-warp-portal.md)
- [Phase 5 戦闘UI](docs/roadmap/phase5-combat-ui.md)
- [Phase 6 森林の敵・狩場](docs/roadmap/phase6-monsters-hunting.md)
- [Phase 6C/D 敵種AI・自律狩り契約](docs/design/phase6cd-monster-ai-autonomous-hunting.md)
- [Phase 6E/F 森林の守護者・統合受入契約](docs/design/phase6ef-boss-field-integration.md)
- [Phase 7 成長・報酬ロードマップ](docs/roadmap/phase7-progression.md)
- [Phase 7A/B 成長・報酬契約](docs/design/phase7ab-progression-rewards.md)
- [Phase 7C/D skill tree・inventory・equipment契約](docs/design/phase7cd-skill-tree-inventory-equipment.md)
- [Phase 7E/F save/load・成長統合契約](docs/design/phase7ef-save-load-progression-integration.md)
- [Phase 8 MVP ロードマップ](docs/roadmap/phase8-mvp.md)
- [Phase 8A/B 性能・操作性契約](docs/design/phase8ab-performance-playability.md)
- [Phase 8E カメラ・救援帰還契約](docs/design/phase8e-camera-camp-recovery.md)
- [Phase 8F HUD基盤・ポーズメニュー契約](docs/design/phase8f-hud-pause-menu.md)
- [Phase 8G skill・仲間overlay契約](docs/design/phase8g-skill-party-overlays.md)
- [Phase 8H 下部tab・通知・戦闘log契約](docs/design/phase8h-tabbed-command-log.md)
- [Phase 8I-A ボクセル風Actorモデル契約](docs/design/phase8ia-voxel-actors.md)
- [Phase 8I-B 森林フィールド・環境・ライティング契約](docs/design/phase8ib-forest-environment.md)
- [Phase 8I-C モーション・戦闘エフェクト・効果音契約](docs/design/phase8ic-combat-motion-effects.md)
- [Phase 8M 移動応答性改善契約](docs/design/phase8m-movement-responsiveness.md)
- [Phase 8N 外部ルーチン基盤設計・8N-A〜D実装契約](docs/design/phase8n-routine-platform.md)

文書では、合意済み方針、設計案、将来検討を区別します。数式の係数、状態重複、性能目標などの未確定事項は、後続の設計・実装で根拠を見ながら決めます。

## 技術構成

| 要素 | 現在の固定値 |
| --- | --- |
| Godot | 4.7.2 Standard（Windows x86_64） |
| Rust | 1.100.1 stable（`rust-toolchain.toml`） |
| Cargo | 1.100.1 |
| godot-rust | `godot` crate 0.5.6、`api-4-7` |
| Rust target | `x86_64-pc-windows-msvc` |
| core | `crates/game-core`。Godot非依存のゲーム状態・規則 |
| CLI | `crates/healer-cli`。coreを直接呼び出す |
| GDExtension | `crates/godot-extension`。Godotとの境界 |

Rust依存は `Cargo.lock` で固定します。Rust crate 0.5.6の宣言MSRVは1.94です。Godot実行ファイルやexport templateはローカルの `tools/godot/` に置き、リポジトリには含めません。

## Windows nativeでの確認

ビルドと検証はVisual Studio 2022の **x64 Native Tools PowerShell** を基準にします。

```powershell
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p healer-duty-cli
cargo run -p healer-duty-cli -- --internal
cargo run -p healer-duty-cli -- --combat
cargo run -p healer-duty-cli -- --combat --internal
cargo run -p healer-duty-cli -- --combat-report
cargo run -p healer-duty-cli -- --autonomous-combat
cargo run -p healer-duty-cli -- --field-scenario
cargo run -p healer-duty-cli -- --hunting-scenario
cargo run -p healer-duty-cli -- --boss-scenario
cargo run -p healer-duty-cli -- --progression-scenario
cargo run -p healer-duty-cli -- --save-scenario
cargo run -p healer-duty-cli -- --balance-scenario
cargo tree -p healer-duty-cli
.\scripts\build-godot.ps1
.\scripts\verify-godot.ps1
& .\scripts\verify-field.ps1
& .\scripts\verify-hud.ps1
& .\scripts\verify-teleport.ps1
& .\scripts\verify-ground-units.ps1
& .\scripts\verify-field-roster.ps1
& .\scripts\verify-boss.ps1
& .\scripts\verify-progression.ps1
& .\scripts\verify-aqua-benedicta.ps1
& .\scripts\verify-save.ps1
& .\scripts\verify-balance.ps1
& .\tools\godot\Godot_v4.7.2-stable_win64.exe --headless --path .\godot --quit-after 8
.\scripts\export-windows.ps1
& .\godot\export\HealerDuty.exe --headless --quit-after 8
```

Godot実行とWindows exportにはGodot 4.7.2 Standard、exportには対応templateが必要です。GUI確認は自動検証と区別して実施状況を[ロードマップ](docs/roadmap/phase1a-design-foundation.md)に記録します。ビルド、Godot cache、DLL、export成果物は追跡しません。

## Godot GUI起動と操作

Visual Studio 2022のx64 Native Tools PowerShellで、次の手順を実行します。

```powershell
.\scripts\build-godot.ps1
& .\tools\godot\Godot_v4.7.2-stable_win64.exe --path .\godot
```

- **画面サイズ / HUD**: 1280x720を基準に、1024x640/1280x720/1920x1080で配置を検証しています。左上に自己名・Base/Job・HP/MP・状態、上中央に習得済みskill icon、右上に仲間名/役割/level/status icon、中央field、下中央に戦闘・指示・救援・結果/logへの操作を置きます。自己と仲間の頭上は許可済みHP/MPの細いbarをHeadAnchor真上へ固定し、名称は足元の固定pixelラベルに表示します。actorや他barと重なってもbar位置は動かず、画面端は同じ位置でclipします。公開された実効回復/ダメージ量は頭上に符号付き数値で約1秒表示します。選択enemyだけ簡易head infoを表示し、左上の自己HP/MP重複は作りません。選択中actorの詳細は左上の「対象情報」で開閉します。
- **WASD / マウスホイール**: 固定俯瞰basisに沿ってヒーラーを移動し、Orthographicカメラをズームします。移動は正規化され、試遊向けのplayer水平速度は6.0m/sです。味方NPCは非戦闘時7.0m/s、戦闘中5.5m/sでNav移動します。通常Followの目標更新は約83ms間隔、新しい指示は次のphysics frameに反映します。camera followの新規defaultは10.0です。既存`settings.cfg`の保存値は上書きされず、5.0のままでも移動速度・指示反映の調整は有効です。ズーム範囲は12〜36、カメラ位置だけを描画frameで追従補間し、向きは固定します。
- **party listクリック / フィールド左クリック / F1〜F4 / E・Tab**: party listまたはF1〜F4でparty slotの味方を選び、フィールド上では最初にrayへ当たったactorを選びます。地形の奥にいるactorは選択されず、何も当たらないクリックは選択を維持します。E/Tabはplayerから近い敵を先に選び、その後距離順、同距離はEntityId順で選択を進めます。選択中のactorにはEntityId別ringを表示し、KO中のactorも選べます。
- **AL_PNEUMA ground targeting**: 習得済みAL_PNEUMAをskill treeから使うとground target modeになり、9 m rangeと3×3 cell footprintを表示します。field左クリックで設置位置を送信し、Escapeで配置前にcancelします。1 cell = 1 mは暫定換算で、実map gridへsnapしません。
- **AL_WARP / portal**: AL_WARPを習得すると下部に「ポータル設置」と「現在地をmemo」が出ます。rank 1〜4から選んでsavepointまたは習得rankで開いたmemoを選び、fieldの地面をクリックします。rank1〜4はSP 35/32/29/26、詠唱1000ms（DEX短縮）、Blue Gemstone 1個を使います。portalは2秒待ってから5/10/15/20秒開き、rankごと7/8/9/10回の通過で閉じます。同時設置はcasterごと3基です。memo登録はrank2以上で現在地を登録し、同じmapはひとつのslotへ更新します。Blue Gemstoneはsafe-camp shopまたはslimeの通常dropから所持品へ入手できます。今は同じforest map内のsavepoint/memoだけを転送先にできます。
- **自己・仲間・対象情報**: 自分のHP/MPは左上で数値表示します。右上は自分を除く仲間3人の名前/役割/投影済みlevel/status iconを表示し、hoverで感知tierに応じた情報を確認します。頭上は透明背景のHP/MP barのみで、自己HP/MPは常に正確なbar、仲間HP/MPは既存tierに従います。HP未習得は公開された定性状態、Basicは公開割合、Preciseは既存の数値/割合を使い、MP Noneは隠します。名前は足元の14px以上固定画面ラベルで表示します。HP警告閾値はpause設定で5〜30%（初期10%）へ変更でき、許可された割合が閾値未満なら赤、閾値ちょうどは緑です。敵意の詳細はparty row tooltipまたは対象情報で確認します。予兆形状は常に表示し、残り時間や基礎damage予測は予兆tierに応じて表示します。tierが低下すると許可外の値をclearします。
- **Escape pause menu / 操作案内**: 起動時に案内dialogは出ません。Escapeでpause menuを開き、最上段の「ゲームに戻る」、保存/読込/backup復元/新規開始、設定、操作案内、育成/skill tree、所持品/装備、shop、終了を選びます。操作案内はmenuからいつでも開けます。空間同期中は再開buttonが無効です。load/backup/new game/終了は確認dialogが出ます。
- **ホットバー 1〜0 / U・M・T・R**: 1/QはAL_HEAL rank 1、2は即時回復、3は習得後にAL_HEAL rank 2（旧大回復互換）、4は魔法弾、5は再生、6は障壁、7は独自の与ダメージbonus祝福、8は保護、9は毒、0は浄化、Uは蘇生、Mは瞑想、Tは挑発、Rは影隠れです。slotクリックでも同じrank指定要求を送ります。習得済みの複数rankがあるskillはslotを右クリックして使用rankを巡回します。hover tooltipにcore投影のrank、効果説明、MP、射程、詠唱/CD等を示し、共通CD/個別CD/recovery/詠唱の進行を表示します。未実装効果は「効果未実装」と示し、使用要求をcoreが拒否します。MP不足等は目安で、最終可否はcoreが判定します。`X`で詠唱中断を要求し、`Escape`はpause menuを開閉します。
- **F（明示practice fixtureのみ）**: HP感知段階を切り替えます。「練習・開発」panelのHP/MP/状態/敵意/予兆ごとの自由設定もpractice fixture内だけで有効です。通常森林fieldではこれらのcontrolを無効化し、coreも変更要求を拒否します。訓練damage/poisonと練習リセットも明示的な単一敵training fixture用です。現在の各tierはhotbar上に簡潔に表示し、通常HUDにはAI内部理由やraw tickを常時表示しません。
- **J / K / G / B**: partyへFollow / Wait / Gather / Restを指示します。Restは戦闘外だけ受理され、解除後は回復を止めます。C / PはCamp（現在地をanchorにする）/ MoveWithPlayer（player追従）を切り替えます。
- **H / 自律狩り**: 初期OFFです。Hまたは下部操作領域のbuttonで開始/停止します。Campではanchor近辺、MoveWithPlayerではplayer近辺からtankが到達可能な敵を選び、戦闘後はparty状態に応じ休憩または次戦へ進みます。playerの移動/skill/healは手動です。Wait/Rest/Retreatは新しいpullを止めます。KOした味方は自動蘇生せず、蘇生後に再開してください。
- **F5 / F6**: 選択した生存敵との戦闘開始 / 撤退。通常森林fieldで敵を選んでいない場合は選択を促し、味方/KO/不正EntityIdを選んだ場合はcoreの理由を表示します。別の敵やtraining fixtureへ自動切替しません。Wait/Gather/Follow中も戦闘と危険回避を続け、予兆は地面の形状で表示します。
- **forest guardian**: 北側の「守護者エリア」で選択しF5を押すと専用sessionを開始します。phase通知は「毒気」「激昂」の公開名のみです。終了後はreportを確認でき、撤退後のcleanupと死体40 tick退役・spawn点確認が済むと表示される「守護者に再挑戦」buttonから新しいEntityIdで再戦できます。guardianはH自律狩りや通常8体のrespawn cycleには入りません。
- **森林の敵spawn/行動**: 初期配置はスライム、森林狼、毒蜘蛛、術師を各2体（計8体）、field内最大12体です。spawn地点はcontent定義の候補からNavigationMeshと物理adapterで確認します。KO後40 game tickでbodyを消し、200 game tick後に新EntityIdで再spawnします。core 20Hz tickで進み、アプリ終了中は進みません。スライムは非先攻、狼は視界内LOSで先攻し同種へ連携、毒蜘蛛は毒skill、術師は距離を取る詠唱とMP不足時の近接fallbackを使います。各敵は小さく巡回し、leashでhomeへ戻ります。通常森林fieldは練習リセットで全敵を初期化しません。
- **下部操作tab / メッセージ / 戦闘ログ**: 下部中央の同じpanelでtabを切り替えます。操作tabには戦闘開始/撤退、party指示、狩り、救援、結果、育成、pauseを表示します。メッセージtabには公開されたsystem通知、戦闘ログtabには投影済みcombat feedbackが表示されます。各履歴は独立して最大150件です。新着をtab見出しに表示し、末尾を追っているときは自動追従、過去行を読んでいる間は位置を保ちます。「新着を表示」で末尾へ戻れます。panelは折り畳めます。reportは最新1戦のみで、休憩中も固定され、新しい戦闘または練習リセットで消えます。
- **育成・skill tree・所持品**: Escape pause menuまたは下部の育成buttonから中央の大きなmodalを開きます。初期tabは全skill/感知nodeと前提線を配置したskill treeです。Job Lv/pointを常時表示し、取得可能nodeをクリックするとcoreへ即時習得要求を送り、取得済み・条件不足nodeは取得しません。hoverで既存投影の効果/条件を確認できます。通常fieldから開いたmodalは閉じると再開し、pause menuからはpause階層へ戻ります。能力配分、所持品/装備、shopは別tabで既存機能を維持します。未習得skillは通常HUDに表示せず、キー要求もcoreが拒否します。practice fixtureでは14slotすべてを表示します。割当キー1〜0、U/M/T/Rと`Q` aliasを維持します。感知はHP/MP/status/threat/telegraphごとに独立し、装備の感知補助を外すと学習tierへ戻ります。HP/MP薬は「所持品・装備」の「使う」から、通常戦闘requestとして使用します。
- **equipmentとshop**: 所持品の「装備/外す」からweapon/armor/accessoryを変更します。中央safe camp markerから6m以内、非戦闘中にbuy/sellできます。治癒杖、布の防具、感知の護符などの補正は自己能力・感知へ反映し、装備変更でcurrent HP/MPは回復しません。使用/購入/売却/習得は拒否理由を画面へ表示します。
- **save/load**: Escape pause menuの保存/読込/backup復元/新規開始を使います。保存先はmenu内だけに表示するWindows user data内の`user://HealerDuty/save.json`で、同じ場所に直前backupを保持します。通常fieldの非戦闘・tick完了境界だけ保存/読込でき、active combat・未解決cast・未処理request・practice状態は保存しません。status/pulse/盾/CD/respawn/corpseや現在のHP/MP、KO、party/world状態は保持し、アプリ終了中はtickを進めません。読込・backup復元・新規開始は未保存進捗を失うことを確認してから実行します。壊れたprimaryは通常読込で拒否し、backup復元は明示操作です。新規開始は既存slotとbackupを変更しません。pause中のロード後空間同期はtickを止めたまま完了し、失敗時は管理menuからload/new gameで復旧できます。練習panelの自由tier/全skill設定は明示practice fixtureだけに閉じ、通常fieldの戦闘・報酬・成長をresetしません。
- **HUD入力とpause**: open dock/dialogがあればEscapeで最前面から閉じ、pause menu/settingsへ順に戻ります。pause menu最上段のbuttonまたはEscapeでfieldへ戻ります。pause中はworld tick・移動・詠唱/CD・status・natural recovery/respawnを止めます。`X`は自己詠唱の中断要求です。dock上のホイールは内容のscroll、field上はcamera zoomです。通常buttonはkeyboard focusを取らず、HUD操作はフィールド選択とWASD移動から分離されています。
- **Windows GUI手動チェック**: 実機で起動し、3 viewport size、左上自己HP/MPの単一表示、頭上barの固定/重なり/画面端、頭上heal/damage数値の1秒fade、仲間barと右側status iconのtier変化/閾値/clear、選択enemy overlay、14 icon/tooltip/cast/MP、WASDの応答/移動距離/停止・方向転換、J/K/G指示の反映とNPC追従、field wheel、camera追従、下部tab切替・折畳み・新着表示・過去行復帰、pause最上段「ゲームに戻る」click、戦闘・救援理由と撤退後帰還、結果/report、育成/skill/薬/装備/shop、Escape/X、pause中の時間停止、settings値保存と実display mode、paused save/load/new gameの確認・同期・失敗回復を確認してください。headless合成入力の受入とは区別し、人手/OS mouseを確認した場合だけロードマップへ記録します。
- **Phase 8手動GUI起動**: Visual Studio x64 Native Tools PowerShellでrepository rootへ移動し、`& .\godot\export\HealerDuty.exe`を実行します。exportを作り直す場合は`& .\scripts\export-windows.ps1`を実行します。現在のexport path/sizeと未実施の手動確認は[Phase 8ロードマップ](docs/roadmap/phase8-mvp.md)に記録します。

### Phase 8 MVP 初回プレイと敗北復帰

1. repository rootから`& .\godot\export\HealerDuty.exe`で起動します。初回案内は閉じても「案内」から再表示できます。
2. WASDで移動し、fieldのactorをクリックするか`E`で敵を選びます。初期のスライム1体を選び、`F5`で戦闘、HP/MPを見ながらhotbarまたは`1`/`2`で回復します。`F6`は撤退です。
3. 戦闘後は`B`またはHUDのRestでcamp休憩します。勝利報酬でlevel/pointが得られたら「育成」dockから回復・防護・浄化・感知などのnodeを習得します。初期skillでも序盤を開始でき、報酬後の技能は通常CombatRequestで使用できます。
4. safe campの中央商店付近で薬・杖・護符等を購入し、必要なら素材を売却します。「所持品」から薬を使い、weapon/armor/accessoryを装備します。装備でcurrent HP/MPは回復しません。
5. partyを整えて狼/毒蜘蛛/術師へ挑戦し、公開telegraphから移動して範囲攻撃を避け、毒は`0`（浄化）などで解除します。感知の習得で味方の許可情報が増えます。guardianは北の守護者エリアで選択して`F5`、3phaseと召喚に対応しながら勝利を目指します。
6. 戦闘外のtick完了時に「保存」を使います。次回起動時に「読込」または明示的な「backup復元」で再開できます。現行save schemaはv4です。旧v1/v2/v3は読込時に[能力配分を移行](docs/design/phase2a-prerenewal-progression.md)します。
7. 下部「操作」tabからKOした味方の救援帰還を行えます。救援buttonは常に表示され、戦闘中・未解決cast・request処理中・KOなし等の利用不可理由も表示します。戦闘中にKOした場合は撤退完了後に使えます。帰還後はKO memberが1 HP/0 MPで復帰し、健在memberのHP/MPと敗北/撤退report、成長、装備、所持金、所持品は維持され、partyはRestになります。`H`で自律狩りを明示的に再開できます。Save/load後も進行を続け、終了はwindowを閉じます。

### Phase 8E カメラ・救援帰還

カメラの初期配置・load/new game・通常追従でtarget高さとworld offsetを共通にし、俯瞰basisを保ったまま位置を描画frameで補間します。救援帰還は既存core条件を保ち、利用可否と理由を同じcore判定経路から表示します。空間同期中/失敗中は帰還buttonをdisabledにして同期状態を示します。`verify-field.ps1`、`verify-hud.ps1`、`verify-camp-recovery.ps1`、`verify-save.ps1`、`verify-field-roster.ps1`、`verify-boss.ps1`とworkspace testsはPASSしました。Windows GUI目視、OS mouse、実機render FPSは`NOT_RUN`です。確定契約と自動受入結果は[Phase 8E設計契約](docs/design/phase8e-camera-camp-recovery.md)と[Phase 8ロードマップ](docs/roadmap/phase8-mvp.md)に記録しています。

### Phase 8F HUD基盤・ポーズメニュー

HUDを左上の自己情報、上中央の14slot skill、右側の仲間、中央field、下部中央の操作へ配置しています。旧常設対象詳細はなく、左上の「対象情報」で必要時に開きます。救援、結果、育成、skill tree、所持品/装備、shopは既存dockを下部操作tabまたはEscape menuから開きます。通常fieldでは練習/診断buttonを表示しません。skill icon・仲間status icon・頭上HP/MPは8Gで追加し、下部操作/メッセージ/戦闘ログtabは8Hで統合しました。8Iでは3D素材を扱います。

`Escape`でpause menuを開きます。再開、保存、読込、backup復元、新規開始、設定、操作説明、育成・skill、所持品・装備、shop、終了を選べます。保存先はpause menu内にのみ表示されます。load/backup/new game/終了は確認dialogを表示します。dialog・dock・settingsが開いているときのEscapeは上位画面へ戻り、pause menu最上位で再開します。従来の詠唱中断は`X`へ移しました。pause中はworld tick、物理移動、詠唱/CD/status/回復/respawnが停止し、load後の空間同期もtickを止めて完了します。失敗したときはpause menuからloadまたは新規開始で復旧できます。

設定は`user://HealerDuty/settings.cfg`へ保存します。windowed/fullscreen、FPS上限30/60/120/unlimited、camera追従速度、zoom感度、HP警告閾値5〜30%（初期10%）を変更できます。閾値は投影済み割合が設定値を下回るときに頭上HPを赤くし、ちょうど一致した値は緑で表示します。音量やkey remap、解像度選択は含みません。

自動受入は`& .\scripts\verify-pause.ps1`、`& .\scripts\verify-hud.ps1`、`& .\scripts\verify-save.ps1`と既存field/recovery/roster/boss/progression/GDExtension/balance verifier、および`cargo test --workspace`で実行できます。今回のworkspace testは260 passed / 0 failedでした。Windows GUI目視、OS mouse event、実描画FPS、実機window mode切替は`NOT_RUN`です。確定範囲と結果は[8F設計契約](docs/design/phase8f-hud-pause-menu.md)と[Phase 8ロードマップ](docs/roadmap/phase8-mvp.md)を参照してください。

### Phase 8G スキルアイコン・仲間表示

上部skill領域は自作SVGの異なる14 iconを使い、通常fieldでは習得済みskillだけを表示します。practice fixtureは全14枠を維持します。キー表示・`Q` alias・click/keyからのCombatRequest、content由来tooltip、MP/CD/GCD/cast/recovery状態を保ちます。アイコンは色とシルエットの両方で区別し、右側status iconにも共通registryを使います。

右側party rowにはname/role/level/選択/生存状態/status iconと既存の脅威情報tooltipを置きます。仲間の許可済みHP/MPはEntityId別の固定pixel頭上overlayへ表示します。HP/MPとstatusのNone/Basic/Precise境界、丸め割合を使うHP警告、KO・解除・期限切れ・tier低下・roster/load時のclearを維持します。頭上status iconは重複させず右側party rowへ集約し、敵は選択中だけ簡易情報を表示します。

`& .\scripts\verify-phase8g.ps1`は実main sceneを使い、skill icon/習得filter、tier別projection/clear、閾値、EntityId overlay、遮蔽・配置・paused追従、3 viewportを検査します。今回のheadless overlay診断は40 sampleで位置更新平均158 µs、遮蔽判定平均84 µs、physics遮蔽ray 2回でした。これはheadless計測であり、描画FPSの測定ではありません。Windows GUI目視、OS mouse event、実描画FPSは`NOT_RUN`です。契約と自動受入結果は[8G設計契約](docs/design/phase8g-skill-party-overlays.md)と[Phase 8ロードマップ](docs/roadmap/phase8-mvp.md)を参照してください。

### Phase 8H 下部tab式操作・通知・戦闘ログ

下部中央の同じ領域に「操作」「メッセージ」「戦闘ログ」を表示します。初期は操作tabで、折り畳み中もtabと未読表示を使えます。操作にはF5/F6、J/K/G/B、C/P/H、救援帰還と利用不可理由、結果、育成、pause、boss再挑戦を残します。Escape/Xと他の既存shortcutはtab選択に関係なく有効です。

通知と戦闘feedbackは別履歴です。通知はsystem種別の公開メッセージのみ、戦闘logは許可済み`consume_combat_feedback`のみを一度ずつ登録します。各150件を保持し、過去scroll、eviction、新着、最新復帰を扱います。成功load/newgame、training reset、感知tier低下時は古いfield履歴をclearし、失敗loadでは現在fieldの履歴を保ちます。戦闘reportはcoreの最新1戦分を維持します。

`& .\scripts\verify-phase8h.ps1`は実main sceneでtab/collapse/unread、合成GUI clickとworld選択の分離、通知重複/path除去、履歴上限とscroll、clear境界、操作route、救援理由、wheel/overlay配置、3 viewportを確認します。`verify-hud.ps1`と`verify-save.ps1`では既存log、privacy、操作、load復旧を維持して確認します。Windows GUI目視、OS mouse event、実描画FPSは`NOT_RUN`です。確定範囲とcloseoutは[8H設計契約](docs/design/phase8h-tabbed-command-log.md)と[Phase 8ロードマップ](docs/roadmap/phase8-mvp.md)を参照してください。

### Phase 8I-A ボクセル風キャラクター・モンスター

Healer、tank、melee、mage、training fixtureはローブ/鎧/帽子/髪/武器で見分けられる小さなprimitive meshの組合せです。森林のslime、wolf、spider、caster、guardianもappearance別の自作geometryを使います。生成元はGodot内蔵primitiveだけで、外部有料素材やBlender projectは含めません。`CharacterBody3D`、collision/Nav寸法、EntityId、選択/raycast、save/load actor再構築は維持します。

KO時はvisual全体が倒れて暗くなり、蘇生時にpose/materialが戻ります。combat flashはActor単位で色が分離し、pause中は演出時間を進めません。移動yawはvisual rootだけに適用し、頭上表示は`HeadAnchor`を基準にします。playerの主要combat feedbackは操作tab中も短い一時previewに出しますが、通知履歴へ複製せず投影済みcombat logへ一度だけ残します。

`& .\scripts\verify-phase8ia.ps1`は実main sceneで4職/敵種/fallback/fixture、部品/anchor/地面/材料分離、KO/flash/pause/yaw、feedback previewを検査します。`verify-field-roster.ps1`、`verify-save.ps1`、`verify-camp-recovery.ps1`はrespawn/staged load/救援後のモデルも確認します。8I-Bの環境と8I-Cの動き/演出/音も後続sectionのverifierで確認します。headlessは造形の見た目を証明しません。Windows GUI目視、OS mouse、実描画FPS、実画面capture、実聴は`NOT_RUN`です。確定範囲と検証結果は[8I-A設計契約](docs/design/phase8ia-voxel-actors.md)と[Phase 8ロードマップ](docs/roadmap/phase8-mvp.md)に記録します。

### Phase 8I-B 森林フィールド・環境・ライティング

64m四方の森林fieldは歩行面y=0、既存collision/Nav/LOS/戦闘配置とcameraを保ち、緑のvertex-color地面、土色の既存path、幹・段状樹冠、faceted岩、石積み・苔の遺跡、淡いcamp/guardian zone、暖色主光と寒色ambientで描画します。低草373個と小石174個は固定seedの2つの非衝突MultiMeshにまとめます。外部素材は使用していません。寸法・palette・配置率は文章参考画像から定めた暫定値です。

`& .\scripts\verify-phase8ib.ps1`は実main sceneの有限frameで18個の既存static body/nav sourceと寸法、ground/path/zone、tree/rock/ruin bounds、装飾の決定性と通路回避、light/rendererに加えてground/rock/stoneworkのtriangle windingとnormal方向を確認します。8JでGodotのclockwise front-faceに合う幾何式へ直し、cull mode共有による地面/石積みの両面化も修正しました。GUIで欠けて見えたとの判定ではありません。Windows GUI目視、実画面capture、OS mouse、実描画FPSは`NOT_RUN`です。headless環境計数は描画FPSを示しません。詳細は[8I-B契約](docs/design/phase8ib-forest-environment.md)と[8J契約](docs/design/phase8j-windows-playtest-package.md)を参照してください。

### Phase 8I-C モーション・戦闘エフェクト・効果音

partyとmonsterは水平velocityに合わせた控えめな歩行、待機時の小さな揺れ、appearance別の動きをします。KOを最優先し、actorの物理rootを変えず、alive同期を繰り返してもアニメーションposeを戻しません。詠唱/攻撃/被弾motion、heal/障壁/浄化/蘇生/statusの短い表示は既存の単一投影feedback経路を使います。

効果表示は再利用する最大10枠、効果音はコード生成した短いmono PCMを最大3 voiceで再生し、kind別の短い再要求抑制を行います。status分類・残量・stack・隠しamountから追加情報を表示/再生しません。効果音の初期音量は50%、pause menuの「設定」から0〜100%とmuteを変更できます。独立`user://HealerDuty/settings.cfg`へ保存し、既存設定fileはdefaultで読み込みます。game save v1は変更しません。

`& .\scripts\verify-phase8ic.ps1`はmain sceneで4職/敵appearance/明示training fixture、移動/idle/KO復帰、投影feedback、演出pool、pause/clear、SE設定・合成音源を検査します。`& .\scripts\verify-phase8ib.ps1`は環境meshの面向きも検査します。headlessで音源生成と再生要求は確認できますが、実際の描画や聴取は確認できません。Windows GUI、OS mouse、実描画FPS、実聴は`NOT_RUN`です。仮値と確定境界は[8I-C契約](docs/design/phase8ic-combat-motion-effects.md)を参照してください。

### Phase 8J 改善版Windows試遊候補

8Jの試遊候補は`D:\HealerDuty-MVP-8J-2026-12-06`と`D:\HealerDuty-MVP-8J-2026-12-06.zip`に保存した歴史的候補です。ZIPは48 files、41,855,824 bytes、SHA-256 `D3B6CF514ACC151D34493602DFB3AAD3C6A522143C60F7AC4B78F4D8720B9DE7`。export source commitは`530f006a97011a9b0c4cc058861a972132c38110`です。8K候補を別directory/ZIPへ作成し、8Jを変更していません。

この試遊候補は正式releaseではありません。既存save v1を使い、独立設定は`user://HealerDuty/settings.cfg`に保存します。通常の手動受入ではcamera左右/斜め/停止/方向転換時のぶれ、OS mouseによる選択、KO後の救援帰還、3 viewportのHUD/tooltip/tab/pause、model/ground/影/予兆、効果音、save/load/restartと体感遅延を確認してください。上限30/60/120/unlimitedを切替えて比較できます。8Jの修正内容・検証結果・NOT_RUN範囲は[Phase 8J契約とcloseout](docs/design/phase8j-windows-playtest-package.md)と[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)に記録しています。

### Phase 8K 試遊後のUI改善

8Kでは育成を中央85% modalへまとめ、スキル/感知の全nodeと前提線をcore投影に沿って表示します。取得可能nodeはクリックで習得し、既存の能力配分・所持品/装備・shop tabを維持します。通常playから開くとpauseし、Escape/閉じるで元のpause階層へ戻ります。

自己・仲間の頭上表示は透明背景の細いHP/MP barのみとし、名称は足元の固定pixelラベルへ移しました。上部skill panelと右party panelは内容数に応じて高さを抑え、14slot時のみ必要なら折り返します。自己情報、感知tier、EntityId選択、遮蔽、HUD reserved rect、通常入力の境界は既存投影を使います。

`& .\scripts\verify-phase8k.ps1`で1024x640/1280x720/1920x1080、初期5/途中11/全14 skill、skill graph、獲得、modal/pause、頭上投影と旧UI回帰を確認しました。レビュー後は頭上barをactorより上、nameを足元以下へ制限し、端/密集時に反対側へ移動しない検査を追加しています。renderer captureは[起動画面](D:/HealerDuty-MVP-8K-2026-12-07-Captures/startup-1280x720.png)、[skill tree modal](D:/HealerDuty-MVP-8K-2026-12-07-Captures/skill-tree-modal-1280x720.png)、[撮影用dense-party](D:/HealerDuty-MVP-8K-2026-12-07-Captures/party-dense-1280x720.png)を参照してください。dense-partyはcapture用の配置です。

### Phase 8L 試遊後の戦闘フィードバックUI改善

8Lでは頭上barをHeadAnchor画面投影の真上8pxへ固定し、actor/他bar/name/HUDとの重なりで移動や非表示にしないようにしました。behind、画面外、地形遮蔽、感知tier、選択敵の公開範囲は従来どおりです。pause menuの最上段に全幅の「ゲームに戻る」を置き、Escと同じresume経路へ接続しました。空間同期中はbuttonを無効化し、resume API側でも同期完了前の解除を拒否します。

combat feedback target IDと実適用HP差分から、回復/蘇生は緑の`+量`、damageは赤の`−量`で頭上に表示します。現在HP/最大HP/割合やoverhealの感知tier規則は従来どおりです。要求量やHP差分推定は使いません。20px太字のscreen-space表示は1秒で約36px上へ移動しながら消え、同額を含む各eventを個別に表示します。128枠を再利用し、枯渇時は既存表示を残して新規のみを記録付きで拒否します。pause/同期中は寿命が止まり、field reset、load、救援、知覚低下、対象退場では既存clear境界に従います。#196 hotfixはmain commit `615ed358f086cdda29df2d1d75b1a4a923beb644`へ統合し、Hotfix試遊候補を新規作成しました。旧8L package、通常save/settings、save v1、既存FX/SE/logは変更していません。

`& .\scripts\verify-phase8l.ps1`と8K/8G verifierで3 viewport、同位置/重複bar、選択/移動/zoom/遮蔽、pause click/Esc/subpage/sync、自己/仲間/敵の許可数値、DoT/HoT/蘇生、連続3件、0/overheal、pause時間、KO/despawn、pool上限を確認しました。8L packageのexport source commitは`e5ed349eef83a0633349359e206eafaf62e7a9af`です。Windows GUI、OS mouse、実描画FPS、実聴、配布版GUI save/load/restartは`NOT_RUN`です。設計・closeoutは[Phase 8L設計・closeout](docs/design/phase8l-combat-feedback-ui.md)と[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)を参照してください。

最新候補は`D:\HealerDuty-MVP-8K-2026-12-07`、起動先は`D:\HealerDuty-MVP-8K-2026-12-07\HealerDuty.exe`、ZIPは`D:\HealerDuty-MVP-8K-2026-12-07.zip`です。directoryは48 files / 117,453,556 bytes、ZIPは41,890,709 bytes、SHA-256 `3BC81310A262828D13CB1B55B85B0248A6EDC81090B63FFF7754EC300889AE05`。export source commitは`8e3f0153db831d348bf64dccfb8ce183fc4eede4`。EXE/PCK/GDExtension SHA-256は順に`4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668` / `9808B765D98A4DD514AA9FCF81636C85B7E187D97F0603479837718FEC325566` / `6B1C4A1A9368680B80A3BD70F89CF2D430986899CD227F3F6124A529A3BAE469`です。ZIP内47 checksum entriesは展開時に全一致し、隔離APPDATAの展開版headless起動もPASSしました。隔離先にはlogのみ作られ、save/settingsはありません。

操作説明/manifest/checksum/license noticesを同梱し、capturesは配布payload外に保持しています。Windows GUI、OS mouse、実描画FPS、配布版GUI save/load/restart、実聴は`NOT_RUN`です。通常renderer captureとheadless検査を対話受入と区別します。8K設計とcloseout evidenceは[設計](docs/design/phase8k-playtest-ui-refinement.md)と[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)に記録しています。

#### Phase 8L Windows試遊候補

候補は`D:\HealerDuty-MVP-8L-2026-12-08`、起動先は`D:\HealerDuty-MVP-8L-2026-12-08\HealerDuty.exe`、ZIPは`D:\HealerDuty-MVP-8L-2026-12-08.zip`です。48 files / 117,460,544 bytes、ZIP 41,897,497 bytes / SHA-256 `97671F25E8DB63117743D09FB32D595E3066F7FF8B4445B49855B833A9532E71`。export source SHAは`e5ed349eef83a0633349359e206eafaf62e7a9af`。EXE/PCK/GDExtension/VCRUNTIMEのhashとサイズは[Phase 8L設計・closeout](docs/design/phase8l-combat-feedback-ui.md)に記録しました。ZIP展開時に47 checksum entriesがすべて一致し、隔離APPDATAのheadless起動はexit 0でした。隔離領域にsave/settingsは作られていません。

通常renderer captureは[Dense bars](D:/HealerDuty-MVP-8L-2026-12-08-Captures/dense-bars-1280x720.png)、[pause menu](D:/HealerDuty-MVP-8L-2026-12-08-Captures/pause-menu-1280x720.png)、[combat-number verifier fixture](D:/HealerDuty-MVP-8L-2026-12-08-Captures/combat-numbers-verifier-fixture-1280x720.png)です。最後の画像は数値表示だけを既存verifier経路で配置したfixtureで、実戦画面ではありません。画像とcapture notesはpackage payload外です。8J/8K ZIP、通常user save/settingsは変更していません。GitHub release/tagは作成していません。

#### Phase 8L #196 combat-number hotfix 試遊候補

8L試遊の「攻撃/回復数値が出ない」報告を通常fieldで再現し、初期HP senseが未習得のとき既存feedback `amount`がtierで省かれることを原因として確認しました。専用`effective_hp_amount`を追加し、既存HP/MP/perception表示規則を保ちながら、通常fieldのdamage・heal・enemy damageを実core投影から検証しました。新candidateは`D:\HealerDuty-MVP-8L-Hotfix-2026-12-08`、起動先は`D:\HealerDuty-MVP-8L-Hotfix-2026-12-08\HealerDuty.exe`、ZIPは`D:\HealerDuty-MVP-8L-Hotfix-2026-12-08.zip`（48 files / 117,460,803 bytes、41,898,160 bytes、SHA-256 `C2E715D9A6C597EC1B858C8E79813083682A2685AC3712D17C2FBD2FAE1F7244`）です。使用したGDExtension SHA-256は`E900CA12E1358DDA75FDA76EEA917E6D6F069D63EA6B99FD1AEA77015AE407FF`で、hotfix Release buildのDLLと一致し旧8L DLLとは異なります。展開後checksum47件と隔離APPDATA headless smokeはPASS、save/settings作成なしです。

通常field実core eventの通常renderer captureは[味方damage](D:/HealerDuty-MVP-8L-Hotfix-2026-12-08-Captures/live-damage-untrained-1280x720.png)、[同対象damage+heal](D:/HealerDuty-MVP-8L-Hotfix-2026-12-08-Captures/live-damage-and-heal-untrained-1280x720.png)、[敵damage](D:/HealerDuty-MVP-8L-Hotfix-2026-12-08-Captures/live-enemy-damage-untrained-1280x720.png)です。対話GUI、OS mouse、実描画FPS、実聴、配布版GUI save/load/restartは`NOT_RUN`です。旧8L ZIP hashは`97671F25E8DB63117743D09FB32D595E3066F7FF8B4445B49855B833A9532E71`と一致し、旧版を変更していません。検証・設計詳細は[8L #196 hotfix記録](docs/design/phase8l-combat-feedback-ui.md)を参照してください。

8C/D balance scenarioの再実行は`cargo run -p healer-duty-cli -- --balance-scenario`または`& .\scripts\verify-balance.ps1`です。CLI seed/fixtureの再実行は決定性確認であり、独立した勝率測定ではありません。自動受入と人手受入の対応は[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)、短い確定契約は[Phase 8C/D contract](docs/design/phase8cd-mvp-balance-release.md)に記録しています。

#### Phase 8D local Windows package

MVP候補は`D:\HealerDuty-MVP-8CD-2026-12-05`と`D:\HealerDuty-MVP-8CD-2026-12-05.zip`です。ZIPは41,721,881 bytes、SHA-256 `63293FCAAF2DE36E7696E2FE81082A6D43F2F95696E3522F052B083A09EF66EA`。展開後は`HealerDuty.exe`、同梱の`HealerDuty.pck`、`healer_duty_gdextension.dll`、`vcruntime140.dll`を同じdirectoryに保って起動してください。EXEだけでは起動できません。`HOW_TO_PLAY.txt`、build SHA/checksum、HealerDuty/Godot/Rust dependencyのlicense noticeも含み、source/project filesやユーザーsave/logは含めていません。展開版のisolated-APPDATA headless起動はPASSしました。配布版自身のsave/load、Windows GUI/OS mouse/render FPSは`NOT_RUN`です。source main-sceneのsave/loadは`& .\scripts\verify-save.ps1`でPASSしています。チェック項目は以下のWindows GUI checklistを使います。

- **練習リセット**: 明示的training fixtureでHP/MP、状態、脅威、cast、AI、report、actor位置とpath状態を初期化し、再戦可能にします。通常森林fieldの敵はKO表示、despawn、game tick後の新EntityId respawnで進みます。
- **CLI `--combat-report`**: 複数enemyを使ったKO→蘇生→撤退fixtureを実行し、終了後reportを表示します。詳細は進行中に出しません。
- **CLI `--autonomous-combat`**: 同じcore AI/request/tickで無支援Defeatと回復・Protection・Barrier・Regen支援Victory、healerへの敵視移動/Tank再確保、扇形予兆とNPC回避/プレイヤー被弾、Camp/Mobile/Wait/Rest/Retreat fixture、7軸profileの行動比較と再現性を実行します。CLI簡易移動は0.22m/tick、LOS clearです。
- **CLI `--field-scenario`**: 初期8体/4種、2体参加sessionと未参加敵保持、休憩後の別敵session、KO→despawn→新ID respawnを同じcore経路で確認します。
- **CLI `--hunting-scenario`**: 自律狩りで異なる敵と2回戦い、間の休憩、各report、通常player Barrier支援を確認します。fixture内のtank初期damageは回復ループ検証用です。
- **CLI `--boss-scenario`**: forest guardianを同条件で2回ずつ実行し、phase/毒/浄化/増援/円形と扇形/回避/盾/回復/MP/threat/reportを比較します。手動支援ON fixtureは通常skill requestだけを送信し、勝利用のHP直書きやkill操作を行いません。初回の実測は支援OFFが473 tickでDefeat、支援ONが1065 tickでVictoryでした。
- **CLI `--progression-scenario`**: 既存10 modeを保ったまま通常森林field 8体の報酬でBarrierとHP感知を習得し、Barrierを次戦で使用、safe-campで杖/薬/護符を購入、薬の戦闘使用、感知の装備補助と解除、INT配分、magic bolt 20→23、同条件drop再現、boss本体/召喚報酬境界を検証します。
- **CLI `--save-scenario`**: 通常報酬→成長/技能/装備/薬→保存→別Simulation/新process読込→次戦・新報酬/IDを実行し、過去reportの報酬再付与がないことを確認します。
- **CLI `--balance-scenario`**: 通常fresh stateから4種各単独/複数敵を支援なし/初期支援で比較し、通常報酬で育成・装備後の自然respawn毒蜘蛛soloも比較してからguardianへ進みます。seed/replay、結果と集計境界は[Phase 8ロードマップ](docs/roadmap/phase8-mvp.md)に記録します。
- フィールド・戦闘の受入確認: & .\scripts\verify-field.ps1、HUD/選択/hotbar/privacy/resizeの受入確認: & .\scripts\verify-hud.ps1（どちらも実main sceneをGodot headlessで有限physics frame実行）
- Phase 4-E3-A Teleportの受入確認: & .\scripts\verify-teleport.ps1（実main sceneでrank別option、NavMesh/physics placement、SP、同map body同期、no_teleport拒否を検証）
- Phase 4-E3-B AL_WARP/memo/portalの受入確認: `& .\scripts\verify-progression.ps1`（通常報酬からskill treeの前提を習得し、shopからBlue Gemstoneを購入してforest memo登録→rank2 portal設置→waiting/active→player transfer/body同期まで実main sceneで検証。rank/source flag/capacity/saveはcore workspace testsで検証）
- AL_PNEUMA ground placement/target cancellation/range・footprint projection/overlap rejectionの受入確認: & .\scripts\verify-ground-units.ps1（実main sceneをGodot headlessで有限physics frame実行。GUI/OS mouseの人手確認とは分ける）
- Phase 6 field roster/spawn/respawnと自律狩りの受入確認: & .\scripts\verify-field-roster.ps1（実main sceneで複数body、raycast選択、同じEntityIdのtarget ring/skill/telegraph/feedback/report、未参加敵、KO/despawn/respawn、Camp passive pull、H停止/再開、Retreatを有限frame検証）
- Phase 6 guardian bossの受入確認: & .\scripts\verify-boss.ps1（実main sceneで明示交戦、phase/毒浄化/増援/circle mesh、勝利report freeze、撤退cleanup、40tick退役後の再戦を有限frame検証）
- Phase 7成長/報酬/skill tree/inventory/equipment/shopの受入確認: & .\scripts\verify-progression.ps1（実main sceneで通常field報酬、locked拒否→技能習得→通常skill使用、5軸感知tier、装備補助/解除、薬使用、safe-camp購入、INT配分、report/休憩/複数sessionを有限physics frameで検証）
- Phase 7 save/loadの受入確認: & .\scripts\verify-save.ps1（実main sceneで通常field保存、直前backup、破損primary時の非破壊拒否/backup復元、party/monster body・ID・HUD再構築、停止中tick維持、復元後の通常戦闘を検証）
- Phase 8C/D balance/救援帰還の受入確認: & .\scripts\verify-balance.ps1（通常progression、4種のsolo/pair比較、実報酬によるguardian勝利、決定的replay、敗北後Rest/Search再開をCLIで検証）。& .\scripts\verify-save.ps1はactive combat中の直接load/backup/new-game拒否とbackup snapshot単一readも確認します。
- Phase 8H下部操作/メッセージ/戦闘ログtabの切替・折畳み・履歴/scroll・新着・3 viewport確認: & .\scripts\verify-phase8h.ps1（実main sceneを有限frame実行）
- Phase 8I-A role/appearance model、visual pause/KO、head/equipment anchor、feedback preview確認: & .\scripts\verify-phase8ia.ps1
- Phase 8I-B forest environment, fixed decoration layout, collision/Nav preservation, lighting and zones: & .\scripts\verify-phase8ib.ps1
- Phase 8I-C appearance motion, projected combat effects, bounded synthesized SFX and settings: & .\scripts\verify-phase8ic.ps1
- Phase 8E通常fieldのKO→撤退→救援帰還UI・camera snap確認: & .\scripts\verify-camp-recovery.ps1。& .\scripts\verify-field.ps1は初期camera offset、固定basis、追従、zoom、snapを、& .\scripts\verify-hud.ps1はKOなし/active combat時の常時表示・拒否理由と既存raycast選択を確認します。
- Phase 8A/Bの性能・初回案内・操作導線・save failure recoveryのheadless受入は`& .\scripts\verify-boss.ps1`、`& .\scripts\verify-hud.ps1`、`& .\scripts\verify-save.ps1`を使います。測定は手動physics callback、core tick、HUD projection、Nav/LOS/query、save/load stageを区別し、Windowsの描画FPSやGUI目視とは扱いません。
- Windows GUI手動チェックでは、guardianの選択/F5、phase表示、円形/扇形予兆、partyの防護/回復/毒浄化/範囲回避、終了report、F6撤退と再挑戦buttonも確認してください。実施記録がない場合は`NOT_RUN`のままです。

Phase 4の暫定値はTank 180 HP/100 MP、Melee 110 HP、Mage 120 HP/100 MP、訓練敵750 HP/100 MPです。tank_strikeは4 damage/20tick、melee_strikeとmagic_boltは20 damage、enemy_strikeは35 damage/30tickです。訓練敵のenemy_sweepは前方扇形（range 5m、半角40度）、24 damage、20tick cast/予兆、10 MP、80tick cooldownです。Mageは6〜8〜10mの距離帯を使います。役割位置/AI許容距離0.55m、休憩回復は1秒あたり最大HPの3%・最大MPの5%です。個性profileはmastery、reaction speed、aggression、caution、coordination、resource management、threat managementを0〜100で指定し、既定値と判断への反映は[4E/F設計契約](docs/design/phase4ef-npc-personality-integration.md)に記録しています。値はfixtureでの実用性を確認するための暫定設定で、最終バランスではありません。Phase 4のGodot GUI目視は`NOT_RUN`です。自動受入と結果はPhase4ロードマップに記録します。

#### Phase 8M Windows試遊候補

8MのWindows x64試遊候補は D:\HealerDuty-MVP-8M-2026-12-08、起動先は D:\HealerDuty-MVP-8M-2026-12-08\HealerDuty.exe、ZIPは D:\HealerDuty-MVP-8M-2026-12-08.zip です。export元はmain source SHA 9ef8590e678ae01c894747e8ca0b489183347266。directoryは48 files / 117,465,270 bytes、ZIPは41,901,303 bytes、SHA-256 B62F02E8D78994D399EAC67C863B27CF28CA63E6B059087707EBAAF65B6F82D6です。EXE/PCK/GDExtension/VCRUNTIMEのサイズとhash、BUILD_INFO、MANIFEST、checksumはPhase 8M設計・closeoutへ記録しました。

プレイヤー速度6.0m/s、非戦闘中の仲間7.0m/s、戦闘中の仲間5.5m/sです。通常追従の経路目標は約83msごとに更新し、新しい明示指示や移動先は次のphysics更新で反映します。同じ指示の連続送信で毎frame再計算しません。camera追従速度の新規設定値は10ですが、既存保存値5は保持します。必要に応じてpause menuの設定から10へ変更できます。8L combat-number hotfixも含み、初期状態から実際に適用された回復量は緑、damageは赤で約1秒表示します。

ZIP展開後の47 checksum entriesはすべて一致し、展開EXEの隔離APPDATA headless smokeはexit 0でした。隔離領域にsave/settingsはありません。旧8J/K/Lおよび8L-hotfix package ZIPは変更せず、指定SHAと一致しています。Windows GUI/OS mouse・keyboard/実描画FPS・frametime/実聴/配布版GUI save-load-restartはNOT_RUNです。candidateは正式releaseではなく、GitHub release/tagは作成していません。

### Phase 8N-A 型付きルーチン契約

8N-AはRust coreに`RoutineProvider`とBehavior/Growth/Partyの型付きcontext・decisionを追加し、既存Rust NPC判断を`BuiltinRoutineProvider`へ接続します。既存tick APIは引き続きbuiltinを使い、provider注入APIから同じcore処理へ外部providerを差し替えられます。観測はactor視点の投影と候補に限り、combat request/移動candidateはcoreが通常規則で検証します。Growthは既存配分/習得要求の検証だけを行うadvisory APIで、実際の配分や自動化は行いません。8N-Aでは合法候補の選択だけをprovider化しました。8N-Fで自律狩りの休憩/再索敵/候補選択方針をLuaへ接続し、core FSM・命令・KO停止・session・報酬・実回復は引き続きcoreが正本です。

8N-Aは限定review修正後にmainへ統合済みです。actor視点の公開DTO、builtin provider接続、通常core命令/skill/loadout/candidate検証、明示Attack target束縛を実装し、通常save/schema/settingsと8M移動契約を維持しました。A時点の証跡はworkspace 293 tests、CLI既存12 mode、Godot 19 verifier、VS 2022 x64 Release GDExtension、format/check/clippy PASSです。builtinの同条件比較とboss headless p50/p95/p99/maxは[8N設計記録](docs/design/phase8n-routine-platform.md)と[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)に記録しています。headless callbackは実描画FPSではありません。

### Phase 8N-B Lua runtime・manager

`healer-duty-routines`はmlua 0.12.3のvendored Lua 5.4を使うRust crateです。coreにLua/FS/Godot依存はなく、CLIの`--routines-validate <root>`とGDExtensionの`HealerRoutineManager`が外部rootを明示管理します。manifest/source/moduleはUTF-8相対pathだけを読み、root外/絶対/親参照/ADS/symlink/reparseを拒否します。source revisionとactive revisionを分け、compile/validateに失敗したreloadはactive版を維持します。

Luaにはactor視点のA公開DTO、host束縛decision、同一tickのcore候補IDだけが渡ります。behavior/growth/partyは既存core APIへ返し、未割当routineはRust builtin、growthはadvisory、partyは既存FSM内の候補選択/Waitまでです。8N-Bの時点では通常field AIへ接続せず、CLI/GDExtension managerを明示利用する設計でした。memory/命令/配列/状態/戻り値を制限し、OS/filesystem/process/clock/random/任意module実行やglobal/closureの暗黙状態は提供しません。具体的manifest/API/制限は[8N設計記録](docs/design/phase8n-routine-platform.md)を参照してください。

`cargo run --release -p healer-duty-cli -- --routines-validate <routine-root>`はsource/manifest/module/entrypointを検証します。実際のLua behavior/party/growthをRoutineProviderに割り当てるRust fixtureは通常core tick/evaluate経路を使い、感知境界、request権限、provider失敗fallback、instance state、命令/heap/C library上限を検査しました。8N-Bは`e1d5bd9f84f381eb5c8f808cb76b84b452ce7ac3`でmainへ統合済みです。Cの通常main scene接続は次節を参照してください。個体ファイル/save migration、player自動化、NPC自動育成、package/exportは引き続き対象外です。

8N-Bの自動受入はworkspace 323 tests、既存CLI 12 mode、Godot 19 verifierがPASS。`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、VS 2022 x64 Release GDExtension build/copyもPASSです。sandboxのstring methodはglobal `string`と同じallowlistを使い、`pairs`は混在scalar keyを安定順で返します。命令hookは100命令単位で確認するため上限超過は最大100命令、超過callのstate/decisionはcommitしません。Lua出力がdecode/size検証を通った後のcore合法拒否ではstateをcommitし、runtime異常とは区別します。通常field/bossの120 core tick×3 run比較ではLua callback p95が全runで1ms未満でした。一部boss p99は1msを超え、各runのp50/p95/p99/max、call/instruction countと候補数を[Phase 8N roadmap](docs/roadmap/phase8-mvp.md)へ記録しています。これらはheadless Rust callback値で、Godot描画FPSではありません。Rust exact 1.94 build、GUI/OS mouse/render FPS、8N-B exportは`NOT_RUN`または対象外です。

### Phase 8N-C 種族別monster routine

通常fieldではproject隣の`routines`、Windows exportでは実行ファイル隣の`routines`を起動時に検証します。配置例は`routines/manifest.toml`、`routines/common/monster_combat.lua`、`routines/monsters/<definition_id>/behavior.lua`です。現行5 routeは`slime`、`forest_wolf`、`poison_spider`、`forest_caster`、`forest_guardian`です。開発中は許可root内のLuaを編集し、GDExtensionの`reload_monster_routines()`管理APIで明示reloadできます。無効/欠損rootやreload失敗時はbuiltinで続行し、active revisionを保ちます。練習fixtureとplayer/party/growthはbuiltinです。

8N-CではGDExtensionが通常field tickへRoutineManagerを接続し、CLIと同じtyped provider経路を使います。各species sourceは共有しますが、VM/stateは`EntityId`単位です。Despawn/rechallenge時にinstanceを解放し、boss phase切替では現在のcore loadout DTOを使います。Rust coreがskill/CombatRequest/LOS/range/session/telegraph/summon/rewardを検証・実行します。ファイル編集から再読込、headless scenario、通常main scene検証は次を使います。

```powershell
cargo run -p healer-duty-cli -- --routines-validate .\routines
cargo run -p healer-duty-cli -- --monster-routines-scenario .\routines
.\scripts\verify-phase8nc-routines.ps1
```

`--monster-routines-scenario`はfield 4種とguardianをbuiltin/Lua各3回で比較します。`verify-phase8nc-routines.ps1`は隔離APPDATAで通常main sceneを起動し、離れたpartyから実Nav/LOS adapterが返す到達可能候補、Lua由来approach destination、EntityId-local instance、実skill castとfailure/diagnosticなしを確認します。math allowlistにない`math.huge`を使用していた移動候補の比較は、nil-safeな初回候補選択に修正済みです。Cのworkspace/CLI/GDExtension回帰は[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)に記録します。修正後Release CLIのheadless core callback p95/p99/max、Godot verifier実測、限界は[8N設計記録](docs/design/phase8n-routine-platform.md)と[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)を参照してください。これはGodot physics callbackや実renderer FPSを示しません。physics callback分布3run、GUI/OS操作、実描画FPSは`NOT_RUN`です。

### Phase 8N-D NPC個体別routine

coreの永続`CharacterId`と`campaign_id`で`routines/npcs/<campaign_id>/<character_id>/`へTank/Melee/Mageの`SOUL.md`、`MEMORY.md`、`profile.toml`、`behavior.lua`、`growth.lua`を初回のみ作成します。Markdownは人が編集する人格/記録資料で、実行時に解釈しません。既存ファイルは上書きせず、初回に有効な個体routineがない場合だけ不正なbehaviorをbuiltin AIへ戻します。同一identityのactive behaviorをreloadできない場合は、旧Lua/revision/stateを維持して診断にsource/active revisionを記録します。growth資料のcompile失敗はbehavior fallbackにしません。`growth.lua`は8N-Gまで実行しません。`profile.toml`の既存7軸overrideは未実装で、core profile ID照合のみです。ルーチンrootはrepo隣の`routines`（または`HEALER_DUTY_ROUTINES_DIR`で指定）です。実行時の個体フォルダは`.gitignore`対象です。

このPhase 8N-D closeout当時のsave schemaはv2でCampaignIdを保持し、v1も読み込めました。現行schema v4と旧saveの移行は[Phase 2-A契約](docs/design/phase2a-prerenewal-progression.md)を参照してください。通常fieldのLua NPCは既存Rust core tickに接続し、CombatRequest/skill/候補の正当性はcoreが維持します。player操作、party運用FSM、自動育成は変更しません。

```powershell
.\scripts\verify-phase8nd-routines.ps1
.\scripts\verify-phase8nc-routines.ps1
.\scripts\verify-camp-recovery.ps1
```

8N-Dの通常main-scene verifierは個体別routeと実skill、v1 repeated read/v2 save、invalid-load維持、同期失敗時の凍結/new-game復旧を確認します。camp-recovery verifierは救援後の個体VM/metrics/diagnostic clearも確認します。8N-D受入はworkspace 341 tests、CLI 14 entry path、Godot verifier 21/21、x64 Release GDExtension buildでPASS。3-run headless callback測定と未実施のGUI/FPSは[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)および[8N設計記録](docs/design/phase8n-routine-platform.md)に記録します。

### Phase 8N-E player行動slot

Esc pause menuの「ルーチン」ページで行動slotを選び、行動autoと自動移動を個別にON/OFFできます。標準slotは回復優先、攻撃支援、MP温存、ボス向け支援です。選択slotだけがsettings.cfgへ保存され、起動・load・new game・救援後はauto OFFから始まります。

Lua行動は既存player skill/target規則に従います。未習得skillや別actor操作は使えず、手動skill/item/cancelは同tickのauto行動より優先します。手動WASD/明示移動は自動followを止め、10tickの抑止後に再開します。自動移動は初期OFFで、選択中の有効な戦闘対象に既存NavigationAgentで追従します。手動操作、スキルツリー、既存の戦闘ルールは維持します。

```powershell
.\scripts\verify-phase8ne-player-routines.ps1
```

このverifierは通常fieldで実Luaの攻撃/回復要求、pause内のslot操作、入力優先、詠唱とX cancel、Nav follow、load/new-game後のauto OFFを確認します。通常guardian戦闘のOFF/ON各3回headless比較も記録し、Godot GUI/OS keyboard・mouse/実描画FPSとは区別します。自動受入結果と性能値は[8N設計記録](docs/design/phase8n-routine-platform.md)および[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)にあります。GUI/OS入力と実FPSは`NOT_RUN`です。8N-Eは`7b9d209044d0e36b3b934bf4f2f5ccc0f3385d57`でmainへ統合済みです。

### Phase 8N-F party自律狩りルーチン

H自律狩りは従来どおり初期OFFです。CampとMoveWithPlayerは外部rootの`routines/party/`にあるLua routeを使い分けます。既定方針は既存の狩り範囲、候補順位、Tank profile由来の休憩閾値を維持します。H OFF、明示Wait/Rest/Retreat、戦闘不能の味方、戦闘session/自然aggro/報酬/実際の休憩回復はcoreが管理し、Luaは許可された候補選択と休憩・再索敵方針だけを返します。player行動slotは独立しており、通常の手動操作優先も変わりません。

```powershell
cargo run --release -p healer-duty-cli -- --party-routines-scenario .\routines
.\scripts\verify-phase8nf-party-routines.ps1
```

CLI scenarioはparty policyのみをBuiltin/Luaで比較し、他domainをBuiltinに揃えます。通常main-scene verifierは隔離APPDATAとコピーrootでCamp/Mobile route、変更したpolicyのreload、H OFF/Wait停止、通常fieldのLua pull、Victory→Recover→次のLua選択を確認します。後半の再現可能なfixtureでは非対象の敵だけを離し、隔離したCamp Luaで勝利時Restを選んでcoreの回復・再索敵を通します。通常の敵配置や既定ゲームバランスは変更しません。

Release CLIの同一snapshot 120 tick×3回は、party Lua/Builtinともparty call 1、query row 1、合法候補1、LOS/Nav candidate 7,880 positionsで一致し、core/CLI adapter全区間に50ms超tickはありませんでした。workspace 358 tests、CLI 15/15 entry paths、Godot 23/23 verifiers、VS 2022 x64 Release GDExtension build/copyもPASSです。headless callback値でGodot physics/render FPSを示しません。8N-Eの短いguardian比較にはstate/候補数の差をLua費用だけへ帰属できないtailがあり、8N-Hでは長い同一入力比較でcore・LOS/Nav・adapter・Lua区間を分け、実renderer測定が可能なら別途記録します。full regressionでは既存8N-D verifier終了時にObjectDB 4件warning/exit 0、F verifierではwarningなしでした。これは実game leakの証明ではなく、Hで再現性を確認します。GUI/OS keyboard・mouse/実FPS/exact Rust 1.94は`NOT_RUN`です。詳しい測定・回帰は[8N設計記録](docs/design/phase8n-routine-platform.md)と[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)を参照してください。8N-Fは`176bf2b039b6419b0bae5056f2b2e05d8cf03aec`でmainへ統合済みです。


### Phase 8N-G 育成ルーチン

NPCは通常fieldで初回Baseレベルアップ後に、TankはVIT/INT、MeleeはSTR/VIT、MageはINT/VITの優先順位で能力を1段階ずつ自動配分します。優先候補の費用が足りない場合は次の候補を確認し、配分できる候補がなければ残高を温存します。NPC用skill treeは未定義のためskill pointは温存します。AGI/DEX/LUKは配分できますが、現状は戦闘式への効果がありません。

playerは行動slotと独立した育成slotを選び、stat autoとskill autoを別々に開始できます。初期は両方OFFです。pause menuの「ルーチン」でslot/autoを操作し、Escで再開した後の通常fieldの非戦闘時に適用します。既存の育成画面で手動配分/習得したpassはその回の自動適用を抑止します。load/new game/救援後はauto OFFです。

標準slotはバランス、回復優先、耐久、攻撃魔法です。選択slot IDだけを`user://settings.cfg`へ保存し、auto状態やLua stateは通常saveへ保存しません。未使用pointがない、条件不足、wait、routineエラー時は不正な状態変更をせず、同じ条件で無限再試行しません。スキル習得条件、stat上限、非戦闘/生存はcoreが再検証します。

```powershell
.\scripts\verify-phase8ng-growth-routines.ps1
```

このmain-scene verifierは通常fieldの勝利報酬、NPC/playerの自動配分、手動優先、slot独立、3 viewportのpause UI、save/load/new game後のauto OFFを隔離APPDATAで確認します。GUI/OS input/実FPSは自動受入と区別し、未実施なら`NOT_RUN`です。8N-Gの設計/API・Rust/Godot検証結果は[8N設計](docs/design/phase8n-routine-platform.md)と[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)を参照してください。

8N-GはChatGPT review承認後、`c28bf76d72830b2193a10adc6bdb522a5d5f41fb`でmainへ統合済みです。workspace 364 Rust tests、CLI 15経路、Godot 24 verifier、Release CLI/GDExtension buildをPASSしました。growth schedulerは同じ入力/revisionでの再試行抑制と1 tick最大8要求を検査しています。既存8N-C verifierは4 growth routineを含む15 routeを確認します。Windows GUI/OS keyboard・mouse/実描画FPSとRust 1.94 exact toolchainは`NOT_RUN`です。

### Phase 8N-H 統合管理・受入・Windows試遊候補

Esc内の「ルーチン」pageから外部root/source/active revision、behavior/growth/party route、instance/call/quarantine/instruction/memory/runtime診断を確認し、明示reloadできます。正常reloadはpause中に適用し、session/cast/report/save進行をresetしません。invalid candidateでは前の正常版を維持します。選択slotの削除時だけ該当autoを停止し、slotが戻っても自動再開しません。player行動/自動移動/成長は起動時OFFのまま、手動優先です。

NPC個体`profile.toml`で既存7人格軸を0〜100の範囲でoverrideできます。省略軸は既存content値を保ち、NPC ID/role/HP/XP/statを変えません。`SOUL.md`/`MEMORY.md`は静的資料でruntime解釈しません。現在の標準growth slotは既存skill-tree node `starter_meditation`を使います。

8N-Hの隔離自動受入はworkspace **366 Rust tests**、CLI **15/15**、Godot **25/25** verifier、`fmt/check/clippy -D warnings`、VS2022 x64 Release CLI/GDExtension build/copyでPASS。通常field/Wolfとguardianを同一snapshotからbuiltin/Lua player OFF/ONで各3run、200 core tickずつ比較しました。headless tick p95中央値はfield 22.04〜24.23ms、guardian 17.02〜20.63ms。50ms超の少数tickは残り、単一原因が特定できないため広域最適化はしていません。区間、cast/移動差、ObjectDB警告の扱いは[8N設計記録](docs/design/phase8n-routine-platform.md)と[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)を参照してください。これらのheadless値は描画FPSではありません。

Windows候補は`D:\HealerDuty-MVP-8N-2026-12-10`（162 files、119,917,228 bytes）と同名ZIP（42,913,054 bytes、SHA-256 `9FAB3D0C18EF50B26190E44FAE9C1A4DEB9DE6A0779F4EB1EEF4AE00CB453A08`）です。export sourceは`f70f3057f6bb3fe7423de69cdb36190b0de40acb`。EXE/PCK/Release DLLのSHA-256は順に`4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668` / `88A9650CB80CF675AEF4569246D83BF5E9B7F6D4461E7CDF78E41F89D2A4F11F` / `89B083F48B132EF4021F33BF6EA4D8A1CA05568A537BCB27ACEA02FDE9796D5F`です。`routines/`は34 standard filesを同梱し、実ユーザー`npcs/`、save/settings/log/cacheはpayloadから除外します。ZIP展開後161 checksum entriesすべて一致し、isolated EXE startupとpackage routine payloadによる通常main-scene route検査を確認しました。初回個体資料の生成は展開copyの隔離rootで別途検証し、初期payloadには含みません。配布内容、source/runtime確認の区別、旧ZIP hashは[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)と[8N設計記録](docs/design/phase8n-routine-platform.md)にあります。Windows GUI/OS input/実renderer FPS/実聴/package GUI save-load-restartは`NOT_RUN`です。正式release/tagは作成しません。
