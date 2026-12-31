# Phase 4 — NPC自律戦闘

## 目的と段階

Phase 4は、プレイヤーヒーラーが操作で参加できる4人PTの最小戦闘ループを作る。戦闘状態と行動決定は`healer-duty-core`、Godotは物理移動・LOS・表示を担当する。数値は暫定値として調整する。

| 段階 | 内容 | 状態 |
| --- | --- | --- |
| 4A | 決定的な共通判断、AI入力/観測境界、状態・候補行動・移動意図 | 実装・自動受入済み |
| 4B | tank/melee/mage/enemyの自律行動とプレイヤーヒーラー参加ループ | 実装・自動受入済み |
| 4C | 戦闘位置取り、AoE危険回避 | 実装・自動受入済み |
| 4D | 指示、狩り行動 | 実装・自動受入済み |
| 4E | 個性、熟練度 | 実装・自動受入済み |
| 4F | Phase 4統合自動受入 | 実装・自動受入済み |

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

## 4A/B closeout時点の対象外

4A/B closeout時点では4E以降の性格/熟練度と4Fの総合受入は対象外だった。後続の4C/D・4E/F closeoutを経て、Phase 4全段階の自動受入を完了した。複数敵の探索/respawn、スキル習得ツリー、ECS、外部LLMは引き続き対象外。4C/D・4E/Fは既存の4人partyと訓練敵1体を使う。

## 4C/D今回の確定契約（2026-12-03）

短い契約記録は[Phase 4C/D設計](../design/phase4cd-positioning-party-orders.md)。

- AIの位置/対象/危険判断、敵対向き、party order、休憩回復、予兆とAoE解決はcoreが正本とする。GodotはNavigationServer/physics raycastで候補の到達可能性・候補地点から対象へのLOSを返し、選択規則を複製しない。CLIは全候補到達可能な簡易空間adapterで同じcoreを呼ぶ。
- Tankは敵の向く側に立ち、meleeは側面/背面、mageはcontentで定義した距離帯とclear LOSを優先する。敵はcoreの脅威対象へ接近する。候補の評価は役割方向・距離帯・経路距離・危険を用い、同点はEntityId/候補順で決定する。LOS遮蔽時は距離内でも射線再取得の候補へ移動し、候補なし/到達不能は待機理由を示す。詠唱中は通常の再位置取りをせず、危険回避時だけ明示的に中断する。
- 通常敵の範囲攻撃はJSON定義の前方扇形のみを導入する。telegraph_ticksはcast_ticksと同値にし、cast開始時に中心・向き・対象形状・発動tickを固定して予兆を公開する。発動時は元targetの生存/位置に依存せず、その時点で扇形内かつcasterからLOSが通る全ての生存敵対者へ通常damage処理を一度ずつ適用する。遮蔽対象には当たらない。MP/CDは既存cast完了時に一度だけ消費し、中断/KO/session終了/reset時に予兆も破棄する。
- 予兆表示は地面の色付き扇形とし、正確なdamage量・発動までの残tickはAI専用のcore判断以外へ投影しない。回避は攻撃より優先し、安全な候補へ移動した後に攻撃へ戻る。playerは自動回避しない。
- Party orderはFollow/Wait/Gather/Attack(target)/Retreat/Rest。既存NPC assignmentをroster正本として再利用し、第二のrosterを持たない。Waitは指定時の位置、Gatherはplayer近辺、Followはrole formation位置、Attackは指定中の有効敵へ集中する。Camp huntingはanchor付近で待ち/戦闘後に戻り、MoveWithPlayerは追従から明示Attackへ移る。自動pull、spawn/respawn、複数群探索は行わない。
- 戦闘中のFollow/Wait/Gatherも通常交戦と危険回避を継続し、戦闘放棄にはRetreatを使う。Restは戦闘外のみ、固定tickで最大HPの3%/秒・最大MPの5%/秒を回復し、KOは蘇生しない。order変更でRestを停止する。order拒否理由はcore APIと簡易HUDへ表示する。
- UIは既存F1〜F6/WASD/skill操作を維持し、orderボタンと狩りモード表示を追加する。F5は選択中敵（未選択時は訓練敵）へのAttack開始/切替、F6はRetreatを維持する。4C/D設計時点では本格report/UIをPhase 5、個性/熟練度を4E、総合受入を4F、敵種/spawn/ボス/狩場をPhase 6へ残した。4E/Fの受入結果は後段のcloseoutに記録する。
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

## 4E/F実装結果とPhase 4 closeout（2026-12-03、Windows native）

- roleと分離した7軸profileをcontent JSONに追加し、`NpcAssignment`でactor別に参照できるようにした。JSONの未知ID・重複・0〜100範囲・role参照を検証する。actor overrideの未知IDはroster設定とcombat session開始の双方で拒否する。profile省略時はmastery 50 / reaction 100 / 他軸50の明示defaultへ解決する。
- `demo.json`はTank=`steadfast_veteran`（90/90/55/70/90/75/90）、Melee=`aggressive_striker`（70/80/95/25/65/40/45）、Mage=`disciplined_mage`（80/85/35/85/88/90/95）、enemy=`default`を割り当てる。数値順はmastery/reaction_speed/aggression/caution/coordination/resource_management/threat_management。比較profile値と採用理由は[4E/F設計契約](../design/phase4ef-npc-personality-integration.md)に記録した。
- 7軸は候補選択と判断周期、最初に観測したtelegraph IDのreaction delay、攻撃/接近/防御utility、Tank防御HP閾値と危険形状の安全余裕、tank focusと明示Attack順守、Mage MP温存閾値、公開threat targetを用いたtaunt/Fadeに反映する。通常HUDはprofile数値/utilityを表示しない。
- 予兆ごとの初回観測tick/遅延/回避状態をactor別に保持し、予兆消滅・KO・session/resetで整理する。danger判定はhostile factionとcaster→actor LOS、対象位置を使い、味方予兆に反応しない。candidate safetyとAoE発動/AIは同一core形状判定を共有する。Godot候補未取得は明示的な空queryとして渡し、候補未提供と空候補を区別する。休憩は生存actorだけを回復し、KO中のHP/MPと端数を破棄する。
- Phase6で複数敵へ移行するとき、session開始で`npc_actors`を再構成するため未参加敵assignmentが失われ得る。今回world rosterは増設せず、複数敵の世界roster課題として残す。

| 確認 | 結果 |
| --- | --- |
| `phase4ef`専用integration tests | PASS、10 tests: 7軸の判断差、反応tickと再現性、敵対faction/LOS、候補未提供と空query、actor profile参照、KO rest処理 |
| mastery unit test / content tests | PASS、熟練度による位置候補差と判断周期、content 30 testsでprofile JSON/重複/範囲/role参照/既定値を確認 |
| `cargo fmt --all -- --check` / `cargo check --workspace` / `cargo clippy --workspace --all-targets -- -D warnings` | PASS、1.13秒 / 1.67秒 / 2.76秒 |
| `cargo test --workspace` | PASS、163 tests（CLI 5、core 158、GDExtension 0、doc tests 0）、失敗なし、3.56秒 |
| CLI既存5 mode + `--autonomous-combat` / `cargo tree -p healer-duty-cli` | PASS、すべてexit 0。CLI依存treeはcore/serde系のみ、ECSなし |
| CLI `--autonomous-combat` | 無支援Defeat 537tick/26.9秒（Tank KO、敵HP198残）、healer支援Victory 461tick/23.1秒（有効回復109、Tank KOなし）、healerへのthreat移動後Tank再確保445tick→Retreat report。Protection/Barrier/Regen、扇形警告、NPC回避/player被弾、party order/restも確認 |
| CLI profile比較 | mastery novice=front/veteran=back、fast reaction=tick4/HP110・slow reaction=回避なし/HP86（同条件再実行一致）、aggressive Tank=strike/neutral=guard、caution高=guard、resource saver=meditation、低coordination=近い敵/明示Attack=focus、threat aware=taunt+fade |
| `scripts/build-godot.ps1` / `scripts/verify-godot.ps1` | PASS、release GDExtension配置23.48秒 / Godot 4.7.2 bridge検査約3.5秒 |
| `scripts/verify-field.ps1` | PASS、約18秒。有限physics frame内の実main sceneでprofile割当、役割別反応遅延、evasion NPCのAoE回避と露出actor被弾、nav移動/LOS、order、KO/revive、Retreat/report/reset/rebattle、Restを確認。party separation 0.77m |
| main scene headless / Windows export / exported smoke | PASS、8 frames約1.6秒 / Windows Desktop export約23秒・109,127,680 bytes / exported exe headless smoke exit 0・約6.5秒 |
| `git diff --check` | PASS、exit 0 |
| Windows GUI目視 | `NOT_RUN`。main sceneの自動/headless受入とは区別 |

既存操作は変更なし。F5でAttack開始、F6で撤退、J/K/G/BでFollow/Wait/Gather/Rest、C/PでCamp/MoveWithPlayer。全profile式、暫定値、比較理由、結果は[4E/F設計契約](../design/phase4ef-npc-personality-integration.md)を参照する。Phase 5本格UI/report、Phase 6敵種/spawn/複数群/ボス/world roster、Phase 7成長/装備/永続ID、Phase 9の持続的NPC社会は後続課題。数値は引き続きPhase 4の暫定値とする。

## Phase 4-C2: Increase AGI / Decrease AGI（2026-12-30）

確定契約・固定rAthena Pre-RE source照合・未整備依存は[Phase 4-C2設計](../design/phase4c2-increase-decrease-agi.md)に記録する。

- `al_incagi` / `al_decagi` の全10rank、rank別SP・HP・時間・cast/recovery・9m暫定を通常core request経路へ追加。DECAGIはcaster BaseLv/effective INT、target hard MDEF resistance、source rounding/capを反映し、player相手durationを半分にする。相互解除、Replace再付与、rank-aware skill tree/HUD表示を追加した。
- Signed status stat modifiersでlower bound/overflowを処理し、VIT/INT変更に伴う最大HP/MPを再計算してcurrent値をclampする。status save cache・content rank・Replace重複を検証する。save schemaは変更していない。
- Coreがauthoritativeな速度projectionを返し、Godotのplayer/NPC NavigationAgentとCharacterBody実移動を同期する。Pre-RE ASPDは既存effective AGI経路を使うため、Renewal専用のrank bonusを重ねない。DEX cast reductionは明示opt-inの新しいAGI skillだけに適用した。

|確認|結果|
|---|---|
|Rust format / `cargo check --workspace` / `cargo test --workspace`|PASS、467 passed / 0 failed|
|Clippy全workspace/all-targets|既存4 lint categoryを個別allowした再実行PASS。strict `-D warnings`の既存警告箇所は設計記録へ記録し、今回taskで変更していない。|
|CLI `--progression-scenario`|PASS、rank/cost/HP boundary/DECAGI chance/core speed/request integration。非Victory再発なし。|
|Windows `scripts/build-godot.ps1` + `scripts/verify-godot.ps1`|PASS、release GDExtension build/deployとGodot 4.7.2 headless bridge。|
|`scripts/verify-field.ps1` / `scripts/verify-progression.ps1`|PASS、実main sceneでPC/NPCの実移動、status表示、reset速度復帰、progression regressionを確認。|
|`scripts/verify-hud.ps1` / `scripts/verify-phase8g.ps1`|PASS、14 slot HUDと既存表示境界、icon/rank、status/perception、roster/overlayを確認。|
|GUI目視/OS mouse|`NOT_RUN`。headless受入と分離。|

9-cellからmeterへのscale、hard MDEFのactor/equipment/monster content入力、Item resistance/BossResist/status DB min-rate、関連する他statusは未整備依存のまま。9mは暫定値。GUI人手受入は未実施。

## Phase 4-E2: Pneuma地面設置（2026-12-31）

確定契約と固定rAthena Pre-RE source照合は[Phase 4-E2設計](../design/phase4e2-pneuma-ground-units.md)に記録する。TaskHub #970 attachment 77 revision 3、#990 close comment 2759、#988 physical path、main `7dec9c17e1c03cf03b4eb87f616baa9dd499001c`を基点にした。

- 固定rAthena commit `1c3305835acb7387463b9e1395c2b58082bc8a1b`でAL_PNEUMAのSP10、instant、ACD0、10秒、range9cell、Layout1=3×3、NoDamage/NoEnemy/NoReiteration/RangedSingleUnitを照合した。PneumaはSafety Wall/Steinwand/Pneuma/Maelstromの競合groupに入り、Land Protectorとも重複しない。Sanctuary/Warpはこの競合groupに含まれない。`battle.cpp`の判定は`(BF_MAGIC | BF_LONG)`を含むflagが`BF_LONG`のみの場合で、long non-magicを遮断しlong magicは通す。unit areaの進入/離脱でPneuma状態を付け外しし、`status.cpp`のgeneric damage mitigationにはしない。
- `UseSkillAtGround`をtyped requestとして追加し、既存entity requestは維持した。ground unit ID、owner、faction snapshot、位置、layout、expiryはcoreが所有する。range、LOS、valid ground、overlap、request readinessをMP消費前に検証し、配置範囲とowner relationに従ったblock feedbackを共通physical damage経路へ接続した。
- weapon/physical skillの遠近分類はsource-backed content metadataを使い、距離から推測しない。現行短距離weaponをshort既定とし、physical skillの未指定もshortとした。通常攻撃/physical skill/近接/長距離magic/DoT/回復を分け、blockでHP・threat・damage report・shieldを変更しないことを確認した。
- Godotにskill button/hotbarから地面target mode、9m range/3×3 footprint表示、ground click、Escape cancelを追加した。Lua routineにはtyped skill projectionとground requestを追加した。cell-to-meterは暫定1m/cell、unitは200 fixed ticksでexpiry。KO/Retreatではfield objectを保ち、map変更でclear、save schema v6を維持して旧v6 snapshotはempty ground unitsとして読める。
- Safety Wall、Sanctuary、Warpの効果は実装していない。将来再利用できるcontent conflict group、ground unit state、placement request、damage blocking seamを追加した。

|確認|結果|
|---|---|
|専用`phase4e2_pneuma` integration|PASS、6 tests: rAthena値/placement/overlap/expiry、ownerをまたぐ競合、weapon metadata分類、通常攻撃/physical skill、long physical範囲攻撃、magic/melee/DoT境界、save round-tripと旧schema v6|
|`cargo fmt --all -- --check`|PASS|
|`cargo test --workspace --quiet`|PASS、502 tests、0 failed（CLI/core/GDExtension/Lua integration/doc tests）|
|CLI `--progression-scenario`|PASS、exit 0。通常field報酬、skill learning/次戦使用、成長、装備/薬、save・新Simulation読込・継続報酬を確認|
|Windows release `scripts/build-godot.ps1`|PASS、release GDExtensionを`godot/bin/healer_duty_gdextension.dll`へ配置|
|Godot headless bridge / field / HUD / progression / save / ground placement|PASS、全6 verifier exit 0。ground placementは実main sceneでtargeting、Escape cancel、synthetic ground click、配置、overlapのMP前拒否を確認|
|Windows GUI目視 / OS mouse|`NOT_RUN`。headless verifierの結果から人手確認を推定しない|
|`git diff --check`|PASS|

Ground unitは設置したfield objectとして固定tickで期限切れする。KO/Retreatとsave/loadを通して保持し、新規開始とmap変更ではclearする。画面UIでのWindows GUI操作とOS mouse実測は未実施。

## Phase 4-E4: Aqua Benedictaと水場判定（2027-01-01）

確定契約とrAthena Pre-RE原典照合は[Phase 4-E4設計](../design/phase4e4-aqua-benedicta.md)に記録する。TaskHub #1012、基点`79bf0c016fb2ef7a65bc7ac527112fe58414cf0e`、#970添付77 rev3、#1002を参照。

- 固定rAthena `1c3305835acb7387463b9e1395c2b58082bc8a1b`のAL_HOLYWATER Lv1/前提なし、Water条件、SP10、1000ms cast、500ms ACD、DEX scale 150、Empty Bottle 1→Holy Water 1を照合した。rAthenaはcastendにSP等を消費し、その後producerが材料を消費して生成し、inventory満杯時は設定に応じ床dropを試みる。HealerDutyでは指定どおり水場条件をcast start/completionで再検証し、SP/Bottle/productをall-or-noneで扱う。
- reusable `TerrainAttributesQuery(actor, current_position, attributes)`を既存space adapterへ追加。Godotがplayer位置のwater terrainをphysics queryし、そのtickのcore advanceへ渡す。query欠落とdry groundを別理由にし、stale position sampleを受け入れない。
- AL_HOLYWATER rank1を既存skill tree/HUD/typed Lua projectionへ接続。森林demoに視認可能かつ歩行可能な水場、safe-camp shopの空き瓶、slimeの通常dropを追加。既存cast/movement/death cancel、GCD/recovery、inventoryとsave schema v7を使う。
- `phase4e4` integration testsと実main-sceneの通常progression verifierで、開始/完了、重複、失敗、中断、save/load、店入手から聖水製造までを確認する。

|確認|結果|
|---|---|
|原典照合|PASS、skill_db/tree、water cell/Deluge/Suiton/Land Protector条件、DEX補正、castend消費順、produce recipeとinventory失敗を設計へ記録|
|core/Lua/workspace test|PASS、`cargo fmt --all -- --check`と`cargo test --workspace --quiet`。Aqua fresh water/bottle/MP/capacity rejection、duplicate request、cast DEX timing, cancellation, completion atomicity、schema v7 inventory roundtrip、Lua typed projectionを含む|
|CLI `--progression-scenario` / `--phase3f-integration-scenario`|両方PASS、exit 0。通常報酬/skill learning/shop/saveとPhase 3-F integrated progressionを確認|
|Windows release GDExtension|PASS、VS 2022 x64 Release build後に`godot/bin/healer_duty_gdextension.dll`へ配置|
|Godot headless bridge / field / HUD / save / related skills|PASS。`verify-godot.ps1`、`verify-field.ps1`、`verify-hud.ps1`、`verify-save.ps1`、`verify-ground-units.ps1`、`verify-teleport.ps1`がexit 0|
|Godot ordinary progression → Aqua Benedicta craft|PASS、`verify-aqua-benedicta.ps1`。earned skill pointでAL_HOLYWATERを習得、safe-camp shopでEmpty Bottleを通常購入、visible forest waterへ歩行、HUD requestからHoly Waterを生成。dry-ground rejectionの通常feedbackと無消費も確認|
|既存full `verify-progression.ps1`|PASS、通常field victoryでJob Lv8へ到達し、AL_RUWACH/AL_TELEPORT/AL_WARP習得、forest memo登録、portal ground placementまで完了。exit 0|
|Windows GUI目視 / OS mouse|`NOT_RUN`。headless受入と分離|
|`git diff --check`|PASS|
