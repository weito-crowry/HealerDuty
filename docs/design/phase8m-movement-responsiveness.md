# Phase 8M 移動応答性改善

## 状態・対象

Phase 8Mで今回実装する契約。対象は通常forest fieldのプレイヤー移動、既存party NPCのNav移動先更新、カメラ追従と、その自動受入である。戦闘規則・敵速度・core AI cadence・physics/combat tick・collision/Nav配置・save schemaを変更しない。NPCの非戦闘Nav速度だけを試遊向けに上げ、戦闘中は既存速度に戻す。

ユーザー試遊報告は「反応が鈍いのと移動指示したときの移動自体が遅いかな」。この文書の値は初回の試遊用調整値で、恒久的なバランス確定値ではない。

## 実装前に確認した現行値

- WASD入力はGodot InputMapから`game_demo._movement_input_direction()`を通り、player `CharacterBody3D`へ直結する。入力focus/help/pause制約を維持する。
- player水平速度は4.5m/s。味方NPC `NavigationAgent3D.max_speed`はFieldBuilderで5.5m/s。敵速度はcore projectionを使うため変更対象外。
- coreは20Hz、Godot physicsは60Hz。NPCは各physics frameにbodyを移動する。
- 通常Nav目標更新は前回目標から0.8m以上かつ12 physics frame以上（200ms）で実行する。
- 既存のparty order変更とcombat movement actionのtarget/kind切替は通常throttleを越えるまで次のNav目標に反映されない場合がある。
- camera follow defaultは5.0、独立`user://HealerDuty/settings.cfg`の値を読み込む。既存値は設定反映時に保持する。

## 変更契約

- player試遊速度を6.0m/s、非戦闘時のparty NPC Nav speedを7.0m/sとする。active combat中はNPC speed 5.5m/sを保ち、combat follow更新も0.8mかつ12 physics frameの既存cadenceを使う。敵movement speedとcore側の判断・combat cadenceは変更しない。
- 新しいparty order/目的・movement kind・target IDへの切替と、近似値でも異なるreposition/evade destinationは次のphysics updateでNav目標へ反映し、通常follow用throttleを越えて待たせない。同じorder/action/target/destinationを繰返してもNav pathを毎frame再計算しない。core action更新は20Hzなのでgoal切替はphysics各frameでなく新しいcore actionに対して一度行う。
- 通常非戦闘followは目標移動距離0.4mかつ5 physics frame（約83ms）を試遊値とする。到達判定、障害物回避、formation offset、KO/復帰、pause、救援、cast interruptionは既存経路を維持する。
- 明示training fixtureの敵は`create_party_member`を再利用しているため、非戦闘party速度の試遊変更から除外し、従来5.5m/sを保つ。通常敵は既存coreのmonster movement speed projectionを引き続き使う。
- actor despawn、staged scene/roster置換、training resetで追加したmovement signature/force refresh cacheをclearし、退場したEntityIdのNav履歴を残さない。
- 新規設定のcamera follow defaultを10.0とし、設定UIの既存1〜10範囲を維持する。明示保存済み設定値（例5.0）は読み替え・上書きしない。camera既定10による追従誤差の変化を測る。既存値5でもplayer/NPC移動速度の改善は有効。
- 手動physics callback時間はGodot headless CPU計測として記録し、render FPS/frame pacingと混同しない。実renderer/実OS入力が取れなければ`NOT_RUN`。

## 計測方法

通常main sceneをpractice fixtureへ切替えず起動し、既存core/field roster/Nav/body/input経路を使用する。WASDはGodot InputMap actionを押下する合成入力で、OS keyboard受入ではない。1秒の同一field移動を3run測り、player実移動距離/秒、NPC最大実速度、follow目標との差、camera目標との差、manual `_physics_process` CPU時間のp50/p95/p99をrun別に記録する。別に新しいparty order後の最初のphysics frameにNav目標が変わること、同じorder再送でpath update countが増えないことを検証する。別の実main-scene boss verifierはactive combat中のparty speed 5.5m/sと通常勝利/行動を確認する。

## 実装前baseline

baseline測定後に同一verifier条件でrun別の値を追記する。通常renderer FPSと実OS inputは自動headless計測から推定しない。

| run | player m/s | NPC max m/s | follow gap max m | camera target gap max m | physics callback p50/p95/p99 ms |
| --- | ---: | ---: | ---: | ---: | --- |
| 1 | 4.500 | 5.500 | 1.983 | 0.857 | 1.178 / 9.396 / 12.090 |
| 2 | 4.500 | 5.500 | 1.983 | 0.857 | 1.109 / 8.185 / 9.114 |
| 3 | 4.500 | 5.500 | 1.983 | 0.857 | 1.327 / 11.388 / 16.372 |

run中央値はplayer 4.500m/s、NPC max 5.500m/s、follow gap max 1.983m、camera gap max 0.857m、physics callback p50/p95/p99 1.178/9.396/12.090msだった。これはheadless main sceneの60 sample/runであり、描画FPSではない。試験は初期通常field（practice fixture=false、active combat=false、通常monster 8体。mapped enemyにはguardianも含む）で行った。

followからGatherへorderを切り替えた際、Nav goalは0.200m変化したが次physics frameのpath更新はなく、update countは1→1だった。同じGather再送も1→1だった。rate 10.0を既定化前に一時設定で比較したところ、4.5m/sの同一移動でcamera target gap maxは0.414mだった（rate 5.0は0.857m）。これはcamera追従速度の試遊比較で、実機の描画性能ではない。

4m移動時間のbaselineは実速度4.5m/sからの理論値0.889秒、60Hzで4m以上へ到達する54frame/0.900秒として算出したもので、baseline verifierで独立した距離タイマーを取った値ではない。InputMap key-equivalentの最初の物理frame遅延もbaselineでは測っていない。

## 実装後計測・判断

同じ通常main scene、InputMap `move_right`、60 physics frame/3runで計測した。実速度は全runで6.000m/s、4m到達は40frame/0.667秒、party tankの実測最大速度とNavAgentは7.000m/s、follow gap max/endは1.983/1.000m、通常followのNav目標更新は12回/60frame（約5frame=83msごと）だった。

| run | player m/s | 4m elapsed | party max/Nav m/s | follow gap max/end m | Nav updates/60 frames | camera gap max at rate 5 | callback p50/p95/p99 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 1 | 6.000 | 0.667s | 7.000 / 7.000 | 1.983 / 1.000 | 12 | 1.143m | 0.911 / 8.554 / 10.330 |
| 2 | 6.000 | 0.667s | 7.000 / 7.000 | 1.983 / 1.000 | 12 | 1.143m | 0.985 / 7.765 / 8.514 |
| 3 | 6.000 | 0.667s | 7.000 / 7.000 | 1.983 / 1.000 | 12 | 1.143m | 1.283 / 10.400 / 11.809 |

post run中央値はcallback p50/p95/p99が0.985/8.554/10.330ms。baselineのrun中央値1.178/9.396/12.090msより低いが、headless環境の短い標本なので改善原因を速度/経路変更へ帰属しない。1回の別試行ではcallback maxに117.870msが出たが、連続試行では再現せず、局所原因は特定していない。これらは描画FPS/全体frame pacingではない。

速度6.0m/sでcamera follow rate 5.0を保った際のtarget gap maxは1.143m、rate10.0は同条件で0.551mだった。rate10を新規設定defaultにする。existing保存値5.0はload/apply後も5.0のままで、player/party速度と通常follow cadenceの変更はrate5でも有効である。

FollowからGatherへの切替はNav goalが0.200m変わった条件で次physics frameにNav targetを更新した（update count 1→2）。同じGather再送は1frame後も2→2で再計算しなかった。movement kind/target EntityId変更と新しいparty orderはroute refreshをqueueし、次のphysics updateで一度だけ消費する。

最初の回帰一式で`verify-field.ps1`がenemy_sweep cast completionを観測できず失敗した。追加traceはcast start tick325、movement cancel tick342を示した。training fixture enemyはparty factory経由で通常味方用7.0m/sを受け取っていた。fixture enemyだけ5.5m/sに戻し、その速度をverifierで固定した後、`verify-field.ps1`はPASSし、enemy_sweepの回避・非回避対象へのAoEを含む既存検査が成立した。通常fieldの敵速度や戦闘規則は変更していない。

## 自動受入・未確認

- `verify-phase8m-movement.ps1`: PASS。通常fieldの実sceneでInputMapからphysics frame 1でplayer velocity、3run実速度/距離、NPC speed/follow gap/update count、camera rate比較、明示order即時反映、movement kind/target ID/destination切替、同一action抑制、既存保存camera rate保持を確認。
- `verify-field.ps1`: training enemy legacy 5.5m/s assertion追加後PASS。追従/待機/集合/撤退、戦闘中の詠唱中断、KO/蘇生、通常戦闘、予兆/回避/AoEとcore位置同期を確認。
- `verify-boss.ps1`: PASS。通常verifierのparty speed overrideを除去し、active boss combat中5.5m/sを検査。実戦支援fixture Victory、574 ticks、phase/召喚/poison/cleanse/retreat/rechallengeを確認。
- `verify-godot.ps1`, field/field-roster/HUD/pause/progression/save/camp/boss/balance、8G/H/I-A/I-B/I-C、8K/8L/8L live-combat-numbers関連verifier: PASS。個別記録はPhase 8 roadmap。
- Windows GUI/OS keyboard/mouse、通常renderer FPS/frametime: `NOT_RUN`。headless `InputMap`合成入力とmanual physics callback時間は実機操作/描画計測として扱わない。

## 受入

- 新規main-scene verifierが3runの前後比較、通常field/fresh field、実body速度、follow/camera gap、callback percentile、Nav update cadence、明示order切替、同一order再送、existing saved camera rate 5の保持を確認する。
- 既存field/field-roster/HUD/pause/save/progression/boss/camp/8L回帰を維持する。自動入力・headless結果と人間の操作/描画性能を区別する。
- READMEに操作値の説明、ロードマップにbaseline/post測定値と未確認事項を残す。

## Windows試遊candidate closeout（2026-12-08）

ChatGPT review承認後、8M featureをmainへFF統合・pushし、export時のmain source SHAを9ef8590e678ae01c894747e8ca0b489183347266に固定した。配布記録はexport後の文書のみcommitとする。

Godot 4.7.2 Standard Windows x86_64 Release template exportはPASS。8L #196 hotfixのGDExtension Release DLLを再利用し、SHA-256 E900CA12E1358DDA75FDA76EEA917E6D6F069D63EA6B99FD1AEA77015AE407FFを確認した。8MはRust/GDExtension source変更なし。直前hotfixのworkspace 263 testsとVS 2022 x64 Release build証跡を引継ぎ、8Mでは再実行していない。

candidate: D:\HealerDuty-MVP-8M-2026-12-08
EXE: D:\HealerDuty-MVP-8M-2026-12-08\HealerDuty.exe
ZIP: D:\HealerDuty-MVP-8M-2026-12-08.zip
Package: 48 files / 117,465,270 bytes
ZIP: 41,901,303 bytes / SHA-256 B62F02E8D78994D399EAC67C863B27CF28CA63E6B059087707EBAAF65B6F82D6
EXE: 109,127,680 bytes / SHA-256 4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668
PCK: 362,620 bytes / SHA-256 AAE28A159825C875B167F13F2F7AF0242870CD4183977332F68CA7AD73513C4B
GDExtension: 7,551,488 bytes / SHA-256 E900CA12E1358DDA75FDA76EEA917E6D6F069D63EA6B99FD1AEA77015AE407FF
VCRUNTIME140.dll: 124,544 bytes / SHA-256 D5E4D9A3E835FA679450145D6A7D94E36573A509317111904D9B3712C30D9066

BUILD_INFO、MANIFEST、HOW_TO_PLAY、SHA256SUMSとlicense noticesを収録。ZIP展開後47 checksums全件一致。隔離APPDATAで展開版をheadless起動しexit 0、save/settingsを作成しなかった。旧8J/K/L/L-hotfix ZIPは従来SHAと一致し、変更していない。通常user save/settingsも変更なし。

配布candidateは正式releaseではなくGitHub release/tagは作成しない。GUI/OS mouse・keyboard/実描画FPS・frametime/実聴/配布版GUI save-load-restartはNOT_RUN。暫定速度とcamera設定を人手で試遊し評価する。