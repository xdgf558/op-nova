<p align="center"><img src="assets/nova.png" alt="Station Cat" width="104"></p>
<h1 align="center">Station Cat 0.5.11</h1>
<p align="center">An AI-native game engine for 2D and 3D games, from the first gameplay idea to a playable export.</p>
<p align="center"><a href="docs/station-05-start.md">Quick start (中文)</a> · <a href="README.md">简体中文</a> · <a href="examples/orbital-defense">Example project</a> · <a href="LICENSE">MIT</a></p>

<p align="center">
  <a href="https://github.com/xdgf558/op-nova/actions/workflows/ci.yml"><img alt="Build and test" src="https://github.com/xdgf558/op-nova/actions/workflows/ci.yml/badge.svg?branch=dev%2Fstationcat-0.5"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-29aa92"></a>
</p>

**Station Cat 0.5.11** · Try [Harbor Shift](examples/harbor-shift) for a complete 2D trading game with saves, undo and two pages of orders. Create a **Bunker Four** project in the project center or select **Project → Open Bunker Four** in the editor for a legacy copy. Press **F5** to play in your browser. Use **Map editor** for offline maps. Choose **Build** to inspect targets, export a Web ZIP and verify the output. Use `op-nova --project DIR preview` or `preview map` to write just the HTML page. See [the workbench guide](docs/station-05.md) and [content packs and saves](docs/station-04.md) in Chinese. Download links below refer to upstream builds.

![Harbor Shift with a warehouse and paginated orders](docs/screenshots/harbor-en.png)

**Describe what players do and press F5 to play.** Station Cat generates project-specific rules, controls and artwork tasks. Build a convoy escort, a first-person extraction game or a two-lane siege from the same editor. English and Simplified Chinese are available in the language menu.

You work in the visual editor. AI agents use the CLI or one of 15 MCP tools to work on the same project. Start with a game brief, let an agent break it into tasks, and choose different models for planning, art, 3D modeling and combat rules. Generate assets in parallel, edit the results and playtest a draft before applying it.

Station Cat is written in Rust. [Jian UI](https://github.com/ZSeven-W/jian) renders the editor and 3D viewport. [OP Studio](https://github.com/ZSeven-W/op-studio) supplies model editing and GLB export.

**Switch languages** using **English / 中文** in the project center or **Language / 语言** in the project menu. **System default** uses Simplified Chinese for Chinese system languages and English otherwise. The editor saves the choice locally and switches immediately. New examples and built-in AI instructions follow this setting. Existing project text and filenames stay as you wrote them.

**Studio design rules** are shared across projects in the same local settings directory. Use **Settings → General → Design rules** to add up to 32 rules of 10,000 characters each. Enter starts a paragraph. **Save & continue** enables the current rule and opens a blank entry. The studio matches enabled rules locally to each task. Choose **Always** for rules you need every time. Use **Rules** near the prompt to preview the selection. Matching and Always rules precede the task in their original order, including on fallback and custom providers. Keep secrets out. Local inspection and the separate Flow audio workflow do not send them.

**Continue an existing game** by opening its source folder and choosing **Continue**. Describe your change and select **Suggest files** to search locally by path, keyword and imports. Review the suggested editable and read-only files. **Adjust access** lets you switch roles, add or remove files. Only **Send to Codex** shares the request, selected paths and full contents. Review the changes on a separate copy before applying them. The editor rejects edits to reference files and keeps the originals under `Changes` in its settings folder.

## Get Station Cat

Choose the editor for your OS in the Station Cat distribution or build the [0.5 development branch](https://github.com/xdgf558/op-nova/tree/dev/stationcat-0.5). Open either standalone HTML demo locally. The editable sample archive contains two project folders. Open one containing `nova.json` and press F5.

<details>
<summary>Upstream OP Nova 0.2.1 downloads</summary>


| Host | Download | Start |
| --- | --- | --- |
| Apple silicon · macOS 14+ | [Mac ZIP](https://github.com/ZSeven-W/op-nova/releases/download/v0.2.1/OP-Nova-v0.2.1-macOS-arm64.zip) | Move OP Nova.app to Applications. The build is ad-hoc signed and has not been notarized. |
| Windows 10/11 x64 | [Windows ZIP](https://github.com/ZSeven-W/op-nova/releases/download/v0.2.1/OP-Nova-v0.2.1-Windows-x64.zip) | Extract the entire archive and launch OP Nova.exe. It is unsigned. |
| Linux x86-64 | [Linux tar.gz](https://github.com/ZSeven-W/op-nova/releases/download/v0.2.1/OP-Nova-v0.2.1-Linux-x64.tar.gz) | Extract and run ./op-nova from the op-nova directory on a graphical desktop. |

[Source for this build](https://github.com/ZSeven-W/op-nova/releases/download/v0.2.1/OP-Nova-v0.2.1-source.tar.gz) · [SHA-256 checksums](https://github.com/ZSeven-W/op-nova/releases/download/v0.2.1/SHA256SUMS)

Linux builds target Ubuntu 24.04. Install a graphics driver, CJK fonts, zenity, xdg-utils and either wl-clipboard or xclip.

</details>

## Play Star Surge

Create a **Star Surge** project and press **F5**. Move with WASD, the arrow keys or a mouse drag. Weapons auto-target. Press Space to dash, collect crystals and choose upgrades with 1–3. F8 plays a live automated run. Move to take control. Use P to pause, R to restart and Esc to return to the editor.

![Star Surge](docs/screenshots/survival-en.png)

Press Tab to adjust speed, enemy density and boss timing. Save these in survival.json or package a standalone game for your current desktop platform. The cross-platform export table below applies to the turn-based editor and gallery.

## Play and record Orbital Defense

Create an **Orbital Defense** project in 2D or 3D and open the battle editor. Press **F8** to replay a winning sequence against three different ships. Press **1**, **2** or **3** to take over. **Tab** toggles immersive play and **Esc** returns to editing. No AI account is required.

![Orbital Defense in the battle editor](docs/screenshots/battle-en.png)

To create a 1080p, 30 fps walkthrough from the editor renderer, run `python3 scripts/record-demo.py --binary /path/to/op-nova --output demo.mp4` with FFmpeg installed. It records Star Surge by default. Add `--demo orbital` for Orbital Defense.

To reproduce Orbital Defense from a source checkout, run these commands on macOS with Git, Xcode and stable Rust installed.

```sh
git clone --branch dev/stationcat-0.5 https://github.com/xdgf558/op-nova.git
cd op-nova
scripts/bundle.sh
nova="$PWD/out/stationcat-0.5.11/Station Cat.app/Contents/MacOS/Station Cat"
projects="$(mktemp -d)"
"$nova" --project "$projects" demo 3D
project="$projects/轨道防线"
"$nova" --project "$project" battle '{"op":"simulate","actions":[1,2,1,1,3,1,1,3,2,2,3]}'
"$nova" --project "$project" gui
```

The CLI demo keeps its original Chinese project name for script compatibility. Open the example from the English editor for the [English brief and task list](examples/orbital-defense/plan.en.json).

Compare the [game brief](examples/orbital-defense/game.md), [battle rules](examples/orbital-defense/battle.json) and [winning sequence](examples/orbital-defense/solution.json). The sample ends in victory on turn 11 with 33 HP. Try lowering the turn limit from 18 to 10 and run the solver again. Can you still defend the station?

The build script fetches the required source modules at pinned public Git commits. If you already have both Git repositories, set `OP_REPO` and `JIAN_REPO` to use them. Run `scripts/prepare.sh` before invoking Cargo directly.

### Performance profiling

Use the [`$nova-performance` skill](.agents/skills/nova-performance/SKILL.md) to investigate frame pacing, memory and recording overhead. Match camera paths and quality settings, then measure drawing, readback and encoding separately. The [comparison script](.agents/skills/nova-performance/scripts/compare.py) checks frame order and summarizes repeated runs.

`scripts/prepare.sh` pins [OP Studio](https://github.com/ZSeven-W/op-studio) and reads the exact [Jian UI](https://github.com/ZSeven-W/jian) revision from its `vendor/jian` submodule. Animation previews, shadows, and capture use the upstream implementations. Dependency updates replace `.deps/op`. Make source changes in the upstream repositories.

### Visual references and 3D

Paste an image or a copied video file into the brief with **Cmd+V** or **Ctrl+V**, or drop files on the editor. Add up to four references. The per-file limits are 64 MiB for images and 1 GiB for movies. A visual planner receives re-encoded images and up to four ordered stills per video. Original movies, audio and the reference directory stay out of game packages. macOS uses AVFoundation when possible. Other desktop platforms and unsupported movie formats need FFmpeg and ffprobe.

Leave the dimension on **Auto** to infer 2D or a depth-tested 3D scene. Portrait and landscape layouts are supported. Camera, lighting, fog, geometry and imported meshes share a Jian viewport. Mechanics that are invisible in a screenshot are inferred.

### Character motion

The [built-in character rig](docs/movement.md) uses individual foot contacts, knee bends, independent aiming and recoil. Use `g.actor` with a stable ID and pass the ground speed for scrolling tracks.

### Upgrading from OP Nova or OP Forge

Open **Station Cat.app** on macOS, **Station Cat.exe** on Windows or **Station Cat** on Linux. The new packages start with `Station-Cat-v0.5.11-`. Keep the old version in its own folder. The editor looks up Design Lab, Projects and preferences independently. It uses the first existing folder under `Station Cat`, `OP Nova` or `OP Forge`, in that order. New installations use `Station Cat`. Original folders stay in place. You can still open a custom folder or set `--project`. Use **Upgrade copy** for a 0.4 project.

The Mac bundle keeps `op-nova` and `op-forge` command aliases in `Contents/MacOS`. If an external client uses an absolute path to the old app, copy the new command from **Developer tools**. `OP_NOVA_HOME` and `FORGE_HOME` still work.

## Workflow

![Design Lab](docs/screenshots/start-en.png)

Use the arrows to browse six ideas. Choose **Use idea** to start a brief or **Append idea** to add to an existing draft. The project menu includes language settings, Star Surge and developer tools.

- Describe the gameplay and click **Generate game**. Nova creates a draft and art plan in `plan.json`. In workbench projects, review and accept changes under **Proposals** to replace the playable game in `game.json`. New projects use a QuickJS runtime with engine drawing and input functions. Only play projects you trust.
- Click **▷ F5**, press **F5**, or run `op-nova --project DIR play`. Press **P** to pause or **Esc** to return.
- **Generate art** shows the proposed work and providers before requests are sent. The queue supports up to five parallel jobs, including multiple jobs on one provider. Provider usage may incur charges.
- Scripted games support standalone builds on the current desktop OS. Apply a battle script before using the cross-platform battle exporter.
- Open the settings gear to see the current version, switch language or manage tools. **Release notes** lists the three most recent versions offline. Station Cat 0.5 updates are manual. Install each version in a separate folder and keep the previous package. The editor leaves older update preferences and error logs untouched.
- Import PNG, JPEG, WebP, an editable OP 3D layer, GLB or self-contained glTF 2.0. Imported models use a static pose. The native builds approximate textures with vertex colors.
- Choose [2D sprites](docs/screenshots/sprites.png) or [3D models](docs/screenshots/model-en.png). Adjust three skills, one to five waves, attack patterns and the turn limit. Review the draft and apply it to `battle.json`.
- Run `review` to replay a solution and capture frames at two sizes. The legacy exporter supports applied turn-based battles and asset galleries.
- Export native macOS and iOS simulator apps, an unsigned iOS device IPA or a debug-signed Android APK. Apple targets require Xcode and their SDKs. Android requires SDK 36, Build Tools 36.1.0 and a JDK such as Android Studio's JBR.

## Turn-based game and gallery exports

<p align="center">
  <img src="docs/screenshots/build-en.png" width="69%" alt="The export menu">
  <img src="docs/screenshots/web-mobile.png" width="20%" alt="The 2D mobile browser layout">
</p>

| CLI target | Output |
| --- | --- |
| `macos` | Apple silicon .app |
| `android` | Debug-signed APK |
| `ios-sim` | Apple silicon simulator .app |
| `ios` | Unsigned device IPA |
| `windows` | Standalone x64 EXE |
| `linux` | Linux.zip with a native x86-64 GTK 3 player |
| `web` | Static offline folder and ZIP |
| `wechat` | Mini Program source project and ZIP |

```sh
"$nova" --project "$project" package '{"target":"windows"}'
"$nova" --project "$project" package '{"target":"web"}'
"$nova" --project "$project" package '{"target":"wechat"}'
```


Applied turn-based battles and galleries support Windows, Linux, Android, Web and WeChat Mini Programs when the host has the required tools. Script projects support Web and the current desktop host. Story, board and survival prototypes target the current host. Apple targets require a Mac with Xcode. For Android, install SDK 36, Build Tools 36.1.0 and JDK 17 or newer. Set ANDROID_HOME and OP_NOVA_JAVA_HOME for nonstandard installations.

Open the extracted Web build’s index.html directly. Import the WeChat project into WeChat DevTools with your own AppID. Mini Program verification is offline only.

[Export and release workflow](docs/exports.md) · [GitHub Actions](https://github.com/xdgf558/op-nova/actions)

## Local tools and privacy

Generate game defaults to Codex, with Antigravity as the first fallback for text-only briefs. Your explicit planning preferences take precedence. Press **Cmd + comma** on macOS or **Ctrl + comma** on Windows and Linux for routing settings. You can set ordered model preferences for planning, prompt editing, image generation, modeling and battle scripting. The editor discovers local CLIs and supports opt-in ACP clients and custom CLI/MCP adapters. External tools, accounts and credentials are not included.

**Audio → Flow Music / Flow SFX** opens a dedicated Chrome window. Station Cat attempts a single submission and downloads one unambiguous match. Sign in, select a video or choose and download a result in that tab when needed. A valid audio download goes into the current project's `audio/` folder. Google credits may apply. Requires Chrome, Node.js 20+ and `playwright-core@1.66.1` installed in the [Flow settings folder](docs/scheduling.md#google-flow-配乐与音效).

Select **Blender + Codex** for 3D modeling to send the brief and optional reference to Codex. The built-in script uses local Blender to create editable parts and import a static GLB. Keep the source file under **Tool settings → Open generation logs → [run] → Blender → model.blend** when backing up the project. Tested with Blender 4.5 LTS. Set `STATION_CAT_BLENDER` to the absolute executable path for a custom install.

Automatic fallback may send a brief and reference assets to other enabled services and use their quotas. Disable unwanted services or limit each task to an explicit list before working on a sensitive project. Run the CLI with `--help` for all 15 MCP tools. Use `--project DIR mcp` for a stdio server with project write access.

## Continuous integration and delivery

For a local distribution on Apple silicon, run `python3 scripts/package-stationcat.py out/StationCat` in a clean Git checkout with the two native player templates in `out/players`. Choose a new destination. The script builds from HEAD, checks the extracted app, exports both examples and writes checksums. No upload is performed.

[CI](.github/workflows/ci.yml) builds on GitHub-hosted Apple silicon Macs, Windows and Linux. The [release workflow](.github/workflows/release.yml) verifies all three builds and test results for the same revision. It publishes only the three editors, matching source archive and checksums. For a repackaged version, GitHub’s automatic source links still point at the original tag.

## Tests

Run `scripts/prepare.sh` before building with Cargo. On Ubuntu, install pkg-config and libasound2-dev as well.

```sh
cargo build --release --locked
cargo test --release --locked
cargo clippy --locked --all-targets -- -D warnings
nova="${CARGO_TARGET_DIR:-target}/release/op-nova"
python3 scripts/integration.py "$nova"
python3 scripts/check-dispatch.py "$nova"
python3 scripts/check-workbench.py "$nova"
bash scripts/check-station.sh --unit
```

Licensed under [MIT](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.txt) and [asset prompts](docs/prompts.md).
