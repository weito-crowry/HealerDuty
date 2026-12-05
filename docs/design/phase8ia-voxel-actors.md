# Phase 8I-A ボクセル風キャラクター・モンスターモデル

## 状態と境界

- この文書はレビュー済み8I分割の8I-Aだけを扱う。8H統合後の`5721d9086e895078ec844114d4cab9b4703a5671`から`codex/phase8ia-voxel-actors`で作業する。
- 今回の確定範囲はキャラクター/森林モンスターの表示モデル、既存visual adapterの置換、重要なcombat feedbackの一時previewである。森林地形・環境・照明は8I-B、歩行/魔法/音は8I-Cで扱う。
- `CharacterBody3D`、CollisionShape、physics layer/mask、NavigationAgent、EntityId、role/appearance key、world position、selection ring、raycast、save/load staging、rosterのcore経路を変えない。モデル形状からcollisionや戦闘規則を推定しない。
- save schema v1、core/perception境界、8F/8G/8H操作を維持する。Phase 9/10、map配置、性能最適化、配布は対象外。

## 確定した表示構造

- `ProfessionBody`は`Node3D`のyaw用visual rootとする。配下に`ModelPose`、その下に身体部位、`HeadAnchor`、`WeaponAnchor`、`OffhandAnchor`を置く。role/status labelはbody側の既存表示部品として保つ。
- Actor生成・再生成は共通の`ActorVisualFactory`を通す。幾何はGodot内蔵Box/Cylinder/Sphere等の低ポリprimitiveで構成し、palette materialはActor内だけで共有する。外部の有料素材、Blender、imported model fileを必要としない。
- roleごとの識別色と装備形状: healerは白/青/金のローブと杖、tankは鋼色鎧/兜と青/金盾、meleeは茶髪/軽鎧/赤いスカーフと剣、mageは紫帽子/ローブと青い杖。明示training fixtureも通常fieldと混同しない赤系dummyを使う。
- `appearance_key`ごとの敵造形: 緑色の段付きcube/slimeと黒目、四足/耳/鼻/尾の森林狼、8本脚/毒色の蜘蛛、ローブと杖の術師、大型石/樹皮/苔のguardianを作る。未知keyには汎用fallbackを使う。
- 現在の仮寸法は4職/一般敵の既存collision範囲を基準にし、足を概ね地面y=0へ合わせる。head anchorは頭の真上に置き、武器やselection ringを基準にしない。weapon/shieldはanchor配下の表示だけで、equipment stat/instanceと結び付けない。
- モデル差し替えを可能にする部品名とanchorを維持する。初期造形・色・各部位サイズは文章参考画像に基づく暫定値であり、配布素材や最終art directionとは扱わない。

## Visual adapter

- KOは`ModelPose`全体を倒し、Actor所有paletteを暗くする。復帰時は保存したposition/rotation/scaleと各material base colorを戻す。武器・盾も同じposeに含め、他Actorへ色変化を伝えない。
- flashはActorごとのtintと残り時間で管理する。経過時間はgameplay deltaで進みpause中は止まる。wall clock timestampは使わない。
- `ProfessionBody`のyawのみを実velocityの水平方向へ向け、停止時は最後の方向を保つ。Actorのphysics transform、Nav、LOS、core facingは変えない。
- Name/KO labelと8G head overlayは明示`HeadAnchor`を使う。KO時もanchorがposeと一緒に移動し、labelを頭上へ再配置する。既存selection ring、telegraph、floating feedback、world ray pickはそのまま使う。

## 重要combat feedback preview

- 8Hの`consume_combat_feedback`単一消費とcombat logの正本を維持しつつ、playerのrequest reject/cast開始・完了・中断、公開boss phaseを既存projected formatterで短時間preview表示する。
- previewは操作tabで内容を見失わないための一時表示であり、message historyへ複製しない。許可されないraw event/HP/threshold/AI情報を追加しない。表示時間はgameplay deltaで進みpause中は保持する。
- 感知tier低下、field load/new game、training reset、camp救援後は古いpreviewを消す。combat log clearやmessage clearの既存契約は変えない。

## 自動受入と手動確認

- `verify-phase8ia.ps1`は実main sceneから4職、通常敵key、guardian、未知key fallback、明示training fixtureのモデル部位・anchor・palette・地面位置を確認する。既存collision/Nav寸法と選択/raycastは既存verifierでも維持する。
- Actor単位material flash、pause中のflash/yaw停止、移動方向へのvisual yaw、KO/復帰pose・色・label、feedback preview対象・履歴非重複・期限切れを検証する。
- `verify-field-roster.ps1`、`verify-save.ps1`、`verify-camp-recovery.ps1`では通常respawn、staged load/new game、救援復帰後にもvisual rootとanchorが揃うことを確かめる。
- 文章参考画像のみで自動生成したprimitiveはheadless検査だけでは見栄えを証明しない。Windows GUI目視、OS mouse、実描画FPS、実際の画面captureを行っていない場合は`NOT_RUN`とする。

## 素材出所と将来

- 出所: Godot 4.7.2の組込みprimitive meshと、`actor_visual_factory.gd`内の自作配置・色定義。外部画像/モデル/texture/音声は使わない。
- 数値寸法・palette・造形密度は8I-Aの仮設計。8I-Bは環境、8I-Cは歩行・魔法・必要最小音を別契約で扱う。最終アニメーション/素材差し替え/GUI上の見え方は後続受入まで未確定。
