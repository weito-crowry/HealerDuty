# Phase 7C/D スキル習得・所持品契約

## Global Constraints

- Work only in the current checkout and Windows native flow; no worktree or sub-agent.
- Do not add unplanned approval stages or extra performance optimization.
- Preserve Phase 7A/B state and its 5run measurement history; save/load and named later phases remain out of scope.
- Keep ordinary battle rules in `healer-duty-core`; Godot only projects public state and submits typed requests.

## Review Focus

- An unlearned skill must be refused by the core field request path, including direct API use.
- A perception tier lost by unequipping must disappear from the next projection and retained observation cache.
- Item consumption, equipment movement, reward receipt, and shop transactions must not leave partial state on rejection.
- A shop request outside the safe-camp radius or during combat must be refused by core regardless of UI state.
- Explicit training access must not leak into field rewards or reset field progression.

## 目的と範囲

Phase 7A/Bのcore所有CharacterProgressionを拡張し、通常戦闘で使える技能、正式感知、消耗品、装備、固定camp shopを追加する。通常skill request、報酬、戦闘計算、投影は既存core経路を使う。Godotは内容と許可済み自己状態を表示し、typed requestの結果を示す。

確定範囲はhealer player tree、味方NPCの既存role loadoutの初期習得、5感知軸、stack item、装備instance、HP/MP薬、装備補正、中央安全campの固定売買である。skill rank、転職、NPC自律配分、NPC item操作、商人AI、動的経済、save/load、永続character ID、7F統合調整、Phase 8実機性能評価、Phase 9 NPC社会/自律育成、Phase 10動的市場/製作/精錬は後続。

## 採用方式

技能・感知・stack・装備instance・walletを`CharacterProgression`に置き、`ContentPack`に型付き定義を置く。通常のCombatRequest検証で習得済み技能を判定し、装備による能力・感知補正も同じ正本から計算する。独立したinventory/shop状態をGodotや別serviceへ作る方式は採らない。複数正本による報酬・使用・装備の部分適用を避け、7Eで保存するstateを明確にするため。

## 7C 契約と仮値

- healer treeは回復、防護、強化、浄化・救命、感知、自己管理の6系統。JSON nodeはID、grant(skillまたはsense axis/tier)、cost、必要Job level、prerequisite、表示名/説明、初期習得を持つ。
- 初期習得は`basic_heal`、`quick_heal`、`magic_bolt`、`cleanse`、`meditation`。残り9つのplayer技能は各1 pointで習得し、`barrier`/`protection`はJob Lv.2、`resurrection`はLv.3までに選べる。その他の必要Lvと接続はcontentの仮値として記録する。14個は`basic_heal, quick_heal, greater_heal, magic_bolt, regen, barrier, blessing, protection, poison, cleanse, meditation, taunt, fade, resurrection`。
- HP/MP/status/threat/telegraphの各Basic/Preciseに独立nodeを置く。Preciseは同軸Basicを前提とし、各nodeは1 point。BasicはJob Lv.2、PreciseはLv.3から習得可能。
- Job capを10から20へ延ばし、1 levelあたり1 skill pointを維持する。既存Level 1〜10のXP閾値は変更せず、11〜20に`925, 1105, 1305, 1525, 1765, 2025, 2305, 2605, 2925, 3265`を追加する。capで19 pointとなり、starter以外9技能と10感知nodeをすべて取れる。途中の専門化を残し、後戻りできない重要技能欠落を避ける。
- 初期node以外の習得は非戦闘中のみ。未知node、重複、point不足、Job level不足、前提不足は拒否し、成功時にnode/skill/tier/pointを一括更新する。player向け14技能だけがtreeに登録可能。NPC party memberは既存role loadoutを初期習得としてcoreに記録し、自律配分しない。敵skillはplayer treeへ登録しない。
- 通常fieldは習得がskill使用権限となる。通常CombatRequestのcore検証で拒否し、range/LOS/MP/cast/CDなど既存規則を保つ。明示practice fixtureだけ全skillと自由tier設定を使える。trainingは報酬なし、通常fieldの成長をresetしない。
- PerceptionSettingsは学習tierと装備補助tierの最大値を投影し、HPは`SenseLevel`と対応づける。practiceの自由tierはpractice fixture内に閉じる。装備解除・習得・tier変更後は次のprojectionから反映し、権限が下がった場合は過去の観測値を残さない。過去eventは遡及更新しない。

## 7D 契約と仮値

- `CharacterProgression`の既存wallet/stackを正本に保つ。item kindはmaterial/consumable/equipment。stackableと非stack equipment instanceを分け、instance IDはsimulation内で決定的に採番する。装備中instanceはbag表示・売却対象から除き、同一instanceを二重所持しない。
- consumableは自己HP/MP回復。生存、所持、回復余地、item cooldownをcoreで検証し、効果0では消費しない。HP/MPを上限でclampし、KOを蘇生しない。戦闘中は個別40 tick cooldownと既存20 tick GCDを共有する。回復は通常heal/report/feedback経路を通すが自己使用だけで支援報酬資格を作らない。
- equipment slotはweapon/armor/accessory。装備/解除は非戦闘時に行い、slot、所持、class制限をcoreで確認する。基礎statと装備補正を別保持し、HP/MP最大値変更はcurrent absolute値を保ち上限だけclampする。KOを起こさず、装備感知tierは学習tierを上書きしない。
- 固定shopは`SafeCampMarker`の中心`(0,0,0)`、利用半径6m、非戦闘時・生存actor限定。価格はcontent仮値、在庫無限。薬/最低限装備を購入でき、素材を売れる。未知item、数量0、所持なし、wallet不足/上限、stack上限、overflow、装備中売却、距離/戦闘中は原子的に拒否する。
- 仮価格: 小回復薬/小魔力薬は各購入6・売却2、森の繊維は売却1、守護者の核は売却5。治癒杖は20、布の防具は15、感知の護符は18で購入可能。杖+2 MND、防具+1 VIT、護符はHP Basic補助とする。開始時は装備なし。

## Godot・受入

- 既存scroll可能な育成dockへ習得node/接続・不足理由・point・tier、inventory/equipment/use、wallet/shopを投影し、3 viewportでfield視認性を保つ。14 hotbar slotは維持し、未習得はlocked/説明を表示する。習得後すぐ使用可能。F/練習panelによる自由tier変更はexplicit practiceでのみ有効。
- 7E用正本は`CharacterProgression`のlevel/XP/points/base stats/learned nodes/skills/wallet/stacks/equipment instances/equipped slots、ならびに決定的instance採番状態とする。shop定義はcontentに留める。
- core testはcontent検証、循環/前提/point/class/未習得request、NPC loadout/practice分離、5軸tierと装備合成/解除/hidden表示、報酬後習得、instance一意性・原子性・stack cap・薬効果/KO/CD・装備効果/clamp・売買境界/距離/戦闘/再現性を確認する。
- CLIは実通常戦闘の報酬から習得・装備/薬を使い次戦へ進み、shopと勝利reportを確認するscenarioを追加する。診断XP/HP直書きは境界testのみ。
- Godot実main scene有限frame verifierはfieldでのlocked拒否→実報酬→習得→通常使用、5軸tier、装備補助/解除/hidden clear、薬、shop、報酬/report、field/boss/huntingと既存input/layoutを確認する。practice verifierは別構成を使う。GUI目視/OS mouseは自動検証と分ける。
- workspace既存233 test、CLI既存10 mode、Godot既存verifier群、`cargo fmt/check/clippy/test`、release extension、Godot verifier/export/smokeを再確認する。今回は候補削減後の追加性能最適化を行わない。headless時間をGUI FPSとしない。

## 実装順

- [x] 1. 型付きtree/item/shop validationと不正content test。
- [x] 2. 習得・skill authority・practice限定tier・NPC初期loadout・装備tier合成。
- [x] 3. 薬/equipment instance/equip/shopのcore atomic requestと境界test。
- [x] 4. GDExtension投影/request、Godot scroll dock・locked hotbar、README操作記録。
- [x] 5. 通常報酬CLI scenario、Godot実main scene verifier、roadmap受入記録、全回帰。
