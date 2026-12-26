# Phase 1-B: 6能力体系と旧save移行

## 確定範囲

- 現行の能力型・content・equipment・core API・Godot projection・同梱LuaはSTR/AGI/VIT/INT/DEX/LUKの6能力を使う。`BaseStat`、`BaseStats`、UI projectionにMNDは持たない。
- 既存のBase/Job cap、XP閾値、point獲得・消費、manual allocation、NPC戦闘と成長の実行経路は維持する。旧stat配分は1段階ごとstat point 1を消費していたため、migrationでも配分済みMND 1段階につき1 pointを返す。
- 既存回復のpower補正元をINTへ移す。+200 basis points/INTと既存の四捨五入、status、resource、shield、threat、report処理を維持し、Heal計算をPre-RE skill式へ切り替えない。
- MND由来MP補正は削除する。現行MP補正は既存のINT係数だけを使う。治癒杖の従来の+2 MNDは+2 INTとして現行contentに定義し、装備の回復powerとMP効果をINTから得る。
- Base能力はクラスcontentの6項目を使う。旧クラスbaseline MNDは能力point配分ではなかったので新能力へ加算せず、pointも返さない。旧equipment MND bonusもpointへ返さない。

## save schema移行

- 現行schemaはv3。旧schema v1（campaign IDなし）とv2（campaign IDあり）を読み取り、v3へ移行してから通常の型・参照・progression検証を行う。v1は旧snapshot bytesからcampaign IDを復元する既存規則を維持する。
- v1/v2の各キャラクターについて、保存済み`base_stats.mind`と`baseline_stats.mind`の差分だけを取り、同じ旧schemaの`unspent_stat_points`に加算する。class初期baseline自体、`equipment_stat_bonuses.mind`、装備品のbonusesは返還対象にしない。
- migration後は`base_stats`、`baseline_stats`、`equipment_stat_bonuses`から旧`mind` fieldを削除する。装備効果は現行contentから再構築する。HP/MP current値を保ち、再計算された新maximumを超える場合だけclampする。
- baseline MNDが欠落または数値として復元できない旧progressionは`LegacyProgressionBaselineUnavailable`で明示的に拒否する。現在のclass initial statsを使った推測返還はしない。値が返還された後はschema v3で保存され、再読込で再返還しない。
- 旧content version `demo-v1`から現行`demo-v2`への更新はv1/v2 migrationでのみ行う。未知のcontent version、未知schema、壊れたfieldは拒否する。
- 現行`BaseStats`は未知fieldを拒否し、schema v3にMND fieldを残さない。読み取り互換はsave migration内の旧JSON keyに限る。

## Lua境界と共通式module

- 同梱のplayer growth routineとNPC templateは6能力だけを参照する。外部Luaファイルの自動書換えやMND aliasは提供しない。旧routineが`context.base_stats.mnd`を読むと値がなく、`allocate_stat`へ`mnd`を返してもhostが受理しない。外部routineのstat keyを6能力へ更新する。
- `healer_duty_core::formulas::pre_renewal`はPhase 1-Aどおりstandaloneの共通式正本である。今回の既存heal power補正は既存progression coefficientをINTへ接続し、式をLua/GDScriptへ複製しない。skill移行時に該当skillからcommon moduleを呼ぶ。
- Phase 7/8の設計・closeoutに残るMND記述は当時の実装履歴であり、現行API/content/save仕様ではない。この文書と現行ソースを適用する。

## 受入範囲

core migration fixtureでschema v1/v2、返還額、baseline欠落、二重返還、resource clampを確認する。通常配分・装備・INT回復・MP、Lua proposal、Godot progression projectionを回帰する。実ユーザーsaveは検査・変更しない。

## 実装・自動受入記録（2026-12-27）

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace` | PASS |
| `cargo test --workspace` | PASS、377 passed / 0 failed / 0 ignored（34 test result groupsを合算） |
| `git diff --check` | PASS |
| `scripts/verify-progression.ps1` | PASS。Godot main sceneで6能力projection、配分、healing staff INT/MP効果を確認 |
| `scripts/verify-save.ps1` | PASS。Godot main sceneのsave/load・backup復元・失敗時保持を確認 |
| `scripts/verify-phase8nd-routines.ps1` | PASS。実main sceneで旧schema v1移行、明示再保存、失敗時保持、NPC Lua戦闘を確認 |
| Windows GUI目視・OS mouse・render FPS | NOT_RUN |

- 実ユーザーsaveは読取・変更していない。Godot verifierは一時APPDATAと一時routine rootを使用した。
- Phase 8C/Dの通常progression guardian replayはVictory、713 tick、healer MP spent 208を維持し、party HP deficitは当時の352から347へ変わった。MND由来回復powerをINTへ移し、既存のINT damage statと共用する結果であり、HP/MP係数や敵balanceを追加調整していない。
- 旧schema v1/v2からv3への移行と、現行v3での旧MND field拒否を確認した。baselineのない旧saveは推測返還せずtyped errorで拒否する。
