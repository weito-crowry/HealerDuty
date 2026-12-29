# Phase 3 — 戦闘・スキル実行

## 目的と段階

Phase 3では、Phase 2のフィールド位置と空間queryを使い、coreを正本とする固定tickの戦闘・スキル実行を追加する。数値は遊びを確認するための仮値で、調整可能とする。3A/B、3C/D、3E/Fはそれぞれのcloseout記録を保持する。後続はPhase 4のNPC戦闘AI。

| 段階 | 内容 | 状態 |
| --- | --- | --- |
| 3A | HP/MP、陣営、生存、効果量と観測投影 | closeout済み |
| 3B | 型付きskill content、共通要求、cast/CD/GCD/recovery、移動中断、Godot/CLI接続 | closeout済み |
| 3C | 状態異常、buff、DoT/HoT、shield | closeout済み |
| 3D | threatとengagement | closeout済み |
| 3E | KO/reviveのゲーム仕様、combat report | closeout済み |
| 3F | 統合・操作/情報境界の仕上げ | closeout済み |

2026-12-28以降のTaskHub #955は、Pre-Renewal式の実装を別の小段階として進める: 3-AはATK/MATK/DEF/MDEFのpure formula、3-BはHIT/FLEE、3-Cは通常攻撃/ASPD、3-Dは実戦接続。以下の旧3A〜3F記録は当時の戦闘・skill基盤のcloseout履歴として保持し、TaskHub #955の式段階を混同しない。

## 3A — 戦闘状態と観測

- HP/MPの正本は`healer-duty-core`の`WorldState`。MPは0〜最大値、HPも既存の上限を保つ。
- 陣営は最小の`Ally`/`Enemy`。同陣営はfriendly、異陣営はhostileとして判定する。
- HPが0のentityは行動できない。戦闘用通常healはHP 0から蘇生しない。蘇生の完全仕様は3Eで決める。
- Phase 1のraw damage/healは、明示的な診断API・CLI `--internal`経路に残し、ゲームskill requestとは別の型で扱う。
- 内部heal記録は対象のHP前後、要求量、実回復量、overhealを保持する。観測eventはPhase 1Eの規則で投影し、観測者本人またはPreciseのみ数値を受け取る。
- 自分のMPは正確に観測できる。他entityのMPは今回の`PerceptionView`に含めない。死亡/生存は視覚的に区別できる最小情報として公開し、HP数値はPhase 1Eの規則を維持する。
- MP自然回復、level、stat式、状態異常、buff、threat、敵AIは今回実装しない。練習リセットは明示的なdebug操作として使える。

## 3B — contentと固定tick

### tickと仮content値

- combat tickは20Hz、1tick=50ms。Godot Standardのphysicsは60Hzを維持し、3 physics frameごとに1 combat tickを進める。ゲーム描画frame rateとは独立する。CLIはlogical tickを直接駆動する。
- 全entityの衝突解決後positionを各physics frameでcoreへcommitする契約を保つ。combat tickでは、その同期済み座標から関連actor/target pairのLOSを取り直してcoreへ渡す。
- 初期範囲は12m（3D Euclidean）、skillはLOSを要する。将来8〜12mの範囲で調整する。
- `basic_heal`: heal 25 / MP 8 / cast 20 ticks (1.0s) / cooldown 20 ticks (1.0s)。
- `quick_heal`: heal 15 / MP 12 / instant / cooldown 40 ticks (2.0s)。
- `greater_heal`: heal 60 / MP 22 / cast 50 ticks (2.5s) / cooldown 60 ticks (3.0s)。
- `magic_bolt`: damage 20 / MP 5 / cast 20 ticks (1.0s) / cooldown 20 ticks (1.0s)。
- 共通GCDは20 ticks (1.0s)、短いrecoveryは5 ticks (0.25s)。skill定義に値を持ち、将来調整できる。

### 要求の順序と状態遷移

1. tick番号を1増やす。
2. 詠唱中actorについて、actor/targetの失効と移動中断を確認する。移動中断対象はcast開始位置から0.1m以上離れた場合に中断する。判定は最後にcommitされた物理位置を使い、0.1m未満の揺れは許容する。
3. 期限到来castを、到来tickの新規要求より先に解決する。完了時に生存、対象陣営、3D射程、当該tickのLOS、MPを再検証する。
4. 新規要求をslice順に評価する。1actorは同時に1castまで。tick内で先に受け付けた要求がGCDを開始するため、同actorの後続要求はGCDで拒否する。拒否された要求の後も残りを処理する。
5. 即時skillは受付tick内に解決する。詠唱skillは`completion_tick = start_tick + cast_ticks`とし、期限tickに解決する。
6. 受付時と詠唱完了時は同じ対象関係/距離/LOS検証を使う。LOSを要するskillはそのtickに取得したpair結果を必須とし、未取得とblockedを別理由で拒否する。selfまたはLOS不要skillはLOS fixture不要。
7. GCDはcast開始時に開始し、失敗/中断後も残る。MP消費、効果、cooldown、recoveryは効果が成功した時点で適用する。cast失敗/中断でMP/cooldownは消費しない。
8. cancel request、死亡、対象失効、完了時の遮蔽/射程外/MP不足はcastを終了し、理由を記録する。完了tickと同じtickに来たcancelは、完了が先なので間に合わない。

受付拒否には要求index、actor/target、skill、理由を記録する。無効要求は効果を持たず、後続要求を止めない。entity削除時はactorのcast/cooldown状態を消し、削除targetを参照するcastを掃除する。

### GodotとCLI

- Godotは4人partyとPhase 2のfield/movement/follow/cameraを維持し、静止・AIなしのtraining enemy 1体を加える。combat規則はGodotへ複製しない。
- F1〜F4でparty対象（F1は自分）、Eでtraining enemyを選び、1〜4でskillを実行する。Qはbasic heal alias、Fは既存sense操作。画面ボタンも同じcore requestを送る。
- HUDは自分MP、cast進行、対象の観測HP、生存状態、skill cooldown/GCD、発動/拒否理由を最低限示す。他entityのMPと正確HPは感知境界を越えて表示しない。
- HUD buttonは操作後のWASD移動をfocusで抑止し続けない。ボタン入力の消費は保ち、実main sceneで操作後移動を確認する。
- playerが閾値以上移動すればcast中断。NPC followの移動は許可する。検証damageは明示debug API、通常skill経路から分離する。
- Godot adapterはphysics frameで同期されたpositionから対象pairのraycastをcombat tickごとに採り、`clear`/`blocked`/`missing`をcoreへ渡す。古い値の再利用や無条件clearをしない。CLI fixtureはpairごとに結果を明示する。
- 既存CLI観測scenarioは診断経路として維持し、新しいcombat scenarioは同じcore skill要求/効果経路を駆動する。

## 3C〜3Fの段階分割履歴

- 3C/Dはこの文書の下段「3C/D 実装・受入記録」と、詳細な[実装契約](../design/phase3cd-status-threat-contract.md)に沿って実装した。3A/Bに未使用の汎用拡張基盤は追加していない。
- 当初の分割では3EでKO/revive、報告対象、戦闘終了条件を決め、3Fで操作と観測情報境界を含む総合受入を行う計画とした。後続合意により3E/Fを一括実装し、確定契約とcloseoutを下記へ追記した。

## 3A/B 受入条件

- Core: HP/MP上下限、陣営、生存制約、0HP通常heal禁止、要求/実適用/overheal、自己MPだけの公開、決定性。
- Combat: skill contentのschema/ID/reference/range検証、同tick順、actor単位のcast/GCD/recovery/CD、即時/詠唱期限、手動/移動/失効中断、解決時再検証、射程/LOS/陣営拒否。
- Adapter/CLI: Phase 1の観測シナリオと診断出力を維持し、combat CLIとGodot bridgeが同じcore経路を使う。
- Godot実scene: party 4体、training enemy、selection、skill request、MP/cast/CD、対象切替、WASD移動キャンセル、range/LOS、ボタン操作後移動、Phase 2 field regression。
- 完了時にfmt/check/clippy/workspace tests/CLI/Godot build/verify/field/combat/main scene/Windows export+smokeと`git diff --check`を記録する。GUI目視が未実施なら`NOT_RUN`として残し、自動受入のブロッカーにしない。

## 3A/B 完了記録

### 実装closeout（2026-12-02）

- 3A/Bの合意済み範囲を実装し、3C〜3Fは将来段階として残した。Phase 2 closeoutの内容と証跡は変更していない。
- Coreは`WorldState`のHP/MP、Ally/Enemy陣営、生存判定、通常healの0HP蘇生禁止、要求/実適用/overheal記録を保持する。観測Viewでは自己MPのみ正確に公開し、他者MPを含めない。HP数値とeventはPhase 1Eの投影規則を維持する。
- `demo.json`の仮値は全skill射程12m、GCD20 tick、recovery5 tick。basic healは25/MP8/cast20/CD20、quick healは15/MP12/instant/CD40、greater healは60/MP22/cast50/CD60、magic boltは20/MP5/cast20/CD20。1 tick=50ms、combatは20Hz。Godot physics 60Hzとは3 frameごとに接続し、衝突解決後のpositionを毎physics frame同期する。
- 同tickは既存castの中断確認、期限castの完了、診断効果、新規要求の順。新規要求はslice順、GCDはcast受付時、成功時だけMP/効果/CD/recoveryを適用する。開始/完了時とも現在の生存・対象関係・3D距離・そのtickのLOS・MPを評価し、LOSのmissing/blockedを区別する。
- Godot main sceneはparty 4人と静止訓練敵1体を表示する。対象はF1〜F4/E、skillは1〜4、Qはbasic heal alias、Fは感知、Escはcast中断。debug damageと練習リセットはゲームskill requestと別の診断操作。HUD操作後のWASD移動もmain scene headlessで確認した。
- GUIの手動目視は`NOT_RUN`。headlessのbridge/field/main scene、CLI、Windows export/smokeを受入根拠とする。

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS、exit 0、0.91秒 |
| `cargo check --workspace` | PASS、exit 0、1.22秒 |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS、警告なし、exit 0、0.77秒 |
| `cargo test --workspace` | PASS、合計54件（core 51・CLI 3・GDExtension 0）、失敗なし、1.66秒（増分build） |
| CLI default / `--internal` / `--combat` | PASS、exit 0、2.26秒 / 0.26秒 / 0.27秒。Phase 1 observer出力とraw diagnostic経路を維持し、combat fixtureでtick 21 heal、tick 46 damageを確認 |
| `scripts/build-godot.ps1` | PASS、release GDExtensionを配置、exit 0、7.61秒 |
| `scripts/verify-godot.ps1` | PASS、party 4人+enemy、20Hz、self MP/他MP隠蔽、projection、cast+MPをbridge経由で確認、exit 0、0.89秒 |
| `scripts/verify-field.ps1` | PASS、実main sceneでcast+MP、移動cancel、LOS blocked/clear、field collision/nav/follow、button後移動、core位置同期を確認、exit 0、13.60秒 |
| main scene headless（8 frames） | PASS、exit 0、0.60秒 |
| `scripts/export-windows.ps1` | PASS、`HealerDuty.exe` 109,127,680 bytes、exit 0、13.87秒 |
| exported EXE headless smoke（8 frames） | PASS、exit 0、1.77秒 |
| Windows GUI目視 | NOT_RUN。自動/headless受入のブロッカーではない |
| `git diff --check` | PASS、exit 0、0.12秒 |

## 3C/D 完了記録

### 実装closeout（2026-12-02）

- 3C/Dを[暫定実装契約](../design/phase3cd-status-threat-contract.md)に沿って実装した。型付きJSON複数effect、状態効果、共通damage/heal、独立enemy threat table、taunt/fade、対象選択とGodot/CLI訓練表示をcore正本に接続した。既存4 skillの値と3AB request/MP/射程/LOS/cast/CD/GCD契約を維持した。
- tickは、状態期限→HoT/DoT→cast中断→期限cast→raw diagnostic→訓練command→通常requestの順。付与tickには周期発動せず、期限は排他的。Refreshは周期を一本のまま更新し、StackはJSON上限まで。damageは攻撃強化→軽減→安定順shield吸収→HP。
- threat/heal係数、taunt margin、fade、各status数値は調整可能な仮値。0 threatはtarget選択から除外するが、table行がある限りengagementは維持し、明示clear/KO/despawnで終了する。NPC自律攻撃・追跡はPhase 4。
- 操作は既存1〜4を維持し、5 regen、6 barrier、7 blessing、8 protection、9 poison、0 cleanse、M meditation、T taunt、R fadeを追加。training damage/poisonは通常skill requestと別commandだが、coreの通常effect/threat helperを通す。
- Phase 1EのHP投影を維持し、selfのみ状態詳細とcombat statusを返す。他entityは状態有無だけ。Godotの`combat_status`は他actor IDへ空dictを返す。内部effect event/threat tableはGodot UIへ出さず、CLI `--combat --internal`だけが内部tableを表示する。
- Windows GUI目視は`NOT_RUN`。許可済みの自動/headless確認でPhase 3C/Dを受入。3EのKO/revive完全仕様とcombat report、3F総合受入、Phase 4戦闘AIは後続。

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS、exit 0、0.50秒 |
| `cargo check --workspace` | PASS、exit 0、1.55秒 |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS、警告なし、exit 0、2.59秒 |
| `cargo test --workspace` | PASS、88件（core 84・CLI 4・GDExtension 0）、失敗なし、16.09秒 |
| CLI default / `--internal` / `--combat` / `--combat --internal` | PASS、exit 0、2.04秒 / 0.33秒 / 0.32秒 / 0.26秒。combat fixtureはtick 21 heal、tick 46 damage、敵ごと別tableを確認 |
| `scripts/build-godot.ps1` | PASS、release GDExtension配置、exit 0、12.07秒 |
| `scripts/verify-godot.ps1` | PASS、HoT/DoT/shield/Cleanse/MP、threat heal+taunt、self-only投影と他actor combat status隠蔽、1.08秒 |
| `scripts/verify-field.ps1` | PASS、20Hz/cast/MP/movement cancel/collision/navigation/LOS/button後移動/core sync、13.79秒 |
| main scene headless（8 frames） | PASS、exit 0、0.43秒 |
| `scripts/export-windows.ps1` | PASS、`HealerDuty.exe` 109,127,680 bytes、16.86秒 |
| exported EXE headless smoke（8 frames） | PASS、exit 0、2.45秒 |
| Windows GUI目視 | NOT_RUN。自動/headless受入のブロッカーではない |
| `git diff --check` | PASS、exit 0 |

起動はx64 Native Tools PowerShellで`.\scripts\build-godot.ps1`を実行し、`& .\tools\godot\Godot_v4.7.2-stable_win64.exe --path .\godot`を起動する。Rust/CLIのみなら`cargo run -p healer-duty-cli -- --combat`で固定tick fixtureを確認できる。

## 3E/F 完了記録

### 実装closeout（2026-12-02）

- 3E/Fは[実装契約](../design/phase3ef-ko-revive-report-contract.md)に沿ってcloseoutした。3C/Dの履歴と受入証跡は保持し、同tick status直接効果とTaunt強制targetの不整合修正だけを3C/D契約へ追記した。
- KOはHP=0で同一entity/ID/位置を保持し、coreの生死遷移helperがイベントを一度生成する。KO時にcast/status/threatを即時掃除し、既存cooldownを保持する。ResurrectionはMP30、60tick詠唱、300tick cooldown、HP30%/MP10%（切捨て、正HP最小1、最大HP0は不可）。受付/完了時に対象/LOS/射程/MP等を再検証し、同一対象の競合castは先に成功した一人だけ消費する。
- 戦闘は明示rosterを持つ単一sessionとし、複数enemyを許す。結果はVictory/Defeat/Retreat/Interrupted。tick末尾にroster despawn、味方全KO、撤退、敵全KOを評価し、同tick全滅はDefeatを優先する。reportは終了後だけ公開し、実damage/heal/overheal/shield、MP spend/restore、KO/revive、cleanse、beneficial status付与回数をactor IDへ帰属して凍結する。raw diagnosticは量とKO数に計上せず、training commandは通常effect経路として計上する。残存HoTは次session開始後のpulseから次reportへ計上する。
- GodotはU/ボタン蘇生、練習戦闘start/retreat/reset、KO bodyの姿勢/色表示と移動/follow停止、終了後actor別report表示を追加した。CLIは既存`--combat`を保ち、`--combat-report`で複数actor/enemyのKO→蘇生→撤退を実行する。進行中のsession APIは経過tickだけを返す。Phase 4 NPC戦闘AIとPhase 5本格report UIは範囲外。
- Windows GUI目視は`NOT_RUN`。headless bridge/main scene/field、CLI、export/smokeの自動受入を根拠とする。

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS、exit 0、0.89秒 |
| `cargo check --workspace` | PASS、exit 0、2.14秒 |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS、警告なし、exit 0、5.83秒 |
| `cargo test --workspace` | PASS、合計112件（core 107・CLI 5・GDExtension 0）、失敗なし、24.02秒 |
| CLI default / `--internal` / `--combat` / `--combat --internal` / `--combat-report` | PASS、exit 0、各0.28 / 0.03 / 0.03 / 0.03 / 0.03秒。既存mode維持、report fixtureの蘇生・途中非公開・複数actor/effect帰属を確認 |
| `scripts/build-godot.ps1` | PASS、release GDExtension配置、16.76秒 |
| `scripts/verify-godot.ps1` | PASS、KO/revive/session report bridge、進行中の詳細非公開、0.94秒 |
| `scripts/verify-field.ps1` | PASS、実main sceneのKO表示・移動停止・蘇生・retreat/report、field regression、13.68秒 |
| main scene headless（8 frames） | PASS、exit 0、0.29秒 |
| `scripts/export-windows.ps1` | PASS、`HealerDuty.exe` 109,127,680 bytes、12.70秒 |
| exported EXE headless smoke（8 frames） | PASS、exit 0、1.22秒 |
| Windows GUI目視 | NOT_RUN。自動/headless受入のブロッカーではない |
| `git diff --check` | PASS、exit 0、約0.1秒 |

基本戦闘の自動受入を完了した。Phase 4 NPC自律戦闘AI、Phase 5本格レポートUI、GUI目視は未実施。その他の未確認事項はない。

## Phase 3 Pre-Renewal式段階（TaskHub #955、#958）

### 3-A: 戦闘式基盤（2026-12-28）

- [確定契約](../design/phase3a-combat-formulas.md)に従い、`formulas::pre_renewal`へeffective stat由来のstatus ATK/MATK、physical hard/soft DEF、magic hard/soft MDEFの純粋計算APIを追加した。Phase 1-Aの既存関数は公開名を維持した。
- base statは1..=99で検証し、既存`BaseStats`のbonusを加えたeffective statは99で切らない。Playerはmelee/ranged status ATK curveと入力済みweapon rangeを使い、non-playerはcontent attack rangeを使う。player/non-player soft VIT DEFは別の式・乱数境界を使う。
- weapon/equipment ATK/MATK/DEF/MDEFは数値入力契約に留めた。weapon DB、element/race/size、HIT/FLEEの追加補正、通常攻撃/ASPD、combat接続と既存battle挙動の変更は行っていない。乱数値は関数入力で受け、global RNG stateを導入しない。
- Golden vectorsはPhase 1-Aの回帰に加え、effective stat 109/104、melee/ranged ATK、MATKのexclusive上限、player VIT roll 35 inclusive、non-player VIT roll 16 exclusiveと幅0を固定する。詳細は契約と`pre_renewal_combat_stats.rs`を参照。
- TaskHub #60 rev.1、#63 rev.3、Phase 1-A文書、rAthena固定revision `1c3305835acb7387463b9e1395c2b58082bc8a1b`の該当Pre-RE式とdefault configを照合した。GPLコード/DB本文・行データの転記はない。

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS、exit 0 |
| `cargo check --workspace` | PASS、exit 0、警告なし |
| `cargo test --workspace` | PASS、exit 0。新規combat formula test 8件を含めworkspace全件成功 |
| `git diff --check` | PASS、exit 0。WindowsのCRLF正規化に関するwarningを表示 |

PRは[#6](https://github.com/weito-crowry/HealerDuty/pull/6)、baseは`main`。TaskHub #955には報告コメント#2517を記録し、statusを`review_pending`へ変更した。TaskHub task/activity応答にthread_idは含まれず、この連携からChatGPT thread IDは取得できないため`UNAVAILABLE`として報告した。

### 3-B: HIT/FLEE・通常攻撃命中・CRI・完全回避（2026-12-28）

- [確定契約](../design/phase3b-pre-renewal-accuracy.md)に従い、HIT/FLEE、通常攻撃命中率とdefault clamp、critical rate/抽選、perfect flee/Lucky Dodgeを`formulas::pre_renewal`へpure APIとして追加した。既存`base_hit`、`base_flee`、`default_normal_attack_hit_rate_percent`は公開互換を維持し、Phase 3-A `EffectiveCombatStats`を使うeffective APIは99超を保持する。
- rAthena default target-count FLEE penaltyはPC対象にだけ適用し、rate clamp前に整数切捨てする。CRIは1/1000、通常hit rateは1%単位。`rnd()%1000 < rate`と`rnd()%100 < hitrate`のrollを関数入力にし、乱数生成・global stateは加えない。
- target LUK critical shieldは通常`2*LUK`、non-PC attackerからPC targetのみ`3*LUK`。PC targetのcritical defense percentはその後に整数除算。Lucky Dodgeはcritical/hitより先に評価し、critical成立は通常hitを保証する契約を記録した。
- skill id、必中skill/property、perfect-hit、Fogwall/arrow/weapon/status固有命中補正、range/LOS、属性等は入力対象外として明記した。現行combat実行へは接続せず、通常攻撃/ASPDは3-C、実戦接続は3-Dに残す。
- 手計算golden vectorsと7件の新規境界テストでeffective stat 99超、PC/non-PC target-count penalty、5..=100 clamp、critical盾/PC defense順、0..999と0..99 roll境界を固定した。

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all` | PASS、exit 0 |
| `cargo check --workspace` | PASS、exit 0、警告なし |
| `cargo test --workspace` | PASS、exit 0。新規`pre_renewal_accuracy` 7件を含むworkspace全件成功 |
| `git diff --check` | PASS、exit 0。CRLF正規化warningあり |

PRは[#7](https://github.com/weito-crowry/HealerDuty/pull/7)、baseは`main`（`2e58df37aa6ba11a509fc8d0549a4877e77e5986`）。GitHubでOPEN/CLEANを確認し、未mergeのレビュー待ち。TaskHub #958へ検証コメントを記録して`review_pending`へ移行する。ChatGPT execution thread IDはTaskHub API応答で取得できないため、`UNAVAILABLE`として報告する。

### 3-C: 通常攻撃・ASPD（2026-12-28）

- [確定契約](../design/phase3c-pre-renewal-normal-attack-aspd.md)に従い、job×weaponの基礎motion値を数値入力とするPC ASPD/motion/delay計算と、content AttackMotion/AttackDelayを分けたordinary monster計算を追加した。職業/weapon全tableはPhase 7へ残した。
- Phase 3-A/B APIを合成する単発物理attack resolverを追加した。perfect dodge→critical→hit、critical weapon maximumとDEF無視、通常hitのexclusive weapon range roll、hard→soft DEF、minimum damage 1、条件付きrandom stream消費順を実装した。
- `AttackCadence`は絶対millisecond時刻でdue件数を返し、遅れ後もcadence phaseを保つ。UI/action timing・session中断処理へは接続しない。
- review #2520/#2529の関連P2を確認した。stat/motionの積はu128、attack component和と時刻進行はoverflowを明示処理。critical defense u16/全u8 attacker count/乱数消費順を境界テストにした。MDEF policy、256以上roster countへの変換、multi-attackの前段抽選は3-Dへ記録した。
- 代表job/weapon値はNovice/Fist=500ms、Swordman/1hSword=550msのみをfixtureとして利用した。fixed rAthena Pre-RE commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` のsource linkと手計算vectorsを契約へ記録し、GPL code/DB rowを転記していない。

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS、exit 0 |
| `cargo check --workspace` | PASS、exit 0、警告なし |
| `cargo test --workspace --quiet` | PASS、全416件成功、0 failed |
| `pre_renewal_normal_attack` | PASS、新規15件 |
| `git diff --check` | PASS、CRLF正規化に関するwarningのみ |

PRは[#8](https://github.com/weito-crowry/HealerDuty/pull/8)、baseは`main`（`c2fbed73eb33a74af24b78d1c910512dd210a062`）、head branchは`phase3c-normal-attack-aspd`。GitHubでOPEN/mergeableを確認し、自己mergeせずレビュー待ちとした。TaskHub #959には報告コメント#2537を記録し、statusを`review_pending`へ変更した。TaskHub task/activity API応答にexecution thread_id欄がないため、この連携からのThread ID報告は`UNAVAILABLE`。

### 3-D: 通常物理攻撃の実戦接続（TaskHub #960、2026-12-29）

- 詳細設計は[Phase 3-D design](../design/phase3d-prerenewal-combat-connection.md)、試験結果は[Phase 3-D acceptance evidence](phase3d-prerenewal-combat-acceptance.md)に記録した。
- [確定契約](../design/phase3d-prerenewal-combat-connection.md)に従い、3-A/B/Cのpure formulaと通常攻撃resolverを固定tickのSimulationへ接続した。プレイヤーは既存どおりヒーラーで、通常攻撃は明示request時だけ。session中のtarget付きAct/Wait NPCと敵はexisting plain-damage `attack_skill`を通常攻撃へ写して反復し、special/cast skillは既存経路を維持する。
- 通常damageは既存HP/shield/mitigation/threat/report/event経路を通す。Godotへは既存feedback APIでattack kindを追加投影し、HUD logにhit/critical/miss/perfect dodgeを表示する。Lua routineのtyped requestにも通常攻撃/停止を追加した。
- 同tickはactor EntityId昇順、1 actorあたり最大1発。遅れたdue攻撃のburst catch-upを行わず次回を現在tick起点へrebaseする。attempt前にtarget、生存、hostile session pair、range、fresh LOSを再確認し、先行lethal attack後のactorはskipする。attacker countはu8最大255へsaturateする。
- P2のaggregate total_range整合性、u32 random width可到達性（幅2^32まで）、count 256以上のsaturationを実装・テストした。3-A effective physical status ATKの極値積算はu128へ変更し、component合算はcheckedのままにした。
- 固定rAthena commitの代表job/weaponを照合し、現行healing_staffにstaff/ATK10/level3/range1mだけを持たせた。full DB、element/race/size/refine、dual wield、arrow/ammo、special skill、multi-attackは後続。magic resolverは接続せず、hard MDEF >100とmagic極値の実戦挙動は未確定のためPhase 3-E追跡とする。

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS、exit 0 |
| `cargo check --workspace` | PASS、exit 0、警告なし |
| `cargo test --workspace --quiet` | PASS、全workspace suite |
| CLI autonomous / progression / balance / boss | PASS。normal attack実damage、同一fixture replay、support ON/OFF、save/new-process readを確認 |
| Godot x64 release GDExtension build | PASS |
| Godot headless extension / field / HUD / balance / boss / progression / save / field-roster / camp-recovery / pause / Phase 8G/H/I-A/I-B/I-C/K/L/L-live/M/8N-C/D/E/F/G/H | PASS、全25対象verifier |
| Windows GUI目視 / OS mouse | NOT_RUN |
| `git diff --check` | PASS、CRLF正規化warningのみ |

### 3-E: Pre-Renewal魔法攻撃/MDEFの実戦接続（TaskHub #962）

- [確定契約](../design/phase3e-prerenewal-magic-connection.md)、[受入証跡](phase3e-prerenewal-magic-acceptance.md)に従い、Phase 3-A MATK/MDEF pure APIを通常CombatRequest/cast経路へ接続した。contentの`damage_formula`指定により`magic_bolt`/`caster_bolt`だけを対象にし、friendly heal/support、未指定skill、practice/physical attack、area skillのfixed effect behaviorを保つ。
- Existing `EffectDefinition::Damage { amount }`を変更せず、magic skillのamountをMATKへ加算する。rank power/flatを適用し、exclusive MATK roll、hard MDEF percentage→soft MDEF減算→minimum 1、checked conversionの順で解決する。formula errorは`CombatFormulaOutOfRange`へ統一し、cast completion時は既存`InvalidAtCompletion` cancelへ流す。
- Fixed rAthena Pre-RE source commit `1c3305835acb7387463b9e1395c2b58082bc8a1b`との照合では、hard MDEF 101の負signed intermediateをsoft stageまで保ち、その後minimum damageを適用する。rAthena default hard MDEF capとの違いもpure numeric API boundaryとして記録し、stock actorで101が可能とは主張しない。
- 現contentにweapon/equipment MATK・hard MDEF fieldがないため、実戦入力は0。effective INT/VITからstatus MATKとsoft MDEFを得る。決定的rollはtick/actor/target/skill/rankでkeyし、global RNGやsave stateを加えない。save schema v6、Godot/Lua projection、既存physical attack pathは変更しない。
- Golden coverageはhard MDEF >100、minimum placement、exclusive range、weapon/equipment加算、checked u64/i128 overflow、RNG width 2^32、final u32 boundary、通常Damage/report統合、overflow cast completionでのMP/HP無変更を含む。

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` / `cargo check --workspace` / `cargo test --workspace --quiet` | PASS |
| CLI `--autonomous-combat` / `--progression-scenario` / `--balance-scenario` / `--boss-scenario` | PASS。INT+3後のmagic_bolt requested damageは20→23、balance fixture replay一致 |
| Windows x64 release GDExtension build | PASS。Visual Studio 2022 x64 DevCmdを使用 |
| Godot headless verifier suite | PASS、25/25。通常field magic bolt feedbackを含む |
| `git diff --check` | PASS。CRLF normalization noticeのみ |
| Windows GUI目視 / OS mouse / render FPS | NOT_RUN |

TaskHub #962の設計・受入添付を実装前に登録した。main向けPR作成後、TaskHubを`review_pending`へ移行する。

### 3-F: Pre-Renewal戦闘基盤の統合受入（TaskHub #967、2026-12-29）

開始基準はmain `f3b2d6a94b4f54b5e2a0e1bccf2a4a2e061ef3d8`。設計と受入境界は[Phase 3-F文書](../design/phase3f-prerenewal-integration-acceptance.md)、前段レビューと共有資料の判断はTaskHub #967設計添付#75・verification evidence添付とreport commentに記録した。

- プレイヤーはヒーラー手動操作のまま。複合受入は`--balance-scenario`、`--save-scenario`、新設`--phase3f-integration-scenario`と通常攻撃専用core regressionで構成する。balance/save fixtureの正本や戦闘規則は複製しない。
- 新規core regression `multi_enemy_normal_attack_orders_retarget_and_replay_without_duplicate_attempts` は、同じ複数敵sessionでplayer requestなしの攻撃なし、同tick重複orderの1 attempt化、死亡tick/死亡後のdead target除外、NPC target切替、actor単位1 attempt/tick、20tick以上のcadence、同一trace replayを確認する。dead target生成のDiagnosticCommandはテストfixtureの死亡境界を固定するためだけに使う。
- balanceの通常狩り/育成支援fixtureはpoison spiderを通常field報酬・習得/装備後に撃破し、Victory、heal/overheal/shield/cleanse `17/0/65/1`、KO/revive `3/0`、reward XP/jobXP/currency `120/80/21`で2回一致。自律狩りはRetreat後の帰還・Rest・再索敵と報酬なしを確認。guardianはVictory、phase通知、summon 2/2、cone/circle cast `2/1`、player dodge `2/1`、heal/shield/cleanse `62/97/5`、4 recipient reward `500/400/100`、save schema v6 roundtripを確認した。save runnerはreport再読込時の重複grantなし、new Simulation/new process read、次session Victoryと報酬までPASS。
- 8N-C CLI受入runnerはcombat出力をUseSkillだけで判定していた。Phase 3-D以降の合法normal attackで戦闘するslime/wolfをfalse failureにしていたため、通常攻撃eventをdeterministic signatureに加えてSkillまたはnormal attackのどちらかを認めるよう修正し、`normal_attacks_count_as_monster_routine_combat_output`を追加した。core/Godotのゲーム挙動は変更していない。

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS、exit 0、3.2秒 |
| `cargo check --workspace` | PASS、exit 0、2.5秒 |
| `cargo test --workspace --quiet` | PASS、37 test targets、439 passed、0 failed、24.3秒 |
| CLI全entry path | PASS、16/16: default、internal、combat、combat+internal、combat-report、autonomous-combat、field、hunting、boss、progression、balance、save、Phase3F、routines-validate、monster-routines、party-routines |
| Windows x64 Release GDExtension build/copy | PASS。Visual Studio 2022 Community `vcvars64.bat`でx64環境を初期化。 |
| Godot headless `scripts/verify*.ps1` | PASS、25/25、0 failed。balance/boss/field/roster/camp recovery/HUD/pause/progression/save/8G/H/I-A/B/C/K/L/L-live/M/8N-C/D/E/F/G/Hを含む。 |
| source main scene / exported EXE headless smoke | PASS、各`--quit-after 8`、exit 0。isolated APPDATA/LOCALAPPDATAを使用。 |
| Windows GUI目視 / OS mouse / render FPS | NOT_RUN。GUI起動をComputer Useで試したところauto-reviewに拒否され、`Computer Use was not approved to use healerduty`。headless成功から人手受入を推定しない。 |
| `git diff --check` / `git diff --cached --check` | PASS、exit 0。CRLF normalization warningのみ。 |

既存export手順でcandidateを`D:\weito\Documents\src\codexapp\HealerDuty\godot\export`へ出力した。起動はworkspace rootのPowerShellで次を実行する。PCKとDLLはEXE横の同directoryに置く。

```powershell
Start-Process -FilePath (Resolve-Path .\godot\export\HealerDuty.exe) -WorkingDirectory (Resolve-Path .\godot\export)
```

| 成果物 | bytes | SHA-256 |
| --- | ---: | --- |
| `godot/export/HealerDuty.exe` | 109127680 | `4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668` |
| `godot/export/HealerDuty.pck` | 412844 | `E7F31D2B1108E2B9AA8D573DD8FDEFCF1CB2C48E370B26D641C43D02A8EBED23` |
| `godot/export/healer_duty_gdextension.dll` | 9953792 | `23268DB9F5A2DC4FD268538F45E51AAC5DC2B6D1FCE58CFE06E2566573B8EE16` |

P2留保の扱い:

- #2520: effective physical status ATKの極値積算はPhase 3-Dでu128へ移し、component合算はchecked。hard MDEF >100はPhase 3-Eどおりraw pure numeric API境界で、現stock contentから設定できず、今回の不具合ではない。
- #2529: CRI/roll境界は3-B/Cのpure API・回帰で固定。非MOBの将来actor分類や未導入bonusは後続。
- #2539: cadence burst catch-up、range total整合、u32 random widthとu8 count saturationは3-Dで対処済み。multi-attack/arrow/ammo/special statusは未導入。
- #2555: schedule数とrAthena `unit_counttargeted`は完全同義でない。今回の死亡/多敵/cadence fixtureはcore観察結果を固定したが、全対象count意味論をsourceと一致すると主張しない。progressionのないnon-PC全stat=1 fallback、hard DEF=0、代表PC weapon/job値、RNG分布性質の未評価は引継ぎ。
- #2566: weapon/equipment MATKとhard MDEF content fieldがないため現実戦入力は0。非PC stat fallback、skill固有の完全rank/modifier、status/element/card/属性互換、同key deterministic RNGの重複可能性は後続/既知境界。

共有資料#63 rev.3は固定rAthena source照合用、#62 rev.2は参考調査、#61 rev.3と#60 rev.1は検討/分割案として扱い、確定仕様に置き換えなかった。#67のskill-tree契約を含め、既存Phase 3-A〜E文書を優先した。

Phase 4の開始可否: Phase 4A-Fは`docs/roadmap/phase4-npc-ai.md`で実装・自動受入済み。新たなPhase 4開始や追加ゲートは不要で、既存closeoutを維持する。Phase 3-FはPhase 4を再開/やり直す条件を作らない。

PRは[#11](https://github.com/weito-crowry/HealerDuty/pull/11)、base `main`=`f3b2d6a94b4f54b5e2a0e1bccf2a4a2e061ef3d8`、head `1f966c04a5b47a55dbea09f3ff176b95fd9ce050`。OPEN、review待ち、未merge。TaskHub #967はdesign #75 rev.2とverification evidence/reportを記録して`review_pending`にする。CodexBridge Thread ID `01a2c083-d250-79e3-a2a9-685f5ac28ce2`。
