# Phase 8J 改善版Windows試遊パッケージ

## 状態と対象

- 8I-Cの統合済みmain SHA `dc63b19a3dab8e874c88f94582176eaac3bc7810`から`codex/phase8j-mvp-playtest-package`を作成した。8Jの実装・試遊候補作成だけを扱い、main統合はレビュー後とする。
- 配布前に見つかった8I-B mesh verifierの向き判定誤りと、実際のcull mode漏れを修正する。地形/障害物のmesh寸法、配置、collider、Navigation、ゲーム規則は変更しない。
- 改善候補はWindows x64のローカル試遊用で、正式releaseではない。GitHub release/tag、Phase 9/10は対象外。8C/D候補とユーザーsave/settingsは上書きしない。
- 参考情報はGodot公式の[ArrayMesh](https://docs.godotengine.org/en/stable/classes/class_arraymesh.html)、[SurfaceTool](https://docs.godotengine.org/en/stable/classes/class_surfacetool.html)、[BaseMaterial3D](https://docs.godotengine.org/en/stable/classes/class_basematerial3d.html)。Godotのtriangle front faceはclockwise、標準surface materialはback-face cullingを使う。

## 確定修正

- 旧8I-B verifierは`(b-a).cross(c-a)`をGodotのclockwise front-face normalとして扱っていた。この右手系のcross順はGodot規約の幾何normalと逆向きなので、誤った順序のmeshでも合格し得た。
- 実main sceneで修正前のmaterial modeを読むと`ground=2, rock=0, stonework=2, grass=2`だった。groundとstoneworkはgrassと同じ`_material(Color.WHITE, true)`のcache entryを使い、grass生成時にその共有materialを`CULL_DISABLED`へ変更していた。石積みはさらにvertex順反転後も`generate_normals(true)`を残していた。
- ground triangleをclockwise front faceへ並べ替え、+Yの格納normalを維持する。rock/stoneworkは各triangleの末尾2頂点を交換し、`generate_normals(false)`で幾何面に沿うnormalを作る。
- material cache keyへ`cull_mode`を含め、作成時に明示設定する。ground/rock/stoneworkは`CULL_BACK`、意図して両面表示する草bladeだけ`CULL_DISABLED`とする。
- verifierはGodot規約の幾何normal `(c-a).cross(b-a)`から外向きとstored normalを照合し、実sceneの各material cull modeも検査する。既存静的layout/collider/Nav設定は同verifierで比較する。

## 試遊候補の確定範囲

- Godot 4.7.2 Standard、Windows x86_64 Release、Visual Studio 2022 x64 Developer環境のRust Release GDExtensionを使う。export templateとGDExtension/EXEの依存DLLを確認する。
- exe、隣接するPCK/GDExtension/VCRUNTIME140、更新した日本語`HOW_TO_PLAY.txt`、manifest/checksumと既存license noticesをまとめ、既存8C/D出力とは別の新規directory/ZIPを作る。
- save schema v1と既存save読込互換を維持する。settings.cfgは既存独立設定を使う。ユーザーdataはpackageへ含めない。
- 展開ZIPからAPPDATAを隔離してheadless起動し、配布物のmain scene/extension/resource loadを確認する。人手操作やGUIによるsave/load確認をheadlessで代用しない。

## 自動受入と結果

packageは実装・export source commit `530f006a97011a9b0c4cc058861a972132c38110`から作成し、設計/受入文書はexport後のcommitで追記した。

| 検証 | 結果 |
| --- | --- |
| `& .\scripts\verify-phase8ib.ps1` | PASS。修正前の実scene cull mode `2/0/2/2`で失敗を再現。修正後は`ground=0, rock=0, stonework=0, grass=2`。clockwise outward mesh normals、ground格納normal、rock/stonework各triangle normal、18 static body/Nav source、位置/寸法/layer/mask、装飾・zone・lightingもPASS。environment counts: grass 373、pebbles 174、visual nodes 115、unique meshes 16、materials 29、MultiMesh 2。 |
| Phase 8I-A/B/C、8G/H、HUD/pause/save/field/roster/boss/camp/progression/balance/Godot verifier | 15本すべてPASS。main scene、selection/LOS/Nav、HUD/input、pause/save復旧、roster/camp/boss/progressionとGDExtensionを確認。 |
| `cargo fmt --all -- --check`; `cargo test --workspace -- --quiet` | PASS。26 test targets、260 passed、0 failed。 |
| 既存CLI regression | PASS。11 mode: `--internal`, `--combat`, `--combat --internal`, `--combat-report`, `--autonomous-combat`, `--field-scenario`, `--hunting-scenario`, `--boss-scenario`, `--progression-scenario`, `--save-scenario`, `--balance-scenario`。 |
| `& .\scripts\build-godot.ps1`; `& .\scripts\verify-godot.ps1` | PASS。Visual Studio 2022 Community `VsDevCmd.bat -arch=x64 -host_arch=x64`からRelease GDExtensionをbuild/copyし、Godot 4.7.2でload/API projectionを確認。 |
| `& .\scripts\export-windows.ps1` | PASS。Windows Desktop release EXE/PCKをGodot 4.7.2 Standardからexport。x64 release templateを確認済み。PE import確認ではGDExtensionの追加配布依存はVCRUNTIME140.dllのみ。 |
| ZIP展開後の`HealerDuty.exe --headless --quit-after 120` | PASS、exit 0。隔離APPDATAで起動し、GDExtension initializationとmain scene起動を確認。展開後48 files、checksum 47 entriesすべて一致。isolated save/settings fileは作成されなかった。package版save/loadは未検証。 |
| `& .\scripts\verify-boss.ps1` | PASS。headless Victory/582 ticks。manual physics callback p99 53.343ms/max 126.569ms、sampled tick p99 70.090ms/max 126.569ms、`visual_nodes=0`。単一headless runであり、描画FPSや原因の比較には使わない。 |
| `git diff --check` | PASS。 |

## 試遊候補の実体

- directory: `D:\HealerDuty-MVP-8J-2026-12-06`、48 files、117,415,165 bytes。
- ZIP: `D:\HealerDuty-MVP-8J-2026-12-06.zip`、41,855,824 bytes、SHA-256 `D3B6CF514ACC151D34493602DFB3AAD3C6A522143C60F7AC4B78F4D8720B9DE7`。
- EXE: 109,127,680 bytes、SHA-256 `4A9EADED8955EF789AB02651ED9D2DDE80328FBB342BD2A6DB4DB33E86305668`。
- PCK: 315,596 bytes、SHA-256 `C9A4978E42E40D0422343517C36AC59D10874BC139F01A1ADE3B90B6D53144B7`。
- GDExtension: 7,551,488 bytes、SHA-256 `6B1C4A1A9368680B80A3BD70F89CF2D430986899CD227F3F6124A529A3BAE469`。
- `BUILD_INFO.txt`と`MANIFEST.txt`はexport source commitを記録し、`SHA256SUMS.txt`は全payloadとmanifestをhashする。ZIP hashはこの文書へ記録する。
- 既存`D:\HealerDuty-MVP-8CD-2026-12-05`とそのZIPは変更していない。packageのGitHub公開もしていない。

## 手動確認

Windows GUI、OS mouse、通常rendererの画面capture、実描画FPS、実聴、package GUI save/load/restartは`NOT_RUN`。repository内に既存の通常viewport capture手段が見つからず、人工生成/headless画像は実画面の代替にしていない。操作案内と試遊checklistはpackageの`HOW_TO_PLAY.txt`およびREADMEに記録した。
