# Phase 8 MVP ロードマップ

Phase 8は現在の4人party/forest fieldをMVPとして、実行性能と初回からの遊びやすさを整え、8Cの実戦バランスと8Dの統合受入・配布へ引き継ぐ。8A/Bの確定範囲と受入契約は[性能・操作性契約](../design/phase8ab-performance-playability.md)に記録する。

## 境界

- 8A: 実測、必要な局所最適化、決定性・戦闘結果・空間情報境界の回帰。
- 8B: 通常起動案内、save/load/new gameの説明、実scene操作競合、局所HUD改善、通常exportの起動確認。
- 8C: 戦闘難易度/育成/報酬バランス。8A/B中に戦闘係数や進行曲線を調整しない。
- 8D: 8A-CをまとめたMVP統合受入と配布手順。
- 後続: Phase 9 NPC社会/複数party、Phase 10経済/新content、本格Camp釣り戻し、クリック移動。現行操作、既存契約、save format v1を維持する。

## 8A/B 作業と証跡

- [x] `main`をPhase 7E/F SHA `1a60d5001cd670bf5cbb67e2cef53c0272dcdd0d` まで`--ff-only`で統合し、通常push後に`codex/phase8ab-performance-playability`を作成。
- [x] 8A/Bの短い確定契約とPhase 8 roadmapを作成。
- [x] 変更前に同じboss main-scene fixtureをheadlessで3runし、各run Victory/582 tick・同じquery数を確認。p95のrun中央値32.391 ms、p99 54.403 ms、max 90.498 ms。詳細と履歴値は[8A/B契約](../design/phase8ab-performance-playability.md)。
- [x] field idle、通常field combat、通常連戦、boss+増援、HUD dock open/closed、save/loadを既存verifier/CLI scenarioで計測。回数/時間のfixture境界とheadless条件は[8A/B契約](../design/phase8ab-performance-playability.md)に記録。通常Windows exportのframe pacingはGUI起動承認が得られず未計測。
- [x] 静的map closest-pointの重複queryを再利用。boss fixtureを前後3run比較し、候補/AI pair/LOS、勝敗/tickを維持。fresh Nav path/LOS、LOS遮蔽、危険回避cadence、session/rechallenge、spawnとload後のcache invalidationを自動受入。
- [x] 初回案内、save/load/new game/backup restoreの説明・確認を実装。New Gameはprimary/backupを保持。失敗時現world維持・postcommit空間同期失敗時のtick停止/回復を実装。
- [x] save preflightでMVP固定4人のrole、unique CharacterId、party membership、world registration/projection/position/skill presentationsを確認。staged body/disabled collisionを準備してからcommitし、failure injectionでprecommit・postcommit failureを受入。正常load/new gameでcollision・camera/selection/cache/HUD・tick復帰を確認。
- [x] 実main sceneのheadless合成入力で操作競合、1024x640/1280x720/1920x1080、初回案内/保存dialog/失敗回復、HUD input、通常combat/save/reloadを検証。GUI目視/OS mouseとは区別。
- [x] `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（256 passed/0 failed）、CLI 11 mode、7 existing Godot verifiers、release GDExtension、main scene、Windows export/headless smokeを実行。
- [x] READMEにPhase 8A/Bの操作、通常GUI起動、Windows手動受入手順、測定条件/結果と8C/D引継ぎを記録。GUI目視/OS mouseは`NOT_RUN`、Node環境更新/installなし。

## 8A開始時の変更前計測

変更前fixtureは[契約のrun表](../design/phase8ab-performance-playability.md)に記録。3runすべて通常CombatRequestのboss Victory/582 tick、AI pair 7,978、candidate 128,592、combat LOS 10,182、candidate LOS 162,672、Nav closest point 162,672、Nav path 156,301、spawn points 320だった。平均tick中央値16.637 ms、p50 14.465 ms、p95 32.391 ms、p99 54.403 ms、max 90.498 ms、50 ms超過中央値6。

この記録はheadless上で手動physics処理する`verify-boss.ps1`の測定であり、Windows GUIのrender FPSやOSのcauseを示さない。8Aの前後比較では同じfixtureと入力、run数を使い、8A/B契約で区間の包含関係を保つ。

## 8A/B 結果

同じboss fixtureを変更後も3run実行し、Victory/582 tick・actor max 15・AI pair 7,978・candidate 128,592・combat LOS 10,182・candidate LOS 162,672・path 156,301・spawn request/point 320を維持した。Nav closest request 162,992のうち158,366がcache hit、actual closest callは4,626。変更前run中央値に対して平均/p50/p95/p99、16.7ms/50ms超過数は低下したが、maxのrun中央値は90.498msから104.093msへ上がった。通常連戦の`--field-scenario` 3runは18/13/14msで、2つのVictory report、3 KO/despawn/respawn lifecycleを維持した。詳細、各run、追加のidle/combat/HUD/save/load計測は[8A/B契約](../design/phase8ab-performance-playability.md)を参照。

save異常系では壊れたprimaryの非破壊拒否、backup復元確認、precommit failureで現world/cache維持、postcommit spatial sync failureでtick停止・再起動導線、normal load後の通常戦闘再開を実main sceneで確認した。core save validationにMVP固定4人のrole uniqueness/party対応を追加し、guardian reward CLI fixtureを新しい契約へ合わせた。

自動受入はworkspace 256 test、CLI 11 mode、Godot 7 verifierすべて成功。release GDExtension build、main scene finite-frame smoke、Windows export `godot/export/HealerDuty.exe`（109,127,680 bytes）とheadless smokeも成功。各コマンドと数値は契約書に記載。

Windows GUI目視/OS mouseは`NOT_RUN`。Computer Useのexport起動は`Computer Use was not approved to use healerduty`で拒否された。GUI render FPS、viewportの実機描画、人手操作、実OS mouseは未確認で、キャプチャもない。手動確認はVisual Studio x64 Native Tools PowerShellからrepository rootで`& .\godot\export\HealerDuty.exe`を実行し、README記載のGUI checklistを使う。headless finite-frame/合成入力の成功は手動確認の代わりにしない。

## Closeout

8A/Bの実装と自動受入は完了。GUI/OS mouse手動受入は上記のとおり`NOT_RUN`で、通常exportのGUI起動とrender FPSは未確認のまま8B手動checkへ引き継ぐ。専用3runのrun中央値maxは104.093ms、個別maxは87.656〜114.138ms。最終verifierの追加boss runはp95 35.509ms/p99 56.977ms/max 73.656msで、run間の幅が出た。原因を未特定のまま残し、単発spikeに追随した最適化は追加しない。8Cでは戦闘難易度・育成・報酬バランス、8DではMVP統合受入と配布を扱う。Phase 9/10、本格Camp leash、クリック移動は対象外。Phase 7の歴史・計測記録は上書きしていない。
