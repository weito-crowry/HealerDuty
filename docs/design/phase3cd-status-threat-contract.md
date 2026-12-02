# Phase 3C/D 実装契約

本書はPhase 3C/D実装時の暫定契約であり、最終バランス値ではない。3EのKO/revive完全仕様・戦闘報告、3F総合受入、Phase 4戦闘AIは対象外とする。

## 方針

`Simulation`を状態の正本として維持し、状態効果と脅威表をcore内の`simulation/status.rs`、`simulation/threat.rs`へ分ける。GodotやCLIに規則を複製せず、新しいフレームワークや汎用イベント基盤は導入しない。効果定義は型付きJSONとし、既存`effect_id`を読み続けながら`effect_ids`配列を追加して将来の複数効果を支える。

## 3C 状態・効果

- 定義は一意なID、beneficial/harmful分類、1以上のduration tick、dispellable、Refreshまたは上限付きStack、1つ以上の型付き効果を持つ。Stack上限は1〜10。HoT/DoTはperiodを持ち、`1 <= period <= duration`のみ受理する。HoT/DoT以外にperiodを指定した定義は拒否する。
- 効果種別はApplyStatus、RemoveStatus、Cleanse、RestoreResource(MP)、および状態内のHoT/DoT、shield、damage bonus、damage reduction、healing received reduction。未対応種別、重複定義ID、参照切れ、空効果、無効時間・倍率・stack上限はcontent load時に拒否する。
- 状態キーは`(status_id, source_actor)`。Refreshはstack数を1へ戻し、期限と次回周期を更新する。Stackは上限まで1ずつ加算し、上限時も期限を更新する。周期は状態ごとに1本とし、再付与で二重発生させない。
- 状態の直接効果（強化、軽減、shield）は付与直後から有効で、同tickの後続効果にも作用する。期限は`N + duration + 1`（排他的）とし、周期は`N + period`から開始する。tick開始時に期限切れを除き、その後に期限未到来の周期効果を適用する。周期の順はtarget ID、status ID、source IDの昇順。期限境界tickに期限後の周期発動はない。
- 1 tickの順は、tick加算 → 状態期限処理 → HoT/DoT周期処理 → 死亡/移動cast中断 → 期限cast完了 → raw diagnostic → 訓練用Damage/ApplyStatus command → 通常requestを入力順に処理 → KO/期限状態の掃除と死亡actorのcast中断。訓練用Damageはraw diagnosticと分け、通常damage helperを通して軽減・shield・threatを反映する。周期効果や先行cast完了、同tickの即時効果でactorが0 HPになった場合、そのtick終端までに進行castを中断する。
- damageはJSON基礎量に攻撃強化を加算し、軽減を適用し、盾を吸収し、残量をHPへ適用する。各basis point計算は整数除算で切り捨て、途中値はu128、最終効果量はu32上限へclampする。damage bonus、damage reduction、healing received reductionは1効果あたり0〜100,000 bps。減算率の合計はdamage/healingごとに10,000 bpsへclampする。
- 複数shieldは`(status_id, source_actor)`昇順で吸収する。shield量は残量として保持し、枯渇した状態を終了する。通常heal/DoTは0 HP対象へHPを戻さず、蘇生しない。HealingOutcomeのoverhealは軽減後の要求量から実回復を引いた値。
- 付与tick中は新しい状態を周期処理しない。KOまたはdespawnした対象の状態と、そのactorが付与した他対象の状態を除く。DoT/HoTは各周期時に付与元と対象の生存を確認する。3EのKO後復帰方針は別途決める。
- Cleanseはtarget上のharmfulかつdispellableな状態のみを対象とし、`(status_id, source_actor)`昇順で最大指定数の状態groupを全stack除去する。RemoveStatusは指定IDのdispellable状態をsource ID順に除去する。MP回復は既存上限へclampする。
- 自分自身には状態名、残りtick、stack、shield残量を観測Viewで返す。他entityは状態の有無だけを返し、ID・時間・shield量を含めない。GDExtensionの`combat_status(actor_id)`もobserver本人だけにMP/cast/CD詳細を返す。他actor IDには空dictを返す。内部効果eventと正確な脅威値は観測View/Godot UIに載せない。HP投影はPhase 1Eの規則を維持する。

## 3D 脅威・engagement

- 各actorが独立した`BTreeMap<EntityId, u64>`脅威表を持つ。敵対damage actionで双方向engagementを開始し、被害側の表へ攻撃元の実HP damageを加算する。攻撃元の表には被害actorをengagement開始値1で記録し、被害側が敵対対象を選べる関係も保持する。盾吸収量はdamage threatへ含めないが、全吸収でもengagement開始分の1を記録する。
- 実HP回復があったときだけ、回復対象と交戦中で、回復対象にhostileな生存actorの表へ、回復実量の半分（整数除算、切り捨て）を回復者へ加算する。実回復1はthreat 0の行でengagement参加を記録し、0脅威の対象選択はしない。overhealだけなら行を追加しない。HoT/DoTは元の付与actorへ帰属する。shield付与/吸収、buff、cleanse、MP回復はthreatを生まない。
- Tauntはskillのcasterを指定敵の最大threat+JSON marginへ設定し、成功時にその敵の現在targetをcasterへ一度だけ即時変更する。marginは0以上、u64で飽和し、同値はEntity ID昇順。Fadeはcasterの全engagementでthreatを指定bps分、`floor(value*bps/10000)`減らす。0 threatは通常target候補から除外する。
- Engagementは脅威table行の存在で保持し、threatが0になっても明示clearまでは継続する。これにより対象選択から外れたactorにも、交戦中の味方への回復でthreatを加算できる。候補は生存し、table ownerとhostileで、threatが0より大きいentity。最大threatを優先し同値はEntity ID昇順。現在targetが候補でなければ即再選択し、候補ならchallengerが`best*100 >= current*110`（u128整数比較）のときだけ切り替える。Taunt成功後の後続切替はこの通常規則を使う。候補なしはNone。選択中targetはcoreが保持し、Godot/CLIから別のcurrent値を渡さない。
- `clear_engagement(actor)`はactor所有表と全表のactor行を取り除く。KO/despawn時も同じ整合性掃除をする。NPCの自律攻撃・追跡は実装せず、coreはthreat由来の選択結果のみ返す。完全なtable/数値はCLI `--combat --internal`診断に限る。

## 仮デモ値と実装順

JSONの調整可能な初期値は、regen 5 HP/20 tick・100 tick、poison 4 HP/20 tick・100 tick、barrier 60 shield/120 tick、blessing +1,500 bps/120 tick、protection -2,000 bps/120 tick、healing reduction 2,000 bps、taunt margin 50、fade 5,000 bps、meditation 30 MPとする。stack上限のデモは3。既存4 skill、12m/LOS、cast/CD/GCD/recovery規則を維持する。全数値はJSON上の仮値。

1. typed content、validationと既存effect互換を実装・受入。
2. status/計算/周期・KO処理を実装し、core fixtureで境界と効果を受入。
3. source attribution、独立threat table、target選択、taunt/fade、CLI internal fixtureを受入。
4. GDExtension投影、Godot追加操作、main scene headlessと情報漏洩・既存field regressionを受入。1–0を状態/解除skillへ割当て、M/T/Rはmeditation/taunt/fade。訓練用damage/poison操作は通常skill requestと区別してcore通常効果へ渡す。
5. README、roadmap、AGENTS、設計記録を更新し、指定されたworkspace/CLI/Godot/Windows検証を記録する。

### 検討した実装方法

- 現行`simulation.rs`へ全状態を追加すると既存1,224行の戦闘実装がさらに集中するため採用しない。
- `status.rs`と`threat.rs`にのみ責務を分け、固定tickの順序と既存request経路はSimulationが調停する。これはユーザー指定のcore正本を守り、必要な局所分割だけで済むため採用する。
- ECSや汎用effect DSL/event busを導入すると3C/Dを越えるため採用しない。

## 受入範囲

不正content、周期/期限境界、Refresh/Stack、damage/heal/shield/overheal、Cleanse/RemoveStatus、MP上限、KO/despawn、source attribution、独立した2敵table、heal threat、taunt/fade、0 threat/110%切替、無関係敵、clear、再現性、観測投影とHP情報境界を自動確認する。Godot main scene headlessでは通常skill経路による状態効果、threat target切替と非公開情報、既存入力/移動/LOSを確認する。GUI目視はNOT_RUNでよく、3E/3Fのcloseoutは行わない。
