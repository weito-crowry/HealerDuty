# HealerDuty 開発ルール

## 作業範囲と進め方

- 作業対象は現在のcheckout rootのみとする。親・兄弟ディレクトリへ変更を加えない。
- Windows native環境を基準とし、Windowsで実行できるPowerShell手順を利用者向けに記録する。
- 追加worktreeを作成せず、サブエージェントへ委任しない。
- ChatGPTで設計レビューを先に行い、合意した段階の範囲でCodexが実装・試験する。ロードマップの段階を飛ばして本番相当の全機能を一度に作らない。
- 既に設計・合意された内容に、計画にない安全ゲートや承認段階を追加しない。実装上の矛盾や未決定点は該当段階の文書で明示する。
- Phase 1A〜F、Phase 2、Phase 3A/B、Phase 3C/D、Phase 3E/F、Phase 4A/B〜4F、Phase 5A/B〜5E/F、Phase 6A/B〜6E/F、Phase 7A/B〜7E/Fは実装・自動受入済みで、各closeoutをロードマップに記録する。後続作業はロードマップと対象段階の契約に沿って進める。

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
- 4A/Bの実装対象は既存forest 4PTと訓練敵1体だった。4C/Dは`docs/design/phase4cd-positioning-party-orders.md`、4E/Fは`docs/design/phase4ef-npc-personality-integration.md`の契約で実装・自動受入済み。Phase4全体の契約と受入結果は`docs/roadmap/phase4-npc-ai.md`を参照する。
- Godot操作: F5で開始、F6で撤退、練習リセットで位置/HP/MP/AI/path/reportを初期化する。GUI起動と全操作はREADMEの「Godot GUI起動と操作」に記録する。

## Phase 4C/D実装範囲

- 位置候補の規則、facing、危険予兆、PartyOrder/休憩回復はcoreに置く。Godotは到達可能性・候補LOSのadapter、描画、入力を担う。AIの情報入力はobserver view/自己状態/公開情報の境界を保つ。
- 4CはTankの敵前面位置、Melee側背面、Mageのcontent距離帯/LOS、敵のthreat target接近、射線再取得、通常敵の予兆扇形とNPC回避を含む。暫定candidate距離許容は0.55m。扇形発動はcast開始時の中心/向きを固定し、範囲内かつcasterからLOSの通る生存敵対者へ通常damage処理を行う。
- 4DはFollow/Wait/Gather/Attack(target)/Retreat/RestとCamp/MoveWithPlayerを対象とし、既存assignmentsをroster正本として使う。Restは戦闘外で最大HP 3%/秒・最大MP 5%/秒、KOは蘇生しない。戦闘中のFollow/Wait/Gatherは交戦を継続し、撤退にRetreatを使う。
- GUI操作はJ/K/G/BでFollow/Wait/Gather/Rest、C/PでCamp/MoveWithPlayer、F5/F6でAttack/Retreat。形状予兆だけを表示する。Phase4C/Dの数値は暫定値として記録し、Phase4E/Fの個性profileと自動受入は`docs/design/phase4ef-npc-personality-integration.md`に従う。Phase5以降はroadmapで扱う。

## Phase 4E/F実装範囲

- roleと独立した型付き個人profileをcontent JSONで定義し、actor別runtime assignmentから参照する。既定profileは4C/D互換を保ち、個性値は通常HUDに出さない。熟練度、反応速度、攻撃性、慎重さ、協調性、資源管理、ヘイト管理の7軸を実際の判断へ反映する。
- 危険予兆の認識tickとprofile反応遅延をactor別に保持し、通常のurgent処理で遅延を飛び越えない。位置候補なしとadapter未提供を区別し、Godotで未提供候補を到達可能・安全と見なさない。AoE形状はcoreの共通判定を使う。
- Phase4自動受入とCLI比較は`--autonomous-combat`で行う。実Godot main sceneの有限frame検査を含む。Windows GUIの目視確認は別に記録し、今回の自動受入結果では`NOT_RUN`。
- Phase6の複数敵移行ではsession開始時に未参加敵assignmentが失われ得る。今回world rosterを追加せず、課題をroadmapに記録する。Phase5本格UI、Phase6敵種/spawn/ボス、Phase7成長/装備/永続ID、Phase9 NPC社会は対象外。

## Phase 5A/B実装範囲

- Phase 5A/Bはdocs/design/phase5ab-game-hud-targeting-hotbar.mdとdocs/roadmap/phase5-combat-ui.mdの契約に従い、現在checkoutの初期4PT/訓練敵sceneへ実装する。5C以降とPhase 6 world roster/可変敵は対象外。
- godot/scripts/ui/game_hud.gd、party_member_row.gd、skill_slot.gdと対応sceneをHUDの表示部品とし、coreのPerceptionView、playerだけのCombatStatus、skill content metadataを投影する。HUDへHP/MPや戦闘可否の規則を複製しない。
- 選択正本はselected_entity_idひとつ。初期demoのroleとEntityIdの変換はgame_demo.gd adapterに留める。party行、F1-F4/E、camera ray pickは同じ選択を更新し、rayの先にある地形を越えて選択しない。KO actorは選択でき、world clickは移動を起こさない。
- 他者HPは未習得=定性的表示、生命感知=数値なしbar、精密=数値/bar。自己HP/MPはexact、他者MPは非表示、他者statusは有無のみ。hidden barへ古いexact値を残さない。
- player hotbarはcontentのskill presentation APIを使い、1-0の10枠とU/M/T/Rの補助4枠を出す。Q alias、Esc、F1-F6、F、J/K/G/B/C/P、WASD、wheelを維持する。CD/MP表示はhintに留め、requestはcoreへ送る。
- 詳細AI診断、tick、訓練damage/poison/resetは閉じた練習・開発panelに置く。通常のevent/rejection投影へNPC内部理由や完了tickを含めず、テスト診断はdiagnostic_* APIとして区別する。現行reportへのアクセスは結果panelに保つ。
- scripts/verify-hud.ps1は実main sceneの有限frame検証を行う。viewport layout、EntityId選択/地形遮蔽、3段階HP表示、MP/status/event境界、14 hotbar skill、cast/CD、report/reset等の受入状況とGUI目視の実施有無はPhase 5 roadmapへ記録する。

## Phase 5C/D実装範囲

- Phase 5C/Dはdocs/design/phase5cd-perception-combat-feedback.mdとdocs/roadmap/phase5-combat-ui.mdに従い、現在の初期4PT/訓練敵sceneへ実装する。5E/5F、Phase 6 world roster、Phase 7永続化等は対象外。
- HPは既存SenseLevelを維持する。MP/状態/敵意/予兆はobserverごとに独立したNone/Basic/Precise tierを使い、練習panelに各軸の個別設定・advance/resetを置く。Fは従来のHP advance。selfの詳細と5A/Bの入力・hotbar・report参照を維持する。
- party rowと選択対象は投影済みMP bar/値、status名と許可tooltip、敵意順位/現在注目対象を表示する。hidden fieldをUI側に渡してから隠さず、許可消失・対象変更時はbar/tooltipをclearする。
- `game_demo.gd`の通常戦闘表示は`consume_combat_feedback`の単一bridge消費だけを使う。`combat_events`、`combat_rejections`、diagnostic APIから通常ログを作らない。日本語ログは投影済みfieldのみを最大150件保持し、同一player拒否の連続表示をまとめる。許可されたamountだけfloating numberにする（同時6件まで）。
- 予兆MeshInstance3Dはopaque IDで保持・更新し、毎回破棄/再生成しない。終了、取消、KO、練習reset、scene終了で除去する。3 viewportのfield/hotbar配置を維持し、GUI目視/OS mouse eventの実施有無はroadmapへ別記する。

## Phase 5E/F実装範囲

- `docs/design/phase5ef-combat-report-ui-integration.md`と`docs/roadmap/phase5-combat-ui.md`の確定契約に従う。終了済みcore reportが集計正本で、actor ID/factionと戦闘時identity metadataで陣営・名前を保つ。専用report panelは日本語で勝敗/時間/self/味方/actor別集計を表示し、最新1戦を保持する。終了後だけ開き、休憩で更新せず、再戦/resetでclearする。集計分母0は「対象なし」、盾吸収は実吸収量を使う。
- 通常HUDにFollow/Wait/Gather/Attack(target)/Retreat/Rest/Camp/MoveWithPlayerを置き、coreの受理状態/公開可能な拒否理由を表示する。生存中のparty選択は訓練敵fallbackを維持する。明示選択されたKO/不正IDはcoreへそのまま渡して拒否し、別対象へfallbackしない。練習リセットと通常再戦は別操作として保つ。
- 5Fはlogの末尾追従/過去閲覧維持/150件eviction/最新復帰、event identityでの連続拒否まとめ、実投影fieldのみの日本語文言、tier低下時の旧表示消去、wheelのscroll/field zoom分離、Escapeのpanel close優先を対象にする。実main sceneのfinite-frame合成入力検証とWindows GUI目視/OS mouse受入を分けて記録し、人手確認を推定で済ませない。
- Phase 5の自動受入と手動GUIチェックリストをREADME/roadmapへ記録する。Phase 6複数敵/world roster/spawn/狩場/ボス、Phase 7育成/感知習得/装備/saveは後続段階で扱い、5E/Fに先行追加しない。

## Phase 6A/B/C/D実装範囲

- Phase 6A/Bは実装・自動受入済みの歴史記録として保持する。複数EntityId field roster、初期8体/4種、cap12、KO corpse40 tick、despawn後respawn200 tick、通常skill/rejection境界、field report/identityは[6A/B契約](docs/design/phase6ab-field-roster-spawn.md)と[Phase 6 roadmap](docs/roadmap/phase6-monsters-hunting.md)に従う。
- Phase 6C/Dの確定契約は`docs/design/phase6cd-monster-ai-autonomous-hunting.md`を参照する。monster loadout/behaviorはcontent型で定義し、既存Enemy role fallbackを維持する。NPC判断、CombatRequest、effect/skill/MP/CD/cast/LOS/range、status、報告を共通core経路に通し、種別IDの分岐やGodot内の戦闘規則を増やさない。
- natural proactive aggroは生存party actorとの当tick clear LOSとsight range、social linkは同種・設定範囲・clear LOSを要求する。passiveは自然pullしない。session参加/roster/report/threat更新は決定的EntityId順とし、既存actor stateをresetしない。新respawn EntityIdは正規aggro/明示Attackなしで既存sessionに追加しない。
- KO後40 tickのcorpse despawnを維持する。active sessionではcoreが確認した正常retire enemy IDを記録して、撃破済みactorのidentity/faction/report集計を保持する。全missing actorを撃破扱いしてはならず、生存actorの予期しないdespawnはInterruptedを維持する。dead actorをAI focus/movement/aggro/spatial候補から外し、status/threat/runtimeをcleanupする。
- world status duration/pulse scheduleはsession外もtickする。field monster由来harmful pulseは有効な同一session roster内だけ適用し、off-sessionではdamageを発生させない。friendly buff/HoTの時間は継続し、別session/off-roster pulseでreportを汚さない。既存closeoutを上書きせず理由をPhase 6 roadmapへ記録する。
- 敵profile初回値: slime passive 2.5m/s slow melee、wolf proactive 4.0m/s short-CD melee/10m same-species link、spider proactive 3.2m/s bite+dispellable poison、caster proactive 2.8m/s 6〜10m cast+low-MP staff fallback。値は仮設定として変更根拠とともに記録する。巡回は固定候補、Nav到達性/LOSはadapterが返し、pathfinding規則をcore/Godotに重複実装しない。
- autonomous huntingは初期OFF、HUD/Hでtoggle、C/PでCamp/MoveWithPlayer。Camp search 12m、mobile 16m、tank主体、danger count/distance/EntityId tie-break、未成立時20 tick retry。Wait/Rest/Retreatで新pull停止、Follow/Gatherは整合、playerの移動/heal/skillは手動。KO party memberは自動蘇生せずpullを止める。Defeatは停止、Retreat/Interruptedは停止/帰還、Victory後はtank exact HP/MPとPerceptionView HPで既存3%HP/5%MP毎秒の休憩か次戦を選ぶ。閾値、hysteresis、grace/leash、状態名は6C/D設計契約の値を使い、計画外の承認段階を追加しない。
- Phase 6C/D受入証跡は[Phase 6 roadmap](docs/roadmap/phase6-monsters-hunting.md)に記録する。現状はworkspace 200件、既存CLI 6 modeとfield/hunting scenario、Godot release/headless field+HUD/monster roster、Windows export/smokeが成功。GUI目視/OS mouseは`NOT_RUN`、6E boss/6F closeout/Phase 7/9は後続。
- Windows GUI目視とOS mouse確認はheadless受入と区別し、未実施は`NOT_RUN`と記録する。6E boss、6F総合closeout、Phase 7成長/装備/報酬/save、Phase 9並行party/world simulationを先行追加しない。

## Phase 6E/F実装範囲

- Phase 6E/Fは[確定契約](docs/design/phase6ef-boss-field-integration.md)と[Phase 6 roadmap](docs/roadmap/phase6-monsters-hunting.md)に従う。bossは型付きcontentと独立した小さなboss runtimeを使い、既存monster AI/loadout、通常skill/area/status/threat、field lifecycle/session/reportへ接続する。通常field 8体/cap12/respawn cycleを維持し、bossと有限召喚は別枠。
- forest_guardianは自然aggro/social link/自律狩りから除き、選択後のF5またはAttackで単独sessionを開始する。phaseは整数HP比で50%以下/20%以下、進行方向のみ、同tickは順番に各一度entry、KO tickではentry/召喚なし。Circleはcaster中心・cast snapshotで既存coneと共通impact経路を使う。
- summonはcontentの候補点のうちGodot adapterがNav/衝突確認した点のみを使用する。最大2体、5 tick間隔でretryし40 tickで未成立分を終了する。非勝利report freeze後は召喚とphaseをcleanupし、勝利後は明示的再戦まで再spawnしない。再戦は既存死体退役後にHUD buttonから行う。
- boss phase通知は公開名だけを表示する。threshold/exact HP/敵側内部phase情報を通常logや未習得感知へ流さない。AoE予兆は既存の感知tierに従い、shape-only表示を維持する。
- Phase 6Fは`--boss-scenario`と実main scene有限frame検証で行う。実戦勝利fixtureはHP直書き/無条件killを使わず、通常CombatRequestで防護・回復・浄化・回避・MP管理を行う。CLI簡易space adapterの計測は軽量な実行時間だけを記録し、Godot query/tick profilingを実施したように扱わない。
- Godot自動受入は`verify-boss.ps1`を含める。Windows GUI目視/OS mouseはheadless結果と分離し、未実施を`NOT_RUN`とする。Campの本格的な敵釣り戻し/leash、Phase 7成長/装備/報酬/save、Phase 9他party並行world simulationは対象外としてroadmapへ引き継ぐ。

## Phase 7A/B実装範囲

- Phase 7A/Bは`docs/design/phase7ab-progression-rewards.md`と`docs/roadmap/phase7-progression.md`の確定契約に従う。core純Rustがactor別成長、stat派生、session勝利報酬、wallet/item stacksとimmutable reportを所有する。Godotはprojection/typed command/空間adapterを行い、戦闘規則や報酬計算を複製しない。
- progressionはplayer/味方NPCに限る。初期Base/Job Level1、上限20/10、Base levelごとstat point+3、Job levelごとskill point+1。現在の能力はSTR/AGI/VIT/INT/DEX/LUKの6種類。初期役割別HP/MPを維持し、VITは最大HP+12、INTは最大MP+8、役割に応じたSTR/INT攻撃とINT回復powerは1 statごと+200 basis points。damage/healを四捨五入でscaleし、その後既存status/reduction/shield/resource/threat/report経路を通す。HoT/DoTは各pulseでsource progressionを参照する。current resourceは最大値変更時に保持し、KOを自動蘇生しない。旧save schema v1/v2のMND値はread-only migrationでのみ読み取る。詳細は`docs/design/phase1b-six-attributes-mnd-migration.md`。
- 能力配分は非戦闘時のみcore要求で検証し、point不足・stat上限・不正値で状態を部分更新しない。NPC成長はactorごとに保持し、今回自律配分しない。Job skill pointは7Cまで貯める。training reset、休憩、KO/蘇生、field移動、再戦で成長をresetしない。
- Victoryのみで、実戦session内の通常damage/heal/shield/revive/cleanse/有益status等の有効寄与を確認したら、参加party rosterへ個別XP/currency/dropをgrantする。敵definition/reward可否をsession開始/join時にfreezeし、normal retirement後も保持する。report読込で再grantしない。敗北/撤退/中断/training/diagnosticだけ/boss summonは無報酬。最小wallet/item stack超過はrecipient単位でatomic拒否する。
- GUI育成dockは自己Base/Job XP/point/stat、partyの公開level、所持金/受領itemを表示し、配分拒否理由を投影する。reportは既存の戦闘統計と今回報酬を別区画に置く。14技能hotbar、感知tier、field/HUD入力を維持する。この7A/B当時のscope記録ではitem使用/装備/shop/save/loadを後続としていた。7C/Dと7E/Fで実装済み。
- P0は`game_demo._collect_npc_spatial_results`等のquery候補をcoreの判断予定に合わせて絞り、combat LOSは毎tick fresh取得、位置変化後に古い候補/LOSを使わない。candidate数・tick分布・内訳はPhase 7契約とroadmapに記録し、headless CPU時間をGUI FPSとして扱わない。
- 7A/B時点で後続とした7C/D skill tree/正式感知習得/inventory/equipment/consumable、7E/F save/load/CharacterId/成長統合は完了済み。Phase 9持続NPC社会/自律配分/商取引/並行world simulationは後続。既存Phase 0〜6の歴史証跡を書き換えない。

## Phase 7C/D実装範囲

- 確定契約と受入条件は`docs/design/phase7cd-skill-tree-inventory-equipment.md`、roadmap/closeoutは`docs/roadmap/phase7-progression.md`に記録する。現在checkoutのhealer player tree、既存role loadoutのNPC初期習得、通常fieldと初期安全campを対象にする。
- Skill treeは回復/防護/強化/浄化救命/感知/自己管理の6系統。typed content nodeに技能または感知grant、point cost、必要Job level、前提を持つ。7C/D時点でJob cap20、levelごと1 pointを使う。Job XP閾値0〜10の既存値を維持し11〜20をcontentで続ける。初期skill、node値、価格は本契約の仮値を使う。
- 通常player CombatRequestは習得済みskillをcoreで検証し、UI上で隠すだけにしない。未習得/重複/point/level/前提不足/戦闘中習得をcoreが拒否し、成功時はnode・grant・pointをatomic更新する。自由skill/perception tierは明示practice fixtureのみ。practice報酬なし、通常field成長はresetしない。
- 学習tierとequipment perception bonusを別sourceとしてcoreで合成し、装備解除時は次projectionと観測cacheから許可外の値をclearする。base statとequipment bonusを別保持し、HP/MP上限更新でcurrent値を維持/clampする。
- Itemはmaterial/consumable/equipment。stack itemは既存7A/B wallet/inventory正本を使い、equipmentはimmutable content definitionと決定的instance IDを持つ非stack item。装備変更は非戦闘中、薬使用は通常item requestとして、売買/stack/cap/instance/原子性をcoreで検証する。
- Safe-camp shopはcontent marker中心から半径6m内・非戦闘中のみcoreで利用可。Godotは投影とtyped requestだけを行い、skill tree/inventory/equipment/shopはscroll dockへ表示する。14slot hotbarと既存キー、3 viewport、Escape/scroll/world pickingを維持する。
- 既存`--progression-scenario`を拡張し、CLI 10 modeを維持する。通常報酬→習得→次戦使用、shop/装備/薬、5軸tier、existing practice/field/boss/hunting受入を分けて確認する。試験用XP grantやdiagnosticは境界testに限定する。
- 待機・休憩中でactive sessionがない場合は自然aggroの新規pullを停止する。Retreatは既存のgrace/clear-window後に自然aggroを再開する契約を維持し、active combat session内の既存戦闘とsocial joinも従来規則を使う。
- 7C/D時点では7E save/load/character IDと7F育成統合を後続としていた。両段階は[7E/F契約](docs/design/phase7ef-save-load-progression-integration.md)に従って実装・自動受入済み。Phase 8実機性能評価、最終GUI/人手操作、最終バランス調整、Phase 9 NPC自律育成/社会、Phase 10動的市場/製作/精錬は後続。P0候補削減後の追加最適化は行わず、5run中央値と最終max 294.623msをroadmapへ維持する。

## Phase 7E/F実装範囲

- 確定契約は`docs/design/phase7ef-save-load-progression-integration.md`、証跡は`docs/roadmap/phase7-progression.md`。純Rust coreがversion付きJSON v1のSimulation snapshotを所有し、Godotは保存I/Oとbody/adapter再構築を担う。SQLiteは複数slot/検索/履歴が必要になった場合の将来候補で、MVPでは採用しない。
- Windows user dataの`user://HealerDuty/save.json`と同directoryの直前backupを使う。既存primaryはWindows replace semanticsで置換し、先に削除しない。backup復元は明示操作。破損/未知version/content/referenceはtyped errorで拒否し、失敗時は現在Simulationを維持する。
- 非戦闘の固定tick完了境界を保存対象とし、active combat・未解決cast・未処理request・practiceは拒否する。field status/pulse/shield/cooldown/respawn/corpse/KO・party/order/hunting/report/reward sequenceも保存し、停止中tick/HPMP/報酬は変えない。GUI一時cache・LOS/Nav候補は再構築する。
- `CharacterId`はruntime `EntityId`と分離し、初期4人を含め一意・単調・非再利用とする。派生stat/装備補助/感知tierはcontentと進行から再計算する。通常HUDの保存/読込/backup復元/新規開始と表示先をREADMEに記録する。
- CLI `--save-scenario`は実戦報酬から育成・購入・装備・薬、snapshot、新Simulation/new process読込、継続戦闘と次報酬までを検証する。Godot `scripts/verify-save.ps1`は実main sceneのfield/body/ID/HUD復元、backup/破損primary、非戦闘境界、通常戦闘再開を確認する。
- 7A/B 5run性能履歴、最終max 294.623ms、P0 50ms超過は保持し、Phase 7E/Fで追加最適化しない。Node環境は変更しない。GUI実機性能/人手操作/最終バランスはPhase 8、Phase 9/10は後続。

## Phase 8C/D実装範囲

- 確定契約は`docs/design/phase8cd-mvp-balance-release.md`、履歴と受入表は`docs/roadmap/phase8-mvp.md`に記録する。8Cは通常fresh fieldからの戦闘/報酬/成長/装備/回復/guardian到達を検証し、8DはMVP候補の自動受入とWindows local配布をまとめる。
- balance scenarioは`practice_access=false`、初期5技能、Base/Job 1、感知/装備なし、通常walletから開始する。通常field enemy 4種とguardianのHP/数を試験用に変更せず、HP/XP直書き、無限MP、強制skill/tier、production auto healerを使わない。試験用request policyはCLI内に閉じ、PerceptionView/公開telegraph/自己状態を使う。
- 通常敗北で進行不能にならないよう、KO memberがいる戦闘外・cast/request解決後に限りHUDの「救援帰還」を使える。現在のreport/成長/所持品を維持し、敗北報酬は与えない。KOは1 HP/0 MP、健在者のHP/MPは維持し、partyをsafe campへ移動してRest、auto huntは停止する。戦闘中/練習中の救援は拒否する。
- Phase 8C/D当時はsave schema v1を維持した。現行schema v3と旧schema v1/v2のMND移行は`docs/design/phase1b-six-attributes-mnd-migration.md`を参照する。通常load/backup restore/new gameは現在Simulationがsave可能な境界でのみ受け付け、active combat/cast/pending request/practiceからの直接API呼び出しも拒否する。backup restoreはstage検証済みsnapshotと同じbytesを反映する。postcommit空間同期失敗の停止/復旧動線は維持する。
- release候補はrepo外の`D:\HealerDuty-MVP-8CD-2026-12-05`とZIPへ作成する。実測した依存ファイル、必要license/notice、README/build SHA/checksumを含め、ソース、開発ツール、ユーザーsave、ログ、secret、巨大binaryをGitへ含めない。GitHub release/tagや公開は対象外。
- `docs/roadmap/phase8-mvp.md`の受入表にCLI/core/Godot headless/syntheticと人手GUI/OS mouse/render FPSを分けて記録する。未実施は`NOT_RUN`とし、headless成功から人手受入を推定しない。過去P0/8A性能記録を維持し、追加最適化を行わない。
- Phase 9/10、本格Camp釣り戻し、クリック移動は後続段階とする。

### Phase 8C/D closeout

- 通常fresh fieldのbalance scenarioは実content/通常request/rewardで実行し、4種のsolo/pair・無支援/初期支援16 fixtureを再実行一致で確認した。同一replayを独立勝率には数えず、数値調整は不要だった。通常8体の報酬から育成・装備・薬・感知を進め、実通常progressionからguardian Victoryまで確認した。
- 敗北後camp救援はreport/成長/所持品を保持し、KOをHP1/MP0で帰還、健在者のHP/MP維持、Rest/auto hunt停止を行う。active combat/cast/request/practice中とpostcommit空間同期復旧中は救援を受け付けない。active combat中のload/backup/new game直接呼出拒否とbackup snapshot単一readは実main scene verifierで確認した。
- workspace test 260件、CLI既存11 modeとbalance scenario、Godot 7既存verifierとbalance verifierを自動受入対象とする。全結果・配布物・Phase 0〜8受入対応表は[Phase 8 roadmap](docs/roadmap/phase8-mvp.md)へ記録する。
- MVP local candidateは`D:\HealerDuty-MVP-8CD-2026-12-05`（47 files、117,254,112 bytes）と同名ZIP（41,721,881 bytes、SHA-256 `63293FCAAF2DE36E7696E2FE81082A6D43F2F95696E3522F052B083A09EF66EA`）。EXE SHA-256は`4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668`。EXE/PCK/GDExtension/VCRUNTIME sidecar、HOW_TO_PLAY、build/checksum、HealerDuty/Godot/Cargo license noticesを含め、source/project fileは含めない。release build source SHAは`3492f04c4536a3294700f6f2d8417d2e6cf3e6fe`。
- 展開ZIP headless smokeはisolated APPDATAでPASS、そこにはlogのみでsaveなし。EXE単体probeはPCK missingでexit 1。配布版のGUI保存/読込は`NOT_RUN`、source main-scene `verify-save.ps1`はPASS。
- Windows GUI目視、OS mouse、描画FPSと人間の面白さ/操作感は自動受入に含めず`NOT_RUN`としてREADMEの手動checkへ引き継ぐ。MVPの自動受入は手動受入の完了を意味しない。

## 生成物

- `target/`、`tools/godot/`、`godot/.godot/`、`godot/bin/`、`godot/export/`、その他のビルド・export出力を追跡しない。
- `Cargo.lock`、ソース、必要なGodotリソース識別メタデータは追跡対象とする。
