# Phase 4-E3-A — Teleport・world transfer基盤

## 状態

- TaskHub #996 の実装契約。
- 基点 `main` / `200016fbc89259603aba1dba3776572f635dc1e4`。
- rAthena照合点は固定Pre-RE commit `1c3305835acb7387463b9e1395c2b58082bc8a1b`。このsnapshotを特定地域の公式クライアント挙動と同一視しない。
- 実装では利用可能なdemo map `forest` 内のTeleportを完成させる。未登録mapやsceneを実装済みのように扱わない。

## 固定rAthenaで確認したAL_TELEPORT

|項目|固定sourceの確定内容|
|---|---|
|skill_db|AL_TELEPORT、最大rank 2、Magic、Self target、rank1 SP 10、rank2 SP 9。行にCastTime、AfterCastActDelay、Cooldownの指定なし。DB parserの未指定値は0。|
|skill tree|AL_RUWACH rank 1 が前提。AL_TELEPORT rank 2 はrank 1が前提。JobLevel条件なし。|
|handler|rank 1 はRandom。rank 2 はRandomとsave pointを選択する。Randomは現在mapのrandom warp。AL_TELEPORTのmenu経路はmemo pointを列挙しない。|
|map restriction|rank 1/2は現在mapの`no_teleport`で拒否。handlerに`no_return`/`no_warp_to`によるAL_TELEPORT追加拒否はない。Duel制約はあるがHealerDutyにduel機能がないため未導入。|
|random placement|固定sourceの`pc_randomwarp`はmap edge内から最大1000回候補を選び、通行不能cellと設定によりwarp NPC範囲を除いて`pc_setpos`する。Godot adapterは現在forestのNavMesh上から候補を生成し、player body collisionを照会する。coreがadapter承認候補を決定的に選ぶ。|
|save/memo|AL_TELEPORT rank 2はstatus save pointへ移動する。memo pointはAL_WARPのdestination群。`no_memo`/`no_warp_to`はmemo登録に関係し、`no_save`はsave point設定を扱う。これらをAL_TELEPORTへ追加の拒否条件として流用しない。|

参照: [skill_db.yml](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_db.yml)、[skill_tree.yml](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_tree.yml)、[AL_TELEPORT handler](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skills/acolyte/teleport.cpp)、[random warp / memo](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/pc.cpp)、[skill menu resolution](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp)、[map flags](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/map.hpp)。

## 実装契約

- `al_teleport`をusableなrank付きskillとし、rankごとのSP、0 cast/ACD/cooldown/GCD/recoveryをcontentで保持する。既存skill-treeのRuwach1とrank1→2前提をそのまま使う。
- hotbar起動でTeleport destination UIを開く。rank1はRandom、rank2はRandomとSave Pointを表示する。選択結果はenum相当のtyped requestでcoreへ送る。
- coreはactor/learned rank/skill cost/current map flags/destination/map identity/adapter placementを検証し、すべて成功してからSPを消費してactor位置を更新する。通常の`UseSkill`経路からdestinationなしでTeleportを解決しない。
- Randomはcurrent map限定。Godotはforest NavMesh上の通行可能候補を取り、player体積で衝突検査してtyped placement adapterへ渡す。coreは候補の中からtick/entity由来の決定的選択を行う。候補枯渇、衝突、map不一致、無効save pointはSPを消費しない。
- Save Pointはmap identityとworld positionを持つ。現行demoは`forest`開始位置をsave pointとして初期化し、旧save v6にsave pointがない場合は復元後のplayer位置で一度だけ初期化する。forest以外への移動先は明示的に拒否する。
- Random Teleportはplayer actorだけを同一map内で移動する。party/NPC/ground units/active session/actor ID/target selection/status/threat/report/progressionをresetしない。position updateに伴うNavAgent targetを同期し、次tickから新位置のLOS/spatial queryを使う。移動で詠唱中castが中断される既存規則を維持する。
- map identityが実際に切り替わるadapter入口はground unitsをmap-localとしてclearする。現在のdemoに別map loaderやexternal map routeは追加しない。save v7でmap identityとsave pointを保持し、v6以前はmap identityをenvelopeから移行してloaded player positionを初期save pointにする。memo登録・保存・移動先UIはこの段階に追加しない。map flagsはscene/content側の現在値を使う。
- `no_teleport`はcurrent mapでこのskillを拒否する。`no_return`、`no_warp_to`、`no_save`、`no_memo`は型付きmap metadataとして保持できるが、固定AL_TELEPORT handlerにない拒否条件は加えない。
- `no_save`は新しいsave pointの登録/初期化を拒否するが、既に登録されたsave pointへのTeleportは拒否しない。`no_return`、`no_warp_to`、`no_memo`、`no_warp`もAL_TELEPORTを拒否しない。
- AL_WARPのBlue Gemstone、memo UI/registration、ground portal、他PC portal use、Holy Water、quest skill取得は対象外。

## 受入項目

- rank1/2 SPとdestination choices、Ruwach prerequisite、0 cast/ACDを確認。
- random candidateの範囲/決定性、NavMesh/physics-invalid placement、save point map mismatch、安全候補なしを確認。
- `no_teleport` reject-before-SPと`no_return`等をAL_TELEPORTへ誤用しない境界を確認。
- `no_save`によるsave point登録拒否と、既存save pointへのrank 2移動を確認。
- active combat中の同map transferでparty/NPC/ground/session/report/targetを維持し、cast/movement/LOS同期とcombat中save拒否を確認。
- v6 save migration、v7 roundtrip、map reset時のmap-local state cleanupを確認。
- Godot option UIとLua typed projectionを含むheadless受入を行う。GUI目視とOS mouseは別枠で記録する。
