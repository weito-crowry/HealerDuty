# Phase 6E/F 実装計画

**目的:** 森林の守護者bossを追加し、core・CLI・Godotの自動受入でPhase 6をcloseoutする。

**構成:** boss phase/召喚/退役stateは小さなcore runtimeに置く。既存monster loadout、skill/area、field actor、combat session、reportを再利用する。Godotはspawn/LOS/Nav確認と表示を行い、CLIは簡易space adapterを使う。

**契約:** [Phase 6E/F 森林の守護者・統合受入契約](../../design/phase6ef-boss-field-integration.md)

## 境界

- 現在のcheckoutのみ。追加worktree・サブエージェントは使わない。
- 6A/Bの通常8体・cap12・respawnと6C/Dの敵AI/自律狩りを維持する。
- Phase 7の成長/装備/報酬/save、Phase 9の他party並行worldは対象外。
- GUI目視/OS mouseは自動受入と分け、未実施なら`NOT_RUN`とする。

## 作業

### 1. typed boss encounter content

- [x] 不正参照・閾値順・重複skill・数値・最大MP・召喚上限の検証を追加する。
- [x] guardianと仮skill値をdemo JSONへ定義し、通常region cycleから分離する。
- [x] Circle形状を型付きskill contentへ加える。

### 2. Circleと既存coneの共通処理

- [x] 境界・LOS・shield・threat・report・投影とcone回帰をcoreで確認する。
- [x] cast開始時snapshot、impact tick、移動回避、MP/CDとshape-only表示を共通経路へ接続する。
- [x] Godotのopaque telegraph ID別mesh再利用を確認する。

### 3. phase runtimeと有限field lifecycle

- [x] 50%/20% inclusive、同tick順、回復後の単調性、KO tick suppressionを確認する。
- [x] adapter確認済みspawn候補、最大2体、retry期限/skip、通常40 tick corpse退役を実装する。
- [x] non-Victory cleanup、Victory report freeze、明示rechallengeとfresh EntityIdを実装する。

### 4. AI・party roster・aggro scan

- [x] phaseごとのtyped loadoutを既存AI判断へ流し、bossを自然aggro/自律狩りから除外する。
- [x] natural-aggro rosterにKO味方を保持し、索敵/行動は生存者に限る。
- [x] proactive detectionのsession tick内再走査をまとめ、6C/D回帰を確認する。

### 5. CLI boss scenario

- [x] 通常core tickとplayer CombatRequestで支援なし/支援ありを比較する。
- [x] phase、poison/cleanse、circle/cone、増援/退役、report freeze、決定性を出力する。
- [x] 既存8 modeと合わせ9 modeを確認する。

### 6. Godot adapterと表示

- [x] guardian/summon候補をNav/physics確認後だけcoreへ渡す。
- [x] camp/boss zone marker、body/Nav/selection/F5、circle meshとphase公開名を実装する。
- [x] main scene有限frameでphase/poison/cleanse/add/report/retreat/rechallengeを確認する。
- [x] GUI/OS mouse受入を`NOT_RUN`で分離する。

### 7. closeoutとbranch delivery

- [x] `AGENTS.md`、README、Phase 6 roadmap、契約に操作・仮値・証跡・未計測・後続境界を記録する。
- [x] fmt/check/clippy/workspace test、CLI 9 mode、Godot各verify、release build、Windows export/smokeを実行する。
- [x] `git diff --check`と最終diff reviewを完了。feature branchへの通常commit/pushを行い、mainへは統合しない。
