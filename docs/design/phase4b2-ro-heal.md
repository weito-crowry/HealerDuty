# Phase 4-B2：Pre-Renewal AL_HEAL

## 確定仕様

- 対象skillは`AL_HEAL`（content ID `al_heal`）のrank 1〜10。使用rankごとに`floor((BaseLv + effective INT) / 8) * (4 + 8 * rank)`を計算する。BaseLvはcore progression、effective INTはBase INTと装備INT bonusの合計を使う。
- Pre-Renewalの`AL_HEAL`標準式を使い、`AB_HIGHNESSHEAL`のrank係数は適用しない。Skill formulaにすでにINTを含むため、progression由来の回復power係数は重ねて適用しない。
- SP費用は`10 + 3 * rank`。本作では既存のMP resourceをSPとして使い、resource種別やsave schemaは追加しない。
- 詠唱0 tick、skill固有cooldown 0 tick、GCD 0 tick、actor-wide recovery 20 tick（20 Hzで1秒）。Quick Healを含む他技能の設定値は維持する。回復は既存のstatus軽減、HP変化、threat、戦闘report、feedback経路を通す。
- rank 1〜10はそれぞれ取得可能な実装済みrankとしてcore contentに定義する。HUDの「1」はLv.1固定、「3」は選択中rankを使う。rank可変slotを右クリックすると、習得済み1〜learned rankを循環してcoreの選択rankを更新する。
- 効果が未実装の技能nodeには、取得でpointを使い、現在は払い戻せない旨をtree上で示す。取得条件やcore validationは変えない。

## 暫定値

- 既存fieldとGodot空間adapterは距離をmeterで扱い、cell座標やcell寸法を持たない。そのためROの9 cellを現行距離へ反映する実装上の仮置きとして`9m`（1 cell = 1m）を設定した。これはゲーム内field寸法から導いた換算ではなく、RO原典のcellと本作meterの同値性を確定するものでもない。cell寸法が定義された時点で調整できる。

## 互換性と後続

- content ID/versionは`demo-v4`、save schemaはv6のまま。Quick Heal、既存技能の時間契約、Luaの`al_heal`要求ID、rank selection保存形式を変更しない。
- 現行content/coreにraceとelementの判定軸がないため、Pre-Renewalで必要になるUndead向け例外（回復がdamageとして扱われる条件）は本段階で追加しない。後続課題で扱う。

## 参照

- TaskHub #970 attachment 77 rev3、review 2593
- TaskHub #971 attachment 78 rev2、review 2606
- 実装元main: `939a07699b87f77ec92e34d9368a3252f8ec73f8`
