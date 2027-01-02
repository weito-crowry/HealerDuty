# Phase 5-B2 Priest転職UI

## 状態と参照

- 確定: TaskHub #1029。Phase 5-A2はTaskHub #1023 attachment 104 rev.1、Priest catalogとsave契約は#1025 attachment 105 rev.1およびreview #2890/#2907を引き継ぐ。
- 実装base: `main` `fc28d7fcbf1ef90d6d4bd0a83400ae61a734a25c`。同SHAのorigin/mainを確認した。
- 既存のcore `change_character_job`を転職処理の正本として使う。今回のUIはGodot既存「育成・管理」dockの「能力」pageに追加し、新しい画面や別の条件判定を作らない。

## 確定契約

- PlayerのAcolyteからPriestへの転職だけを対象にする。必要Job Lv.40、未配分skill pointが0であること、現在職・practice・戦闘・actor/cast状態の検証はcoreに置く。
- coreの`validate_character_job_change`は実行APIと同じ判定を読み取り専用で返す。GDExtensionは現在職、Job Lv、未配分点、必要Job Lv、core拒否理由を投影する。UIはその投影を表示し、条件から転職可否を再計算しない。
- Acolyteの時だけ既存育成pageへ「プリーストへ転職…」を表示する。要求後に確認dialogを開き、確定時は既存`change_character_job`経路を呼ぶ。成功・拒否どちらもHUDとskill tree/point historyを通常のrefresh経路で更新する。
- 転職後はPriest Job Lv.1、Job XP 0、Priest未配分点0。Acolyteの習得node、skill rank/selection、職別point history、Base XP/level/stat/point、HP/MP、装備、所持品、CharacterId/runtime identityを保持する。重複転職と未配分点ありの拒否は状態を変更しない。
- Priestのカタログ技能は既存`not_implemented`状態を維持し、習得・CombatRequest実行可能にはしない。save schema v7とcontent `demo-v5`を維持する。
- JobLv.39は拒否、JobLv.40と50はpoint 0でcore成功。通常play経路のheadless受入では、schema-v7 seedをfield coreで読み込んだ後、実HUD Button/ConfirmationDialog signal、game_demo bridge、core transitionを通す。positive caseをfixture単体で成功扱いしない。
- NPC職変更、quest award、Priest技能効果、GUI目視、OS mouse操作はこの段階の自動実装・受入対象に含めない。

## 実装

- `healer-duty-core`にJob Lv.40の公開定数と読み取り専用validatorを追加し、transition APIも同validatorを先に呼ぶ。以前からあるcombat/practice/liveness/castの境界を維持した。
- GDExtensionのstatus projectionはvalidator結果をそのまま理由として返し、転職bridgeは既存core transition APIだけを呼ぶ。
- `game_hud.gd`は育成dockの能力pageに現在職・必要Lv・未配分点・core拒否理由と確認dialogを表示する。`game_demo.gd`でsignalを接続し、成功後は既存refresh経路を使う。
- Godot verifierは通常main sceneで境界stateを読み込む。seed加工時にGodot JSON parse/stringifyで未変更のRust整数fieldをfloat化しないよう、core生成saveの対象player progression object内の整数fieldだけを置換する。

## 検証記録 — 2027-01-02

### Rust / CLI / Windows release

| Command | Result | 実経過時間 |
| --- | --- | ---: |
| `cargo fmt --all --check` | PASS | 2.79秒 |
| `cargo check --workspace` | PASS | 0.69秒 |
| `cargo test --workspace` | PASS、41 test groups、534 passed、0 failed、0 ignored | 27.17秒 |
| `cargo test -p healer-duty-core --test progression` | PASS、22 passed、0 failed | 5.80秒 |
| `cargo run --quiet -p healer-duty-cli -- --progression-scenario` | PASS、exit 0 | 56.19秒 |
| `cargo run --quiet -p healer-duty-cli -- --phase3f-integration-scenario` | PASS、exit 0 | 11.17秒 |
| `scripts/build-godot.ps1` (Visual Studio x64 developer environment) | PASS、release GDExtension build/copy | 1分48.35秒 |

Workspace初回実行ではprogression test 2件が失敗した。ひとつはAcolyte rank nodeの前提point不足、もうひとつは遷移を適用した後にvalidatorを確認していたテスト順だった。fixtureの支出順・費用と検証順を修正した。転職直前にsafe-campで薬と杖を購入し、杖を装備してからinventory/equipmentの保持を比較する。progression 22件、続いてworkspace 534件を再実行して全件PASSした。

### Godot headless

| Command | Result | 実経過時間 |
| --- | --- | ---: |
| `scripts/verify-progression.ps1` | PASS。通常main sceneのJob39拒否、Job40未配分拒否、skill tree操作で0点化、確認dialog経由転職、Priest状態、Acolyte履歴・rank・装備等保持、重複拒否原子性、schema7/demo-v5 save roundtrip | 5分05.76秒 |
| `scripts/verify-godot.ps1` | PASS、exit 0 | 1.42秒 |
| `scripts/verify-field.ps1` | PASS、exit 0 | 24.66秒 |
| `scripts/verify-hud.ps1` | PASS、exit 0 | 13.48秒 |
| `scripts/verify-save.ps1` | PASS、exit 0 | 6.05秒 |

Progression verifierの初回seedではGDScript JSON parse/stringifyによる整数fieldの型変化でloadが失敗したため、対象recordだけのraw JSON整数値置換へ修正した。次の実行でrank mapの`[learned, selected]`配列全体をinteger castしていたテスト側の誤りも修正した。最終progression実行は通常play UI signal/bridgeを通過し、`PROGRESSION_VERIFY_JOB_CHANGE_PASS`を出力した。

## GUI手動確認

- Windows GUI目視: `NOT_RUN`
- OS mouse event受入: `NOT_RUN`
- headless signal検証は人手GUI受入や実画面視認性を表さない。
