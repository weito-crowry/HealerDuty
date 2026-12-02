# Phase 1A 設計基盤とロードマップ

## 目的と状態

Phase 1Aは設計文書のみを整備する。既存コードを変更せず、Phase 1B〜Fの境界、成果物、受入条件を後続実装の出発点として記録する。未確定事項は選択肢または案のまま残し、不要な抽象化や本番仕様の固定を避ける。

- Phase 0 技術スパイク: **受入済み**。実測記録は `docs/architecture/phase0-spike.md` を参照。
- GUI画面の目視確認: **未実施**。Phase 0受入とPhase 1Aのブロッカーではない。
- Phase 1A: **完了**。設計文書のみを変更し、合意された契約をmainへ統合済み。
- Phase 1B/C: **実装・自動受入確認済み**。本書末尾に仕様と受入証跡を記録する。
- Phase 1D/E/F: **実装・自動受入確認済み**。本書末尾に仕様と受入証跡を記録する。
- Phase 1全体: **1A〜1Fの契約範囲を実装済み**。Phase 2のフィールド移動・衝突・カメラ・ナビゲーション以降は未実装。

## 設計上の優先順位

1. coreを状態とルールの唯一の正本にする。
2. GodotとCLIが同じRust coreを使う。
3. command、固定tick、event、PerceptionView、JSON contentの小さな境界を段階的に作る。
4. 感知情報を隠す遊びを、UIとNPCの両方で同じ情報境界に適用する。
5. 後の拡張余地を残しつつ、今の段階で必要ないECS、プラグイン基盤、LLM判断を追加しない。

## Phase 1B〜Fの実装契約

以下は各段階で満たす振る舞いと確認項目を示す。Rustの型名や内部ファイル分割は既存coreに合わせ、契約を満たす最小構成を選ぶ。段階間で公開境界を共有し、Godot固有型をcoreへ持ち込まない。

### Phase 1B — entity管理

**契約**

- 単一HP状態から、core所有の複数entityを作成・参照・更新・削除できるようにする。
- entityはcore内で一意なIDを持ち、Godot Nodeの生存期間やメモリアドレスに依存しない。
- IDは実行中のシミュレーションで参照可能であることを契約とする。セーブをまたぐ永続IDはここでは約束しない。
- 参照順序を明示し、同じ初期状態から同じ順で参照・列挙できるようにする。
- HPの所有権は引き続きcoreに置く。ECS導入や職業別の完全なentityモデルは要求しない。

**受入条件**

- 複数entityを追加して異なるIDで取得できる。
- 不明または削除済みIDは、別entityの状態を返さず明確に扱われる。
- entityを削除すると以降の一覧・参照に残らない。
- CLIとGodot adapterが、Node参照をentityの正本として保持しない。

### Phase 1C — 固定tick、command、event

**契約**

- coreは外部commandを受け、明示的な固定tickの進行時に順序を決めて適用する。
- tick結果は状態snapshotと、そのtick中に発生したeventを呼び出し側へ返す。
- command処理、AI更新、戦闘更新の実行順を文書またはコード上で明示する。同じ初期状態・seed・command順ではcore結果を再現可能にする。
- eventはcore内の状態変化を伝える。Godot UIへ未加工の隠し情報を流すための経路にはしない。
- 実時間との接続と、20/60/5〜10Hzの各更新頻度は後続で扱う。Phase 0の手動tickを新周波数の実装済み証拠にしない。

**受入条件**

- 固定tickを指定回進めるとtick番号が同じ回数だけ進み、各tickの結果を取得できる。
- 同一seed・同一command列を複数回適用し、coreのsnapshot/event列が一致する。
- commandの順序を入れ替えたケースで、coreの適用順が定義どおり反映される。
- eventの受取側がGodot APIに依存しない。

### Phase 1D — JSON content検証

**契約**

- スキル、職業、ステータス、アイテム、敵、マップ、AIのデータをJSONから読み込む方向にする。
- Phase 1では後続で必要な小さなデータ型から開始し、識別子、参照、型、必須値、範囲、対応する効果種別を検証する。
- 不正な定義は、対象ファイルと項目が分かるエラーとして返す。未対応の効果を暗黙に成功扱いしない。
- データ形式の版管理やhot reloadはこの段階の必須契約に含めない。

**受入条件**

- 有効な最小JSON定義を読み込み、core内の利用可能な定義として参照できる。
- 重複ID、存在しない参照、誤った型・範囲、未知の効果種別を個別に検出する。
- エラーには修正対象を特定できるファイル名と項目位置またはパスが含まれる。
- 不正な定義が正常な定義へ黙って置き換わらない。

### Phase 1E — Perception基盤

**契約**

- WorldStateは正確な戦闘状態を保持し、PerceptionViewは観測者ごとに公開可能な情報を表す。
- プレイヤーUIとNPC判断はPerceptionViewを入力にできる。Godot側がWorldStateを直接読まない。
- HPの段階表示、MP、状態異常、バフ残り時間、敵意、攻撃予兆などを、情報段階と観測者に応じて表現できる基盤を作る。
- 感知能力・装備などの解放方法は差し替え可能な案として残し、個別スキルの習得表をこの段階で固定しない。
- 戦闘中のeventやログも同じ公開範囲を尊重する。

**受入条件**

- 情報が制限された観測者には、未解放の正確な数値がPerceptionViewに含まれない。
- 解放済み観測者には、対象情報の正確な値を含むPerceptionViewを返せる。
- 外見・動作などの定性的情報と、正確な数値情報を区別して扱える。
- UI向けとNPC向けの投影で、権限外のWorldState情報を返さない。
- event/log表示経路のテストでも、未公開数値が露出しない。

### Phase 1F — CLI統合

**契約**

- CLIはcoreの初期状態、seed、command列を与え、複数entity、tick、event、PerceptionViewの検証に使う。
- CLIにゲーム規則や独自HP/戦闘状態を複製せず、coreの公開APIを通じて結果を表示する。
- Godotを起動しないWindows nativeの反復確認経路とする。

**受入条件**

- CLIで短い固定シナリオを実行し、tickとcoreが返した主要状態・eventを表示できる。
- 同じ入力で繰り返したCLI実行が同じ主要結果になる。
- CLIとcoreの統合確認でGodot engine/crateを必要としない。
- CLIに独自のHP正本や、coreと異なる戦闘計算がない。

## 後続ロードマップ

| 段階 | 目標成果 |
| --- | --- |
| Phase 0 | Godot Standard、Rust、GDExtension、CLI、coreの技術スパイク。受入済み |
| Phase 1A | 設計体系とPhase 1B〜Fの契約・受入条件。文書のみ |
| Phase 1B | core内のentity識別とライフサイクル |
| Phase 1C | 固定tick、command適用、event返却、再現性の土台 |
| Phase 1D | JSON contentの読み込みと参照・値の検証 |
| Phase 1E | WorldStateからPerceptionViewへの観測投影 |
| Phase 1F | 同一coreを使うheadless CLIシナリオ |
| Phase 2 | 連続空間のフィールド移動、衝突、ナビゲーション、射程・射線境界 |
| Phase 3 | 共通戦闘規則とスキル効果。回復、防護、強化、ヘイト、資源、状態異常 |
| Phase 4 | 追従、索敵、位置取り、役割行動を持つNPC AI |
| Phase 5 | PerceptionViewを用いた対象、HP/MP、状態、スキル等の戦闘UI |
| Phase 6 | 敵編成、狩場、ボスフェーズ、予兆、追加召喚 |
| Phase 7 | レベル、職業、スキル、装備、消耗品、必要最小限のセーブ |
| Phase 8 | 森林1マップ、基本4人PT、4種の通常敵＋簡易ボスを通したMVP統合 |
| Phase 9 | NPCの固有ID、募集、目標、関係、評判、ギルド、他パーティー |
| Phase 10 | 市場・精錬・製作・Need/Greed、経済、ゲーム内時間、LOD世界シミュレーション、セーブ版管理 |

各段階の具体的なデータ数値や内容量は、その段階で必要になったときに設計する。後続の実装が前段階の未実施事項を理由に不要な包括ゲートを新設しない。

## MVPの範囲

**設計目標案**は森林フィールド1つ、ヒーラー＋タンク＋近接DPS＋魔法DPSの基本PT、基本狩り、スライム／狼／毒蜘蛛／術師の4種と守護者の簡易ボス、感知／回復／バフ／ヘイト／MP／状態異常の最小ループ、必要最小限の育成・装備・セーブ。戦闘後レポートは回復、overheal、防護、バフ、浄化、MPなど支援の成果を記録する。

この範囲は実装順の目安であり、バランス、敵のAI詳細、セーブ形式、各スキルの係数を確定するものではない。

## 設計継続項目

- ダメージ・回復式の係数と適用順
- 状態効果ごとの重複方針
- 感知段階とスキル／装備ごとの解放情報
- entity IDのセーブをまたぐ永続性
- NPCの役割ごとのUtility評価、指示UI
- tick周波数と性能目標の実測条件
- Godot空間処理と簡易空間アダプターが共有する範囲
- セーブデータの導入段階、版管理方式

## Phase 1B/C 実装記録（2026-12-02）

### 確定した実装挙動

- `healer-duty-core` の `WorldState` がlive entityとHPの正本を持つ。Godot Nodeは描画上の存在であり、HPを所有しない。
- entity IDは同一simulation内の型付き`EntityId(u64)`。1から単調採番し、削除後も再利用しない。`u64::MAX`は一度だけ割り当て、その後のspawnは`EntityIdOverflow`を返す。永続IDは提供しない。
- spawn/despawnは初期化・ライフサイクルAPIとしてtick外から行う。despawn済みIDはlookupで`None`、再度のdespawnは`false`となる。
- `WorldState`は`BTreeMap`で管理し、entity一覧とtick snapshotをEntityId昇順で返す。
- `Simulation`はworldと`u64` tickを所有する。`advance_fixed_tick(commands)`はtick overflowを先に検査し、次tickへ進めた後にsliceで渡されたcommandを先頭から順に適用し、更新後snapshotを返す。空command列でもtickは1進む。
- commandは`Damage`または`Heal`。amountが0なら`ZeroAmount`、存在しない/削除済みIDなら`UnknownEntity`として、そのcommandだけを拒否する。amount=0と不明IDが同時の場合は`ZeroAmount`を先に返す。拒否はzero-based command indexとtarget IDを含む。
- 拒否commandはHPを変更せず、tick内の先行commandを巻き戻さない。後続commandも入力順に処理する。過剰damage/healは既存`Health`の上下限処理で適用し、実際に変化した量だけをeventに記録する。上限/下限に達したno-op commandはeventを作らない。
- eventとrejectionはそれぞれ入力順を維持する。snapshotはtick終了時の全live entityを含み、engine API型を含まない。
- tickが`u64::MAX`の場合は`TickOverflow`を返し、そのtickのcommandを適用せずworld/tickを維持する。
- この段階では乱数を使わないため、seed/RNGを追加しない。同一の初期状態とcommand列は、固定tick、安定ID順、明示command順で再現する。
- Godot adapterはdemo allyのEntityIdと未適用command queueを保持し、既存`_physics_process`のfixed tickでqueueをcoreへ渡す。Godot UIには従来どおり感知後のHP scalarを表示するが、内部snapshot/event/rejectionの生データを表示・ログへ流さない。感知表示はPhase 0の仮UIで、正式な観測境界はPhase 1E。
- CLIはcoreのみを使う決定的な複数entity診断シナリオを実行する。正式なPhase 1F CLI契約・入力形式はまだ作らない。

### 今回の範囲外

Phase 1D JSON content、Phase 1E正式PerceptionView、Phase 1F正式CLI、敵AI、本番戦闘規則、RNG/seed、実時間tick頻度の変更は対象外。Godot GUIの目視確認は強制せず、未実施として別記する。

### 受入証跡

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS、exit 0 |
| `cargo check --workspace` | PASS、exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS、警告なし、exit 0 |
| `cargo test -p healer-duty-core` | PASS、unit 2件・integration 9件 |
| `cargo test -p healer-duty-cli` | PASS、1件 |
| `cargo test -p healer-duty-core --test fixed_tick_commands` | PASS、4件。削除済みIDへのcommand拒否と後続commandの適用を含む |
| `cargo test --workspace` | PASS、合計12件、失敗なし。GDExtension test executableのリンクを含めtest profile完了まで13分09秒 |
| `cargo run -p healer-duty-cli` | PASS、2 entity・4 tickの決定的core診断を出力 |
| `cargo tree -p healer-duty-cli` | PASS、依存は`healer-duty-core`のみ。Godot crateなし |
| `scripts/build-godot.ps1` | PASS、release DLLを`godot/bin`へコピー。VS 2022 x64 Native Tools環境で実行 |
| `scripts/verify-godot.ps1` | PASS、GDExtension load status 2（既ロード）、queue反映・HP clamp・tick 2を確認 |
| main scene headless（`--quit-after 2`） | PASS、exit 0 |
| `scripts/export-windows.ps1` | PASS、`HealerDuty.exe` 109,127,680 bytesを生成 |
| exported exe headless smoke（`--quit-after 2`） | PASS、exit 0 |
| `git diff --check` | PASS、空白エラーなし |
| GUI画面の目視確認 | NOT_RUN。自動/headless確認とは別。 |

`verify_extension.gd`はGodot CLIのSceneTree entrypointを`_init()`に揃えた。以前の`_initialize()`では検証本体が呼ばれず、headless processが終了しなかった。Phase 0の技術記録`docs/architecture/phase0-spike.md`は歴史的記録として変更していない。

## Phase 1D/E/F 実装記録（2026-12-02）

### Phase 1D — JSON content

- `crates/game-core/content/demo.json` に `basic_heal -> heal_small (25)` と `practice_damage -> damage_small (15)` を定義する。CLIとGDExtensionは同一ファイルを `include_str!` で埋め込み、同じ `ContentPack` loaderを通す。
- contentはスキルID、効果ID、Damage/Heal kind、正のu32 amountを持つ。loaderは空または空白だけのID、重複skill/effect ID、未知effect、参照切れ、未知field、不正型、0/範囲外amount、必須fieldを拒否する。ID文字種を小文字ASCIIに限定しない（`validate_id`の実装に一致）。
- `ContentError` はファイル名とJSON pathを持ち、Serdeの型・構文エラーはline/columnも示す。未知定義を既定値へ置き換えない。
- JSON Schema基盤は今回作らない。runtime型/意味検証で現在必要な拒否条件と修正対象pathを示せる。複数editor/runtime間でschema共有する必要が出た時点で再評価する。
- スキルからは既存 `Command::Damage` / `Command::Heal` への変換だけを行う。本格的なcast、cooldown、cost、対象検証はPhase 3。

### Phase 1E — observer別PerceptionView

- `Simulation` がlive observerごとに `Untrained` → `LifeSense` → `Precise` を保持し、despawn時に観測段階も削除する。これは全target共通の暫定段階である。
- 未習得のHP区分は `current * 3 <= maximum` がCritical、`current * 3 <= maximum * 2` がWounded、それ以外がHealthy。最大HP0はCriticalとする。
- 生命感知は `(current * 100 + maximum / 2) / maximum` による整数四捨五入の割合を返し、current/maxは返さない。最大HP0の割合は0。精密感知は実current/max。observer自身は常に正確なHPを受け取る。
- 未知observer/targetは `PerceptionError`。viewはlive entityだけを含む。NPC AIは未実装だが、同じobserver IDを使うcore APIを利用できる。
- event投影は `PerceivedEvent` を返し、精密段階または自身targetの場合のみ実適用量を含める。それ以外はamountを省く。raw `SimulationEvent` と `WorldState` は内部診断用で、Godot UI/NPCへ直接流さない。
- Godot GDExtensionは `perception_view` と投影済み `observed_events` を公開し、`current_hp`、`maximum_hp`、raw `status_text` を廃止する。GDScriptはViewからHP表示を描き、WASD移動を維持する。Q/回復と検証用damageは未習得でも使用できる。
- MP、status/buff、threat、telegraph、target別感知、NPC AI、対チート境界は未実装。完全な情報推測防止は目的にしない。

### Phase 1F — 固定CLI

- default scenarioはembedded demo content、player/ally/enemyの複数entity、player/allyの別観測段階、3 fixed tick、command、event projectionをcore APIで実行する。
- default表示は各observerのPerceptionViewと投影eventのみ。`--internal` は明示的な検証用raw snapshot/event診断を追加表示する。
- RNGを使わないためseed/RNG基盤は追加しない。CLI crateはcore以外にGodot依存を持たない。
- Phase 2のフィールド移動・衝突・カメラ・ナビゲーションは対象外。既存GodotデモのWASD移動は維持する。

### Phase 1D/E/F 受入証跡

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS、exit 0 |
| `cargo check --workspace` | PASS、exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS、警告なし、exit 0 |
| `cargo test -p healer-duty-core -p healer-duty-cli` | PASS、core 29件・CLI 2件 |
| `cargo test --workspace` | PASS、合計31件（core 29・CLI 2）、失敗なし、29.6秒 |
| `cargo run -p healer-duty-cli` | PASS、3 tick・複数observerのobserver-facing出力。繰返し結果一致を自動test |
| `cargo run -p healer-duty-cli -- --internal` | PASS、明示したinternal diagnosticに限りraw snapshot/eventを表示 |
| `cargo tree -p healer-duty-cli` | PASS、依存はcoreとJSON loaderのみ。Godot crateなし |
| `scripts/build-godot.ps1` | PASS、VS 2022 x64環境でrelease DLLを生成・配置 |
| `scripts/verify-godot.ps1` | PASS、load status 2。3段階PerceptionView、回復/damage、tick/clamp、投影eventを確認 |
| main scene headless（`--quit-after 2`） | PASS、exit 0 |
| `scripts/export-windows.ps1` | PASS、`HealerDuty.exe` 109,127,680 bytes |
| exported exe headless smoke（`--quit-after 2`） | PASS、exit 0 |
| `git diff --check` | PASS、空白エラーなし |
| GUI画面の目視確認 | NOT_RUN。自動/headless確認とは別。 |

## Phase 1 全体 closeout（2026-12-02）

- Phase 1A〜Fの契約範囲を実装・受入済みとしてcloseoutした。Phase 1D/E/FはChatGPTレビューで受入可能と確認し、Phase 0/1の過去の仕様・試験表・技術記録はそのまま保持する。
- Phase 1統合前の`main`は`d1143cce77fb57d344d4811b966c4ef4a67ad339`。受入済み`codex/phase1def-content-perception-cli`の`b09873483c4eab052b5088efadf62f211c06a105`（ahead 1 / behind 0）をfast-forwardで`main`へ統合し、通常pushした。統合後の`main` SHAは`b09873483c4eab052b5088efadf62f211c06a105`。
- このcloseoutはPhase 1のHP/content/perception/CLI契約までを対象とする。フィールド衝突や仲間追従はPhase 2の範囲として管理する。
- GUI画面の目視確認は引き続き`NOT_RUN`。自動/headless受入と区別し、Phase 1 closeoutのブロッカーにはしない。
