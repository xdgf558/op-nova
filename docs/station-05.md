# 站猫工作台 0.5 开发版

## 项目中心

直接启动桌面版会进入项目中心，选择「新建项目」可从空白设计、轨道防线 2D 或 3D、四号地堡、星潮突围开始。点选示例后可以先改名或选择位置，只有确认创建时才会写入工程。已有工程可用「打开文件夹」，也可用 `op-nova --project "项目路径" gui` 直接打开。编辑器的「项目 → 项目中心」可随时返回。设计实验室保留原有示例库。

最近项目只在本机保存。收藏项置顶，用上下键选择、翻页键换页、回车打开。用 Ctrl 或 ⌘ 加 N 新建、加 O 打开文件夹。移出列表保留磁盘文件。遇到项目已移动或目录被替换时，请重新打开文件夹。

| 操作 | 对原项目的影响 | 副本身份 |
| --- | --- | --- |
| 重命名 | 只修改 `nova.json` 中的项目显示名，文件夹和游戏内标题不变 | 原身份 |
| 复制 | 保持原工程不变，在新目录创建可独立编辑的副本 | 新身份 |
| 工程备份 | 保存下方「工程格式与升级」列出的可编辑文件，保留版本和项目名。不会备份工程外的存档或自定义目录，请另外保留完整原件 | 原身份，旧项目仍保持旧格式 |
| 升级副本 | 从旧工程另建工作台项目，原工程不变 | 新身份 |

```sh
op-nova --project "新项目" project '{"op":"create","template":"station","name":"地堡试作"}'
op-nova --project "新项目" project '{"op":"rename","name":"冷却井"}'
op-nova --project "新项目" project '{"op":"duplicate","destination":"地堡练习"}'
op-nova --project "新项目" project '{"op":"backup","destination":"地堡备份"}'
```

模板名可选 `blank`、`2D`、`3D`、`station`、`survival`。新建工程和所有副本都要求目标不存在。自动化重命名可传入检查结果里的 `projectId`，身份不符时拒绝写入。

## 从桌面试玩四号地堡

在项目中心选择「四号地堡」新建工作台工程。也可以在编辑器项目菜单中选择「打开示例 · 四号地堡」生成旧格式示例副本。按 F5 或点击播放按钮，在默认浏览器中试玩。回到编辑器后按 F5 会重新生成预览。关闭浏览器标签页即可停止这次试玩。

「打包」菜单中的 Web 离线网页选项生成可分发的 ZIP。使用「地图工坊」可以直接编辑当前内容包的快照。导出改动过的 JSON，按项目原文件名放回 `content/`，再按 F5 查看结果。示例的 `deep.json` 对应 `bunker.json`。详见[地图和任务说明](station-04.md)。

## 预览及兼容性

带 `web.json` 的脚本项目默认用浏览器试玩。无该文件时 F5 仍走原生运行时，也可从打包菜单手动生成 Web 预览。本机原型只运行原生分支，不包含 Web 扩展。四号地堡的完整玩法请使用 Web。回合、剧情、棋盘和独立生存示例保持原有运行方式。仅打开可信工程，浏览器会运行项目提供的脚本。

命令行可使用下列命令生成页面，返回 JSON 的 `path` 字段指向本地 HTML。命令本身不会启动浏览器。旧的 `play` 和 `capture` 仍使用原生运行时。

```sh
op-nova --project "项目路径" preview
op-nova --project "项目路径" preview map
op-nova --project "项目路径" package '{"target":"web"}'
```

预览写入项目的 `.forge/Preview.html`，地图工坊写入 `.forge/StationMap.html`。生成失败会保留上一次成功的页面。仅当内容包含有地图时才可生成工坊。正式导出的 `web.json.preview` 独立控制是否附带离线预览，工坊和预览都在 ZIP 之外。浏览器限制本地文件存储时，示例会提示仅本次试玩。

## 工程格式与升级

普通打开和原有的 `demo` 命令保持兼容。直接用文件夹路径检查一个项目，或将旧工程升级到另一个尚不存在的文件夹。目标的父目录须已存在。

```sh
op-nova --project "原项目" project '{"op":"inspect"}'
op-nova --project "原项目" project '{"op":"upgrade","destination":"新版工作副本"}'
op-nova --project "新版工作副本" game '{"op":"get"}'
```

检查命令不会创建工程、锁文件和缓存，也不会执行项目提供的 JS。`format` 可以是 `legacy`、`workbench` 或 `unknown`。升级保留原目录，复制前后核对源文件和副本的 SHA-256。目标存在、来源变化、符号链接、入口文件冲突都会终止操作。工作副本只收录工程文件、根目录媒体资源、`scripts`、`web`、`content`、`textures`、`models`、`audio`、`assets` 下支持的源码和资源，以及 `.forge/references` 参考素材。构建产物、其他隐藏文件、密钥文件、工具运行记录与自定义目录留在原目录。请保留原目录作为完整备份。

| 文件 | 编辑用途 |
| --- | --- |
| `nova.json` | `schemaVersion` 固定为 1。稳定的 `projectId`、工程名 `name`、游戏版本 `version`、引擎版本 `engineVersion`、维度 `dimension`、入口 `entry`、运行方式 `runtime`、可导出目标 `targets`、模块 `modules`、存档版本 `saveVersion` |
| `game.json` | 当前可玩游戏与素材角色绑定。脚本游戏的 `game.script` 固定指向 `scripts/main.js`。战斗草稿和已应用的规则沿用 `battle.draft.json`、`battle.json` |
| `scripts/main.js` | 实时脚本的原始代码。修改后重新按 F5 或导出即可验证 |
| `web.json` 与 `web/` | 按声明顺序加载浏览器扩展，内容包仍放在 `content/` |
| `game.md`、`dimension.txt`、`plan.json` | 设计文字、下一次生成的维度偏好、策划草稿和制作任务 |

工作台工程使用 `runtime` 选择 F5 运行方式。`auto` 根据项目类型及 Web 配置选择，`web` 用浏览器，`native` 运行桌面原型，`survival` 使用独立生存配置。打包还会检查主机与玩法自身支持的平台。在 `game` 返回值中，`active` 是当前游戏，`plan` 是与草稿匹配的制作计划。`draftChanged` 为真时，F5 和打包仍使用当前游戏。修改已有工程中的脚本，请编辑 `scripts/main.js`。未升级的旧工程维持设计稿变化后需要重新生成的行为。

工作台项目按草稿维度调度素材任务。例如在 2D 项目中选择 3D 后，新的模型任务会请求 3D 模型，当前游戏的导出仍为 2D。AI 战斗结果单独保存在 `.forge/proposals/`，命令返回的 `proposal` 指向提案文件。手动编辑战斗仍可预览战斗草稿，确认应用后再导出。

保留文件和目录建议一律使用文档中的大小写。升级时按源磁盘实际可解析的名称读取并统一保留名，出现同名歧义会停止。素材角色名限 1 到 32 个小写英文字母、数字或下划线。
