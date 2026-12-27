# Phase 2-B 職別育成・転職内部契約

TaskHub #933、設計 #66 rev2、共有設計 #67、レビュー #2405 に従う。転職公開はPhase 5、スキルランクと職別ツリーの共通基盤はPhase 2-Cで扱う。

## 確定範囲

- Base上限99、能力配分式はPhase 2-Aを維持する。Base経験値は通常職の共通曲線、Job経験値は職ごとの曲線を使う。
- 固定参照は rAthena `1c3305835acb7387463b9e1395c2b58082bc8a1b` の Pre-RE `db/pre-re/job_exp.yml`。現在Lvから次Lvへの必要量を累積閾値に変換した数値を使用する。上限Lvの番兵値は加算しない。直接のコード・DBファイル転用は行わない。
- AcolyteとNPC暫定対応のSwordman/Thief/Mageは一次職曲線、Priestは二次職曲線を使う。現対象のJob上限は50。戦闘役割と既存content class IDは維持し、Job IDを別に保持する。職別HP/SP・Job能力補正は後続。
- 転職内部契約はAcolyte Lv40以上、未使用skill点0でPriest Lv1/XP0に移行する。Base・能力・資産・現在HP/MPを維持し、職到達Lvと転職時の習得ノードを保持する。NPCの自動転職とプレイヤー向け転職操作は公開しない。
- 固定参照の `skill_tree.yml` ではPriestがAcolyteを継承し、`pc_skillup` は現在職のツリーと共通skill点で判定する。二次職点で継承済み一次職技能を習得できる扱いとする。転職時点の一次職未使用点は持ち越さない。現行の暫定ツリーをRO全技能の代用とは扱わない。

## 保存移行

schema v5 / content demo-v3。v1〜v2のMND処理後、v4相当の固定旧曲線と旧上限でLv/XPを検証する。Lv内進捗は旧区間内の割合を新区間へ整数切捨てで写し、v1〜v3の能力移行を適用する。旧Job上限20は新Lv20の閾値へ移し、Base Lv99は新上限閾値へ移す。旧セーブには転職履歴を作らない。明示保存でv5を書き、再読込時に再移行しない。

## 受入

閾値境界・複数Lv・上限、転職条件と失敗時の原子性、習得済み技能と職別ポイント履歴、旧XP移行と保存往復、Godot/Lua投影、通常報酬経路を検証する。実プレイヤーの転職操作はPhase 5で確認する。通常敵の報酬値は今回変更せず、到達速度の調整は後続のバランス評価で扱う。

Windows PowerShellでの自動確認は次の手順を使う。

```powershell
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace --no-fail-fast
cargo build --release -p healer-duty-gdextension
Copy-Item target/release/healer_duty_gdextension.dll godot/bin/healer_duty_gdextension.dll -Force
$oldAppData = $env:APPDATA
$oldLocalAppData = $env:LOCALAPPDATA
try {
    $env:APPDATA = Join-Path (Get-Location) 'target/phase2b-test-data'
    $env:LOCALAPPDATA = $env:APPDATA
    New-Item -ItemType Directory -Path $env:APPDATA -Force | Out-Null
    .\scripts\verify-progression.ps1
    .\scripts\verify-save.ps1
    .\scripts\verify-phase8nd-routines.ps1
    .\scripts\verify-phase8ng-growth-routines.ps1
    .\scripts\verify-balance.ps1
    cargo run --quiet -p healer-duty-cli -- --progression-scenario
} finally {
    $env:APPDATA = $oldAppData
    $env:LOCALAPPDATA = $oldLocalAppData
}
```

Godot検証は利用者のsaveを避けるため、試験用の`APPDATA`と`LOCALAPPDATA`を指定して実行する。GUI目視とOS入力は別途確認する。

## 実装時の検証結果

- Windowsの`cargo check`、workspace 382件、release GDExtensionビルドが成功。Godotのprogression/save/8N-D routines/8N-G growth routinesとCLI balanceの検証が成功した。GUI目視・OS入力は`NOT_RUN`。
- CLI通常フィールドの初期8体はJob XP 190、20Hzで1,182 tickだった。Job40の755,215 XPに対し、同じ8体分の報酬と所要時間を固定した単純換算は3,975周、約65.3時間。移動・休憩・再出現待ちと成長による戦闘時間の変化は含まない。実際の到達時間や勝率を測定した結果ではない。
- Job39拒否、40と50の転職、未使用点と戦闘中の拒否、転職後の二次職XP・継承技能・保存復元をfixtureで確認した。転職条件を満たす39点の消費は将来の職別ツリーを模した試験データで検証した。
