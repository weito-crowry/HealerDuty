# TaskHub #960 — Phase 3-D Pre-Renewal通常攻撃の実戦接続

## 位置づけ

3-A/B/Cのpure formulaと単発attack resolverを、現在の`Simulation`固定tick戦闘へ接続する。対象は通常の物理攻撃だけ。HP/MP、status、shield、threat、session、reportの正本は既存core経路に保ち、GodotとLuaへ新しい戦闘規則を複製しない。

入力参照はTaskHub #955/#958/#959、レビュー#2520/#2529/#2539、統合記録#2540、共有資料#60/#63、rAthena固定commit `1c3305835acb7387463b9e1395c2b58082bc8a1b`。旧Phase 3A〜3Fの戦闘基盤closeoutとは別のPre-Renewal式段階である。

## 実戦接続

- プレイヤーは既存どおりヒーラーとしてskillを使い、通常攻撃は明示`CombatRequest::NormalAttack`がある場合だけ開始する。自動player攻撃は行わない。`StopNormalAttack`で停止する。
- session中のNPCは既存AIが選んだtargetと既存のplain-damage `attack_skill`を通常攻撃orderへ写し、target付き`Act`/`Wait`状態でもscheduleを継続する。`attack_skill`のdamage effect、射程、cooldownだけを通常攻撃content入力として使い、SkillResolver/GCDを重複適用しない。special/area/cast skillは従来どおりskill経路に残る。active session中のparty Wait orderも交戦を継続する。敵も同じ規則を使い、戦闘外NPCはattackしない。caster敵はprimary cast skillがMP不足のときだけ既存loadoutのinstant・0 MP staff fallbackを通常攻撃入力に選び、cast skillを通常攻撃として即時発火しない。
- 新規target orderはactor/targetの存在、生存、同一active sessionの敵対rosterを確認する。同targetの重複orderはcadenceをresetしない。target変更で新cadenceを開始する。
- 各attemptの直前にsession参加、生存、hostile faction、3D距離、当tickのclear LOS、GCD/recovery/castを再確認する。距離/LOS未成立時はdamageしない。target死亡・despawn・session終了はscheduleを取り除く。
- damageは3-A physical attack componentと3-C resolverから求め、通常damage helperへpre-scaled値として渡す。source progression multiplierを二重適用せず、既存のdamage reduction、shield、HP、threat、report、damage eventへ接続する。
- 現行contentにはequipment/content hard physical DEF scalarがないため、今回のcombat pathではhard DEF=0を渡し、3-Aのeffective VITからsoft DEFを計算する。hard DEF sourceが追加された際はcontent/equipment契約で明示して接続する。
- CombatEventと既存`consume_combat_feedback`へ`normal_attack`と`attack_kind`（`hit`/`critical_hit`/`miss`/`perfect_dodge`）を投影する。許可されたdamage amountは既存感知tierの境界を維持する。Godot HUDは日本語の通常攻撃結果を既存logへ表示する。Lua routineはtyped NormalAttack/StopNormalAttack requestを返せるが、player routineの自動攻撃動作は追加しない。

## 周期、同tick順序、乱数

- cadence intervalはPCでは既存job×weapon base motionとeffective AGI/DEXから計算した`attack_delay_milliseconds`を50ms tickへ切り上げる。NPC/enemyは写像したplain-damage attack contentのcooldownを基礎delayとして使い、`non_player_attack_timing`の境界を通す。
- scheduleはactor `EntityId`昇順で1 logical tickにつき最大1回だけ解決する。tick遅延、射程外、LOS未取得/blockedから複数回をcatch-upしない。due試行後の通常次回を現在tick + intervalへ置き直す。別のspecial skill cast/recoveryと同tick skill発火で保留した場合だけ、次tickへ1回再試行し、cast後にcadence全体を再待機しない。
- target attacker countは同target schedule数へ現在actorを含め、rAthena側のu8入力幅へ飽和する。256体以上でもwrapせず255を使う。先行actorがtargetを倒したら後続actorはそのtickに再検証して停止する。
- orderごとのRNG stateは`tick`, attacker ID, target IDから決定し、固定64-bit mixerで作る。u32 roll列の消費順は3-C契約を維持し、FLEE2（非0時）→CRI（非0時）→非critical時HIT→命中時のweapon range（幅>0のみ）→通常hit時のsoft DEF roll（範囲幅>0のみ）。consumed値だけstateを進める。
- 乱数はstateful simulation内だけに保持する。active combat中のsaveは既存仕様どおり拒否する。session終了/resetでscheduleとstop suppressionをclearし、次session/reloadへ攻撃時刻を持ち越さない。
- NPCの`StopNormalAttack`は現在のAI targetに対して抑止し、movement/state遷移を越えて同targetのままなら自動scheduleを再作成しない。target変更、新しい明示NormalAttack order、またはsession終了で抑止を解除する。

## P2修正と検証対象外

- `PhysicalAttackComponents.total_range`を`status_attack + supplied_attack + equipment_attack_bonus`の両端とchecked arithmeticで照合し、入力成分とaggregateの食い違いを拒否する。
- range rollはu32値から生成するため、exclusive widthが2^32を越える入力を拒否する。width=2^32までは全offsetが到達可能。
- attacker count変換は`usize`からu8へのsaturating変換とし、256以上を255へ固定する。
- 3-A effective physical status ATKの極値積算はu128中間値に変更した。物理attack componentのu64加算は引き続きcheckedである。
- magic attack/MATK/MDEFはこの段階ではCombatRequestへ接続しない。pure `apply_magic_defense`のhard MDEF >100は通常combat上の挙動として合意・検証していない。u64極値のchecked i128 pathもmagic resolverから実行していない。TaskHub #962「Phase 3-E: magic resolver接続、MDEF >100境界、極値overflow、minimum damageとprojectionの順序を確定しgolden testを追加」で追跡する。
- full weapon/job DB、element/race/size/refine、dual wield、arrow/ammo、special skill、multi-attack/Double Attackの前段抽選は対象外。武器テーブルと各bonusのsource-compatibleな網羅はPhase 7へ残す。

## 現行contentとの代表照合

| HealerDuty job/weapon | 固定rAthena Pre-RE参照のbase motion | 現行実装 |
| --- | ---: | --- |
| Acolyte / Staff | 600 ms | 使用 |
| Mage / Staff | 700 ms | 使用 |
| Thief / Dagger | 500 ms | 使用 |
| Swordman / OneHandSword | 550 ms | 使用 |

現在の`healing_staff`はStaff、ATK 10、weapon level 3、range 1mを持つ。content定義は小さな装備値に限り、full item DBを追加しない。参照元は固定commitの[rAthena pre-RE job_aspd.yml](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/job_aspd.yml#L1047-L1165)と[Healing Staff item entry](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/item_db_equip.yml#L10439-L10460)。この範囲での代表値照合であり、全職・全武器の一致は主張しない。

## 自動受入

Core unit testは、player opt-in、HP減少と既存damage event、projected feedback、active save拒否、session終端、射程外からの再attempt、LOS、stop、死亡target、同tickactor order、同tick重複request、敵多数でのu8飽和、RNG再現性を確認する。formula testsはaggregate range不一致、u32 roll domain、極値status ATKを確認する。Godot extension headless verifierは通常player requestから`normal_attack`/`attack_kind` feedbackまで確認する。既存autonomous combat CLIとGodot headless suiteはworkspace変更後に再実行する。

Windows GUI目視、OS mouse input、実機描画FPSは別枠で、未実施は`NOT_RUN`とする。

## 受入結果（2026-12-29）

| 確認 | 結果 |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace` | PASS、警告なし |
| `cargo test --workspace --quiet` | PASS、全workspace suite |
| CLI `--autonomous-combat` | PASS。支援なしDefeat/Healer支援Victory、normal attack回数・実damage、threat handoff、area hazard、orders、profilesを確認 |
| CLI `--progression-scenario` | PASS。通常field報酬、next-fight skill、equipment/consumable、save/new-process readを確認 |
| CLI `--balance-scenario` | PASS、同一fixture replay一致。通常fresh fieldとguardian progressionを確認 |
| CLI `--boss-scenario` | PASS、同一fixture replay一致。通常CombatRequestによるsupport ON Victory / OFF Defeat、cone/circleを確認 |
| Godot release GDExtension build | PASS、Windows x64 |
| 既存Godot headless verifiers | PASS、`verify-godot`, `field`, `hud`, `balance`, `boss`, `progression`, `save`, `field-roster`, `camp-recovery`, `pause`, Phase 8G/H/I-A/I-B/I-C/K/L/L-live-combat-numbers/M, 8N-C/D/E/F/G/H |
| Windows GUI目視 / OS mouse / render FPS | NOT_RUN |
| `git diff --check` | PASS。CRLF正規化warningのみ |

`verify-camp-recovery`では、fixture partyの通常攻撃を明示停止してincoming wolf normal attackからKOを発生させ、通常Retreatと救援帰還を受け入れる。Phase 8N-CはLua monster routineのplain-damage attack結果をcast eventだけでなく`normal_attack` eventとして確認する。Phase 8N-Dのsave assertionは現在のcore schema v6を検証する。
