# Phase 4E/F NPC個性・熟練度統合 実装計画と実績

## 目的

現在のcheckoutで、actor別の決定的なNPC個性profileを追加し、Phase 4全体の自動受入を完了する。設計契約は[4E/F設計契約](../../design/phase4ef-npc-personality-integration.md)。

## 構成と制約

- profile値は`ContentPack`が検証・保持し、`NpcAssignment`からactor別に参照する。戦闘判断と状態の正本は`healer-duty-core`とする。
- Godot adapterは到達可能性とLOS候補を渡し、候補なし・未提供・CLI簡易fallbackを区別する。危険形状判定は既存core経路を共有する。
- Windows nativeで作業し、追加worktreeやサブエージェントを使わない。
- 4C/D互換defaultを保つ。Phase 5 UI、Phase 6敵種・world roster、Phase 7成長・装備・永続ID、Phase 9 NPC社会は追加しない。
- HP/MPや戦闘規則を変更せず、通常HUDへprofile数値・utility・内部threatを出さない。

## 実施項目

### 1. 型付きprofileとcontent検証

- [x] 7軸0〜100のprofile、重複/範囲/未知参照検証、明示defaultとrole別profile参照を実装。
- [x] `NpcAssignment`にactor別overrideを追加し、roster/session設定時の未知IDを拒否。
- [x] content検証、legacy default、同role差、profile割当をテスト。

### 2. 決定的な個性判断と危険予兆

- [x] mastery、reaction speed、aggression、caution、coordination、resource management、threat managementを行動選択へ反映。
- [x] 初回予兆観測tick・遅延・退避状態をactor別に保持し、通常urgent処理で遅延を飛び越さない。
- [x] 味方予兆を無視し、hostile対象とLOSに基づき危険を判定。AoE、AI、候補安全判定で同じ形状関数を共有。
- [x] 位置候補の空・未提供を区別し、KOの休憩HP/MPと端数を破棄。
- [x] 熟練候補選択、各軸比較、反応再現性、危険予兆、Restをcore testsで確認。

### 3. Phase 4全体のCLI比較と自動受入

- [x] 既存`--autonomous-combat`の無支援敗北、支援勝利、threat移動、AoE、party order/rest結果を維持。
- [x] 同条件profile比較と再現性を通常Simulation session/tick/request経路で実装。
- [x] workspace既存testsで通常回復、防護/強化、Cleanse、蘇生、MP拒否/回復、Retreat、reset/rebattleを確認。
- [x] README、AGENTS、roadmap、設計契約にprofile値・操作・結果・将来課題を記録。

### 4. Godot adapterとmain scene自動受入

- [x] demo Tank/Melee/Mageへ異なるprofileを割り当て、HUDへ数値を出さずprofile IDだけを検査。
- [x] Godot実adapterで明示的な空候補queryを渡し、候補未提供をclear/reachable扱いしない。
- [x] 有限physics frameでprofile反応差、回避・被弾、移動/LOS、order、KO/revive、Retreat/report、reset/rebattle、Restを確認。
- [x] Windows GUI目視は`NOT_RUN`と記録し、自動検証と区別。

### 5. 最終確認と配布

- [x] `cargo fmt --all -- --check`、workspace check/clippy/test、CLI全mode、Godot build/verify/field/main scene/export/smoke、`git diff --check`を実行。
- [x] 変更範囲とprofile情報境界をレビューし、Phase 4 closeoutを更新。
- [x] feature branchを通常pushし、remote SHA一致と`main...feature` ahead 1 / behind 0を確認。4EFはmainへmergeしていない。

## 受入実績

- Rust: `fmt` 1.13秒、workspace check 1.67秒、全target clippy 2.76秒、workspace test 163件（core 158、CLI 5、GDExtension 0、doc tests 0）3.56秒、全てPASS。
- CLI全mode: exit 0。無支援Defeat 537tick/26.9秒、healer支援Victory 461tick/23.1秒、threat handoff後445tickでTank再確保。
- profile比較: careful noviceはfront/focused veteranはback、fast reactionはtick4で回避しHP110/slowは回避せずHP86、aggressiveはstrike/neutralはguard、caution高はguard、resource saverはmeditation、協調低は近い敵、明示Attackはfocus、threat awareはtaunt+fade。
- Godot: extension/field検査PASS。main sceneでprofile別反応遅延、回避NPCのAoE回避と露出actor被弾、KO/revive、retreat/reset/rebattle、order/restを確認。Windows exportは109,127,680 bytes、exported smoke exit 0。
- GUI目視は`NOT_RUN`。Phase6の複数敵移行で未参加敵assignmentが失われ得る課題をroadmapに記録し、world rosterは今回追加していない。
