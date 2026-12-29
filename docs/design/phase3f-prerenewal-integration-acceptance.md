# Phase 3-F Pre-Renewal統合受入

TaskHub #967。開始基準はmain `f3b2d6a94b4f54b5e2a0e1bccf2a4a2e061ef3d8`。Phase 3-A〜Eの確定契約を実戦シナリオと横断回帰で確認する。戦闘ルールやcontent範囲を広げる段階ではない。

## 適用範囲

- playerはヒーラーのまま、通常攻撃/skillを明示CombatRequestで操作する。NPCと敵だけが既存AI/session scheduleに従って通常攻撃する。
- Pre-Renewal物理/魔法計算を既存damage、shield、threat、feedback、reportへ流し、回復・補助の既存挙動を維持する。
- 複合受入は既存runnerと専用core回帰fixtureで行う。`--balance-scenario`が通常field combat、複数敵、Healer手動支援、NPC AI、自動狩り、報酬/育成/装備、boss、同一入力replayを検証し、`--save-scenario`がschema v6 save/load/継続戦闘を検証する。新しい戦闘正本やbalance専用規則は作らない。
- Core回帰fixtureでは、重複した同tick normal-attack order、死んだ敵の後続attack、残存敵へのNPC target切替、1 actorあたり1 attempt/tick、同一入力replayを個別に確認する。

## 維持するルールと留保

- 正本は`healer-duty-core::Simulation`。プレイヤー行動を自動化せず、Godot/Luaへ式やcombat stateを複製しない。
- 3-Dの実戦normal attackは遅延時にburst catch-upしない。attempt前にactor/target/session/range/fresh LOSを再評価し、死亡targetへの後続attackを止める。
- 3-Eは明示formula指定の`magic_bolt`/`caster_bolt`だけ。magic castのcancel/完了時再検証、MP成功時消費、checked formula error、shield/threat/report source帰属を維持する。
- hard MDEF >100はpure numeric API境界であり、実contentに値を設定できない間はstock combat bugと扱わない。non-PC全stat=1 fallback、schedule-derived attacker count、deterministic RNG分布は既知の限定として証跡に残す。
- monster stat/equipment combat値、weapon/element/race/size、job別skillおよび完全rank/modifier式は今回追加しない。

## Phase 3-F受入結果

- 新規`multi_enemy_normal_attack_orders_retarget_and_replay_without_duplicate_attempts`は、同一複数敵sessionでplayerのrequestなし攻撃0回、重複same-tick order 1 attempt、診断damageで倒した敵への死亡tick/後続tick attackなし、NPC target切替、actor単位の1/tick、20tick以上の周期、同じfixture trace一致を確認する。診断damageは死亡境界を固定するcore test setupだけに使う。
- `--phase3f-integration-scenario`は既存balance/save runnerのassertionsを連結する。poison spider支援戦はVictory、healer MP spend 67、healing/shield/cleanse `17/65/1`、KO/revive `3/0`、reward `120/80/21`。normal autonomous huntはRetreat後に帰還・Rest・再索敵し、報酬なし。guardianはVictory、phase通知2種、summon 2/2、cone/circle cast 2/1、player dodge 2/1、healing/shield/cleanse `62/97/5`、報酬recipient 4、reward `500/400/100`、save schema v6 roundtrip PASS。balance fixture再playも一致する。
- save scenarioはreport再読込の報酬重複なし、新Simulation/新process JSON read、保存境界tick維持、継続Victoryと次session報酬をPASS。
- 8N-C CLI runnerはPhase 3-D以降のnormal attack eventを比較signatureへ含める。monster combat出力をUseSkill要求だけに限定していたため、slime/wolfの既存normal attackのみの合法戦闘をfalse failureにしていた。新規unit testでnormal attack eventを有効combat outputとして確認し、scenario全体のdeterministic replayは継続する。これは受入runnerの修正で、ゲーム挙動は変更していない。

## Windows試遊候補

Visual Studio x64 Native Tools PowerShellでworkspace rootから`.\scripts\build-godot.ps1`を実行してから、`.\scripts\export-windows.ps1`を実行する。候補はworkspace内`godot\export`に置き、EXE/PCK/GDExtension DLLを同じdirectoryから使う。

```powershell
.\scripts\build-godot.ps1
.\scripts\export-windows.ps1
```

```powershell
Start-Process -FilePath (Resolve-Path .\godot\export\HealerDuty.exe) -WorkingDirectory (Resolve-Path .\godot\export)
```

Windows GUI起動はComputer Useの自動承認reviewで拒否されたため`BLOCKED`。source/exportのheadless 8-frame smokeはPASS。GUI/OS mouse/render FPSは`NOT_RUN`であり、headlessから補完しない。

成果物とSHA-256は[Phase 3 roadmap](../roadmap/phase3-combat.md)とTaskHub #967 verification evidenceに記録する。

## 再実行

Windows PowerShell（workspace root）:

```powershell
cargo run -p healer-duty-cli -- --phase3f-integration-scenario
cargo test --workspace
```

統合runnerは既存balance/save scenarioを呼び、両scenarioの内部assertionとnew-process save smokeが通った場合だけPASSを返す。詳細は[Phase 3 roadmap](../roadmap/phase3-combat.md)に実行結果を記録する。
