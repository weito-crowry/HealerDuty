# Phase 4-E3-B — Warp Portal・memo登録・ポータル転送

## 状態と範囲

- TaskHub #1002 の確定実装契約。基点は `main` / `1191a9c58dbfabbfcb9f4ace78d3120c8451c127`。
- 固定sourceはrAthena Pre-RE commit `1c3305835acb7387463b9e1395c2b58082bc8a1b`。特定地域の公式クライアント差分との同一性は主張しない。
- `AL_WARP`、player別memo登録、地面portalのwaiting/active/entry、同じforest mapへの転送、既存inventory経由のBlue Gemstone購入を実装する。
- map loaderがないため、portal destinationが現在のforest以外なら castを拒否する。未対応mapへの成功を返さない。
- E3-Aの`WorldTransferState`、typed `GroundUnitId`、existing Navigation placement、transfer projectionを再利用する。新しいsave schema versionは作らず、schema v7にdefault付きfieldを足す。

## 固定source照合と補正

|項目|固定source|HealerDuty契約|
|---|---|---|
|skill_db|最大rank 4、SP 35/32/29/26、base cast 1000ms、ACD/cooldown未指定=0、range 9 cells、Blue Gemstone 1、duration 5/10/15/20s、ActiveInstance 3|rank valuesを保持し、現行の1m/cell暫定換算でrange 9m。DEX cast formulaを適用する。|
|skill tree|AL_TELEPORT 2前提。rank 2〜4はひとつ前のAL_WARP rank前提。JobLevel gateなし|既存nodeのskill prerequisiteを保ち、追加のJobLevel gateを置かない。|
|memo API|`pc_memo(sd,-1)`はcurrent positionをslot 0へ記録し、同一mapの重複登録を避けてrecent slotへ移動する。AL_WARP rank 1では登録不可。rank 2/3/4でそれぞれslot 0/1/2まで使える|PlayerまたはPartyMember actor自身が登録するproject extensionとする。memo listはactor別、最大3件、rankで上限を解放する。現在mapを既に記録している場合は新しい座標でslot 0へ移動・更新する。rAthenaのinstance map拒否はmap identityにinstance属性がないため未実装。|
|memo map flags|`no_memo`または`no_warp_to`でmemo登録を拒否|この2 flagを登録拒否へ使う。`no_warp_to`をportal cast/entryの追加拒否へ拡大しない。|
|portal cast map flag|AL_WARPは現在mapの`no_warp`で拒否|`no_warp`時は開始要求を拒否し、SP/Gemstoneを使わない。|
|savepoint|AL_WARPのdestination list先頭はsavepoint。その後にrankで解放されたmemo slotを並べる。`no_save`はE3-Aのsavepoint登録規則に従う|savepointはE3-Aの正本を使う。no_save mapで新規savepointを設定できないが、既存savepointは選択可能。|
|unit lifecycle|生成から2秒はentryを受けず、その後rank durationだけactive。unit設定の`skill_lv+6`は通過回数|waiting 40 fixed ticksの後にactive。active durationはrank別5/10/15/20s、rank1〜4の通過上限は7/8/9/10回。`ActiveInstance:3`はcasterごとの同時portal上限で、1 portalの通過回数とは別。|
|entry actor|通常はPC。mob warpはbattle configの任意設定|local party NPCを同行可能にするproject extensionとして、aliveなPlayer/PartyMemberが各自触れた時に転送する。enemy/monster/training fixtureは通常rAthena mob_warp設定相当として対象外。|

参照: [skill_db.yml](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_db.yml#L1356-L1409)、[skill_tree.yml](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/db/pre-re/skill_tree.yml#L179-L193)、[AL_WARP menu/commit](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L5172-L5233)、[portal waiting/entry](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L6083-L6109)、[unit activation timing](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L5434-L5447)、[memo API](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/pc.cpp#L6794-L6844)、[no_warp check](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L813-L827)、[Pre-RE cast scale and unit config](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/conf/battle/skill.conf#L45-L46), [unit placement flags](https://github.com/rathena/rathena/blob/1c3305835acb7387463b9e1395c2b58082bc8a1b/src/map/skill.cpp#L452-L476)。

## core契約

- `WorldTransferState`がactor別memo destinationsを保持する。memo登録はPlayerまたはPartyMember actor自身のAL_WARP rank、map identity、current position、map flagsをcoreで検証する。他actorのmemoは更新しない。map上のsavepointはE3-Aのmap正本を使う。
- destination menuの順はsavepoint、memo slot 0、1、2。選択可能件数はrank1/2/3/4で1/2/3/4。無効slotや未登録savepointは選択できない。
- typed `WarpPortal` requestはdestination selectionとground `WorldPosition`を持つ。ground target queryはGodot/CLI adapterが提供し、range/LOS/valid ground/overlap、actor rank、source map、map flags、SP、Blue Gemstone、cast readinessをeffect前に確認する。
- destination mapはcurrent mapと一致する必要がある。異map memo/savepointはscene loader未対応として拒否する。
- 1000ms base castは`dex_scaled_cast_ticks`でDEX適用。cast中の移動、manual cancel、death、終了時点の再検証失敗ではportalを作らずSP/Blue Gemstoneを消費しない。
- 成功時はSPと1 Blue Gemstoneを同一core commitで消費し、waiting portal unitを一度だけ作る。ID/overlap/ground/destination再検証は消費より前に行う。portal作成時にCastStarted/CastCompletedを出す。
- Warp portalはtyped `GroundUnitId`、owner、rank、選択destination、destination snapshot、active tick、expiry tick、occupancyを所有する。既存unit expiry/map clear/save validationと同じcore stateで管理する。
- active portalのsingle-cell footprintに新たに入った生存Player/PartyMemberだけが転送される。portalごとのrank+6回を消費し、最後の通過でunitを退役する。stay/同tick duplicateを抑制し、離れて戻るrecrossで再び転送できる。各actorにAL_WARP習得、Gemstone、portal owner一致は要求しない。
- portal transferはactor positionのみを更新し、player/NPC identity、party roster/orders、active session、threat、perception、status、report、ground unit、progressionをresetしない。既存`WorldTransfer` eventを出しGodot body/NavAgentへ同期する。cast中actorがportalで移動した場合は既存movement interruptを適用する。
- destinationが同じportal footprint内でも、転送後のoccupancyを保持して同じactorを連続再転送しない。actorが一度離れてから戻った場合はsourceのentry動作に沿って再転送する。destinationがportal位置と一致する場合はsourceと同じくentryを停止する。transfer destinationはcast snapshotで固定する。
- scene loader未実装のため同map transferだけを成功させる。map identityが変わる既存adapter pathではmap-local ground unitをclearする。

## Godot、inventory、Lua

- AL_WARP操作順は「savepoint/memo選択 → 地面位置選択 → DEX cast → waiting portal → active portal」。Escapeで地面指定を解除する。
- cast中は選択したWorldPositionを保持し、各fixed tickでその地点のground surfaceとplayerからのLOSをPhysics adapterで再照会する。見た目/地面が変わった時はcoreへinvalid resultを渡し、完了時再検証で無消費cancelとする。castが完了または中断したらquery対象を破棄する。
- memo登録ボタンはplayerの現在位置をcoreへ要求し、map flags/AL_WARP rankの拒否はcore結果を表示する。
- ground unit projectionはwaiting/active、expiry、destinationの公開要約を返す。GodotはmeshをIDで維持し、waitingとactiveを視認できる形に変える。entry判定をGodot側で推測しない。
- safe camp shopにBlue Gemstoneをstackable materialとして追加し、通常purchase/inventory経路から購入できるようにする。特別なdebug grantは作らない。
- skill presentationはtyped `warp_portal` metadataとrank destination choicesを返す。Lua routine APIへmemo registerとwarp portal destination/ground requestをtyped actionとして出す。

## 受入

- rank1〜4のselection、SP、DEX cast、duration、Blue Gemstone、rank prereq、memo登録rank/capacity/同map更新、no_warp/no_warp_to/no_memo/no_save、異map拒否をcore testで確認。
- invalid ground/range/LOS/overlap、Blue Gemstone不足、SP不足、cast cancel/movement、completion-time failureで無消費を確認。
- waiting→active、rank+6 entry cap、同一actor duplicate/stay、leave→recross、multi-actor/party entry、cap退役、expiry、self-destination loop suppression、portal overlapを確認。
- save v7 roundtrip後のmemo/portal state、existing world transfer state、NPC/party/session/threat/perception/save integrityを確認。
- normal ground unit/skill、Teleport、Progression shop/inventory、CLI progression/Phase3Fのregressionを確認。
- `cargo fmt --all -- --check`、workspace test、CLI `--progression-scenario`と`--phase3f-integration-scenario`、Windows release GDExtension、Godot headless bridge/field/HUD/save/ground/teleport/Warp verifierを実行する。GUI/OS mouseはheadlessと区別して記録する。
