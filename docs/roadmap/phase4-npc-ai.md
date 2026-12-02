# Phase 4 — NPC自律戦闘

## 目的と段階

Phase 4は、プレイヤーヒーラーが操作で参加できる4人PTの最小戦闘ループを作る。戦闘状態と行動決定は`healer-duty-core`、Godotは物理移動・LOS・表示を担当する。数値は暫定値として調整する。

| 段階 | 内容 | 状態 |
| --- | --- | --- |
| 4A | 決定的な共通判断、AI入力/観測境界、状態・候補行動・移動意図 | 実装・自動受入済み |
| 4B | tank/melee/mage/enemyの自律行動とプレイヤーヒーラー参加ループ | 実装・自動受入済み |
| 4C | 戦闘位置取り、AoE危険回避 | 将来 |
| 4D | 指示、狩り行動 | 将来 |
| 4E | 個性、熟練度 | 将来 |
| 4F | 総合プレイテスト | 将来 |

## 4A/B確定範囲

- 純Rust AIをcore内に置く。入力はactor別`PerceptionView`、自己`CombatStatus`、公開された陣営/生存/位置、同じsessionの参加者、敵自身が選択した`threat_target`に限定し、内部HP/MP/threat値やSimulation診断表をAIへ渡さない。
- 決定的なutility/優先度で候補行動を選び、同点順と簡潔な理由を返す。AIは`CombatRequest`と追従/接近/停止の意図だけを返し、HP・MP・状態を直接変更しない。スキル可否は通常のcore request解決が判定する。
- roleと使用skill ID、希望距離は既存共通skill定義を参照する型付きJSONで検証する。既存content値と既存CLI/Godot操作を維持する。
- 明示的な戦闘開始で一体の通常敵とのsessionを開始する。tankは索敵・接近・挑発・近接攻撃・防御、meleeはtankの対象へ協調、mageは射程/LOS・MPを見て攻撃/瞑想、enemyはcoreのthreat targetへ接近・攻撃する。プレイヤーは手動の回復・補助で参加する。
- AI判断は暫定5Hz（20Hz combatの4tick間隔）、Godot経路追従はphysics 60Hz。詠唱中の移動を止め、session終了・KO・target失効では攻撃と移動意図を速やかに止める。撤退後は味方追従・敵待機へ戻し、明示reset/startで再戦する。
- CLIの`--autonomous-combat`は同じcore AI/request/tickを簡易移動adapterから駆動し、無支援とプレイヤー支援を比較する。簡易adapterとGodot物理の完全一致は主張しない。

## 実装と暫定値

- `healer-duty-core`に純Rust AIと同一tickのrequest実行を実装した。判断周期は4tick（5Hz）、候補utilityはTank防御100/Tank挑発90/Mage瞑想85/通常攻撃70/接近50で、同点は固定順。AI入力・移動意図・理由を公開し、内部utilityやthreat値は公開しない。
- `demo.json`のrole profileは`attack_skill`、必要なtaunt/defense/mana-restore skill、`preferred_range_m`を参照し、role/skill/effect/距離/重複をloaderで検証する。通常skillのMP/GCD/CD/range/LOS/cast判定は既存core経路を使う。
- Godot demo初期値: player 100 HP/100 MP、Tank 180 HP/100 MP、Melee 110 HP/0 MP、Mage 120 HP/100 MP、訓練敵750 HP。`tank_strike` 4 damage/20tick、`melee_strike` 20 damage/20tick、`magic_bolt` 20 damage/20tick（cast20/MP5）、`enemy_strike` 35 damage/30tick。Tank防御は既存Protection（20%軽減）、挑発は既存通常skillを使う。
- GodotはF5開始/F6撤退、NPC状態/対象/行動理由のHUD、物理nav移動、位置/LOS同期を行う。練習リセットは位置・HP/MP・状態・threat・cast・AI/path・reportを戻す。GUI起動と既存操作はREADMEに記録した。
- CLI `--autonomous-combat`は0.22m/tick移動、常時clear LOSの簡易adapterで同一core AIを実行する。Godot physicsとの完全一致、障害物の経路/射線一致は主張しない。
- Phase 3E/F session境界の拡張: 旧`finish_tick`はreport凍結のみだったため、4A/Bではoutcome確定後に該当session rosterのthreat/targetをclearし、castを`session_ended`理由でcancel、味方をfollow・敵をidleへ戻す。撤退要求の次tickでは既にqueueされた通常player skillも実行せず、診断commandの既存outcome優先契約は維持する。全世界状態や戦闘外status/HoTはresetしない。

## 今回の対象外

4C以降の高度な位置取り、AoE回避、狩り指示、性格/熟練度、複数敵の探索/respawn、スキル習得ツリー、ECS、外部LLMは追加しない。4Bは既存の4人partyと訓練敵1体を使う。

## 受入とcloseout

受入結果（2026-12-02、Windows native）:

| 確認 | 結果 |
| --- | --- |
| core `autonomous_ai` | PASS、12 tests: role/content validation, deterministic decisions, tank taunt/defense, melee/mage/enemy, LOS/MP/cast, KO, retreat, reset/rebattle |
| CLI `--autonomous-combat` | 無支援Defeat 553tick/27.6秒（Tank KO、敵HP202残）；healer支援Victory 465tick/23.2秒（有効回復265、Tank KOなし） |
| CLI threat handoff | PASS、healerへの敵視移動後Tankが再確保、785tickでretreat report |
| `cargo fmt --all -- --check` / `cargo check --workspace` / `cargo clippy --workspace --all-targets -- -D warnings` | PASS、0.9秒 / 0.6秒 / 0.8秒 |
| `cargo test --workspace` | PASS、125 tests（core120・CLI5・GDExtension0）、失敗なし、1.3秒 |
| CLI既存5 mode + `--autonomous-combat` / `cargo tree -p healer-duty-cli` | PASS、各mode exit 0。CLI依存はcoreとserde系のみ、ECSなし |
| `scripts/build-godot.ps1` / `scripts/verify-godot.ps1` | PASS、release extension配置14.5秒 / bridge検証0.8秒。API/runtime 4.7、party4+enemy、既存Perception/skill/status/KO/revive/report確認 |
| `scripts/verify-field.ps1` | PASS、実main scene 17.2秒。Tank/Melee/Mage/enemy各skillとphysics nav、被弾/通常quick heal/MP、全5体位置・LOS同期、retreat停止/party追従、report、reset/rebattle、既存field回帰 |
| main scene headless / Windows export / exported smoke | PASS、0.7秒 / 12.2秒・109,127,680 bytes / 1.8秒 |
| `git diff --check` | PASS、exit 0 |
| GUI目視 | `NOT_RUN`。自動/headless受入のブロッカーではない |

4C〜F（高度な位置取り/AoE、指示/狩り、個性/熟練度、総合プレイテスト）、複数敵の探索/respawn、スキル習得ツリー、ECS、外部LLMは未実装。数値はPhase 4の暫定値であり、後続の実測に応じて調整する。
