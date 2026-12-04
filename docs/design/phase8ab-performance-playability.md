# Phase 8A/B 性能・操作性契約

## 状態と対象

本書は、Phase 8A/Bとして今回実装する範囲の確定契約である。対象は現在の通常forest field、4人party、森林8体とguardian boss、HUD、通常save/loadであり、Phase 7までの既存操作と情報境界を維持する。

Phase 8Aは既存計測器を使った性能観測と、観測で継続して確認できた主因だけの局所改善を行う。Phase 8Bは既存main sceneの起動・案内・操作・save動線と局所的なHUD改善を行う。各契約内の確認を追加の承認段階にしない。

## Phase 8A 性能観測と改善

- 60 Hz physics frameは16.7 ms、core 20 Hz tickは50 msを目安とする。p50/p95/p99、最大値、16.7/50 ms超過数を別々に記録し、とくにp95/p99と継続する超過頻度を評価する。
- 同一main scene・同一fixture・同じ設定で、改善前後を最低3run測定する。boss戦は通常CombatRequestでVictoryする`verify-boss`を使い、tick数、結果、候補/AI pair/LOS数が一致することを先に確認する。ノイズを疑ってもOS負荷を原因と断定しない。
- 空間計測はcandidate数、NPC spatial pair数、通常combat LOS、candidate LOS、Nav closest point/path、spawn queryを記録する。時間はNav closest point、Nav path、candidate LOS、spawn/navigation/shape query、core query planning、core tick、HUD/projection/telegraph、body/physicsで可能な区間に分ける。包含関係にある区間は合算せず個別に示す。
- 追加比較は通常field idle、通常の連続session、自律狩りを含む敵再参加、bossと増援、HUD dock open/closed、save/loadを対象にする。Godot headlessの手動physics/tickと通常Windows exportのrender/frame pacingを区別する。exportから取れない値は未計測と記す。
- 継続する候補/Nav処理が確認できた場合、同tick内重複queryや静的mapの位置検査の再利用を優先候補とする。移動位置・Nav経路・LOS・実skill/cast/aggro/AoE・危険回避判断は必要時にfreshな値を使う。新session、途中join、target/threat/LOS/telegraph変化、load後を回帰確認する。
- 選択肢の早期打切り等はcoreの決定順と結果を保つ範囲で使う。HUD row/style/resourceの再生成、bridge allocation/projectionは実測で不要処理と確認できた場合だけ調整する。tick頻度を落として時間・戦闘挙動を変えない。継続負荷と残課題が明確になれば、単発spikeを追って最適化を拡大しない。

過去の測定値は同じ測定条件でないものを一つの平均へ混ぜない。Phase 7A/Bは5runのcandidate 345,280→128,592、平均tick中央値20.194→12.560 ms、p99中央値36.460 ms、max中央値58.539 ms、最終run max 294.623 ms。Phase 7C/Dの単発maxは55.457 ms、Phase 7E/Fの単発maxは73.532 msである。これらの履歴を保持する。

Phase 8A開始時に未変更のmain相当commit `1a60d5001cd670bf5cbb67e2cef53c0272dcdd0d` で取得したboss fixture 3runは次のとおり。全てVictory/582 tick、AI pair 7,978、候補128,592、通常LOS 10,182、candidate LOS 162,672、Nav closest 162,672、Nav path 156,301、spawn points 320、actor max 15だった。

| run | 平均ms | p50 ms | p95 ms | p99 ms | max ms | >16.7 ms | >50 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 16.637 | 14.426 | 31.696 | 55.525 | 90.498 | 226 | 8 |
| 2 | 16.874 | 14.776 | 35.574 | 54.403 | 68.923 | 227 | 6 |
| 3 | 16.400 | 14.465 | 32.391 | 47.412 | 116.165 | 215 | 4 |
| run中央値 | 16.637 | 14.465 | 32.391 | 54.403 | 90.498 | 226 | 6 |

同run中央値の区間平均はcandidate query 8.051 ms、Nav closest point 1.767 ms、Nav path 4.289 ms、candidate LOS 0.506 ms、core advance 0.167 ms、total tick 10.546 msだった。区間は入れ子のため合計しない。

### 8A局所改善と同一fixture再測定

candidate queryの静的map `get_closest_point` が同じ位置でtickをまたいで繰り返されていたため、map RID/iterationをキーに無効化する位置検査cacheを追加した。動的position、path、LOS、shape collision、aggro、skill/cast、AoEのqueryはcacheせずfreshのままにした。cacheは最大8192件で上限時にclearする。戦闘tick、AI cadence、候補順、決定規則は変えていない。

同じboss fixtureを連続3runし、全てVictory/582 tick、同じquery数を確認した。各runの actor maxは15、AI pair 7,978、candidate 128,592、combat LOS 10,182、candidate LOS 162,672、candidate Nav request 162,672、path 156,301、spawn Nav request/point 320で一致した。candidate Nav closest callは4,626、cache hitは158,046、spawn Navは320 hit/0 actual call。通常の候補値、AI pair、LOS、boss phase、増援、勝敗/tickは変わらない。

| run | 平均ms | p50 ms | p95 ms | p99 ms | max ms | >16.7 ms | >50 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 15.742 | 13.439 | 32.550 | 51.951 | 87.656 | 184 | 7 |
| 2 | 14.168 | 12.322 | 28.663 | 44.066 | 104.093 | 154 | 3 |
| 3 | 13.855 | 11.930 | 26.853 | 39.721 | 114.138 | 138 | 4 |
| run中央値 | 14.168 | 12.322 | 28.663 | 44.066 | 104.093 | 154 | 4 |

変更前のrun中央値と比べ、平均 -14.8%、p50 -14.8%、p95 -11.5%、p99 -19.0%、16.7ms超過数 -31.9%、50ms超過数 -33.3%。runごとのquery countは同一。maxのrun中央値は90.498から104.093msへ上がっており、改善とは扱わない。原因をOS負荷と決めつけず、単発spikeを根拠に最適化を広げない。今回のheadless結果はGUI render FPSを測っていない。

同run中央値の区間平均はcandidate query 6.581ms（変更前8.051ms）、actual candidate Nav closest call 0.080ms（1.767ms）、cache lookup 0.808ms、Nav path 3.831ms（4.289ms）、candidate LOS 0.455ms（0.506ms）、core advance 0.153ms（0.167ms）、total tick 8.835ms（10.546ms）。HUD projectionは変更後のみ平均中央値4.541ms、telegraph update 0.033ms。区間は入れ子のため合計しない。

verify-bossが記録した手動physics callbackはrunごと1,746 sampleで、run中央値は平均5.191ms/p50 0.814ms/p95 20.852ms/p99 32.795ms/max 104.093ms、16.7ms超過154回だった。これはheadless main sceneのcallback CPU時間で、実機のframe pacing/render FPSではない。

追加のheadless計測は次のとおり。初回idle fieldは90 callback、p50 0.600ms/p95 6.690ms/max 7.402ms、16.7ms超過0。通常field combatは90 callback、p50 0.876ms/p95 17.994ms/max 22.050ms、16.7ms超過6。saveは15,594 bytes/7.491ms、primary load stage 27.298ms（adapter sync 17.215ms、1 frame）。HUD projection refreshの初回20 sampleはdock closed p50 3.182ms/p95 5.395ms、progression dock open p50 3.219ms/p95 4.223msだった。

最終全verifier再実行の別sampleではidle field 90 callback p50 0.659ms/p95 7.162ms/max 9.242ms、通常field combat 90 callback p50 0.909ms/p95 17.212ms/max 21.475ms/16.7ms超過6、save 15,594 bytes/8.332ms、primary load 29.029ms（adapter sync 9.449ms、1 frame）だった。HUD 20 sampleはdock closed p50 7.462ms/p95 11.704ms、progression dock open p50 6.793ms/p95 10.481ms。boss verifierの最終全verifier再実行sampleは582 tick・同一query数、p50 16.482ms/p95 35.509ms/p99 56.977ms/max 73.656ms、16.7ms超過286/50ms超過10で、専用3run中央値とは別に保持する。headless run間の差があるためこれらを一つの値に混ぜず、描画FPSや原因推定には使わない。

通常連戦の既存`--field-scenario`を3回連続実行した。各runで初期8 actor/4種、2 actor session Victory、別targetの2つ目のreport、3 KO/despawnと3 respawn EntityId、adapter候補12件を維持し、scenario全体（initial spawn + sessions + lifecycle ticks）の経過は18/13/14msだった。全CLI mode回帰の追加実行では同scenarioが28msだった。focused 3runの中央値14msは別に保持し、追加sampleの28msは同じmedianに混ぜない。これはCLIの軽量space adapterを使うcore scenario全体のCPU時間で、Godot Nav/physics/render時間ではない。変更前の同一CLI基準値がないため差分改善率には含めない。

## 8A/B 自動受入結果

- Rust: `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`が成功。workspace testsは256 passed、0 failed。
- CLI: 11 mode（default、`--internal`、`--combat`、`--combat --internal`、`--combat-report`、`--autonomous-combat`、`--field-scenario`、`--hunting-scenario`、`--boss-scenario`、`--progression-scenario`、`--save-scenario`）全て成功。
- Godot: `verify-godot.ps1`、`verify-field.ps1`、`verify-hud.ps1`、`verify-field-roster.ps1`、`verify-boss.ps1`、`verify-progression.ps1`、`verify-save.ps1`、main scene有限frame smoke、release GDExtension build、Windows exportとheadless smokeが成功。save verifierはprecommit failureで現world維持、postcommit spatial sync failureでtick停止/復旧、新規開始のsave保持、normal load後の継続を確認した。
- Windows export: `godot/export/HealerDuty.exe`、109,127,680 bytes。`--headless --quit-after 8` smokeは成功した。
- Windows GUI目視/OS mouseは`NOT_RUN`。Computer Useからこのexeを起動する操作が`Computer Use was not approved to use healerduty`で拒否され、通常GUI起動、描画FPS、OS mouse、実ユーザー操作は確認していない。合成入力/headless成功を人手確認として扱わない。手動起動は`& .\godot\export\HealerDuty.exe`。

## Phase 8B 起動・操作性

- 現在の通常main sceneとWindows exportを実際に起動して確認する。新しい大規模menuやstoryは作らず、初回でも目的、基本操作、14枠のskill操作、skill習得/感知/成長/所持品/shop、save/loadが分かる短い案内を追加する。通常プレイからpractice/診断設定へ不用意に移動しない。
- 既存saveを見つけたときは続きから使う操作と新規開始を区別する。load、新規開始、backup復元で未保存の進捗が置き換わる場合はその旨とsave slotの扱いを日本語で示して確認する。通常saveを暗黙に上書きしない。壊れたprimaryの拒否とbackupの明示復元、操作後の回復先を確認する。
- 育成/習得/装備/shop、戦闘log/report/save controlsは1024x640、1280x720、1920x1080で点検する。scroll、必要なカテゴリ整理、locked/拒否理由、skill CD/MP/射程、初期HP定性表示と被弾/回復、感知tier境界とclearを点検し、必要な箇所だけ局所改善する。
- 実sceneの合成入力でworld click選択とUI click、wheel、Escape、WASD、F1-F4/E/Tab、H/C/P/F5/F6、hotbar、UI focusの競合を確認する。headless/合成入力は人手やOS mouse受入として数えない。
- 通常の勝利/敗北/撤退/再戦/蘇生/休憩、boss視認性、forest地形/safe camp/shop/boss areaを確認する。自律狩りはplayer/skillを自動操作しない。外部font/assetは追加せず、既存meshで小さく合理的にできる範囲にとどめ、戦闘数値の本格変更は8Cへ送る。
- Windows GUI目視/OS mouseを実施できない場合は`NOT_RUN`とし、実行者向け手順、export exeのpath/sizeを残す。GUI FPSの実測値が得られなければ未計測と明記する。可能なcaptureはrepository外へ保存し、目視の有無と分離する。

## 対象外

Phase 8Cは戦闘難易度/育成/報酬バランス、8DはMVP統合受入/配布で後続。Phase 9 NPC社会/複数party、Phase 10経済/新content、本格Camp釣り戻し、クリック移動を先行実装しない。既存操作は維持する。Node環境の更新・package installは行わない。
