# Phase 4C/D — 位置取り・パーティー指示

2026-12-03に合意したPhase 4C/Dの短い実装契約。AIと戦闘状態の正本は`healer-duty-core`、Godot Standardは表示・入力・NavigationServer/physics queryを担当する。Godotは候補を選ばず、到達可能性と候補地点から対象へのLOSだけをcoreへ返す。

## 確定契約

- **位置取り**: Tankは敵の攻撃方向側、Meleeは側面/背面、Mageはcontentの距離帯とclear LOSを優先する。敵はcore threat targetへ近づく。水平facingはcoreで、実移動または敵の脅威対象方向から決める。NavMesh投影誤差を含む候補距離判定の許容は0.55m。候補到達不能/射線不成立なら別候補を選び、候補がなければ理由付きで待機する。距離内でもLOS blockedなら射線候補へ移動する。詠唱中は通常の位置調整を止め、危険予兆に入ったときだけcastを中断して回避する。
- **範囲危険**: Phase 4では敵1体の前方扇形damage skillを使う。cast開始時にcaster位置・向き・形状を固定して予兆を出し、元targetの回避/KOでは無効化しない。発動時の範囲内かつcasterからLOSが通る生存敵対者全員へ、通常damage/status/shield/threat/report経路で一度ずつ効果を適用する。MP/CDはcast完了時に一度だけ処理する。Godotには形状だけを投影し、プレイヤーは自動回避しない。
- **Party order**: 既存assignmentをrosterとして再利用し、Follow/Wait/Gather/Attack(target)/Retreat/Restをcoreに保持する。Followはrole formation、Waitはその場、Gatherはplayer近辺、Attackは指定中の有効敵へ集中する。戦闘中のFollow/Wait/Gatherは交戦と危険回避を続け、戦闘終了はRetreatで行う。Restは戦闘外だけ受理し、1秒あたり最大HP 3%・最大MP 5%を回復する。KOを蘇生せず、order変更で回復を止める。
- **狩りモード**: Campは設定時のplayer位置をanchorとして戦闘外のparty位置に使う。MoveWithPlayerは追従し、明示Attackで訓練敵との戦闘へ移る。自動pull、spawn/respawn、複数群探索はしない。
- **情報境界**: NPCはactorごとのPerceptionView/自己CombatStatus、公開位置・生存・行動、敵自身のthreat targetと予兆形状を使う。内部HP/MP/threat診断値をAIやHUDへ出さない。

## 暫定値・実装上の決定

- `enemy_sweep`: 24 damage、range 5m、半角40度、cast/予兆20tick、MP 10、cooldown 80tick。範囲skillに現時点で使う形状は扇形のみ。
- Mage距離帯は6/8/10m。candidateは役割距離・path距離・敵facing・LOSでcoreが評価し、同点は候補順で決定する。
- CLIは0.22m/tick・常時clear LOSの簡易adapter。Godot physicsとの物理一致は主張しない。
- HUD予兆は赤い地面扇形。order操作はJ Follow、K Wait、G Gather、B Rest、C Camp、P MoveWithPlayer、F5 Attack、F6 Retreat。

## この段階で扱わないもの

4Eの個性/熟練度、4Fの総合プレイテスト、本格report/UI（Phase 5）、敵種・spawn/respawn・ボス・狩場（Phase 6）は対象外。GUI目視は自動/headless受入と区別してロードマップへ記録する。

受入結果・試験件数・操作手順・未実施確認は[Phase 4ロードマップ](../roadmap/phase4-npc-ai.md)を参照。
