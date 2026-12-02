# Phase 4 — NPC自律戦闘

## 目的と段階

Phase 4は、プレイヤーヒーラーが操作で参加できる4人PTの最小戦闘ループを作る。戦闘状態と行動決定は`healer-duty-core`、Godotは物理移動・LOS・表示を担当する。数値は暫定値として調整する。

| 段階 | 内容 | 状態 |
| --- | --- | --- |
| 4A | 決定的な共通判断、AI入力/観測境界、状態・候補行動・移動意図 | 実装・自動受入済み |
| 4B | tank/melee/mage/enemyの自律行動とプレイヤーヒーラー参加ループ | 実装・自動受入済み |
| 4C | 戦闘位置取り、AoE危険回避 | 実装・自動受入済み |
| 4D | 指示、狩り行動 | 実装・自動受入済み |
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

4E以降の性格/熟練度、4Fの総合プレイテスト、複数敵の探索/respawn、スキル習得ツリー、ECS、外部LLMは追加しない。4C/Dは既存の4人partyと訓練敵1体を使う。

## 4C/D今回の確定契約（2026-12-03）

短い契約記録は[Phase 4C/D設計](../design/phase4cd-positioning-party-orders.md)。

- AIの位置/対象/危険判断、敵対向き、party order、休憩回復、予兆とAoE解決はcoreが正本とする。GodotはNavigationServer/physics raycastで候補の到達可能性・候補地点から対象へのLOSを返し、選択規則を複製しない。CLIは全候補到達可能な簡易空間adapterで同じcoreを呼ぶ。
- Tankは敵の向く側に立ち、meleeは側面/背面、mageはcontentで定義した距離帯とclear LOSを優先する。敵はcoreの脅威対象へ接近する。候補の評価は役割方向・距離帯・経路距離・危険を用い、同点はEntityId/候補順で決定する。LOS遮蔽時は距離内でも射線再取得の候補へ移動し、候補なし/到達不能は待機理由を示す。詠唱中は通常の再位置取りをせず、危険回避時だけ明示的に中断する。
- 通常敵の範囲攻撃はJSON定義の前方扇形のみを導入する。telegraph_ticksはcast_ticksと同値にし、cast開始時に中心・向き・対象形状・発動tickを固定して予兆を公開する。発動時は元targetの生存/位置に依存せず、その時点で扇形内かつcasterからLOSが通る全ての生存敵対者へ通常damage処理を一度ずつ適用する。遮蔽対象には当たらない。MP/CDは既存cast完了時に一度だけ消費し、中断/KO/session終了/reset時に予兆も破棄する。
- 予兆表示は地面の色付き扇形とし、正確なdamage量・発動までの残tickはAI専用のcore判断以外へ投影しない。回避は攻撃より優先し、安全な候補へ移動した後に攻撃へ戻る。playerは自動回避しない。
- Party orderはFollow/Wait/Gather/Attack(target)/Retreat/Rest。既存NPC assignmentをroster正本として再利用し、第二のrosterを持たない。Waitは指定時の位置、Gatherはplayer近辺、Followはrole formation位置、Attackは指定中の有効敵へ集中する。Camp huntingはanchor付近で待ち/戦闘後に戻り、MoveWithPlayerは追従から明示Attackへ移る。自動pull、spawn/respawn、複数群探索は行わない。
- 戦闘中のFollow/Wait/Gatherも通常交戦と危険回避を継続し、戦闘放棄にはRetreatを使う。Restは戦闘外のみ、固定tickで最大HPの3%/秒・最大MPの5%/秒を回復し、KOは蘇生しない。order変更でRestを停止する。order拒否理由はcore APIと簡易HUDへ表示する。
- UIは既存F1〜F6/WASD/skill操作を維持し、orderボタンと狩りモード表示を追加する。F5は選択中敵（未選択時は訓練敵）へのAttack開始/切替、F6はRetreatを維持する。本格report/UIはPhase 5、個性/熟練度は4E、総合受入は4F、敵種/spawn/ボス/狩場はPhase 6へ残す。
- この段階は4人PTと訓練敵1体、CLI fixture、Godot実main sceneを受入対象とする。Godot物理とCLI簡易空間の完全一致、全NPCの完全回避、GUI目視は受入条件にしない。暫定値と未実施確認はcloseoutへ記録する。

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

## 4C/D実装結果と受入（2026-12-03、Windows native）

- coreのAI orchestrationを`simulation/ai.rs`、範囲危険解決を`simulation/hazards.rs`、party order/rest処理を`simulation/party.rs`へ局所分離した。simulation APIの既存entry pointを維持し、CLI/Godotは同一coreを使う。
- Tankは敵の向く対象側、Meleeは側/背面、Mageは6/8/10mとclear LOSを候補から選ぶ。0.55mの候補距離許容を使い、NavMeshのclosest-point投影で生じる距離誤差でも全候補を誤って範囲外にしない。LOS blockedでは到達可能な射線候補へ移動し、候補なしは待機理由を出す。敵はthreat targetへ接近し、Tank KO後は生存敵へfocusを移す。
- 敵の`enemy_sweep`は24 damage、5m range、半角40度、20tick cast/予兆、10 MP、80tick cooldown。cast開始時の扇形を固定し、発動時はその範囲内かつcasterからLOSの通る生存対象へ一度ずつ通常damage経路を適用する。UIは地面扇形だけを示し、プレイヤーは自動回避しない。Godotデモ敵はこの通常skillを使うため100 MPを持つ。
- PartyOrderはFollow/Wait/Gather/Attack/Retreat/Rest。狩りはCamp anchorとMoveWithPlayerを使う。戦闘中Wait/Gather/Followは交戦を続け、Restは拒否する。戦闘外Restは20Hz tickから最大HP 3%/秒・最大MP 5%/秒を回復し、order変更で止まり、KOを蘇生しない。
- GUI操作はJ/K/G/BでFollow/Wait/Gather/Rest、C/PでCamp/MoveWithPlayer、F5で選択敵（未選択時は訓練敵）へAttack、F6でRetreat。既存F1〜F4/E、WASD、skill操作を維持する。

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` / `cargo check --workspace` / `cargo clippy --workspace --all-targets -- -D warnings` | PASS、1.6秒 / 3.0秒 / 4.4秒 |
| `cargo test --workspace` | PASS、147 tests、失敗なし、25.3秒（既存4A/Bテストを含む） |
| 新規`phase4cd` core tests | PASS、16 tests: 役割位置/facing/LOS候補なし/Tank KO fallback、形状境界/固定予兆/LOS/KO・retreat/reset、AoE effect、NPC回避/再攻撃、order/rest/determinism |
| 全CLI modeとdependency tree | PASS、default / `--internal` / `--combat` / `--combat --internal` / `--combat-report` / `--autonomous-combat` / `cargo tree -p healer-duty-cli` がexit 0 |
| CLI `--autonomous-combat` | PASS、無支援Defeat 537tick/26.9秒（Tank KO、敵HP198残）、Healer支援Victory 461tick/23.1秒（healing effective 109、Tank KOなし）。支援は通常回復にProtection/Barrier/Regenを加えた。 |
| CLI追加fixture | PASS、healerへの敵視移動後Tank再確保445tick→Retreat report、扇形予兆/NPC回避/player被弾、Camp anchor/Mobile follow/Wait/Rest HP・MP/Retreat close |
| `scripts/build-godot.ps1` / `scripts/verify-godot.ps1` | PASS、15.6秒 / 1.6秒。GDExtension release配置と既存Bridge確認 |
| `scripts/verify-field.ps1` | PASS、21.7秒。実main sceneのNavMesh/LOS/位置取り、4役skill、Enemy cone warning/impact/NPC evade、order、KO/revive/Retreat/report/reset/rebattle、Restを420 physics frames以内に確認。最低party separation 0.77m。 |
| main scene headless / Windows export / exported smoke | PASS、1.0秒 / 18.2秒（109,127,680 bytes） / 3.6秒 |
| `git diff --check` | PASS、1.7秒 |
| GUI目視 | `NOT_RUN`。自動/headless受入のブロッカーではない |

4Eの個性/熟練度、4Fの総合プレイテスト、本格UI/report（Phase 5）、複数敵・敵種・spawn/respawn・ボス・狩場（Phase 6）、完全自動pull/狩りcycleは未実装。数値はPhase 4の暫定値であり、後続の実測に応じて調整する。
