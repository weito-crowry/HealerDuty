# Phase 7E/F セーブ・ロードと成長統合契約

## 目的と範囲

現在の通常fieldの進行をWindows local single-playerで保存し、同じcore状態から再開して、育成・所持品・継続戦闘の循環を自動受入する。正本はpure Rust `healer-duty-core`、Godotは保存操作・表示とbody/space adapter再構築を担う。7E/Fの実装とcloseoutを対象にし、Phase 8の実機性能・GUI人手受入、Phase 9の複数party/NPC社会、Phase 10の動的経済は含めない。

## 方式

- **採用: version付きJSON snapshot。** core既存のSerde JSONを使い、1slotの全状態を見て検査できる。別DB依存とschema frameworkは増やさない。
- **SQLite: 将来候補。** 検索・履歴・複数slotの要件が生じた場合に再評価する。現在の単一snapshot更新には不要。
- **保存単位: Simulation全体の明示snapshot。** CharacterProgressionだけを個別保存する方式ではfield lifecycle・期限・採番を欠落させるため採らない。

## 7E 確定契約

- formatに`schema_version=1`、`content_version`、`map_id`、`saved_tick`を含める。v1以前の実データはないためmigrationを捏造しない。未来/不明version、互換性のないcontent、破損・欠損・重複ID・未知content参照はtyped errorで拒否し、primaryを新規データで置き換えない。
- snapshotはcore tick完了境界で作り、Godot body位置をcoreへ同期してから保存する。初期対応は非戦闘のみ。active combat、未解決cast、未処理requestがある保存・ロードは理由を表示して拒否し、暗黙の破棄や部分保存をしない。practice状態は保存対象外で、復元時にpractice権限を作らない。
- 保存対象はplayer/味方4人の永続`CharacterId`とruntime `EntityId`対応、identity/class/role/party、progression・技能・感知習得・wallet/stack/equipment instance/slot、現在HP/MP/KO/位置、world tickとEntityId採番、field regionのroster/instance/HP/MP/home/patrol/return/initial queue/respawn/corpse/monster cycle、boss再戦・phase/summon状態、party order/camp/hunting状態と次判断、status source/target/stack/期限/pulse/shield、cooldown/GCD/recovery/item cooldown、必要なNPC/threat runtime、reward session/item instance/drop採番と確定済み報酬、最新終了reportとする。
- `CharacterId`はruntime handleから独立し、一意・単調採番・非再利用とする。開始4人にも固定IDを割り当て、将来のNPC recruitmentが同じ正本へ登録できる形にする。ロード後の参照は保存された対応表から再構築する。
- 派生stat/最大資源/装備bonus/感知tierは保存raw overrideを信用せずcontent・progression・learned node・equipmentから再計算する。XP/level/未使用point、class/role/skill/item参照、stack/wallet/instance所有と一意性、HP/MP/KO、有限位置、status期限、field cap/region、actor参照、採番順、reward finalized状態を候補全体で検証する。
- tick accumulator、adapter位置候補/LOS、feedback/event cache等は保存しない。loadは全JSONをdecode→validate→独立した新Simulationを構築してからreplaceし、失敗時は現world・scene・inventoryを変えない。load後にHP/MP回復、敵再生成、報酬付与、tick進行を起こさない。
- `user://HealerDuty/save.json`をprimary、同じdirectoryの直前backupを使う。JSONのwrite/flush/syncとreadback validation後にWindowsのreplace semanticsでprimaryを原子的に更新する。既存primaryを先に削除しない。壊れたprimaryを正常扱いせず、backup復元は明示操作とする。I/Oエラーは日本語のtyped user errorで表示する。
- 起動中の通常fieldにはSave/Load/New Game操作を置き、既存saveを勝手に新規状態で上書きしない。load後はIDでbody/NavigationAgent/roster/HUD/選択表示を再構築し、space adapterが位置同期・fresh queryを返すまでtick/aggroを進めない。停止中の時間は進めない。

## 7F 自動受入

- 通常戦闘→報酬→Base/Job level→stat配分→Barrier等の技能/感知解放→素材売却・装備購入・薬→再戦→save→新Simulation/processへのload→継続戦闘→次の新報酬と採番を検証する。save/loadで報酬を再付与しない。
- 初期4人、通常4種/8体/cap12/respawn/corpse、guardian lifecycle、status/CD/tick、party order/hunting、report、starter 5技能/Job cap 20、装備感知解除、practice無報酬と権限分離を維持する。仮成長曲線・報酬・価格・敵強度は既存契約を保った実戦scenarioで確認し、必要なら最小content調整と理由を記録する。
- core roundtrip/replay・不正/破損/unsupported version/content/active-state拒否・失敗時nonmutation・Windows atomic write/backup復元をtempdirで検証する。CLI save scenarioと新process smoke、実main scene save verifier、既存243件/CLI 10 mode/Godot verifier、release build・Windows export/smokeを維持する。
- 1024x640/1280x720/1920x1080、Save/Load/New Game操作とload後表示を自動検査する。GUI目視/OS mouseは未実施なら`NOT_RUN`。`294.623ms`を含む7A/Bの5run性能記録・未達、P0 50ms超過、Camp leash、クリック移動を維持し、今回追加最適化しない。
