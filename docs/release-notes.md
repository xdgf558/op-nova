## Station Cat 0.5.5

工作台「音频」和设计实验室「素材库 → ＋」增加 Google Flow 配乐、音效入口。工作室会尽量自动提交和下载。登录、选择视频或确认版本请在任务窗口完成。单个音频文件通过解码和容量检查后自动导入项目，保留已有素材。详见[网页组件和使用说明](scheduling.md#google-flow-配乐与音效)。

Start a Google Flow job from **Audio** in the workbench or **Assets → +** in the Design Lab. Use the dedicated Chrome tab for sign-in, video input and version selection as needed. Station Cat validates and imports one downloaded audio file into the project without replacing existing assets.

---

## Station Cat 0.5.4

在「模型调度 → 分配规则 → 3D 建模」可以指定 **Blender + Codex**。Codex 根据描述和所选参考生成部件参数，本机 Blender 保存可编辑的 `.blend`，工作室将静态 `.glb` 导入项目。单次生成和制作队列都支持这项设置。详见[本机 Blender 建模](scheduling.md#本机-blender-建模)。

Choose **Blender + Codex** under Model routing → Routing rules → 3D modeling. Codex interprets the brief and optional reference. Local Blender saves an editable `.blend` and the editor imports a static `.glb` for both individual requests and queued tasks.

---

## Station Cat 0.5.3

修复旧版 Codex CLI 无法读取新版推理强度配置时，工作室未能更新登录状态的问题。首页「AI 生成游戏」默认首选 Codex，纯文字任务的第一备用为 Antigravity。保留手动选择、停用和重试设置。

Generate game now tries Codex first, followed by Antigravity for text-only requests. A compatibility retry lets older Codex CLIs check sign-in with newer reasoning settings. It leaves the Codex config and your routing preferences intact.

---

## Station Cat 0.5.2

macOS、Windows 和 Linux 的应用与安装包统一命名为 Station Cat。新版本会分别查找原来的工程目录、设计实验室和设置。0.5 工程沿用原身份和存档，0.4 工程仍可使用「升级副本」。默认项目位置、命令别名和安装方法见[开始使用](station-05-start.md)。

The app and desktop packages now use the Station Cat name. Existing projects, settings and recent files stay in place. Open 0.5 projects directly or use **Upgrade copy** for 0.4. Update absolute paths in external clients that still point to the old app.

---

## Station Cat 站猫工作台 0.5.1

项目中心、设计实验室、工作台和地图工坊统一使用 Station Cat 字标、荧光黄绿圆底黑猫图标和深空配色。游戏设计页可翻看六组灵感。点「使用示例」写入空白草稿，已有内容时点「追加示例」会把新段落加到末尾。图片和视频仍可粘贴或拖入。通过项目菜单可切换语言、试玩星潮突围或打开开发者工具。

### Station Cat 0.5.1

The project center, design lab, workspace and map editor share a deep-space theme, the Station Cat wordmark and a black cat on a lime circle. Browse six ideas in Design, then use one to start a brief or append it to an existing draft. The project menu provides language settings, Star Surge and developer tools.

---

## OP Nova 站猫工作台 0.5.0

[安装和试玩](station-05-start.md) · [工程与命令行指南](station-05.md) · [潮汐港源码](../examples/harbor-shift)

从项目中心新建游戏，选择主脚本或资源，按 F5 试玩，在「历史」里留存一个能玩的版本，再从「打包」检查平台和生成文件。项目、编辑器和游戏进度采用独立的版本字段。0.4 工程可通过升级副本继续制作，旧版应用与原目录请单独保留。

- 六种起点包括空白工程、轨道防线 2D 与 3D、四号地堡、星潮突围和原创经营小游戏潮汐港。通过[本地打包脚本](station-05.md#交付包构建)生成的交付目录另附潮汐港与四号地堡的离线网页版和可编辑示例。
- 资源索引提供搜索、双向引用和缺失检查。快照、差异和恢复覆盖可编辑工程内容。AI 玩法、战斗、数值提案由开发者审阅后决定是否采用。
- 脚本运行时加入进度隔离、音频、结算和重玩。构建中心提供按项目类型的预检、构建记录和主产物校验。脚本工程支持 Web 与当前桌面原型，完整地图玩法使用 Web。
- 站猫版采用手动安装。macOS 采用临时签名，Windows 编辑器未签名。Android 游戏包使用调试签名，iOS 真机包需要后续签名。Steam 接入、联机服务器和商店发布仍需另行准备。

### StationCat 0.5.0

Create a project, press **F5**, save a snapshot and review changes before building. The workbench tracks asset references, separates drafts from playable files and records exports. Start with Harbor Shift for a standalone 2D game or Bunker Four for a Web project with an offline map editor. Keep the previous installation and upgrade a copy of any legacy project. StationCat updates are manual. Export targets depend on the game type and available tools.

---

## OP Nova · 星启 0.2.1

### 一句话和一张截图就能开始

- **图片和视频参考。** 粘贴剪贴板图片、复制的视频文件或拖入素材。生成时，支持视觉输入的策划工具接收处理后的图片和每段视频最多四张关键帧。原视频和音频不发送给模型。macOS 优先使用系统解码，其他桌面平台需安装 FFmpeg 和 ffprobe。
- **内置三维人形动作。** 角色可在横移和变向时交替落脚、抬膝并转移重心。持枪、瞄准和后坐可以独立于腿部动作。旧项目中的静态人物图片可通过 `g.actor` 迁移。
- **自动选择 2D 或 3D。** 支持横屏与 9:16 竖屏。原生 3D 视口使用透视相机、几何体、导入模型、光照、雾和阴影，二维标记可与三维坐标对齐。
- **兼容性修复。** 老版本回合制项目可在 2D 与 3D 之间切换后继续导出。脚本执行预算同时考虑实际运行量和耗时，避免桌面被挂起时误判超时。

### 从游戏描述到可玩的项目

写下玩家在世界里做什么，点击「AI 生成游戏」，然后按 **F5**。Nova 会把交互、规则、目标与美术任务拆开设计。比如护送商队需要拦截虫群、走位和成长，空间站撤离需要第一人称视野和资源管理，双路推塔需要双方兵线、技能和建筑。这些是实际测试过的创意示例，生成结果取决于描述和所配置的模型。

- **运行当前项目。** 顶部播放键、F5 和 `op-nova --project DIR play` 指向同一项目。脚本游戏可按 P 暂停，F5 重开，Esc 返回编辑器。旧项目缺少可运行内容时会提示继续制作。
- **画面与操作。** 试玩界面减少常驻控件，将操作提示收进暂停面板。脚本支持渐变、光晕、半透明面板、精灵和模型。图片生成前可先用简化图形测试玩法。
- **美术可独立制作。** 「生成美术」列出角色和场景，按用途绑定成品。默认 2 路并行，可在队列调整到 1–5 路。同一工具支持同时制作多个独立任务。脚本依赖素材时会等待素材阶段结束。使用外部工具可能产生费用。
- **独立应用。** 新脚本、地图与剧情项目支持当前桌面平台打包。已应用的回合制关卡保留原有跨平台导出流程。独立游戏无需模型账号，导出内容不包含任务提示词与调度记录。
- **编辑器升级。** 完整安装的编辑器默认检查 GitHub 正式版。通过项目菜单下载、校验后重启，或选择退出时自动安装。校验使用 CI 发布的 SHA-256 清单，升级时保留旧应用备份。0.1.x 需手动升级一次。

新脚本通过 QuickJS 执行，仅提供游戏输入和绘图等接口。请只打开可信项目。旧回合制草稿与示例工程保留原文件。自定义策划工具如只返回任务清单，仍需补充玩法才能运行。

### Visual references and 3D

Paste images and video files into the brief. Vision-capable planners receive still images and up to four ordered frames per clip. macOS uses native decoding, with FFmpeg and ffprobe needed for other platforms or unsupported codecs. Auto chooses 2D or depth-tested 3D, with portrait and landscape support. This release also restores dimension switching for older battle exports and adjusts script execution budgets for suspended desktops.

The new `g.actor` API drives a native 3D humanoid with independent gait, aim and recoil. Use a stable actor ID and specify ground speed on scrolling tracks. Existing static sprites retain their original behavior.

### From a brief to a playable game

Describe the player’s actions and goals. Nova designs the mechanics, controls, win conditions and art tasks. The team tested different briefs for convoy defense, a first-person extraction mission and a two-lane siege. Results depend on the configured model.

- Play the open project with **F5** or `op-nova --project DIR play`. Pause a scripted game with **P** and return with **Esc**.
- Generate art from the design screen or battle editor. Check providers before starting. Independent jobs share 1–5 execution slots, including jobs on a single provider.
- Build scripted games for the current desktop OS. The existing cross-platform exporter remains available for applied turn-based battles and galleries.
- Use **Project → Software update** to check stable releases, download and verify an update, or opt into installation on quit. A system curl and a writable installation folder are required. Users on 0.1.x should install this release manually.
- The embedded QuickJS runtime executes project code with bounded memory and frame time. Only run projects from trusted sources.

### Downloads · 下载

| Platform | Archive | Getting started |
| --- | --- | --- |
| macOS 14+ · Apple silicon | OP-Nova-v0.2.1-macOS-arm64.zip | Move OP Nova.app to Applications. Ad hoc signed, no Apple notarization. 解压后移至「应用程序」，临时签名，未经 Apple 公证。 |
| Windows 10/11 · x64 | OP-Nova-v0.2.1-Windows-x64.zip | Extract the entire ZIP and run OP Nova.exe. Unsigned. 完整解压，保留 Resources 文件夹，运行 OP Nova.exe。程序未签名。 |
| Linux · x86-64 | OP-Nova-v0.2.1-Linux-x64.tar.gz | Run `./op-nova` from the extracted op-nova directory. 在图形桌面解压并运行，构建环境为 Ubuntu 24.04。 |

Linux requires a Vulkan or OpenGL driver. Install CJK fonts for Chinese, zenity for file dialogs, xdg-utils to open files and wl-clipboard or xclip for the clipboard.

Use `SHA256SUMS` to verify the three editors and the source archive. Run `scripts/prepare.sh` before building from source.

可用 `SHA256SUMS` 校验三个编辑器和源码包。从源码构建前先运行 `scripts/prepare.sh`。
