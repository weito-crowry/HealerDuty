# Phase 8C/D MVPバランス・配布契約

## 目的と確定範囲

Phase 8Cは初期4人partyと現在のforest fieldを通常の新規開始状態から遊び、初期戦・成長・装備/薬/商店・感知・guardian挑戦まで進行可能かを自動計測する。Phase 8DはPhase 0〜8のMVP受入境界、Windows操作手順、既知課題、配布物をまとめ、release候補をローカルで再確認する。実装・受入をこの契約内で進め、追加承認段階は設けない。

## 採用する方法

既存`--progression-scenario`とpractice用`--boss-scenario`を残し、通常content・通常field spawn・報酬・CombatRequestだけを使う専用`--balance-scenario`を追加する。fresh Simulationはpractice access無効、初期5技能、Base/Job level 1、未習得感知、未装備、初期walletから開始する。最初の8体（4種各2体）と実contentのguardian/召喚を使い、敵HP、XP、party HP/MP、敵数を試験専用に差し替えない。

支援差は同一fixture/seedの別Simulationで比較する。支援なし、初期技能による基本支援、通常報酬で学んだ技能・装備・薬・感知を使う支援を分け、外部入力は通常CombatRequestにする。試験用player policyはテストコードだけに置き、自己状態、PerceptionView、公開telegraphを優先する。比較表にはseed/fixture、勝敗、tick、資源消費、KO/蘇生、実効heal/overheal/shield/cleanse、敵/skill、報酬/XP/level/point/wallet/itemを記録する。反復結果は記述統計として扱い、十分な独立ケースを実行しない限り勝率とは呼ばない。

別案として既存progression scenarioだけを拡張すると、practice boss比較との分離は保てるが、通常fresh startからguardianまでの連続進行を証明しにくい。既存boss fixtureへprogressionデータを注入すると実プレイ経路を外れる。よって専用balance scenarioを採用し、通常progressionからboss到達の証跡を同じscenarioに含める。

## バランス調整と敗北復帰

初期skillだけのslime、各敵種単独/複数、休憩、撤退または敗北後の復帰、習得分岐、装備/薬/売買、boss三phase/召喚/回避/浄化を確認する。数値は再現した問題だけを根拠にcontent仮値を最小変更し、変更前後の同条件結果と影響を記録する。全滅後も通常手段で進行できるかを確認し、進行不能なら非戦闘時だけの明示的camp帰還/救済復帰を最小実装する。その場合、敗北報酬なし、既存成長/所持品維持、active combat中の回復不可、HP/MP/KO処理を定義して試験する。

save schema v1とcontent互換性を維持し、content version変更が必要なら既存MVP saveの互換/移行方針を明記する。7A/Bおよび8Aの性能測定履歴を保持し、追加最適化を行わない。

## 確定した実装境界

- CLIの試験用request policyはbalance scenario内だけに置き、初期状態は通常fresh Simulationとする。4種のsolo/pair・支援条件の固定fixtureを反復して決定性を確認する。同一replayは独立試行/勝率として数えない。
- fresh fieldのno-support/basic比較に加え、通常の8体報酬/技能習得/感知/装備を済ませたsaveから自然respawnした毒蜘蛛soloを通常CombatRequestで比較する。三条件の結果が違う場合もそのまま記録し、RetreatをVictoryに読み替えない。
- fresh progressionの敗北後も通常の再開経路が必要なため、core/HUDに明示的な「救援帰還」を追加する。戦闘session/castがなく、party KO memberがいる場合のみ実行し、report/成長/所持品を保持、敗北報酬なし、KOは1 HP/0 MP、健在者のHP/MP維持、safe campへ移動しRest、auto hunt停止とする。practiceとcombat中は拒否する。
- `_load_from_slot`は通常load/backup/new gameの入口で現在coreのsave可否を確認する。active combat等の直接API回帰を検証し、backup restoreはstage済みのsnapshot bytesを再readせずatomic反映する。save JSON schema v1、既存content version、precommit world保持、postcommit pause/recoveryを維持する。
- balance観測でcontent tuningを要する再現問題は見つからなかったため、敵/報酬/進行content値は変更しない。auto huntのRetreatは自動狩りの停止条件としてそのまま記録し、救援帰還後にRestと明示再開を確認する。

## 8D受入と非対象

README/roadmapに初回起動から終了・再開までの操作、各PhaseのCLI/core/Godot/headless/synthetic受入、人手GUI/OS mouse/render FPSの別、既知課題、性能と未確認範囲を記録する。既存Windows export scriptからrelease buildし、依存DLL/PCK、license、headless smoke、新規APPDATAでの保存/再読込を確認できる範囲で行う。ソースや開発物、ユーザーsave/ログ/秘密を含めず、repo外の指定local folderとZIPを作成し、絶対path・size・SHA-256を記録する。GitHub release/tag/公開は行わない。

自動受入PASSは人間の面白さ、操作感、GUI描画、実機FPSを意味しない。GUI起動のComputer Use拒否は回避せず、人手確認を`NOT_RUN`として引き継ぐ。Phase 9/10、本格Camp釣り戻し、クリック移動、Node環境変更、性能最適化は対象外とする。

## 実装・自動受入 closeout

- 4種のsolo/pair・無支援/初期支援16 fixtureは同一seed/orderの再実行一致を確認した。通常progressionで初期field 8/8撃破、報酬によるBase/Job 5/5、Barrier・HP/status/telegraph感知、shop/equipment/potion/sale/rest/auto huntを行い、その実通常saveからguardianのphase/召喚/area回避/浄化を経てVictoryした。guardianは713 tick、戦闘終了時party HP不足352、healer MP消費208。HP不足は累積被ダメージではなく、終了時の各party actorの`max_hp - current_hp`合計。
- poison spider soloは無支援Retreatで終了時party HP不足280、初期skill支援Retreatで146、通常報酬で育成したBarrier/感知/杖支援Retreatで118だった。結果は同じVictoryや独立勝率とみなさない。数値調整を必要とする再現問題はなかった。
- camp救援はreport/成長/所持品を保持し、KO HP1/MP0、健在者HP/MP維持、Rest/auto hunt停止をcore/integration testで確認した。未処理CombatRequest/practice中とpostcommit空間同期復旧中は救援を拒否する。save/load API回帰は実main sceneの`verify-save.ps1`で確認し、save schema/content versionはv1/demo-v1を維持する。自動受入の範囲・件数・個別結果は[Phase 8 roadmap](../roadmap/phase8-mvp.md)に記録する。
- Windows GUI/OS mouse/render FPSは`NOT_RUN`。Godotの進行/保存/再開/guardianは既存main-scene verifiersで分割検証し、1回のGUI連続プレイとは扱わない。配布版自身の保存/再読込を確認できない場合も`NOT_RUN`とし、source main-scene verifierのPASSで置き換えない。
- local candidate `D:\HealerDuty-MVP-8CD-2026-12-05`は47 files、117,254,112 uncompressed bytes。ZIP `D:\HealerDuty-MVP-8CD-2026-12-05.zip`は41,721,881 bytes、SHA-256 `63293FCAAF2DE36E7696E2FE81082A6D43F2F95696E3522F052B083A09EF66EA`。EXEは109,127,680 bytes、SHA-256 `4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668`。build source SHAは`3492f04c4536a3294700f6f2d8417d2e6cf3e6fe`。PCK/GDExtension/runtime DLL、HOW_TO_PLAY/build/checksums、HealerDuty/Godot/Cargo licensesを同梱し、source/project filesは含めない。EXE単体はmissing PCKでexit 1、展開ZIPのheadless smokeはisolated APPDATAでexit 0、verifier scriptsはPCKに含まれず、APPDATAにsaveは作成されなかった。
