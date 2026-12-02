# Phase 3E/F KO・蘇生・戦闘レポート契約

この文書は、合意済みPhase 3E/Fの実装契約である。3A〜3Dの履歴と受入記録は変更しない。Phase 4の自律NPC戦闘AIとPhase 5の本格レポートUIは対象外。

## 方針

HP、KO、生存状態、cast、threat、対象選択、戦闘セッション、集計は`healer-duty-core`の`Simulation`を正本とする。Godotは移動・描画・入力を接続し、CLIは同じcoreを駆動する。既存core経路を局所拡張し、ECS、汎用event bus、別の戦闘状態正本を追加しない。戦闘集計だけは`simulation/report.rs`へ分離する。

Taunt成功時はcore内の現在targetをcasterへ一度だけ即時変更する。以後は既存110%切替規則を使う。対象KO/despawn/engagement解消時は同じcore経路でtargetを再選択する。GodotやCLIが別の現在targetを保持しない。

## KOと蘇生

- 生存からKOへの遷移（HPが正数から0）とKOから生存への遷移をcoreの共通経路で検出し、一遷移につきイベントを一度だけ記録する。raw診断damageは通常combat効果と区別するが、HP/KO/cleanupの整合性は共有する。
- KO後もentity ID、entity、座標を保つ。KO時にcastを即時中断し、付与/被付与statusとthreat engagementを掃除する。cooldown・GCD・recovery値は保持し、蘇生で初期化しない。KO actorはskill、通常heal、行動を実行できない。通常healは蘇生しない。
- KOからの移動禁止はGodot adapterが担保する。coreの座標commit APIは外部物理解決用として維持し、KO専用の移動APIや移動安全ゲートを追加しない。Godotでは倒れたbodyの移動・followを止め、床上で姿勢/色を変えて表示する。物理的な転落・衝突解決は位置commitと区別する。KO entityは味方蘇生対象として選択できる。
- 型付き`Revive` effectと`friendly_knocked_out` target ruleを追加する。発動者は生存、対象は別IDの友軍KO entityに限る。蘇生は通常cast/検証/消費処理を共有し、受付と完了でactor生存、対象KO、陣営、射程、LOS、移動中断、MPを検証する。対象が先に別castで復帰した場合、後続castは失敗しMP/CDを消費しない。
- `resurrection`の仮値はMP30、cast60tick、cooldown300tick、復帰HPは最大HPの30%、復帰MPは最大MPの10%。割合は整数除算で切り捨てる。最大HPが0なら復帰不可。正の最大HPに対し計算結果が0ならHPを1にする。MPは最大値を超えない。戦闘中使用可。蘇生後に無敵・threat自動復元・蘇生ペナルティ・XP損失は加えない。
- 同tickのKOと蘇生は全効果後に勝敗判定し、蘇生対象をKOのまま扱わない。KO直後のcleanupは蘇生より先に完了し、旧status/engagement/castを復活させない。蘇生後のDoT/HoTは新たな付与からのみ作用する。

## 単一戦闘セッションと集計

- actor別reportは実damage/heal/overhealをeffect source、shield吸収をshield source、MP消費をskill actor、MP回復を受取actor、KOを倒れたactor、蘇生/浄化/beneficial status付与を実行actorへ帰属する。

- coreは明示的に開始した単一sessionを持つ。指定rosterは可変人数の味方/敵で各1体以上、複数敵を許す。rosterはoutcome判定とreport対象を定義する。世界全体の並列encounter管理は対象外。
- outcomeは`Victory`（指定敵全員KO）、`Defeat`（指定味方全員KO）、`Retreat`（明示要求）、`Interrupted`（roster entityのdespawn）。tick末尾の優先順位はroster despawn、味方全KO、明示撤退、敵全KOとし、同tickで両陣営が全KOなら`Defeat`を優先する。KO以外のdespawnを勝利やKOとして数えない。勝敗判定はtick末尾に一度行う。
- reportには開始/終了tick、combat tick数（20Hz）、outcome、roster actor IDとactor別集計のみを含む。実ダメージ、実回復、overheal、盾吸収、MP消費/回復、KO/蘇生、dispellable状態解除数、beneficial status付与回数を集計する。盾吸収は盾source actorへ帰属し、damageと重ねてdamage量へ加えない。HoT/DoTは元sourceへ帰属する。MP消費は成功解決後のみ。回復効率は`effective / (effective + overheal)`、分母0なら0。回復阻害分はoverhealに含めない。
- raw診断操作は通常combat集計と区別し、集計へ加えない。訓練commandは通常combat effect/threat helperを通るため集計する。イベント/効果はtick内で一度だけ計上する。集計値はu64で飽和加算する。
- session終了時にreportを凍結する。開始tickを現在core tick、経過combat tickを終了tickとの差とする。次session開始/練習resetで前reportを置き換える。勝利時に残るHoT/statusはworldに残る。終了後active sessionがない間はそのpulseを集計しない。次session開始後に発生したpulseは次sessionへ帰属する。
- Godotの進行中APIは経過tick/状態要約だけを返す。正確なactor別reportは終了後のみ取得可能とし、進行中にHP/他者MP/status/threat/未解放eventを追加公開しない。内部core診断と`--combat --internal`は従来どおり可。ランキング・責任追及表示は追加しない。

## Godot/CLIと受入

- Godotは既存4人party、訓練敵、移動/follow、選択、感知、skill入力を維持する。`U`/ボタンでResurrection、KOの見た目と停止、練習戦闘開始/撤退/reset、終了reportの簡易表示を追加する。敵自律攻撃は対象外。
- CLIは既存`--combat`を維持し、複数actor/enemy、KO→蘇生、session結果、集計、進行中非公開情報、決定性をcore経路で検証するfixture/modeを追加する。
- 自動受入はRevive content/target制約、通常heal禁止、KO/revive遷移一度性、同tick cleanup、複数cast競合、開始/完了時再検証、MP/CD/cast中断、source attribution、report指標/outcome/凍結/reset、Taunt高threat、同tick直接status、既存88件回帰を含む。Godot bridge/main scene headlessでKO移動停止・蘇生・report境界とfield regressionを検証する。GUI目視は`NOT_RUN`でよく、自動受入のブロッカーにしない。

### 実装方法

既存`Simulation`とeffect解決を維持し、report session/集計を小さな`report.rs`へ分離する。戦闘規則の重複を避け、core report APIをGodot/CLIが読む。新しい汎用抽象層や依存は導入しない。

### 未確定・将来

戦闘値のバランス調整、複数session並列化、蘇生ペナルティ、蘇生後の無敵/脅威復元、詳細UI、ランキング、NPC戦闘AIは将来段階で扱う。
