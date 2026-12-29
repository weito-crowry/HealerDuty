# Phase 4-C2: Increase AGI / Decrease AGI

## 確定契約

- 対象は`al_incagi`と`al_decagi`のrank 1〜10。sourceの9 cellsを暫定9mとして扱い、INCAGIはfriendly、DECAGIはhostile、どちらもLOSを要求する。
- INCAGI rank LはAGI `+(L+2)`、SP `15+3L`、HP 15、持続 `40+20L`秒。DECAGI rank LはAGI `-(L+2)`、SP `13+2L`、持続`30+10L`秒。player相手のDECAGIだけ持続を半分にする。
- どちらもbase cast 1000ms、ACD 1000ms。ACDは現在のcombat contractに従って`recovery_ticks`へ対応し、独立cooldown/GCDは0とする。
- この実装では両skillの既存cast movement-interruption contract（`interrupt_on_movement=false`）を維持する。移動中もcastを継続し、完了前はHP/MPを支払わない。
- HPコストはcast効果解決時に支払う。HPが15以下なら拒否し、16なら支払い後1 HPを保つ。MP/SP、HPが揃わないrequestは資源を部分消費しない。
- 同じstatusの再付与はReplaceでrank・source・expiryを更新する。Increase AGIとDecrease AGIは互いのstatusを除去してから適用する。
- signed status stat modifierを共通化し、effective statは0〜65535へclampする。VIT/INT変更時は最大HP/MPを再計算し、現在値を新しい上限へclampする。
- Increase AGIの移動速度status値25はrAthenaのdelay-rate補正として扱う。Coreは速度率75/125を基礎m/sへ逆数適用し、GodotはCoreのmilli-m/s projectionをNavigationAgentとCharacterBodyの移動へ使う。既存PC/party/training fixture速度とmonster content速度を基礎値として維持する。
- Pre-RE ASPDではIncrease AGI後のeffective AGIを既存PC攻撃間隔式へ渡す。rankをもう一度直接ASPDへ加算しない。固定status.cppの直接rank加算は`RENEWAL_ASPD`側で、Pre-REの通常経路ではない。
- DEX cast reductionはrank parameterで明示opt-inする。AL_INCAGI/AL_DECAGIだけに固定source `base_ms * max(150-DEX,0) / 150`を適用し、他の既存custom skill cast値は変えない。core tickは50msなので、正の計算結果は完了時間を超えて早くならないようtick単位へ切り上げる。DEX 150以上は0 tick。
- DECAGI成功率は`50 + 3L + floor((caster BaseLv + effective INT)/5)` percentを基礎にする。固定sourceが参照するtarget hard MDEF（`status->mdef`。INT由来のsoft `mdef2`ではない）をpercentage pointで差し引き、positive basis-point rateを0.1%単位へ切り上げ、rateが100%相当以上なら自動成功とする。現在のHealerDuty actor/equipment contentにhard MDEF入力はないためruntime valueは0。追加のarmor MDEF・race/element・item status resistance・BossResist・status-db min-rateは未実装依存として残す。
- Save schemaを上げず、古い正数status cacheはsigned cacheとして読めるようにする。missing legacy cacheはcontentから再構築し、present cacheがcontentと異なるsnapshot、content rank上限を超えたstatus rank、Replace statusのcross-source重複は拒否する。

## 固定source照合

参照commitはrAthena Pre-RE `1c3305835acb7387463b9e1395c2b58082bc8a1b`。
固定revisionの一次資料: [skill_db.yml](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_db.yml)、[skill.cpp](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp)、[status.cpp](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/status.cpp)、[pre-re/status.yml](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/status.yml)、[skill.conf](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/conf/battle/skill.conf)、[status.conf](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/conf/battle/status.conf)。

|項目|固定sourceの確認|HealerDutyへの対応|
|---|---|---|
|Skill rank値|AL_INCAGI: max10、Range9、Cast1000ms、AfterCastActDelay1000ms、HpCost15、SP18〜45を3刻み、Duration60〜240秒を20秒刻み。AL_DECAGI: max10、Range9、Cast/ACD各1000ms、SP15〜33を2刻み、Duration40〜130秒を10秒刻み。|rank JSONへ全20行を明示。9mはcell-meterの暫定対応。|
|AGI|`SC_INCREASEAGI`/`SC_DECREASEAGI`は`val2=2+rank`を足し引きし、effective AGIは0〜`USHRT_MAX`へclamp。|signed status cacheを使い、base/equipment/statusを広い整数で合成後0〜65535へclamp。|
|移動|Increase AGIはmovement haste value 25、Decrease AGIはslow value 25。sourceは`speed_rate`を`100 - 25`/`100 + 25`にして`speed * speed_rate / 100`、rateを40以上へclampした後、walk speedを`MIN_WALK_SPEED..MAX_WALK_SPEED`へclampする。|このprojectの速度率も最低40を保ち、m/sへは`base * 100 / rate`で変換する。Increaseは約4/3倍、Decreaseは0.8倍。|
|ASPD|AGIはPre-RE player base amotionへ反映される。`status_calc_aspd`内のIncrease AGI rank bonusはRenewal ASPD compile branch。|既存Pre-RE `player_attack_timing`へeffective AGIを通す。別rank bonusを重ねない。|
|相互解除|`db/pre-re/status.yml`のIncreaseagi `EndOnStart`にDecreaseagi、Decreaseagi `EndOnStart`にIncreaseagiがある。|効果適用時に逆statusを除去。再付与は同一statusをReplace。|
|持続|Decreaseagi `status_get_sc_def`はplayer durationを1/2。|Player actor種別だけduration ticksを半分にする。|
|DECAGI耐性|status.cppはhard MDEFの`status->mdef`を`sc_def2 = mdef * 100`としてrateから差し引き、positive rateを10単位へ切り上げる。`pc_max_status_def`/`mob_max_status_def`既定100で自然MDEF耐性を最大100 percentage pointに抑え、status DBの`MinRate`適用後、10000以上を確定成功とする。|hard MDEF入力がない現contentでは0、式側にsource同等の自然耐性上限とroundingを実装。Item resistance、BossResist、status-db min-rateは現contentに入力面がないため未実装依存として残す。|
|DEX/ACD|Pre-RE skill.confは`castrate_dex_scale=150`、DEX/AGIによるACD短縮は無効。cast除外flagがない技能のbase castはDEXで短縮される。|新AGI skillsだけopt-in DEX cast。既存skill castとACDは変更しない。|

## 未整備依存

- 9-cellからmeterへの正式world scale mappingは未決定で、9mはこのtaskの暫定値。
- Quagmire、Speedup1、Adoramus、quickening statuses、BossResist、item status resistance、およびstatus DBのmin-rateを現在contentが表現しない。Increase/Decrease AGI本体とMDEF resistanceを先に完成し、上記の既存RO条件だけを未実装依存として記録する。
- actor/equipment/monster definitionにhard MDEF入力がない。DECAGI runtime抵抗は0となり、soft MDEFを代理値には使わない。armor/monster MDEF contentを増やす作業は後続依存。

## 受入項目

- Rank1/10および全rank content値、learned rank、resource cost、target/range/LOS、cast/ACD、duration、HP不足、再付与、相互解除、resistance rounding/capを検証。
- signed stat、lower bound、overflow、Blessing/Heal/既存Pre-RE stat/ASPD/FLEE回帰、最大HP/MP増減clamp、save rank/cache/replacement重複を検証。
- playerとNPCのcore movement projectionとGodot実移動speedを有限frameで確認。buff apply/expiry後の速度も確認。
- Rust workspace、CLI、Windows GDExtension、Godot headlessを記録する。Windows GUI/OS mouseはheadless結果と分ける。
- `verify-progression`で非Victoryが再現した場合だけ、seed・request/action列・combat/internal event列・reportを保存して再現性を確認する。再現しない結果をflakeと断定しない。

## 結果

### 実装内容

- `al_incagi` / `al_decagi` の全10rankをcontentに登録し、skill treeのrank grant、選択rank使用、対象・射程・LOS、resource、cast/recovery、DECAGI成功判定、PC半分durationをcoreの通常request経路へ接続した。
- Signed stat modifierを共通化し、計算中は広いsigned整数、effective statは0〜65535へclampする。VIT/INT変化後の最大HP/MP再計算では現在値を新上限へclampする。Blessing/Heal/既存stat formulaの通常経路は維持した。
- `increase_agi` / `decrease_agi`はReplaceで相互解除し、rank・source・expiryを更新する。saveはversionを増やさず、legacy positive cacheを読める状態を保ち、status rank/cache不整合・content上限超過・Replaceのcross-source重複を拒否する。
- Coreの移動速度projectionをGDExtension経由でplayer/NPCのNavigationAgentとCharacterBodyへ同期した。HUDはAGI技能の学習rankと使用rankを扱い、専用skill/status iconと残り時間を表示する。
- rAthenaの9-cellからmeterへのworld scaleは未決定なので9m暫定。現contentはhard MDEF入力を持たずDECAGIのruntime natural resistanceは0。armor/monster MDEF、Item resistance、BossResist、status DB min-rateと他の関連statusは未整備依存として残す。

### 自動受入（Windows native、2026-12-30）

|確認|結果|
|---|---|
|`cargo fmt --all -- --check` / `git diff --check`|PASS|
|`cargo test --workspace`|PASS、467 passed / 0 failed（38 test groups）|
|`cargo check --workspace`|PASS|
|Clippy (`cargo clippy --workspace --all-targets -- -D warnings`)|既存の`too_many_arguments`、`unnecessary_lazy_evaluations`、`collapsible_if`、`items_after_test_module`警告で停止。これらを明示allowした同workspace/all-targets実行はPASS。該当警告のsource fileは本task diff外。|
|CLI `--progression-scenario`|PASS。全rank/cost、HP 15/16、固定DECAGI率、core速度と通常`CombatRequest` pathを確認。非Victoryの再発はなし。|
|`scripts/build-godot.ps1`|PASS。Visual Studio x64 Native Tools環境でrelease GDExtensionをbuild・配置。|
|`scripts/verify-godot.ps1`|PASS。Godot 4.7.2 headlessでGDExtension load/bridge確認。|
|`scripts/verify-field.ps1`|PASS。実main sceneでPC/NPCのCore speed projection、実CharacterBody移動、skill/status iconと残時間、training reset後の速度復帰を確認。移動で中断しないAGI castと解決前resource不消費も確認。|
|`scripts/verify-progression.ps1`|PASS。実main sceneでprogression/tree/equipment/combat回帰を確認。|
|`scripts/verify-hud.ps1`|PASS。14 hotbar slot、通常HUD投影、既存表示/input境界を確認。|
|`scripts/verify-phase8g.ps1`|PASS。icon重複性、learned rank presentation、status/perception、roster、overlayを確認。重複する同一`al_heal` hotbar slotとSP表記を既存contentに合わせて受入判定した。|
|Windows GUI/OS mouse|`NOT_RUN`。headless結果から人手受入を推定しない。|

DECAGIの未実装resistance/content依存以外で通常のIncrease/Decrease AGI効果を完了した。CLI runで非Victoryは再発しなかったため、再現seed/log fixtureは追加していない。
