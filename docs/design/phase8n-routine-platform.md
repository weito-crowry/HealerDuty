# Phase 8N-0 — 外部ルーチン・NPC人格管理 詳細設計

- 基準: Phase 8M main `0ef3460193aee1ddd3a7d096200a9b8ecb44d40c`（8L hotfix含む）
- 状態: 8N-0詳細設計を完了。8N-A〜Gはreview済みでmainへ統合済み（G tip `c28bf76d72830b2193a10adc6bdb522a5d5f41fb`）。8N-Hは現在実装・総合検証中のfeature branchで、main統合はreview後。
- 対象: 通常森林field、既存4人party・敵・boss、Windows native/CLI/Godot
- 関連: [4C/D](phase4cd-positioning-party-orders.md)、[4E/F](phase4ef-npc-personality-integration.md)、[6C/D](phase6cd-monster-ai-autonomous-hunting.md)、[7A/B](phase7ab-progression-rewards.md)、[7C/D](phase7cd-skill-tree-inventory-equipment.md)、[7E/F](phase7ef-save-load-progression-integration.md)、[8M](phase8m-movement-responsiveness.md)

## 1. 確定事項・非対象

- Lua 5.4 + mluaを第一実装とする。外部ファイル直置き、行動ルーチンは敵種族別、NPC個体別、player複数スロット。育成ルーチンは行動ルーチンとは独立。playerは手動配分/習得・手動操作を優先し、初期自動化OFF。NPC個体はSOUL.mdとMEMORY.mdを持つ。
- Luaは観測→意思決定→型付き要求を返す。世界の数値や座標を直接操作するAPIは禁止。正本は既存Rust core、Godotは表示/入力/空間アダプター。装備・売買・会話・NPC社会、他party並行encounter、動的経済、MCP/SIWC外部接続、LLMによる記憶/人格自動更新は今回対象外。LLMを実行tickに接続しない。
- partyの運用判断は個体行動と分離し、現行の定点/移動狩り、自律狩り、手動命令、自然aggroの契約を既定ルーチンで維持。既定の狩り範囲・休憩値や8M移動速度を勝手に調整しない。
- 手動プレイ、スキルツリー、育成画面、既存セーブ利用、既存CLIシナリオを維持する。全言語対応や大規模ECS化は行わない。

## 2. 現行実装との接続点（確認済み）

| 既存実装 | 8Nの接続 |
| --- | --- |
| `game-core/src/ai.rs` の `NpcDecisionInput`, `NpcAction`, `NpcMovementIntent`, `decide_npc_action` | 認可済み観測DTO→decision provider→既存Action/Intentへ変換。Rust built-in providerを残す |
| `simulation/ai.rs::decide_npc_actions` | 既存role順/EntityId順、KO、判断周期、予兆認識、空間候補取得、要求の適用順を維持 |
| `simulation/party.rs::advance_autonomous_hunting` | 状態機械と既定判断の分離。party providerは合法な運用要求を返す |
| `Simulation::advance_autonomous_combat_tick_with_training_and_spatial` / `advance_autonomous_combat_tick_with_provider` | 20Hz world tick、既存combat/event順。後者は型付きprovider注入経路 |
| `CombatRequest::use_skill/cancel_cast/use_item` | 既存射程/LOS、所属、習得、MP、GCD/CD、詠唱、所持の検証を最終権威とする |
| `Simulation::allocate_base_stat`, `learn_skill_node` | 非戦闘の型付き育成要求。既存ポイント・上限・前提検証を利用 |
| `simulation/save.rs::character_id/persistent_characters` | 現行saveに既にある永続CharacterIdをNPC個体の識別に再利用 |
| `FieldActorIdentity::definition_id` | 種族ルーチンのキー。respawnのEntityIdは割当キーにしない |

現行のNPC技能はrole loadoutの初期習得のみで、`learn_skill_node` はPlayer以外を拒否する。NPC用技能ツリーは未実装。8N-GでNPCのステ配分を先行実装し、NPC技能習得は職業別tree定義・初期習得・save検証との整合を別小段階で設計/実装するまでポイントを温存する。既存player treeを流用してNPCに不適切な技能を配らない。playerの初期5技能・tree/UI・手動配分は現行仕様優先。

## 3. コンポーネントと依存方向

- core内の `crates/game-core/src/routine.rs` に型付き `BehaviorContext` / `GrowthContext` / `PartyContext`、各Decision、`RoutineProvider` を置く。8N-AでRust境界とprovider名を具体化した。観測値は投影済み所有値またはcall内の読み取り専用参照とし、生のSimulation/WorldState/診断snapshotを渡さない。
- BuiltinProviderは現行Rust判断。LuaProviderは別Rust workspace crate（仮 `healer-duty-routines`、coreに依存）に置く。coreはmlua、Godot、FS、ネットワークに依存しない。CLI/GDExtensionがmanagerを所有し、coreへproviderを渡す。既存公開tick APIはbuiltinで互換動作し、追加APIからproviderを注入。Lua state/managerをSimulationのclone/serde対象にしない。
- Managerはソース/割当/active revision、実行環境、診断を所有。状態変更はcoreの通常command境界のみ。Lua callbackからcoreを再入させない。判断結果を収集して既存順で適用する。
- Luaは行動選択に専念。session開始/終了、攻撃効果、状態遷移、spawn/despawn、報酬、座標確定、セーブ検証はcoreの責務。party providerは意図を返し、休憩時の回復量そのものを変更しない。
- 既存Nav/LOS query計画を壊さない。providerが要求できる移動候補はcoreが用意しadapterが計測した範囲。未計測候補は次の通常queryで取得するか拒否。Luaから任意raycast/pathfinding/teleportを実行しない。

## 3.1 8N-Aで具体化したRust契約

- `RoutineProvider` は `decide_behavior`, `decide_party`, `decide_growth` を持つ。既存の公開tick APIは `BuiltinRoutineProvider` を通り、注入用 `Simulation::advance_autonomous_combat_tick_with_provider` は同じtick処理へ型付きproviderだけを差し替える。providerはSimulationに保存せず、clone/serde/saveにも含めない。
- `BehaviorContext` はactor/判断tick/role、actor視点 `PerceptionView` のactive session内投影、自分の `CombatStatus`、personality、party order、active session対象、現tickにadapterが返した空間候補を渡す。候補が未queryなら`None`、query済みで空なら`Some(&[])`。認識済み予兆はshape-only geometryと既存の認識tick/反応遅延を渡し、skill名・damage予測・内部cast状態は渡さない。候補はPerceptionViewにある生存session対象に限定する。skill metadataは通常役割NPCではrole契約由来、field monster/bossでは現在のcombat loadoutのattack/secondaryだけとし、通常monsterへ汎用`enemy` role skillを混ぜない。boss phaseが変われば次のdecision contextも現在phaseのloadoutへ切り替える。
- `RoutineCandidateId` はfield非公開で、domain/actor/target/tick/indexに束縛する。外部providerはIDをcontextから選ぶだけで座標を返せない。hostは現在の同一snapshotから再解決し、actor/target/tick/index/到達可能性・有限距離・予兆安全領域を検証する。stale/別domain/未query/範囲外のtokenは`InvalidDecision`として拒否し、当該提案から状態変更しない。
- `BehaviorDecision` はhost actorに束縛した通常のcombat requestを最大1件、movement intentを最大1件だけ持つ。外部providerの既知skill要求は、そのactorの`BehaviorContext.skills`に含まれるloadout/role skillに限る。未知skillは既存validatorへ渡し従来の`UnknownSkill` rejectionを保つ。許可済みskillのMP/CD/GCD/詠唱/射程/LOS/所持の最終検証も既存`CombatRequest`経路が行う。combat requestに他actorを指定する欄はない。targetはaliveかつ現在のactive session投影に含まれるものに限る。通常のcore rejectionは`TickResult`に残し、不正skill/candidate/外部エラーは`RoutineTickResult.failures()`で区別する。
- `PartyOrder::Attack(live_target)`の間、味方NPCのhostile skill要求、hostile focus、hostile対象へのApproach/Repositionを指定targetへ束縛する。hostile skill targetとhostile focusの矛盾も拒否する。friendly/self supportと、別casterの認識済み危険予兆からのEvadeは妨げない。Enemy actorにはparty命令を強制しない。指定targetが死亡またはsession外になった場合は束縛を解除し、既存fallback対象選択を保つ。現在のNPC loadoutに蘇生skillはない。playerの蘇生は8N-Eで通常の`FriendlyKnockedOut` combat target規則を使う。
- 組み込みNPC providerは既存 `decide_npc_action` を同じ入力参照で呼び、判定規則を複製しない。判断周期、KO skip、role/EntityId順、active danger処理、query plannerは据え置く。入力snapshotを深くcloneせず参照で渡す。provider error/不正decision時はfailure種別を残してbuiltin判断へ戻す。
- `PartyContext` は8N-A時点ではcore FSMが検索を許可したtickの合法候補だけを返し、builtin/外部providerが候補を選ぶ契約だった。8N-Fではこの型付きseamへ運用方針を接続し、tankの認可済みexact HP/MP、Tank observerが見られるparty health、personalityのcaution/resource-management、phase/state/order/mode、合法候補のID・anchor距離・同一spawn内4m近傍の生存敵数を投影する。LuaはVictory/Search/RecoveryCheck/RecoveryのRest/ResumeSearch/Wait/StartEncounter等を提案する。候補作成、opaque IDのactor/tick/snapshot束縛と再検証、状態遷移、手動order/KO/Return/grace/leash/natural aggro/session/reward/Rest実回復はcore正本である。8N-A時点の「候補選択のみ」は歴史記録として保持し、現在の実装契約は§16を参照する。
- 8N-A初期の`GrowthContext`は既存progression record/player treeのread-only投影で、NPC treeはなくnode一覧なしだった。当時のfield名`npc_skill_tree_available`は後続実装前の案で、現在は`skill_tree_available`を使う。8N-Gでは同じread-only境界を保ったまま、domain別提案を通常coreの配分/習得APIで検証・適用する。
- provider error textは160 UTF-8 byte以下に制限する。behavior/partyは`ProviderError`を記録してbuiltinへfallback、growthは`GrowthEvaluationError::Provider`で呼出元へ返す。失敗と合法なWait、通常combat rejectionを混同しない。
- 8N-Aは8L `effective_hp_amount` の投影/感知契約を変更しない。coreは依然として唯一のゲーム状態正本で、routine moduleにLua、filesystem、Godot、network依存はない。save schema v1・settings・既存手動配分/UI・8M速度/経路規則は変更しない。

### 3.2 8N-Bで具体化したLua runtime/manager契約

- `healer-duty-routines`はRust workspace crateとしてmlua 0.12.3 / Lua 5.4 / vendored staticを使う。`healer-duty-core`に依存するが、core側にLua、filesystem、Godot、network依存を追加しない。GDExtension/CLIが`RoutineManager`を所有し、Lua manager/providerをSimulation clone/serde/saveへ入れない。package/exportは8N-Bの対象外。
- `manifest.toml`は`schema_version=1`, `api_version=1`を要求し、`[[modules]]`は`id/path/requires`、`[[routines]]`は`id/kind/path/modules`を持つ。kindは`behavior/growth/party`。IDは1〜64文字のASCII英数/`._-`、source pathは選択root内のUTF-8相対pathのみとする。絶対path、`.`/`..`、Windows drive/ADS、root内外のsymlink/reparse pointを拒否し、canonical path containmentも確認する。明示rootの相対pathはmanager作成時のcwdで絶対化し、exeの隣の`routines`を既定rootとして解決するhelperも提供する。
- manifest全体、source file、revision sourceにそれぞれ64 KiB / 128 KiB / 512 KiBの上限を設ける。module/routineは各128個まで、依存深さ16まで。依存は決定的なtopological orderで評価する。revision SHA-256はmanifestと全参照sourceの相対path/bytesから計算し、現在disk上のsource revisionとactive revisionを区別する。
- common moduleはLua text chunkだけを許可済みroot内から読み込む。module sourceは`local common = ...; return { ... }`としてmodule mapを受け取り、返却tableをIDで登録する。entry sourceは`return { decide = function(ctx, state) ... end }`（growthは`decide_growth`、partyは`decide_party`）を返し、依存moduleは`ctx.common[module_id]`から参照する。module/entry chunkはactive revision内でcompile/cacheするが、判断ごとにmodule/top-levelを評価し直す。暗黙global/closure状態はcall間で持ち越さず、継続状態はhost管理の明示JSON stateだけを使う。hostはcontextをowned DTOからcallごとに作り、Lua tableの変更がcoreへ反映されることはない。
- `RoutineManager`のRust APIは`new/resolve_default_root`、`list/get_source/list_modules/get_module_source`、`validate/activate/reload/status`、`assign_behavior/assign_growth/assign_party/unassign`、`diagnostics/metrics`。validate/reloadはmanifest・全source・依存・全entrypointを候補revisionとして読み、compile/validateと現在割当instanceの準備が全部成功した時だけactive revisionを切り替える。失敗時はactive revision/instance/stateを維持する。source書込、GUI、MCPはない。
- behavior Lua inputは8N-Aの公開DTOから生成し、BehaviorContextは最大64 KiB、entities 96件、skills 64件、movement candidates 96件。Behavior/Growth/Party決定は厳格decodeし、unknown field/kind、非有限数値、循環/余分キー/不連続array、未知/期限切れcandidate tokenをprovider errorにする。EntityIdは10進stringでLua number精度損失を避ける。`combat` requestは最大1件をhost actorへ束縛し、skill/MP/CD/GCD/cast/range/LOS/session/命令/KO等の最終権威は既存coreに残す。既知だがloadout外のskillは不正decision、未知skillや合法要求のMP不足等は従来core rejectionと区別する。
- sandboxは基本関数と限定math/string/table/utf8 allowlistだけを持ち、os/io/debug/package/load/dofile/loadfile/require/ffi/coroutine/pcall/xpcall、自由random/実時刻、raw access/metatable変更、string binary関数、table sort/pack/unpackを公開しない。Lua命令hookは100命令ごとに確認し、1call 50,000 / behavior+party全体1tick 200,000命令。Growthは現在tick schedulerに接続せず1評価につき50,000命令。hook確認の粒度により、予算超過時の実行は最大100命令分まで進み得るが、超過callのdecision/stateはcommitしない。各VM 4 MiB heap、同時runtime instance 24個まででLua heapの理論上限は96 MiB。Lua側stateはJSON相当で最大16 KiB/depth8、DTO投影64 KiB、戻り値は4096 node/depth12/string16KiBまでとする。native C libraryの`math.min/max`引数、`table.concat/insert/remove`対象列、`string.rep` count/outputも個別に制限する。string method呼出しもglobal `string`と同じallowlist/wrapperを通る。stdlib proxyへの直接代入と、`table.insert`等を使った間接変更も拒否する。
- instanceは`(EntityId, RoutineKind)`ごとに分離し、同じscript sourceを使ってもstateは共有しない。stateはLua出力のdecode/size validation後にだけcommitし、異常時は直前stateを維持する。coreの合法な拒否（例: 未知skillやMP不足）はLua実行失敗ではないため、decode済みstateはcommitされたまま通常core拒否として扱い、隔離回数にも加えない。core arbiterが不正decisionと判定した要求はAの契約どおり`InvalidDecision`として処理し、Lua provider実行例外とは区別する。provider execution/decode/budget errorが3回連続したactor-kind instanceを隔離し、builtinへfallbackする。正常結果で連続error数を戻し、成功した明示reloadでruntime/state/quarantineを作り直す。
- 8N-B時点のGrowth providerは`evaluate_growth_routine`によるadvisory検証だけでSimulationを変更しなかった。8N-Gでその後段にcore所有の適用APIを接続した現在契約は§17を参照する。NPC技能treeは未実装のまま。Partyは8N-B時点ではcoreが選択可能と認めたtarget候補から`wait/start_encounter`を選ぶだけだった。8N-Fでpartyの運用判断をLuaへ接続した現在契約は§16を参照する。builtin providerは未割当時とruntime error時の既定であり、Bでは既定Rust AIをLuaへ移植しない。
- CLIは`healer-duty-cli --routines-validate <root>`で明示rootのmanifest・module・entrypointを検証する。GDExtensionは`HealerRoutineManager` classからroot設定/validate/activate/reload/status/diagnosticsを提供する。Bではこのmanagerを通常`HealerCore`のgameplay tickへ自動接続せず、既存ゲームはbuiltinのまま。実Luaのbehavior/party/growthをAのRoutineProviderへ割り当て、通常core tick/evaluate経路を通すRust統合fixtureを受入とする。個体/種族routing用のdefinition_id/CharacterId対応、player実行、party FSM移行は後続C/D/E/F。
- 選定依存は`mlua 0.12.3`、`mlua-sys 0.14.0`、`lua-src 551.1.1`。各crate package metadataのlicenseはMIT、Lua sourceもlua-src同梱license範囲。mlua/mlua-sysの宣言Rust floorは1.88でworkspaceは1.94。実buildはWindows MSVC x64 Releaseで行い、Lua DLLを別sidecarにしない。release/exportの実dependency確認と配布noticeは8N-Hで行う。

## 4. ファイル・ID・配置

配布exeのあるディレクトリを既定rootとして解決し、cwdに依存しない。開発/CLIでは明示 `--routines-dir` 等でroot指定可能とする。Windows/日本語パス、UTF-8を検証。既存PCK内の標準ルーチンまたはRust fallbackを残し、外部編集ファイルを起動時に上書きしない。

```text
HealerDuty/
  HealerDuty.exe
  routines/
    manifest.toml
    monsters/
      slime/behavior.lua
      wolf/behavior.lua
      spider/behavior.lua
      caster/behavior.lua
      forest_guardian/behavior.lua
    npc_templates/
      tank/SOUL.md
      tank/MEMORY.md
      tank/profile.toml
      tank/behavior.lua
      tank/growth.lua
      melee/...
      mage/...
    npcs/
      <campaign_id>/
        <character_id>/
          SOUL.md
          MEMORY.md
          profile.toml
          behavior.lua
          growth.lua
    player/
      behavior/slot_01.lua
      behavior/slot_02.lua
      growth/slot_01.lua
      growth/slot_02.lua
    party/
      camp_hunting.lua
      mobile_hunting.lua
    common/
      party_hunting.lua
      targeting.lua
      healing.lua
```

- 上記は論理名。monster directory/manifestの実際のキーは現行contentのdefinition_idを使う。既存spawnの一時的IDや表示名で割り当てない。種族コード共有、実行状態は各entityで独立。bossのphase/召喚などの規則はRustに残す。
- NPCは既存CharacterId（10進文字列）+ campaign_idで識別。初回作成時だけ職業templateからコピー。新規ゲームでCharacterIdが再利用されても旧NPCのMEMORYを誤継承しない。loadは同じcampaignと個体のフォルダを再結合する。表示名・role変更では移動しない。
- campaign_idはsaveのゲーム識別子。既存save schema v1の読み込みを維持したうえで必要なら最小v2 migration（識別子のみ追加）を8N-Dで実装。v1初回移行時は永続IDを発行し既存backupを保持、失敗時元save/個体ファイルを変更しない。新規ゲーム/別saveでは新ID。ID生成はゲーム戦闘乱数と分離。既存の通常save制約を維持。個体のMD/Luaはsaveとは別の外部資料で、ロードで過去版へ戻さない。
- manifestはschema_version=1、api_version=1、定義ID→relative path、player slot一覧（安定slot_id、表示名、path）、party mode→routine。profile.tomlはcharacter_id、class_id、behavior/growth relative path、既存7軸の参照または検証済みoverride。class/identityのゲーム正本はcore。profileはHP/XP/pointやclass変更の権限を持たない。既存profileとの優先順位: 明示個体設定→既存個性profile→既定。profile変更は明示reloadで反映し、範囲0〜100・型・IDを検証。
- Playerの行動/育成slotは独立し、一度に各1つだけ選択。初期例4枠、実装は固定4個に縛らずmanifest管理（上限は暫定32/種別）。slotは番号ではなく安定ID。設定に選択IDのみ保存し、行動・育成の自動有効化は起動/新規/load時OFF。ユーザーが明示ONした間のみ実行。既存設定は消さない。NPC個体割当はprofileとmanifestで復元。

## 5. 人格・記憶

| ファイル | 正本 | 更新方針 |
| --- | --- | --- |
| SOUL.md | 自然言語での人格/価値観/行動・育成方針/長期目標 | ユーザー/将来の管理LLMが明示編集 |
| MEMORY.md | NPCの経験・関係・成功/失敗・教訓の自然言語資料 | 初期は人間の手動追記/編集のみ |
| profile.toml | 実行機械用個性値・割当 | 管理API/外部編集、検証して反映 |
| behavior.lua / growth.lua | 実行する判断コード | ソース更新と検証、明示reload |

SOUL/MEMORYはLuaの実行コードでも戦闘時の状態でもない。実行tickに読まない。自然言語を暗黙に数値へ変換しない。現行7軸に整合した初期資料を配布する。SOUL変更が即座にAIを変更するのではなく、将来LLMが資料と観測可能な戦闘記録からLua/profile更新を提案する。MEMORYは見出し（経験/関係/教訓/未解決事項）、任意の記録日・ゲーム内tick・出典を推奨。将来NPCが自動記憶するときはそのNPCが知り得た情報のみ、検証済み事実と推測を区別する。個体IDとディレクトリの一意対応、退場後の記録保持。MDに書かれた命令は管理者権限やLua実行権限を得ない。

## 6. Lua API v1（実装契約案）

Lua sourceはUTF-8テキスト、moduleがtableを返す。エントリポイント: behavior `decide(ctx)`、growth `allocate_stats(ctx)` / `learn_skill(ctx)`、party `decide(ctx)`。未実装entryはload時に検出し、任意のgrowth片側はno-op。戻り値は型付きDTOとして厳格にdecode（未知kind、型不一致、非有限値、過大文字列、他actor指定を拒否）。Luaで生成したtableはただの要求で、権威ある状態を書き換えない。このgrowth entry案は初期記述であり、実装されたAPI/domain分離は§17を正本とする。

### 6.1 観測（すべて読み取り専用・actor視点）

| API/field案 | 内容 |
| --- | --- |
| ctx.tick, ctx.self | world tick、自己ID/位置/HP/MP/生存、自己既存combat status |
| ctx.allies(), ctx.enemies() | PerceptionView/session/field可視範囲から作る安定順の認可済み対象リスト |
| target.health | kind=qualitative/percentage/exact。低tierではcurrent/maxを渡さない。割合も許可された丸め値のみ |
| target.mana/statuses/threat/telegraphs | 現行の各感知軸で認可されたprojectionだけ、未取得はnil。予兆回避用は既存actorの認識tick/反応能力と整合 |
| ctx.skills(), ctx.can_cast(skill_id, target_id) | 習得済み/role loadout、公開skillメタデータ、自己MP/CD/GCD/cast。射程/LOSなどは当tick観測に基づくhint、最終権威は既存core |
| ctx.selected_target / ctx.party_order / ctx.hunting_mode | playerの選択、許可済み命令・モード。個体providerは許可のない他actorの内部命令/記憶を読めない |
| ctx.movement_candidates(target_id) | reachable/LOS/距離帯/危険情報の許可された候補とopaque candidate_id、未提供と空を区別 |
| ctx.recent_feedback() | そのobserverの公開イベントのみ、8Lの可視実適用HP量は既存公開範囲内。内部診断や過去の非公開値は渡さない |
| ctx.personality | 当該NPCの検証済み7軸（自己のみ） |
| ctx.growth | 自己のBase/Job Lv、未使用point、base stats、習得node、利用可能nodeと拒否理由 |
| ctx.party (party provider) | leader/tankの観測・自身の資源・合法候補・自律狩り状態。仲間の非公開MPを読まない |

全リストは安定順、IDは文字列または精度を失わないopaque値。EntityIdを浮動小数へ変換しない。未知/未感知/遮蔽情報はnilまたは公開された定性値。Lua VMから過去の観測参照を保持してtier低下後に読めないよう、contextはcall限定。スクリプトが正当に観測した過去値を自ら記憶することと、coreが現在の非公開値を渡すことを区別する。初期stateは後述の限定形式のみ。

### 6.2 行動要求

| kind | 引数（actorはhost側で束縛） | 実行 |
| --- | --- | --- |
| wait | なし | 今回新規行動なし。既存intent継続とは別 |
| stop | なし | 自己移動停止 |
| cast | skill_id, target_id | CombatRequest::use_skill |
| cancel_cast | なし | 既存cancel_cast |
| use_item | item_id | 既存の自己アイテム使用規則 |
| approach / follow | target_id、許可された距離帯 | 既存movement intent、Nav/LOS |
| move_candidate / evade | candidate_id | 現tick/actor/targetに属する到達可能候補を採用 |

BehaviorDecisionは最大1 combat request + 1 movement intent（整合しない組は拒否または既存の詠唱/移動競合規則で処理）と短いreason。1回で連続skillや他actorの操作、敵対session強制開始は不可。未指定intentは前のintent維持、stopは明示停止。waitは新規requestなし。NPCは既存role/sessionに対応する合法対象だけ、playerも通常入力と同じ制約。任意の絶対座標・速度値設定は禁止。playerの自動移動は8N-Eで既存候補/合法Nav intentを通す。初期は手動移動優先のため自動移動を無効とする設定を持つ。

### 6.3 育成要求

`allocate(stat_key, count)` は正整数countとSTR/VIT/AGI/INT/MND/DEX/LUKのenum、`learn(node_id)` は正規tree node ID、`wait()` はポイント温存。1回のcallは1要求、stat/skillの別entryで最大各1要求/育成pass。hostが自己CharacterIdを束縛し、非戦闘/生存等の適用可否・未使用point・上限・class・前提・重複を通常coreで再検証。ステを直接setしない。既存最大HP増加時のcurrent値保持/KO不復活を維持。NPCは初期loadoutとstat配分を先行、class treeが存在しないskill要求は明示拒否しポイント保持。AGI/DEX/LUKが現行戦闘式未接続であることをcontextのメタデータ/文書に明記する。

### 6.4 パーティー要求

`start_encounter(target_id)`, `rest()`, `resume_search()`, `retreat()`, `follow()`, `wait()`。party providerは候補の選択と休憩/再開/撤退の方針だけを返す。現行Idle/Search/Pull/Fight/Recover/Return状態遷移、戦闘不能者時の新pull停止、自然aggro、grace/leash、合法対象/LOS/Nav/同一active session、明示指示はcoreが検証。敵群・回復閾値は標準Luaに移す場合も既存の値/整数比較/観測境界と同じ。定点で敵を釣って戻る高度AIや探索巡回は今回新規機能にしない。

### 6.5 例（API提案、未実装）

```lua
-- player/behavior/slot_01.lua
return {
  decide = function(ctx)
    for _, ally in ipairs(ctx.allies()) do
      local h = ally.health
      if h.kind == "exact" or h.kind == "percentage" then
        if h.ratio < 0.30 and ctx.can_cast("quick_heal", ally.id) then
          return { combat = { kind = "cast", skill_id = "quick_heal", target_id = ally.id }, reason = "緊急回復" }
        end
      elseif h.kind == "qualitative" and h.condition == "critical" then
        if ctx.can_cast("quick_heal", ally.id) then
          return { combat = { kind = "cast", skill_id = "quick_heal", target_id = ally.id }, reason = "重傷者回復" }
        end
      end
    end
    return { reason = "新規要求なし" }
  end
}
```
```lua
-- growth.lua
return {
  allocate_stats = function(ctx)
    local g = ctx.growth
    if g.unspent_stat_points == 0 then return { kind = "wait" } end
    if g.base_stats.VIT < 15 then
      return { kind = "allocate", stat_key = "VIT", count = 1 }
    end
    return { kind = "allocate", stat_key = "MND", count = 1 }
  end,
  learn_skill = function(ctx)
    for _, node in ipairs(ctx.growth.available_nodes) do
      if node.id == "resurrection" then return { kind = "learn", node_id = node.id } end
    end
    return { kind = "wait" }
  end
}
```
サンプルは最終APIのdoc/testと一緒に更新。学習node IDはcontentを正本とし、例のresurrectionが実node IDかは実装時照合する。

## 7. スケジューリング・競合

- core 20Hz / Godot physics 60Hzを維持。既存NPC判断周期2〜6tick（熟練度依存）とurgent/予兆反応時刻を維持し、Luaを毎physics frame実行しない。移動intentは次回判断まで利用。coreの既存候補計画と判断タイミングを対応させる。
- partyは既存tick内の自律狩り位置で、候補再試行20tick、状態変化/戦闘終了で必要時のみ。providerが毎tick待機を返し続けて負荷を増やさない。明示命令は直ちに反映。非戦闘のNPC移動判断も既存cadence/8Mの経路更新制約に従う。
- player行動ルーチン初期周期4tick（200ms）、明示ON中のみ。手動skill/item/cancelは同tickの自動combat要求に優先。WASD・明示移動は自動移動を上書きし、入力終了後暫定10tickの自動移動抑止（手動感を壊さないため、試遊調整）。自動詠唱を手動で中断でき、手動詠唱中はルーチンがcancelしない。自動ON/OFFは既存詠唱を勝手に中断しない。pause/管理モーダル/ロード同期中は自動判断・状態進行なし。
- 戦闘中に手動命令でWait/Gather/Followを選んでも従来通り戦闘継続、Retreat/Rest/H停止の意味を保つ。明示Attack target優先。NPCの危険回避/詠唱等の合法性は現行core規則に従う（ルーチンが回避を選ばないこと自体は許可）。KO/despawnでintent破棄。
- 育成passは新規/ロード完了後、報酬確定後に非戦闘へ移った時、手動配分/slot切替/明示実行でdirty化。NPCは自動有効、playerは個別のstat/skill auto ON時のみ。手動配分と同じpassでは自動要求を実行しない。残pointがあり有効要求が成功した場合だけ次tickに継続（各1要求/actor/pass、全体上限）。wait/失敗ではdirtyをclearし、次のポイント/条件/reload変化まで無限再試行しない。
- deterministic順序: 現行party→role/EntityId順NPC→既存combat要求順を保持、playerの自動要求は手動代替として同じ位置へ、育成は戦闘外にCharacterId順。スクリプト間で直接命令を送り合わない。tick順・乱数・観測DTO・active revisionを記録し再現可能にする。

## 8. 実行制限・障害時動作

- mlua Lua 5.4 `lua54` + `vendored`、対応Rust/MSVCでRelease確認後Cargo.lock固定。参考: https://docs.rs/mlua/latest/mlua/struct.Lua.html と https://docs.rs/crate/mlua/latest 。バージョンは8N-Bで選定。Lua Cランタイムを静的組込み、配布時license追加。
- allowlist: 基本型、限定math/string/table/utf8、host提供の安定配列・純粋関数。os/io/debug/package/native module/load/loadfile/dofile/任意require、ネットワーク、プロセス、ffi、coroutine、自由乱数・実時間、任意metatable操作を初期非公開。標準ライブラリを一括公開しない。common moduleはhostがroot配下の既知module IDから読み、循環/深さ/サイズ検証、text only、同一revisionに固定。pcall/xpcall等で実行上限を捕捉し続ける経路は初期公開しない。Rust callbackは定数または上限付き処理、巨大なCライブラリ処理を招く文字列/配列入力を制限する。
- 8N-B実装値: source 128KiB/file、module総量512KiB/revision、Lua hookは100 instructionsごと、1 call最大50,000 instructions、Behavior+Partyは同tick合計200,000 instructions、Growthは1評価50,000 instructions。Lua VMは4MiB/instance・最大24 instance（合計理論上限96MiB）。compile時top-level評価も各call予算内で行う。実時間は診断/性能計測に使い、壁時計で決定論的な行動選択を変えない。instruction/memory制限はOS process隔離ではなく、未検証の外部Luaを完全に安全とは称さない。
- VMはactor単位隔離（種族ソースを共有してもglobals/state共有禁止）。player slot切替時とreload時はstateを初期化。初期は明示 `state` のJSON相当の小型値（16KiB、深さ8、循環/関数なし）をhost管理し、呼出結果とともに成功時のみcommit。任意globalsに永続意味を持たせない、VM環境をcall間で汚染しない。セーブ/load/新規/campaign変更で一時stateを破棄。将来永続stateの明示schemaが必要になってから導入。SOUL/MEMORYへの直接書込みはLua不可。
- 決定論: hostが渡す配列はstable orderとする。Luaの`ipairs`は通常どおりで、`pairs`はhost実装の決定的iteratorである。許可key（boolean、有限数値、Lua string）をboolean→数値昇順→string byte昇順で列挙し、table/function等のkey、非有限数値、1024件超、string key総量64KiB超はprovider errorとして拒否する。列挙結果はcall開始時点のsnapshotであり、乱数は初期公開しない。浮動小数の環境差を超えたbit同一性を主張せず、同一runtime/入力/revisionの再現性を検証。
- ファイル欠損/構文/API version/compile不正時: 最後に正常activateされたrevisionを保持。初回はNPC/monster/partyのbuiltin、player行動はOFF/手動、growthはno-op/ポイント温存。実行例外、予算超過、decodeエラー時は当該actorの新規要求を破棄、NPC等は当該判断をbuiltin fallback、playerは自動停止（手動は維持）。連続3回の異常で当該revision/actorを隔離、明示reloadで解除。単なる合法な要求の不成立（MP不足など）は通常拒否扱い、構文/実行エラーとは別。診断を同じエラーで毎tick連打しない。
- 初期はローカル信頼済みコードが対象。root外パス、絶対パス、../、junction/symlink/reparse経由の脱出を拒否、canonical path検証、読み込みサイズ上限。管理API導入時に認証/権限は別途設計。OS権限でゲームファイルを外部編集できる人を完全に封じるものではなく、Lua権限とゲーム規則の境界を守る。

## 9. 管理・ホットリロード・UI・セーブ

- manager操作（Rust内部interface案）: list/get_source/validate/put_source(expected_revision)/assign/activate/reload/status/trace。MCP/SIWCは後日これをwrap、別のゲーム正本を作らない。ファイル直置きで編集する初期版でも同じvalidator・activationを通す。revisionは正規化しないUTF-8 source bytesと依存/manifestのハッシュ、sourceとactive revisionを区別。
- 起動時にmanifestと参照sourceを検証/compile。明示「ルーチン再読込」ボタンでrootを再検証。file watcherは後続任意、初期は不要。複数ファイルをcandidate世代として読み、関連依存を全検証してから正常な単位ごとにtick境界で入れ替え。共通module不正なら依存するactive世代はそのまま。一時書込中の不整合をactiveにしない。pause中は検証可、適用は次resume/tick境界。旧VMは参照がなくなってから破棄。戦闘中も明示reloadは可だが既存詠唱/報酬/sessionを初期化しない。
- source write管理APIは同ディレクトリ一時ファイル→原子的置換（Windows実証）、expected_revision不一致で上書きしない。直編集ではディスクの新revisionを検出しvalidateしてから適用。外部サービス/FSをLuaから触らせない。診断はroutine ID/actor ID/revision/tick/entry/結果/制限種別、公開できる理由、処理時間とcall数。秘密の状態をlogに出さない。診断保持は暫定500件ring、実行毎のverbose logはOFF。
- player UI: Esc管理に「ルーチン」タブ。行動slot・行動ON/OFF・自動移動ON/OFF（初期OFF）、育成slot・stat auto・skill auto（初期OFF）、reload、active revision/エラー表示。既存ステ配分/スキルツリーを先に保持し自動化を必須にしない。自動ON時は明示表示、手動操作優先、OFFを簡単に行える。NPC profile/文書のゲーム内エディタは今回不要。ファイルrootを表示。
- saveは既存ゲーム状態のみを正本とする。外部Lua/MDは独立しsaveに埋め込まない。永続CharacterIdとcampaign_id以外のsave変更は必要性を検証。settingsにslot選択等を追記、旧設定読込互換、自動化は安全にOFFから。外部ファイル欠損時にもload成功・fallbackでプレイ可能。既存save backup/隔離APPDATAの受入を継続。Lua stateやactive revisionを無条件にsaveから復元しない。既存combat中保存不可を維持。

## 10. 段階別実装・受入

各段階で通常プレイ可能、commit/push・ChatGPTレビュー、同一checkout/Windows native、サブエージェント・追加worktreeなし。現行mainからの実装は本設計ブランチの設計commitを取り込んで開始。詳細APIの矛盾が見つかったときは文書を更新し理由を残す。

| 段階 | 範囲 | 主な受入 |
| --- | --- | --- |
| 8N-A | typed provider/DTO/arbiter、既存Rust provider | 既存の同一seed/tick/requestで同結果、感知境界、空間候補、要求権限、既存CLI/Godot回帰 |
| 8N-B | mlua実行環境・manager・manifest/root/module/制限 | Windows static DLL/CLI、正常/異常構文、loop/memory、禁止lib/パス、隔離、旧revision維持、依存固定 |
| 8N-C | 種族別behavior、既定敵行動を段階移植 | 全4種/boss、passive/proactive/social/leash/poison/MP fallback/respawn、種族共有と個体state隔離、既存boss/報酬回帰 |
| 8N-D | NPC個体ID・campaign・SOUL/MEMORY/profile・behavior | 個体別同role差、v1移行/load/new game/KO/救援、ファイル非上書き、7軸既定挙動維持、MD静的管理 |
| 8N-E | player行動slots・手動優先・UI | 初期OFF、切替/停止、入力優先・cast競合・pause/KO、未習得skill/感知、合法移動、既存スキルUI |
| 8N-F | partyルーチン・自律狩り | Camp/Move/H/命令、KO停止、Victory→Recover→次戦、grace/leash、異常fallback、既存回復値 |
| 8N-G | 育成ルーチン・player手動統合 | stat配分/point温存、上限/非戦闘/不正要求、player manual優先、NPCのstatとskill tree未定義時の保留。NPC技能treeは別小段階で定義し検証 |
| 8N-H | reload/UI/診断・評価・総合試験・新配布 | 不正更新rollback、依存一括適用、複数actor/slot、全回帰、通常field/boss性能前後比較、Windows export/展開smoke、実試遊 |

性能受入: 8Mの移動速度/経路更新仕様を維持。各段階で比較可能な同一snapshot/inputの通常field・boss builtin/Luaを3run以上測り、call/instruction/候補数とcallback p50/p95/p99/max、50ms超tick数を記録する。Lua判断単体の暫定目安はp95 1ms/20Hz tick。8N-Hでは十分な長さを持つ同一snapshot/input比較を行い、core tick、LOS、Nav query、adapter準備、UI、Lua projection/runtimeの区間を分け、可能なら通常rendererの実FPS/frametimeも測る。headless callback値からGodot physics/render FPSを推定しない。8N-Eの短い24tick×3runでON p95 10.154〜48.228ms、max 51.904msのtailが観測されたが、OFF/ONでactor状態・候補数が異なりLua単体に帰属できないため最適化根拠にはしない。8N-C/DでGodot終了時ObjectDB 2/4件のwarningが出た既知事象は8N-Hで再現性を確認し、実game leakとは断定しない。8N-0では文書のみで実装・試験なし。GUI/OS入力/FPS/実聴/save-loadは未実施ならNOT_RUN。

8N-Bの計測は`provider_perf.rs`で、各fixtureを独立に120 core tick×3 run行い、各tickの`advance_autonomous_combat_tick_with_provider`全体時間を測った。Lua側のprovider decision/call/instruction数と空間candidate positionsは同一入力で比較する。次表の各runは`p50/p95/p99/max`（µs）、かっこ内はprovider decision/Lua call/instruction数とcandidate positions/tick。これはRust core callbackのmanual fixtureで、Godot main scene/描画FPSではない。

| Fixture/provider | Run 1 | Run 2 | Run 3 | decision/call/instruction; candidates/tick |
| --- | --- | --- | --- | --- |
| field builtin | 2/9/18/98 | 2/12/23/44 | 5/21/67/88 | 30/0/0; 32 |
| field Lua | 3/354/384/552 | 3/337/460/469 | 4/614/704/740 | 30/30/6,000; 32 |
| guardian boss builtin | 7/21/38/51 | 13/19/31/42 | 7/36/49/93 | 90/0/0; 128 |
| guardian boss Lua | 41/534/666/705 | 51/626/678/818 | 35/736/1,155/1,404 | 90/60/12,000; 128 |

全6 Lua fixture runのp95は1ms未満。boss Luaの3回目はp99 1.155ms、max 1.404msだった。Lua provider call peakはfield 209〜328µs、boss 362〜679µs。空間候補数はbuiltin/Luaで一致し、予算超過・provider failureはなかった。単発tail値を理由に追加の全体最適化は行わない。

## 11. 後続拡張・未確定事項

- Lua API v1、manager、runtime上限、manifest/root/module、rollback契約は8N-A/Bで型整合・実装・計測済みの契約とする。将来のAPI major/version互換と既存ファイルのmigrationは該当段階で管理する。
- NPC職業ごとの正式技能tree、成長後の技能追加、装備/売買ルーチンは別設計。現行skill pointを消失させない。
- MCP/SIWC: ルーチン/人格/記憶/成績の読み取り・更新・検証・適用、模擬戦闘、診断。最初はlocal managerを共通化し、ネットワークやLLM呼出しは実装しない。外部編集者の認証、revision競合、ロール権限、プライバシー、記憶の事実性は後続契約。
- Phase 9: NPC社会・募集・関係・長期目標/記憶生成・複数party・自律ルーチン改善。Phase 10: 経済/追加コンテンツ。8N完了まで開始しない。

## 12. 8N-B限定review closeout（2026-12-09）

8N-Bの限定reviewで、通常の`string` tableだけでなく文字列metatableの`__index`も検査した。元の全string libraryへ迂回できる状態を残さず、許可した`len`/`sub`/`rep`等のmethodだけを同じwrapper/入力上限で利用できるようにした。`pairs`はhost側の決定順iteratorを使い、boolean→数値昇順→UTF-8 byte順stringのkeyを複数fresh VMで反復検査する。hookは100命令単位で上限を確認するため超過は最大100命令分。Lua出力の型・容量検証を通った後のcore合法拒否ではstateをcommitし、Lua実行/予算/decode異常と分ける。

限定修正は`e1d5bd9f84f381eb5c8f808cb76b84b452ce7ac3`で8N-A mainへfast-forward統合済み。review後のRust workspace 323 tests、CLI 12 mode、Godot 19 verifier、VS 2022 x64 Release GDExtension build/copy、format/check/clippyをPASS。`rust-toolchain.toml`はRust 1.100.1、workspaceの宣言floorは1.94。exact Rust 1.94 toolchain buildは`NOT_RUN`で、利用可能環境を変更していない。

## 13. 8N-C 種族別行動ルーチンの実装契約・検証

### 13.1 種族routeと通常tick

manifest v1のbehavior routeへ任意の`definition_id`を付ける。8N-Cでは`slime`、`forest_wolf`、`poison_spider`、`forest_caster`、`forest_guardian`の5定義だけを登録する。外部sourceは`routines/manifest.toml`、`routines/common/monster_combat.lua`、`routines/monsters/<definition_id>/behavior.lua`に置き、表示名、EntityId、職業roleでrouteを決めない。shared moduleは判断実装の共通処理のみを保持する。

通常GDExtension `HealerCore.advance_combat_tick_with_space`が、通常fieldかつpractice fixture外の場合に同じcore tickへ`RoutineManager`を注入する。CLIの`--monster-routines-scenario`も同じprovider APIを使う。未route/未準備/構文・実行・decode・予算異常はcoreのBuiltinProviderへfallbackし、core combat event/CombatRequest、HP/MP/threat/session/Nav/skill timing/reportは唯一の正本である。training/practice fixtureは従来builtinを使う。起動時に検証済みsource revisionをactivateし、失敗時はbuiltinで通常fieldを続ける。開発rootはproject隣の`routines`、export rootはEXE隣の`routines`。通常save/settingsとsave v1へ外部code/state/revisionを保存しない。

各route sourceは共有するがLua VMとJSON相当stateはEntityIdごとに独立する。field `Despawned` lifecycleとguardian rechallenge時に旧actor VMを解放し、同一actorのboss phase切替では現行core loadout DTOを使いstateを保つ。reloadではB契約どおり新revisionからinstanceを作り直す。ファイル編集は許可済みroot内のUTF-8ファイルへ行い、起動時またはGDExtensionの明示`reload_monster_routines()`で検証・切替する。invalid reloadで前revisionを置き換えない。

DTOはactor視点のPerceptionView、self CombatStatus、実loadout skillとready/cooldown、現行threat target/公開位置/当tick LOS、core発行のopaque movement候補、認識済みtelegraphだけを含む。boss phase別skill集合は現core loadoutから投影する。候補context上限96件は維持し、species routineにはそのactorの現threat targetと認識済みtelegraph casterの候補だけを渡す。通常session全員の候補を並べると実fieldの複数敵sessionで上限を超え、provider error/fallbackする問題をmain-scene verifierで再現したため、不要候補をactor個別に絞った。other behavior/party projectionのAPI契約は変えない。

Lua sourceの判断は現行content loadout/secondary condition/range/cooldown/LOSを読み、攻撃/secondary/fallbackとcandidate-based approach/reposition/evadeの優先を選ぶ。Luaから絶対位置、速度、HP/MP/stat、spawn/session/threatをsetできない。passive/proactive aggro、social link、leash/patrol、respawn cadence、boss phase entry/summon/telegraph、reward/KOはcore rulesのまま。この記述は8N-C時点の記録で、現在のplayer/party/growth接続は各後続節を参照する。

### 13.2 C検証と通常main scene接続

`provider_tick.rs`はrepo defaultの5 route compile、4通常種/guardianのLua reasonと合法skill、同種2個体state分離、slime source reload後もwolf source/stateが不変であること、missing/invalid rootで通常monster tickがBuiltinProviderと同じdecisionになることを確認する。追加した24 instance lifecycle testは同時24 routeを3回繰り返し、despawn時retire後のinstance数0、cap以内を検証する。existing field/boss verifierは通常respawn・boss phase/loadout/summon/telegraph、core経路のKO/報酬を維持する。

`verify-phase8nc-routines.ps1`は隔離APPDATA/LOCALAPPDATAでGodot 4.7.2の通常`main.tscn`を起動し、practice fixtureでない8体field、5 route active revision、選択monsterとの通常combat session、GDExtension経由のLua call、EntityId-local instance、core diagnostic combat event上の実cast skill、provider failure 0を確認する。runは`slime_slam`をcore通常skill経路で実行し、Lua `slime:lua_combat_policy`を確認した。verifierは管理statusの直近RoutineFailureとmanager診断を取得できるが、通常HUD/message/logへ内部診断を渡さない。renderer FPS/OS操作の受入ではない。

### 13.3 builtin対Lua 3run headless比較

`cargo run -p healer-duty-cli -- --monster-routines-scenario routines`は通常forest 4種とguardianをbuiltin/Lua双方で各3回実行する。fieldは最大480 tick、guardianはVictory/終了reportまで最大4000 tick、practice/training accessなし。boss比較のsupporterはfixtureから通常`basic_heal` requestを送り、boss phase 2と2 summonまで通常CombatRequestを通す。fieldのskill request/実cast、boss phase/loadout skill、主要HP結果、candidate行列は両providerで一致し、core rejection/provider failureは0。casterはfixture末尾でKOしたが、KO前に`caster_bolt`を実行し、両provider結果一致。

下表のcallback p50/p95/p99/maxはRelease CLIで3 runのheadless Rust `advance_autonomous_combat_tick`全体時間をpoolした値。candidate row/positionは一runの集計、Lua calls/instance peakも一run値。これはGodot physics callbackでも実描画FPSでもない。8N-B microbenchmarkはLua provider call単体を測る別のfixtureであり、Cの通常field fixture全tick p95に置き換えて解釈しない。

| 通常fixture | Lua calls/run | routed instance peak | 候補row/position run | builtin core tick p50/p95/p99/max ms | Lua core tick p50/p95/p99/max ms | 観測した実skill/結果 |
| --- | ---: | ---: | ---: | --- | --- | --- |
| slime | 416 | 3 | 12,219 / 136,744 | 0.027 / 0.081 / 0.116 / 0.286 | 0.080 / 0.935 / 1.343 / 3.246 | `slime_slam`、結果HP一致 |
| forest_wolf | 320 | 2 | 9,284 / 108,544 | 0.025 / 0.102 / 0.183 / 1.532 | 0.038 / 0.618 / 0.840 / 1.735 | `wolf_bite`、結果HP一致 |
| poison_spider | 560 | 4 | 15,135 / 174,000 | 0.025 / 0.085 / 0.134 / 0.389 | 0.168 / 1.176 / 1.879 / 3.405 | `spider_bite`, `spider_venom`、結果HP一致 |
| forest_caster | 187 | 2 | 5,923 / 67,632 | 0.013 / 0.046 / 0.078 / 0.199 | 0.035 / 0.515 / 0.793 / 1.372 | `caster_bolt`、結果HP一致 |
| forest_guardian | 2,086 | 3 | 54,582 / 613,504 | 0.013 / 0.046 / 0.070 / 0.249 | 0.032 / 0.799 / 1.298 / 3.113 | `guardian_strike/crush/frenzy_strike`、phase 2、召喚2、主要結果一致 |

Lua側のwhole-core callbackはこのfixtureでbuiltinより高く、最大のp95はspiderの1.176ms、最大の単発maxはspiderの3.405msだった。これはRelease CLIで同じfixtureを3回ずつ実行したheadless Rust callback値で、描画FPSやユーザー環境の遅延を表さない。BのLua provider単体microbenchmarkとは別の区間である。Godot main-scene verifierでは実scene全体のphysics callback分布を3 provider-swap run比較する測定は`NOT_RUN`。

8N-Cではworkspace/CLI/GDExtension/Godotの回帰を再実施し、既存19 Godot verifierの契約を保つ。8M速度/命令cadence、既存LOS/Nav/skill authority/reaction delay、save schema v1、通常save/settings/8M配布、既存Boss/field/camp/balance/pause/HUDを変更しない。Windows GUI、OS mouse、実renderer FPS、配布/GUI操作、exact Rust1.94 buildは`NOT_RUN`。8N-D〜H、Phase 9/10は対象外。

### 13.4 C限定review修正・closeout

`routines/common/monster_combat.lua::choose_movement`で`math.huge`を初期スコアに使っていたが、8N-B sandboxのmath allowlistは関数のみを公開するため`math.huge`は`nil`だった。coreが当tickに到達可能な移動候補を渡した場合、Luaの比較でprovider errorが発生する。math sandboxは拡張せず、best candidateが未設定なら最初の候補を選び、その後だけスコアを比較する実装へ変更した。

`provider_tick.rs`へrepo標準Lua root・通常Slime・8m離れたtarget・Nav候補1件を使う回帰を先に追加した。修正前は通常provider tickが`ProviderError`となりRED、修正後は`Approach`、正しいtarget/destination、core failureなし、manager diagnosticなしを確認した。

通常Godot main-scene verifierも、practice fixtureを使わずパーティーをSlimeから7.5m離してsessionを開始する区間を追加した。Godot NavigationServer/LOS adapterからSlime用の到達可能候補を得たことと、そのcandidate destinationをLuaが`approach`/`reposition`として選んだことを確認後、パーティーを近づけ通常coreで`slime_slam`を発動する。今回の実測は`reachable_candidate=true`、destination `(-26.0, 0.2, -18.4)`、`calls_delta=6`、provider failures空、last diagnostic空、8 ordinary monsters。実描画FPSは`NOT_RUN`。

修正後のRelease CLIは既存12 modeと新`--monster-routines-scenario`を13/13 PASS。5種すべてで3 deterministic repetitions、request/skill/result/candidates一致、core rejection/provider failureなしを再確認した。次表は修正後scenario invocationで得た3-run headless Rust whole-core callbackのp95/p99/max (ms)で、実Godot physics/render FPSではない。値は参考計測であり過剰最適化の条件にしない。

| Fixture | Builtin p95/p99/max ms | Lua p95/p99/max ms |
| --- | --- | --- |
| slime | 0.132 / 0.334 / 5.234 | 1.386 / 2.702 / 4.909 |
| forest_wolf | 0.144 / 0.262 / 1.280 | 0.978 / 1.431 / 6.659 |
| poison_spider | 0.190 / 0.334 / 0.813 | 2.259 / 3.393 / 10.370 |
| forest_caster | 0.068 / 0.124 / 0.327 | 1.010 / 1.451 / 4.249 |
| forest_guardian | 0.084 / 0.138 / 3.356 | 1.454 / 2.440 / 11.428 |

限定修正、fixture、verifier、設計/roadmap/READMEを含むC closeoutはmain `d0e33cd703988c82a1628e192731417971d36cb0`へfast-forward統合済み。C時点のworkspace 334 tests、CLI 13/13、Godot 20 verifierはPASS。通常save/settings、当時のsave schema v1、8M配布物、combat rulesは変更していない。

## 14. 8N-D NPC個体別routine実装契約・検証

8N-DはC closeout main `d0e33cd703988c82a1628e192731417971d36cb0`から`codex/phase8nd-npc-individual-routines`を作成し、限定review修正を反映してmain `ead6c29cffb0bde47634c83d8941afe841e407ff`へ統合済み。以下はD実装・closeout記録。

### CampaignIdとsave v2

- `Simulation`は`CampaignId`を保持し、save envelopeはschema v2で`campaign_id`を保存する。IDは32桁小文字hex。Godotの新規game初期化はhost側で暗号学的乱数から独立IDを発行してcore初期化前に設定する。coreの既存combat RNGやtick決定性には混ぜない。
- schema v1読み込みは維持する。v1 bytesのSHA-256先頭16 bytesを小文字hexにした決定的CampaignIdを読み込み時に割り当てる。同じ旧bytesの未移行readを何度行っても同じIDになり、読み込み自体はprimary/backupを書き換えない。次の通常明示saveで初めてschema v2へ書き出す。内容bytesが異なるv1 saveは別IDになる。同一bytesを単純複製した旧saveは同一campaignとして扱う。新規gameは新しいhost IDを発行する。
- 不正/欠落v2 IDはsave validationで拒否する。既存のtemp write/readback/replace/backup・atomic failure契約を再利用し、読込/移行失敗でprimary・backup・現在Simulationを変えない。campaign ID以外のsave項目、NPCの戦闘/roster/KO/reward stateは追加変更しない。

### 外部個体資料とroute

routine root内のrepository templateは`npc_templates/{tank,melee,mage}/`に置く。各roleは`SOUL.md`、`MEMORY.md`、`profile.toml`、`behavior.lua`、`growth.lua`を持つ。SOULは初期人格と方針の読み物、MEMORYは経験/関係/教訓/未解決を記録する空欄テンプレートであり、実行時にMarkdown解釈やLLM生成はしない。growth.luaは型付きGrowth entryを持つ資料として検証するが、Dでは呼び出さず自動育成もしない。

runtime layoutは`npcs/<campaign_id>/<character_id>/`で、CharacterIdはcore永続IDを10進文字列化する。表示名、role、runtime EntityIdで個体folderを命名・永続割当しない。初回route時だけ、そのactorのclass/profileに対応する5 template fileをcopyする。既存個体directoryやfileは上書きしない。初回やidentity変更後に有効な個体VMがなければ、個体file/profile/behaviorの不正はそのactorだけbuiltin fallbackと診断対象にし、他のNPC/monsterを止めない。既に同一identityで動作中の個体routineをreloadするとき、その個体だけの読み込み/compileに失敗しても、旧active VM/revision/stateを維持し、diagnosticへsource candidateとactive revisionの両方を示す。別個体やmonsterの正常なcandidateは適用する。reloadが成功すれば既存契約どおり個体stateを初期化する。外部root/pathのcontainment・UTF-8・symlink/reparse検査はB managerの境界を使う。`routines/npcs/`は`.gitignore`対象で、ユーザーが編集した個体資料をsource管理へ含めない。

個体routeは`(campaign_id, CharacterId)`とcoreの現在class/profileを照合する。既存CharacterIdのsave/loadは同campaignのfileへ戻り、同じCharacterIdでもcampaignが異なれば別folder/VM/stateとなる。VM/runtime stateはactive EntityIdごとに分離し、source revisionは共通file内容のhashに従う。既存種族5 routeと同一RoutineManagerのinstance上限24を共有し、actor retire・load成功・新規game・camp救援の境界で不要instance、過去call metrics、古い診断をclearする。失敗load/空間syncは現行simulationと管理復旧状態を保持し、tickを進めない。

### Behavior DTOと通常field接続

- GDExtension `HealerCore`の通常field・非practice core tickへ同一`RoutineManager`を注入する。未割当/未ready/個体file異常routineはRust `BuiltinRoutineProvider`へfallbackし、practice、player、party運用FSM、自動育成はDでLua化しない。CLIの既存scenario/provider経路はRust fixture/実routine検証に使う。
- Behavior identity DTOはCampaignId、CharacterId、core class_id、既存personality profile idのみ。既存7 personality axesは個体自己分だけ投影し、core既存profile/属性値を上書きしない。追加位置/focus/tank-target/役割skill readiness等は認可済みfieldに限定し、hidden HP/MP/threat、自由座標、世界状態参照は引き続き公開しない。
- 個体`profile.toml`の7軸overrideはDでは未実装で、coreの既存personality profile ID照合のみを使う。profile/資料の管理・編集UIはHで検討し、Dでは先行実装しない。growth.luaは資料としてtemplate copy/独立compile診断を行うが、behavior activationを拒否せず、Dではgrowth decisionを呼び出さない。Gでgrowthのactive/validate経路をbehaviorと独立させる。
- `routines/common/npc_combat.lua`とrole template behavior.luaがTankのtaunt/defense、Meleeの裏取り・threat/fade、Mageの距離・瞑想・threat/fadeをLuaで判断する。詠唱中停止、既存role skill/loadout、skill readiness、PartyOrder Attack、認識済み予兆回避は判断入力に反映する。候補targetは実際にroutineが選び得るexplicit live Attack target、tank focus、最近接hostile、認識済みtelegraph casterに絞り、決定対象と危険casterの合法候補を同tickに提供する。候補96件のmanager上限は維持し、session内全敵の候補を一律展開しない。
- coreはCombatRequest/skill/loadout/LOS/range/CD/GCD/cast/KO/sessionとopaque candidate tokenを従来通り検証する。NPCの蘇生技能・skill treeは未実装のため、behavior/growthが追加権限を得ない。

### 8N-D検証・測定記録

`provider_tick.rs`ではNPC個体identity/file no-overwrite/fallback/独立state/reload/campaign separation、全3role Lua-vs-builtin action parity、8敵target候補×13個があるsessionでの96-candidate DTO cap維持を検証する。D closeoutの回帰は、失敗individual reloadで同一identityの旧Lua reason/stateが続き、診断にcandidate source revisionとactive revisionが出ること、別個体の正常更新、修正後reloadで新stateへ切り替わること、invalid growth templateでもbehavior routeが有効なことを確認する。通常main-scene verifierは、普通のfieldでNPC Lua route/call、実taunt/melee skill、file作成、v1 repeated readと明示v2 save、invalid-load非破壊、load空間同期失敗時凍結、new-game復旧を確認する。camp recovery verifierは通常Wolf戦のKO→Retreat→rescueで個体VM/state/metrics/diagnosticsがclearされることを追加確認する。各runnerはTEMP内のisolated APPDATA/LOCALAPPDATAとroutine rootを使い、既存save/settings/8M配布に触れない。

`provider_perf.rs`は同一120-tick field fixtureでBuiltinと標準Tank/Melee/Mage Luaを各3 run比較する。記録するcallbackはRelease/Debug testのRust headless `advance_autonomous_combat_tick`全体で、実Godot physics/FPSではない。8N-D結果・全workspace/CLI/GDExtension/Godot回帰・Rust toolchain/GUI未実施範囲は[Phase 8 roadmap](../roadmap/phase8-mvp.md)にcloseoutとして記録する。正確なRust 1.94 build、Windows GUI/OS mouse、描画FPSは別に`NOT_RUN`とする。

今回の3 runは`cargo test --release`で実施し、各runは120 core ticks。単位はµs。個体Luaは3役割を含む同一party fixtureの全core callbackで、毎run 143 Lua calls/162,500 instructions、304 candidate positionsを処理した。Builtin/Luaの差はこの比較条件の参考値で、Godot physics/renderの性能値へ外挿しない。

| run | Builtin p50/p95/p99/max µs | 個体Lua p50/p95/p99/max µs | Lua peak call µs |
| --- | --- | --- | ---: |
| 1 | 22 / 43 / 60 / 242 | 564 / 2,225 / 3,600 / 3,840 | 884 |
| 2 | 23 / 57 / 70 / 171 | 573 / 2,722 / 3,525 / 3,958 | 1,376 |
| 3 | 30 / 85 / 101 / 121 | 574 / 2,403 / 3,647 / 3,693 | 797 |

個体Lua全runのp95は2.225〜2.722ms、maxは3.693〜3.958msだった。計測は通常tick全体のRust Release test-profile値であり、通常Godot main sceneのphysics分布やWindows描画FPSの測定はしていない。

## 15. 8N-E player行動slot実装・検証

8N-EはD closeout main `ead6c29cffb0bde47634c83d8941afe841e407ff`から`codex/phase8ne-player-behavior-slots`を作成した。player専用`PlayerBehaviorContext`/provider経路を追加し、NPC roleを偽装しない。Luaへ自己CombatStatus、習得済みskill metadata、既存PerceptionViewで許可されたparty/session target、選択targetの距離/LOS状態だけを渡す。未習得skill・他actor操作・不正target/candidate・未公開情報・直接HP/MP/stat/座標変更はcoreで拒否する。蘇生対象は自身以外の同party KO actorに限定し、最終skill可否は既存CombatRequest validatorを使う。

- `routines/manifest.toml`へ安定slot ID/表示名/routine IDを追加。標準slotは`heal-first`、`attack-support`、`mp-conserve`、`boss-support`の4種。manifestのslot上限は32。slot選択とauto実行は独立し、同時に1 slotだけ実行する。例sourceは`routines/player/behavior/slot_01.lua`〜`slot_04.lua`。
- 行動判断は4 core tick（200ms）ごと、明示有効時のみ。起動/load/new game/rescue/KO/sync待ちではauto OFF。settings.cfgには選択slot IDだけ保存し、auto/movementの有効状態やLua stateは保存しない。従来settingsにslot項目がない場合は空slotで読み込み、既存schema/saveと8M移動速度を維持する。
- Lua要求は通常player CombatRequestとcore検証へ通す。手動skill/item/cancel要求が同tickにあれば、拒否された手動要求を含めauto combatより優先。手動詠唱をLuaがcancelする経路はなく、XでLua詠唱も既存の通常cancel requestを使って中断可能。auto切替は進行中castを勝手に中断しない。
- 自動移動は独立toggle、初期OFF。選択中の有効なsession targetだけにfollowを要求し、NavAgent/8M既存速度を使う。Luaへ任意座標・速度を渡さない。WASD/明示移動で経路をclearし、入力終了後10tick抑止。KO/target切替/非session/失敗時は移動を停止し、routine失敗でauto OFFにして手動を維持する。
- Esc管理の「ルーチン」pageにslot選択、行動ON/OFF、自動移動ON/OFF、停止、状態/エラー表示を追加。通常HUDにauto状態を表示。管理modalはpause階層を使い、pause中のtickを止める。手動skills/育成/選択/party指示の既存導線を維持する。
- Rust受入は`phase8ne_player_routines.rs` 5 testsでunlearned/非法対象/非味方/KO蘇生対象/slot cadenceとprovider requestを確認。`routine::player_behavior_tests::learned_resurrection_can_target_only_a_knocked_out_party_member`の個別testもPASS。
- 通常main-scene verifier `verify-phase8ne-player-routines.ps1`はpracticeなしの通常fieldでslot UI、3 viewport、pause/再開、手動同tick優先、manual cast保護/X中断、実Lua `magic_bolt`/`basic_heal`、party健康projection、Nav follow/WASD抑止、runtime error時auto停止、isolated load/new-game auto OFFを確認。GDScript InputMap相当は検証するがOS keyboard/mouseは別扱い。
- 同verifierの最後に、通常field guardian active combatで行動OFF/ONを各24 tick×3run測定。functional checksとisolated save作成後に実施し、その後保存済みsnapshotをloadして戻す。headless tick p50/p95/p99/maxは下表。candidate avgは1 tick前に投影されていたspatial query pair数、Lua skill eventsはplayerの`cast_started/completed`数。manager callsはNPC/monster/player全routeの合計で、runごとの候補や戦闘状態の差を含み、単独でplayer callback数の増分とは見なさない。render FPSではない。

| run | builtin OFF p50/p95/p99/max µs; calls; candidates/tick | Lua ON p50/p95/p99/max µs; calls; player cast events; candidates/tick |
| --- | --- | --- |
| 1 | 3,769 / 12,461 / 19,154 / 19,154; 37; 12.0 | 3,783 / 11,121 / 11,553 / 11,553; 29; 2; 16.0 |
| 2 | 4,355 / 10,050 / 11,155 / 11,155; 36; 12.8 | 4,149 / 10,154 / 46,255 / 46,255; 34; 1; 16.0 |
| 3 | 4,238 / 10,151 / 13,740 / 13,740; 37; 17.0 | 4,515 / 48,228 / 51,904 / 51,904; 29; 1; 16.0 |

Lua ONの2 runにtail spikeがあった。24 core tickの短いbatchからGodot renderer FPS/physics frame timeは推定できず、actor actionとcandidate数もrun内で変化するため、tailをLua実行コストだけに帰属させない。通常GUI FPS/frametimeは`NOT_RUN`。追加の全体最適化は行わず、数値を参考記録とする。

`cargo test --workspace -- --quiet`は**351 passed / 0 failed**。`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、VS 2022 x64 Release GDExtension build/copy、Release CLI build、`git diff --check`はPASS。CLIは従来11 flag mode、`--routines-validate`、`--monster-routines-scenario`、`--save-scenario`内で起動される`--read-save-smoke` subprocessを含む14 entry pathをPASS。manifest検証は9 routine/2 module。既存21+8N-EのGodot main-scene verifierは22/22 PASS。

既存verifier適合では、隔離routine fixtureがmanifest参照先の`player/`をコピーしておらず、8N-C/D/camp manager起動時にmanifestが不完全となる問題を直した。8I-A verifierの旧「playerにNavigationAgentなし」期待は、Eの移動機能に合わせ既存party Nav寸法0.52/1.7とplayer速度6.0を検証するよう更新。collision/既存NPC速度は変更していない。

GUI/OS keyboard/OS mouse/実描画FPS、exact Rust 1.94 toolchainは`NOT_RUN`。通常save/settings、8M packageは変更していない。Eは`7b9d209044d0e36b3b934bf4f2f5ccc0f3385d57`、Fは`176bf2b039b6419b0bae5056f2b2e05d8cf03aec`でmainへ統合済み。8N-Gの実装記録は§17を参照。package/H/Phase 9/10は未実施。

## 16. 8N-F party自律狩りroutine実装・検証

8N-Fは8N-E統合main `7b9d209044d0e36b3b934bf4f2f5ccc0f3385d57`から`codex/phase8nf-party-hunting-routines`を作成した。`routines/party/camp_hunting.lua`と`mobile_hunting.lua`をmode別entryにし、`routines/common/party_hunting.lua`へ共通閾値・候補選択方針を置いた。manifest routeは`party.camp_hunting`と`party.mobile_hunting`。H自律狩りは既定OFF、モード/既存H toggle/J/K/G/B/F5/F6等の操作意味を維持し、playerの8N-E slotとは独立する。

- `PartyContext`はtank ownerに束縛され、Tank自身のHP/MP exact、Tank observerのperceptionから許可された味方health、caution/resource-management、mode/order/FSM state/decision phase、同一判断snapshotの候補だけを含む。他actorのMP/exact HPやraw threat、任意座標は渡さない。候補はcoreが距離・LOS・Nav到達性・active monster・anchor範囲を確認したものだけで、IDはactor/tick/candidateに束縛される。Luaは許可されたRest/Wait/Follow/Retreat/ResumeSearchまたは候補選択を返すが、未提示/stale ID、無効phase/state/他actor操作はcoreが拒否しbuiltinへfallbackする。
- Campのsearch anchor範囲12m、MoveWithPlayer 16m、候補dangerは同spawn内4mの他生存敵数。既存順位はdanger count→anchor距離→EntityId。閾値は既存core profileを使う: entry HP `3500 + 20*caution` bp / MP `3000 + 30*resource_management` bp、exit HP `8500 + 5*caution` bp / MP `8000 + 10*resource_management` bp。Luaは整数比率判定を行い、回復量・HP/MP変更を決めない。
- Core FSMはH OFF、明示Wait/Rest/Retreat、KO party、active combat、Victory/Defeat/Retreat/Interrupted、Return/grace/leash、自然aggro/social join、session/report/reward、実休憩回復の権威を保持。Victoryは10tick後再索敵、候補なし/adapter未提供は既存20tick retry、decision providerは必要なVictory/Search/RecoveryCheck/Recovery cadenceだけ実行する。Recoveryの明示Restではcoreが既存rest rateとmanual overrideを処理する。カスタムLuaは認可済みcontextでRest/Wait/ResumeSearchや合法candidate選択を変えられる。
- RoutineManagerは現在の単一party owner tankとparty mode routeへ割り当てる。VM/stateはparty routine-kind instanceとして分離され、H OFF、mode/lifecycle境界で旧instanceを解放または切替える。24 instance cap/1 tick 200,000命令予算は既存shared limit。reload不正時はactive版を維持、provider不調はbuiltin fallback。毎tick compile/file readは行わない。
- `--party-routines-scenario routines`はBuiltinとparty-only Luaを同一初期snapshot/tickで比較する。monster/NPC/player providerは双方Builtinに固定し、他domain状態差をparty Lua差として扱わない。3runそれぞれ120 tick/provider、query rows 834、Nav candidate positions 7,880で同数。Release CLI headless callback (ms):

| run | builtin core p50/p95/p99/max | Lua core p50/p95/p99/max | builtin/Lua LOS+Nav adapter p50/p95/p99/max | >50ms | party calls / candidate rows / candidates |
| --- | --- | --- | --- | ---: | --- |
| 1 | 0.016/0.091/0.111/0.177 | 0.010/0.104/0.150/0.348 | 0.008/0.030/0.058/0.061 / 0.005/0.033/0.042/0.043 | 0/0 | 1/1/1 both |
| 2 | 0.010/0.091/0.140/0.162 | 0.009/0.078/0.125/0.149 | 0.006/0.023/0.048/0.075 / 0.004/0.019/0.031/0.060 | 0/0 | 1/1/1 both |
| 3 | 0.005/0.044/0.079/0.098 | 0.004/0.041/0.046/0.132 | 0.003/0.019/0.024/0.033 / 0.002/0.017/0.025/0.026 | 0/0 | 1/1/1 both |

CLI timing excludes adapter preparation in `core` and uses a lightweight CLI LOS/Nav adapter; it is not Godot physics/render FPS, and this 120-tick result is not a Lua-only cost attribution for E's short guardian batch. CLI scenario also validates mode routes, edited policy, legal target candidate, failure fallback, and shared NPC/monster/player domains.

`verify-phase8nf-party-routines.ps1` uses isolated APPDATA/LOCALAPPDATA and a copied routine root, launches ordinary non-practice `main.tscn`, checks default OFF/unassigned, Camp/Mobile route assignment, edited Mobile Wait, H OFF and explicit Wait no-pull, then uses actual normal field target projections and Navigation/LOS adapter. For the deterministic post-victory segment it parks only non-target monsters at legal field positions to prevent natural wolf join from changing the test case, and temporarily edits the isolated Camp route to request Rest at Victory; the standard common Recovery/Search policy is then restored. This makes Victory→core Recover→Lua research→new session observable without changing default game balance. The recorded run selected target 6 by Lua, completed a one-target ordinary combat Victory, entered Recover, then Lua selected target 14 for the next session; party provider failure was zero and 78 party calls were observed before H OFF. Main-scene enemy positions in this verifier are test setup, not a product behavior change.

F Rust tests compare builtin/default Lua on same contexts and test threshold boundaries, Victory/Search/Recovery, legal candidate ordering, explicit stop/KO/Retreat/mode and invalid/stale token fallback, alternate Rest/Wait/target policies, and provider co-existence. Final `cargo test --workspace -- --quiet` was **358 passed / 0 failed**. `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `git diff --check`, VS 2022 x64 Release GDExtension build/copy, and Release CLI build all passed. The existing 14 CLI entry paths plus `--party-routines-scenario` passed 15/15. Existing 22 Godot verifiers plus the new normal-main-scene F verifier passed 23/23. Manifest validation reported 11 routines/3 modules/34,243 source bytes. The final F main-scene run recorded Victory, core Recover, new Lua-selected target 14, 78 party calls before H OFF, and zero party provider failures. No ObjectDB warning appeared in the F verifier; the same full batch emitted a known 4 ObjectDB exit warning from the existing 8N-D verifier with exit 0. This is a verifier observation, not a claim about a game memory leak; H will check reproducibility. Exact Rust 1.94, Windows GUI/OS input and renderer FPS remain `NOT_RUN`. Ordinary save/settings and the 8M package were not changed.
## 17. 8N-G 育成routine実装・検証

8N-GはF統合main `176bf2b039b6419b0bae5056f2b2e05d8cf03aec`から`codex/phase8ng-growth-routines`を作成し、review承認後`c28bf76d72830b2193a10adc6bdb522a5d5f41fb`でmainへ統合済み。GはNPC個体別stat配分とplayerの独立育成slotを通常fieldへ接続した。以下はGのcloseout記録。

### Typed Growth contract

- `GrowthDomain::{Stats,Skills}`で独立passを型付けする。`GrowthContext`はhostが対象actorを束縛し、tick、domain、KO/適用可否、class/role、CampaignId/CharacterId、Base/Job Lv、未使用point、自己のbase stats、上限、習得済みnode/skill、skill treeがある場合だけ公開nodeとeligible/blocking reasonを含むread-only snapshotを持つ。NPC tree未定義時は`skill_tree_available=false`でnodesなしと明示し、player tree情報をNPCへ流用しない。
- Lua entryは`decide_growth(context, state)`ひとつだが、hostはStats/Skillsを別々のcontext/domainで評価する。返却decisionは`allocate_stat(stat,count)`、`learn_skill_node(node_id)`または`wait`。stat decisionをSkills passから、skill decisionをStats passから返した場合は拒否する。1 passで最大1要求だけ評価・適用し、次回の通常scheduler passでpointが残っていれば続行する。
- core `Simulation::evaluate_growth_routine`は公開contextで提案を評価し、既存progressionのcloneへ正規`allocate_base_stat`/`learn_node`を適用して合法性を確認する。`apply_growth_routine`は対象actor/domain、combatなし、KOなし、job/class/tree/point/上限/前提を再検証し、既存core APIを通じて実適用する。LuaはHP/MP/XP/point/stat/nodeを直接変更できず、EntityIdはhostからのみ渡す。最大資源増加時current値保持、KO自動復活なしを維持する。
- NPCは個体`routines/npcs/<campaign_id>/<character_id>/growth.lua`をbehaviorとは別にvalidate/activateし、VM/state/source revisionも分離する。invalid candidate時は同一identityの旧正常版/stateを維持し、初回invalid/missingはstat point温存のno-op。growth failureはbehavior routeに波及しない。初回個体資料の既存ファイルは上書きせず、以前作成されたwait-only growthは明示編集/reloadが必要。
- NPCのstat自動化は通常fieldで有効、skill passはNPC tree未実装のため実行せずpointsを保持する。既定stat例はTank VIT→MND、Melee STR→VIT、Mage INT→MND→VIT。profile/人格資料に合わせた暫定優先順位であり、既存未使用pointのみを各passで1 point消費する。職業別NPC treeと未使用skill pointの自動配布は別設計へ残す。AGI/DEX/LUKは正当なenumとして配分できるが現行戦闘式に効果がない点をUI/資料で明示する。
- player育成slotはbehavior slotから独立し、manifest `[[player_growth_slots]]`へstable `slot_id/display_name/routine_id`を登録する。標準例`balanced`、`recovery-first`、`durability`、`offensive-magic`は実contentのbase statとskill tree node IDを参照する。選択slot IDだけを独立Godot settingsへ保存し、stat/skill auto flagは起動/load/new game/rescue時OFF、通常save schema v2へ追加しない。slot未選択またはinvalidならautomationは停止しpointを温存する。
- player stat/skill autoは独立toggle。pause内「ルーチン」pageでslot選択、各toggle、active/error status、停止を操作できる。pause内で設定できるが実適用はresume後の通常field・非practice・非combat・生存・同期完了後のみ。既存育成画面の手動配分/習得は優先し、同passに手動成功操作があれば該当domainのLua適用をその回だけ抑制する。自動routineのwait/errorはattempt fingerprintで同じprogression/slot/revisionに対する無限再試行を抑える。構文/runtime/provider errorはplayer該当domain autoを停止して診断し、NPCはその個体だけno-op/fallbackする。
- schedulerは永続CharacterId安定順、1 tick最大8 action、actor/domainのstat/skillを各1要求までに制限する。NPCはstat domainのみ。routine sourceは起動/明示reload時にvalidateし、毎tick filesystem read/compileをしない。routine VM/stateはsaveへ含めず、成功load/new game/rescue/reloadで旧runtime attempt/suppressionをclear。load/new game/rescue後はplayer auto OFF。behavior/party/monster runtimeとはmanager共通resource capの下で別growth instanceを使う。

### 標準ルーチンと編集

`routines/manifest.toml`に4 player growth slotを定義し、`routines/player/growth/`にLua examplesを置く。NPC templatesはTank VIT/MND、Melee STR/VIT、Mage INT/MND/VITのstat priorityを指定する。routine更新は明示rootの該当Luaを直接編集してRoutineManager reload APIを呼ぶ。Lua戻り値はcoreが再検証するため、ポイント不足/上限/未習得node/不適切class/KO/戦闘中の提案からprogressionを直接変更できない。通常player manual growth UIとpoint表示は残す。NPC treeがないためNPC skill pointsは温存し、その理由をroutine status/説明へ表示する。

### G検証

`verify-phase8ng-growth-routines.ps1`は通常non-practice `main.tscn`を隔離APPDATA/routines rootから起動し、3 viewportでpause「ルーチン」UI、初期slot/auto OFF、behavior slotからの独立、settingsはslot IDだけ保存、legacy settings、通常field戦闘勝利報酬からのNPC stat配分、player初期OFF、手動配分/習得、manual優先の同pass抑止、明示ON後のplayer stat/skill配分、wait時points温存、load/new game後auto OFFを実core pathで検証する。救援後auto OFFはRust unit testで通常coreのcamp return成功とgrowth runtime reset helperを通して確認する。通常対戦のenemy HP/XPを直書きしない。隔離APPDATAでのみroutine folder/settings/saveを作り、既存user save/settingsには触れない。

Rust testsはGrowthDomainごとのcore適用、cross-domain/KO/combat拒否、NPC tree未定義時のskill point温存、個体growth reload/invalid保持/behavior独立、player growth slots/manifest、既存provider/resource lifecycleを確認する。Rust/CLI/Godot/Release buildのG closeout結果はPhase 8 roadmapとREADMEへ記録する。Windows GUI/OS input/実renderer FPS、exact Rust 1.94は未実施なら`NOT_RUN`とする。G feature branch/commit/pushの状態とmain統合は分けて記録する。

### G closeout検証記録

- `cargo test --workspace -- --quiet`: **364 passed / 0 failed**。`growth_routine_attempts_do_not_repeat_for_an_unchanged_fingerprint`は同じactor/domain/fingerprintを再試行扱いにせず、fingerprint更新と別domainは評価可能なことを確認する。`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`git diff --check`、VS 2022 x64 Release GDExtension build/copy、Release CLI buildはPASS。
- Release CLIは既存15 entry pathを15/15 PASS。routine validatorは`routines=15`, `modules=3`, `source_bytes=39557`を報告した。
- Godot verifierは24/24 PASS（既存23 + G）。Windows PowerShell 5.1で一部既存wrapperのprocess exit codeが取得できなかったため該当16 verifierをPowerShell 7で再実行し、すべてexit 0を確認した。8N-C verifierは追加growth route分のactive routine countを15へ更新し、通常sceneの到達可能candidate/Lua接敵/実core skill回帰を維持して再検証した。
- 8N-Cと8N-D verifier終了時にObjectDB 2件/4件のwarningを観測したが、いずれもprocess exit 0。実game memory leakの証拠とは扱わず、8N-Hで再現性を確認する既知観測として記録する。
- Growth schedulerの最大8要求/tickと同条件のattempt fingerprint抑制はコード・回帰で確認。G固有の複数run timing benchmarkは実施していないため、growthの定量性能比較は`NOT_RUN`で8N-Hの区間測定へ引き継ぐ。Rust 1.94 exact toolchain、Windows GUI/OS input/実描画FPSも`NOT_RUN`。
- 通常user save/settings、8M package、save schemaは変更していない。Gはmainへ統合済み。Hはそのmainを基点とする`codex/phase8nh-routine-acceptance-package`で実装/総合受入中。H main統合とpackageは後述closeoutに記録する。

## 18. 8N-H 統合管理・性能・Windows候補

8N-HはG統合main `c28bf76d72830b2193a10adc6bdb522a5d5f41fb`を基点とする`codex/phase8nh-routine-acceptance-package`上で実装する。mainへはChatGPT review後に統合する。

### 統合管理・明示reload

- Escの「ルーチン」pageは既存行動/成長slot選択と独立auto toggleを維持し、共通managerからroot、source/active revision、routine一覧をbehavior/growth/party domain別に表示する。行動slot、growth slot、party hunting modeは現在の割当を表示し、manager statusにはinstance数、呼出し、quarantine、命令数、memory、runtime/projection時間、最新diagnosticのroute/actor/tick/reasonを含める。内部診断は管理pageに限り、通常message/logへ流さない。
- `HealerCore.configure_routines_root`、`validate_routines`、`reload_routines`、`routine_manager_status/list/diagnostics/tick_metrics`は全domain共通の入口。legacy monster-named methodは互換経路として保持する。statusはroutine sourceをcompileして妥当性確認するため、pause pageを開く時と明示reload後にのみ取得し、毎frame pollしない。last-tick metric APIはcacheのみを返す。
- manager pageの「ルーチン再読込」はGameDemoの既存paused/main-thread event経路からcandidate validate/activateを行う。通常world tick停止中に有効版を切り替え、scene/Simulation/combat session/cast/report/progressionはresetしない。invalid global candidateは旧正常active revision/VM/stateを保持してsource errorを併記し、修正してreloadすると回復する。
- 成功candidateで選択済みplayer behavior/growth slot IDがmanifestから消えたら該当autoだけ停止し、選択IDはsettingsに残す。missing slot controlをdisabled表示し、同じslotを後で戻してもユーザーが再度有効化するまでautoを再開しない。missing/invalid routines rootはbuiltin fallback/manual operationで通常fieldを起動可能にする。external `routines/`は実行ファイル横で編集する。
- Manager list/status/diagnostic ringはstatus/active revisionとsource revisionを分ける。NPC個体のbehavior/growth invalid reloadは同identityの旧正常VMとstateを維持し、それぞれ独立したsource/active revisionとdomainを記録する。共通candidate/module更新はmanifestとして原子的にvalidateし、失敗時activeを保持する。

### NPC個体profile override

- `profile.toml`へ任意の`[personality_override]` tableを追加できる。許可fieldは`mastery`, `reaction_speed`, `aggression`, `caution`, `coordination`, `resource_management`, `threat_management`で各0〜100 integer。省略fieldは既存content profileから引き継ぐ。
- `NpcPersonalityOverrides`はRust core typed valueで上限を検証し、既存content `NpcPersonalityProfile`のID・未指定値を保持して、そのNPCのdecision cadence・reaction・AI評価用effective profileだけを作る。Simulation/saveへoverrideを書き込まず、HP/XP/stat/role/identity/loadoutを変更しない。individual profile invalidは該当identityだけをfallbackし、他actor/monsterは維持する。SOUL/MEMORY markdownはruntime解釈しない。
- Lua behavior/growthを持たない個体でも有効overrideだけを使用できる。reloadで新値を適用し、invalid profile reloadではactive個体の旧値/routeを維持する。旧profileにはtableがないため、v1/v2 save互換や既存個体資料の上書きは不要。NPC skill pointは職業別tree未定義のため保持する。

### 性能計測と比較

- 通常`game_demo`のprofilingはverifier内のmemory-only switchで有効にする。core tick全体、spatial query plan、LOS再計画/照会、候補・spawn query、growth scheduler、HUD投影、telegraph更新、Lua runtime/projection、実`_physics_process` callbackを記録する。managerのcacheからtickごとのcall/instruction/party候補を、実行後のstatusからinstance数とmemory高水位を取得する。計測用の永続設定やlogは追加しない。
- `_process_growth_routines`は適用件数を返し、有効なprogression変更または明示設定変更時だけplayer成長UI signatureを無効化する。empty/wait passではcacheを維持する。攻撃魔法の標準例は実在する`starter_meditation` node IDを使う。
- 比較には通常non-practice save snapshot（SHA記録）を1つ使い、actor/位置/tick/report signature、選択対象、通常core combat開始を揃え、各mode/scenarioを200 core tick×3回実行する。比較modeはbuiltin/fallback、NPC/monster/partyのLua有効・player behavior OFF、同じLua構成でplayer `attack-support` ON。自動移動は独立した初期OFF設定なので比較中もOFFにする。player slotのcallと実castを別に数え、0 castは固定条件で攻撃が成立する局面がなかったことを示すのであって、Lua APIの失敗を意味しない。通常Lua由来の攻撃/回復requestは8N-E main-scene回帰で別途確認する。
- 通常forest/wolfと、同じ保存field snapshotから開始するguardian戦を測る。各runはphase別p50/p95/p99/max/>50ms件数、600 physics callbackの同じ分布、LOS/Nav spatial pair、candidate/spawn query数、growth attempt、Lua call/instruction/party candidate、memory/instance、行動差を記録する。headless Godot callbackは実renderer FPS/frametimeではない。実FPSは別の手動受入で測り、未測定は`NOT_RUN`とする。
- Eの24 tick tailとFのparty単独CLI測定は履歴値として区別する。H比較は測定で支配的な区間を特定するために使い、安定した帰属のない単発maxから全体最適化へ広げない。E/G growthは戦闘中に実行せず、同一fingerprint/waitの再評価を抑える。

### Windows trial candidate

- Build source commit is fixed before `scripts/export-windows.ps1`; use Godot 4.7.2 Standard Windows x86_64 Release template and the VS2022 x64 Release GDExtension. Candidate folder is `D:\HealerDuty-MVP-8N-2026-12-10` (if already occupied, use a fresh suffix without overwrite) and corresponding ZIP. Include EXE/PCK/GDExtension/VCRUNTIME, exe-adjacent `routines/manifest.toml`, standard monster/NPC-template/player/party Lua and common modules, and package/license notices including vendored Lua licensing. Never copy `routines/npcs/` campaign data, save/settings/log/cache or test fixture.
- Isolated exported-package smoke must run the exported EXE outside the repository with isolated APPDATA/LOCALAPPDATA and writable local install path. It must verify EXE/PCK/extension startup, adjacent routine root consumption, initial NPC-template creation without overwrite, and ordinary field initialization; a plain `--quit-after` startup is reported separately from the source main-scene verifier that observes actual Lua calls/route decisions. Do not add a product debug permission/API solely for package probing.
- ZIP extraction checksum verifies every manifest entry. BUILD_INFO records export source SHA; package files first shipped and runtime-generated campaign templates are distinguished. Candidate is for review/playtest only, no GitHub release/tag. GUI/OS input/actual renderer FPS/interactive package save-load-restart remain `NOT_RUN` unless exercised directly.

### 8N-H 実装・検証・配布closeout

H verifierは通常non-practice main sceneでroot/source/active revisionとdomain route一覧、明示reload、invalid source時の旧active版保持、修正後reload、slot消失時のauto停止と復帰時のauto OFF、空growth passでUI cacheが保持されることを確認した。3 viewportでpause管理UIとgrowth操作の可視/到達性を検査した。通常fieldのLua route call、Wolf戦の実core session、同一field snapshotでのfield/guardian性能比較を通り、計18条件（2scenario×3mode×3run）、各200 core tick/600 physics callbackを取得した。8N-Eの別検査では通常player Lua attack/heal requestの実core適用を確認済み。

H性能のsnapshot SHAは`d5bae607a7c153d05173a57664f2214e1448d27052a5730d93b3e4135014cdca`。各runのcore/physics区間p50/p95/p99/max/>50ms、spatial/LOS/Nav/candidate件数、growth scheduler、Lua calls/instructions/memory/instances、cast-start、actor移動量は[Phase 8 roadmap](../roadmap/phase8-mvp.md)に記録する。合計tickのheadless p95中央値は通常fieldで22.04〜24.23ms、guardianで17.02〜20.63ms。50ms超と単発maxは残るが、候補query/HUD projectionが主要な測定区間であり安定した単一原因は特定できなかった。実renderer FPSは`NOT_RUN`。

H時点の統合受入はworkspace 366 Rust tests、CLI 15/15 entry path、Godot 25/25 verifier。`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、VS2022 x64 Release CLI/GDExtension build/copyはPASS。Rust 1.94 exact toolchainは未導入のため`NOT_RUN`。

ObjectDB終了観測は8N-Cでwarningなし/2件が揺れ、package-payload検査後のverbose再実行ではexit 0でwarningなしだった。8N-Dは反復で4件warning/exit 0となり、verbose再実行では`AudioStreamWAV` 2件、`AudioStreamPlaybackWAV` 2件と`StringName Master` 1件が終了時に残った。通常main scene 60 frame起動と展開EXE startupではwarningなし。verifier teardown時の音声参照に関連する観測だが原因は確定しておらず、実ゲームのleakとは断定しない。長時間lifecycleのinstance数とmemoryはHの隔離検査で上限内に収まった。

Windows x64 candidateは`D:\HealerDuty-MVP-8N-2026-12-10`（162 files / 119,917,228 bytes）と[D:\HealerDuty-MVP-8N-2026-12-10.zip](D:/HealerDuty-MVP-8N-2026-12-10.zip)（42,913,054 bytes、SHA-256 `9FAB3D0C18EF50B26190E44FAE9C1A4DEB9DE6A0779F4EB1EEF4AE00CB453A08`）。export source commitはfeature branch `f70f3057f6bb3fe7423de69cdb36190b0de40acb`で固定した。EXE/PCK/DLL/VCRUNTIME140のhashは[Phase 8 roadmap](../roadmap/phase8-mvp.md)に記録する。payload初期`routines/`は34 standard files、revision `e184038240c46bf6c90de82a1f703256dd93b7056ba198c20388ba8f0b3f545c`、resolved GDExtension Cargo dependencyは71 packages。`routines/npcs/`、user save/settings/log/cache、test fixturesは含まない。CARGO dependency inventory/license files、BUILD_INFO、MANIFEST、SHA256SUMSを同梱した。

ZIP展開後162 files / 161 checksum entriesを照合しmismatch 0。展開EXEは隣接routine rootから隔離APPDATA/LOCALAPPDATAで`--headless --quit-after 720` exit 0、diagnosticなし、save/settings作成0だった。この起動のみではcombat入力を行わず、NPC personal templatesは作られなかった。抽出したpackage routine payloadをexternal rootにして既存normal main-scene verifierを実行すると、8N-Dは個体NPC 3体のLua route/calls 6/通常skill、8N-Cはactive revision、calls delta 13、slime Lua routeと`slime_slam`を確認し、両方exit 0。実際の初回template作成は抽出専用rootで45 file（3 NPC identity×5 template file×3 isolated campaign）となり、配布payloadから区別した。verifierはpackage routine bytesと同一GDExtension DLL hashを使用したソースmain sceneで、exported EXEへのOS入力による戦闘確認とは区別する。

旧8M/8J/8K/8L/8L-hotfix ZIPは既定SHAと一致し変更なし。通常save/settingsも変更していない。Windows GUI/OS keyboard・mouse、実renderer FPS/frametime、実聴、package GUI save-load-restart、Rust 1.94 exactは`NOT_RUN`。GitHub release/tagなし。H source feature SHAと後続docs-only closeout SHAを区別し、mainはG統合時の`c28bf76d72830b2193a10adc6bdb522a5d5f41fb`のまま。Hのmain統合はChatGPT review後。
