# Phase 2-C — RO Pre-Renewalスキル共通基盤

## 位置づけ

TaskHub #934（親 #911）で実装した共通基盤。共有設計 #67 rev.1 `ro-prerenewal-skill-system-design.md` とTaskHub #933の統合証跡コメント #2462、レビュー #2411を反映する。

RO仕様の照合元はrAthena `1c3305835acb7387463b9e1395c2b58082bc8a1b` の `db/pre-re/skill_tree.yml` と `db/pre-re/skill_db.yml`。職業別の技能表、`MaxLevel`、rank prerequisite、職業ツリー継承、rankごとの実行値の構造を照合した。GPLコードやDB記述の本文・行データはコピーしていない。

この段階はスキルID/職業/ランク/習得検証/保存の共通基盤を確定する。Acolyte全技能とPriest全技能の数値・効果は後続の個別職実装で照合し、転職操作を通常UIへ公開するのも後続段階で扱う。

## 確定したデータ契約

- `SkillDefinition`は任意の`job_id`とrank 1から連続する`rank_parameters`を持つ。rank上限は20。各rankにはSP（MP）、cast、個別CD、GCD、recovery、range、効果量basis points、固定量、持続tickを保持する。対象種別とLOSは技能共通値とする。
- `SkillTreeDefinition`はplayer classとjobで識別し、親job treeを継承できる。現段階のjob IDはAcolyte/Priest。Priest treeはAcolyte treeのnodeとbranchを保持し、継承nodeのowner jobはAcolyteのまま残す。
- `SkillTreeNode`はowner job、skill ID/rank、point cost、required JobLv、node prerequisite、skill/rank prerequisiteを持つ。rank 2以上は同じskillの直前rankを必須にする。
- `PerceptionExtension` grantは既存の感知データを保持し、RO技能nodeと別domainとしてprojectする。既存感知のtierと操作経路を変えない。
- 共有の未使用skill point残高は1つだけ持つ。levelから得た点と習得で使った点は`CharacterJob`ごとのledgerへ記録する。習得点は現在jobのledgerから消費する。転職前の未使用点は持ち越さず、転職後も技能rankと前職のnode履歴は保持する。
- 習得はjob level、node/rank前提、rank順、point残高の全条件を検証してからrecordを更新する。skillの習得rankと戦闘で選択するrankを別々に保存する。選択rankと明示rankは習得済み範囲内に限る。
- Godot/Luaへ渡すrank、費用、前提、job履歴はcore record/contentから投影する。Godot/Luaの表示値は要求hintであり、習得とCombatRequestの最終検証はcoreが行う。

## v1〜v5セーブ移行

save schemaをv6へ上げる。v1〜v5は読み込み時にv6形へ移行し、v6を通常形式として保存する。

- 現jobのearned点は`(job_level - 1) * job_skill_points_per_level`、spent点はearned点から旧`unspent_skill_points`を引いて復元する。
- 旧Priest記録に保存されたAcolyte job levelから前job earned点を復元する。Phase 2-B転職契約で前jobの未使用点が許されなかったため、前job spent点はearned点に等しい。
- `previous_job_nodes`のIDを現contentのnode費用で引き直さない。旧技能と履歴を保持し、現contentの費用変更を移行で遡及しない。
- 旧`learned_skills`はrank 1として移行し、selected rankも1にする。未知の旧node/skillを削除せず、検証できないsnapshotは通常save/load契約に従って拒否する。

## 確定していない値と次段階

本番の`demo.json`は既存の仮skill/nodeデータを維持し、全RO技能の定義をこの段階へ先取りしていない。テストfixtureの`AL_HEAL`最大rank 10はrank上限・前提・projection shapeを確認するための構造fixtureで、fixture内の費用・効果値をRO確定値とは扱わない。戦闘fixtureはrank別SP/cast/CDを通すための既存skill fixtureである。

rAthena側で明示されないJobLv条件、Phase4以降で実装する各技能のrank別効果/計算式、クエスト技能の対象範囲、rank別対象や例外は個別技能を入れる段階で検証し、未確認値をこの基盤の確定仕様にしない。Phase4はAcolyte技能、Phase5はPriest技能と転職公開を対象にする。
