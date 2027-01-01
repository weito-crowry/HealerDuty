# Phase 5-B1 Priestスキルカタログ・継承ツリー・save互換

## 状態

- 確定: TaskHub #1025、Phase 5-A #1023 添付104 rev.1、review #2890の初期catalog段階。
- 原典: rAthena Pre-RE `1c3305835acb7387463b9e1395c2b58082bc8a1b` の `db/pre-re/skill_tree.yml`、`db/pre-re/skill_db.yml`。
- HealerDuty基準: `main` `0bdc2b0078d3e01edf2a9137382357dcd533a593`。
- 今回はskill metadata、Priest rank tree、content version migration、検証だけを行う。Priest job change UI、quest award、skill effects、触媒消費runtimeは対象外。

## カタログと実行状態

- `demo-v5`にPriest通常技能18件、`PR_REDEMPTIO` quest技能1件を追加する。通常技能の最大rank合計は118、Priest Job Lv.50までの既存獲得点49は変更しない。
- 各SkillDefinitionに全rankのSP、base cast、ACD、duration、range、target、catalog effect descriptorを置く。既存rank point treeの1 rank/1 point、最大rank、skill prerequisiteと直前rank条件を使う。
- 全Priest rankは`execution_state=not_implemented`で、実行用`effect_ids`を持たない。`catalog_effect`と説明文はsource-derived catalog dataであり、CombatRequestのeffect dispatchへ接続しない。
- `item_costs`はitem IDとquantityを持つtyped catalog metadata。source catalystはBlue GemstoneまたはHoly Water各1個。coreはこのフィールドを消費処理へ使わない。
- quest nodeは`acquisition=quest`、point cost 0で登録する。現行`learn_skill_node`から付与できるaward APIは追加しない。Redemptio questのsource取得条件は説明に記録する。
- `ALL_RESURRECTION`はproject target enumでKO friendlyを記録し、sourceにあるUndead enemy分岐はcatalog説明へ保持する。固定sourceで蘇生HP値を確認できなかったため効果は未実装のままにする。
- `PR_REDEMPTIO`はsource runtime effect、対象者、蘇生HP、caster cost/EXPが今回の固定source確認範囲で未確定。いずれも実装しない。

## source値からproject metadataへの写像

- SPを既存`mana_cost`へ整数のまま記録する。現行skill runtimeと同様のresource fieldであり、Priest skillは使用不能なので実際の消費はない。
- 固定tickは50ms。原典のms値は`ms / 50`でtickへ変換する。今回のsource cast、ACD、duration値は50msで割り切れる。
- source ACDは既存combat schedulerの`recovery_ticks`へ記録する。source cooldown fieldがないためskill cooldownは0。project GCD policyは既存規則のままにする。
- 原典cell射程はproject meterへ暫定1:1で記録する。source Rangeがないself/passive技能は0とし、架空の射程を設定しない。RedemptioのSplashArea 14はself-centered circle radius 14mという暫定metadataへ写す。
- DEX cast flagはsourceにCastTimeがある通常技能で既存project cast shorteningを選び、PR_REDEMPTIOのIgnoreDexは無効を示す。これはsourceのDEX係数を実装した意味ではない。
- targetは既存`TargetRule`へ可能な範囲で写す。ground placement、friendly support、hostile single、self、KO friendlyを用い、source固有の複合分岐やpartner条件は説明metadataへ残す。

## 継承と習得

- 新しい`healer`/`priest` treeは既存Acolyte treeを継承する。Acolyte treeに登録済みのNovice ID (`nv_basic`、`nv_firstaid`、`we_callbaby`) とAcolyte 15技能ID/rankをそのまま使い、`nv_trickdead`を追加しない。
- Priest node IDは`priest_<skill_id>_rank_<rank>`。通常rankは1 point。rank 2以降は前rank、rank 1は添付104 rev.1のskill prerequisiteを使う。Priest nodeに追加のJob Lv prerequisiteを置かない。
- Quest技能nodeはrank 1、point cost 0、quest-only。固定source questはALL_RESURRECTION Lv.1を要するが、treeのpoint purchaseには取り込まない。
- 既存の職別`SkillPointHistory`と`previous_job_nodes`を再利用する。Promotion serviceの既存contractを変更せず、Priest向けUIも追加しない。

## save互換

- 保存フィールドは増えないためschema v7を維持する。
- v7 `demo-v4`は加算的catalog migrationで`demo-v5`へ読み替える。
- v7 `demo-v3`は既存のbasic/greater healとlegacy blessing ID migrationを適用してから`demo-v5`として読む。
- schema v1〜v6の既存逐次migrationを維持し、既存のparty identity、XP、item/inventory、learned/selected rank、learned node、previous-job node、職別point ledgerを保存往復で確認する。

## 受入

- 原典matrixの18+1技能について全rank/SP/cast/ACD/duration/range/catalyst/target/effect categoryとmax rankを照合する。通常rank max合計118。
- Acolyte/Novice stable IDs、Acolyte rank definitions、Quest-only rejection、rank order/prerequisite/skill point ledgerを確認する。
- PriestsのNotImplemented requestは`skill_effect_not_implemented`で拒否され、SP、item、cast、cooldown、effectに変化を起こさない。Godot presentationにも使用可能なcost/timing値を出さない。
- save schema v7の`demo-v4`/`demo-v3`移行と、現在v7 snapshotのparty/XP/learned-node/職別ledger roundtripを確認する。
- Windows GUI目視とOS mouseは自動受入と分ける。未実施なら`NOT_RUN`。

## この段階の外

Promotion UI、Redemptio quest award、Priest combat/status/ground/revive effect、catalyst consumption、Benedictio partner resolution、未知のresurrection/Redemptio source semanticsは後続工程で扱う。

## 実装・自動受入記録 — 2027-01-01

- 指定base `0bdc2b0078d3e01edf2a9137382357dcd533a593`から実装した。`demo-v4`から`demo-v5`へ進め、save schema v7は維持した。既存47技能、既存Acolyte tree、他root contentは意味上不変。Priest 19技能、通常rank合計118とquest rank 1を追加した。
- `cargo fmt --all --check` PASS、`cargo test --workspace` PASS。
- CLI `--progression-scenario` PASS、`--phase3f-integration-scenario` PASS。Phase 3-Fのheadless結果にGUI/OS mouse/render FPSは含めず`NOT_RUN`。
- Windows release GDExtension build/copy PASS。`verify-godot.ps1`、`verify-field.ps1`、`verify-hud.ps1`、`verify-save.ps1`、`verify-progression.ps1`は全てexit 0。
- Rust受入はPriest全rank resource/cast/ACD/duration/range/target/DEX/catalyst、正確なrank 1 prerequisitesと直前rank link、Acolyte/Novice ID継承、quest award拒否、point ledger、NotImplemented request拒否、demo-v4/v3からのv7移行、party/XP/learned node roundtripを確認した。Godot bridgeは19技能と各rankのNotImplemented状態、利用可能cost/timing非表示、触媒表示、Redemptio SplashArea metadata、UIからのuse request抑止を確認した。
- `git diff --check` PASS。Windows GUI目視とOS mouse操作は`NOT_RUN`。
