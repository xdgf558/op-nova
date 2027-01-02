# Station Cat 模型调度

点击顶栏「模型调度」或按 Cmd + 逗号。窄窗口中入口显示为交叉箭头。调度设置由所有项目共用，执行记录按项目保存。


## 分配规则

首页「AI 生成游戏」使用「游戏策划」规则。默认首选 Codex。纯文字任务的第一备用为 Antigravity。带参考图或视频关键帧时，只会选择支持图片输入的工具，跳过 Antigravity。手动添加的优先项仍排在自动候选之前。停用 Codex、未安装或确认未登录时会跳过它。其他任务的默认顺序保持不变。

游戏策划、提示词润色、图像生成、3D 建模、战斗脚本各有自己的优先顺序。选择工具和模型，点击「加入顺序」。同一工具可以添加多个不同模型。上下箭头调整顺序，叉号移除一项。每类最多 8 个优先项。

开启「自动补位」后，优先项用完时会考虑其他已启用且输入匹配的工具。关闭后只尝试指定清单。空清单且关闭自动补位会停止该类生成。点击「恢复自动」可以清空该类优先项并重新开启补位。

「调用失败后尝试下一个模型」默认开启。失败退出、结果格式错误或模型校验失败时，按顺序尝试后续候选。关闭后仍跳过未安装、已停用、已知未登录或输入不兼容的项，但只调用第一个符合条件的模型。超时、项目冲突和保存失败会停止当前任务。

## 本机工具

打开项目时会在后台检查 Codex，游戏策划在分配任务时也会复查。旧版 Codex CLI 无法识别较新的推理强度时，工作室只为登录检查临时指定兼容值。不会改写 Codex 配置或更改生成时的推理强度。可在「本机工具」点「重新检测」，在「执行记录」查看实际使用的工具。发现命令和模型目录不代表账号有剩余配额。生图规则中的 Google Flow 只用于明确指定的首选，图片需手动导回。下方的网页音频任务使用独立入口。

macOS 新装默认目录为 `~/Library/Application Support/Station Cat`。Windows 使用 `%APPDATA%`，Linux 使用 `$XDG_CONFIG_HOME` 或 `~/.config`。若没有 `Station Cat` 目录，会依次查找同级的 `OP Nova` 和 `OP Forge` 并原地沿用。可通过 `OP_NOVA_HOME` 指定目录，也兼容 `FORGE_HOME`。调度设置保存在目录内的 `dispatch.json`。首次使用会读取旧版 settings.json，沿用明确偏好，将没有指定模型的旧版默认 Codex 作为自动选择。

一个任务可能使用多个服务的账号额度。对敏感项目，先停用不需要的服务，或在对应规则中关闭自动补位，只添加允许接收内容的模型。

### Codex 的登录与模型

登录成功只说明命令行识别了账号。未在工作室指定模型时，如果 Codex 顶层配置的模型仍出现在本机可选模型清单中，工作室会将该 ID 单独传给生成命令。清单缺失时交给 CLI 选择。工作室里的手动选择优先。不会整份加载用户的工具、权限或推理强度配置。macOS 检测到标准独立版安装链接时优先使用已安装的 ChatGPT 或 Codex 应用内置命令行，保留工作室自定义命令的优先级。

若模型被账号拒绝，执行记录会提示更换模型。Antigravity 在后台请求未授权命令时会提示权限被拒绝。工作室不自动批准命令。

## Google Flow 配乐与音效

工作台选择「音频」，窄窗口先点「工具 → 音频」。设计实验室的图片和 3D 页可点「素材库 → ＋」。两处入口都直接使用 Google Flow，沿用「本机工具」的 Google Flow 停用开关。配乐和音效不进入后台制作队列，不改动 Codex 图片或 Blender 设置。

- **Flow 配乐** 打开 [Google Flow Music](https://www.flowmusic.app/)。描述风格、速度、配器和循环要求。需要手动选取时，试听后从歌曲的「更多 → 下载」保存单曲，详见 [Google 的操作说明](https://support.google.com/flow/answer/17084348?hl=en)。
- **Flow 音效** 打开 [Mondo Sónico](https://flow.google.com/shared/tool/3bc30441-f559-4ab8-a1b7-6e7046613ad2)。它用于视频拟音、环境声和分轨导出，部分操作需要在网页选择视频。工作室不会上传项目里的视频。请下载单条音轨，优先选 48 kHz 以内、5 秒内的 WAV。参见 [Google 的工具说明](https://blog.google/innovation-and-ai/models-and-research/google-labs/six-new-tools-built-by-creatives/)。

首次使用请在弹出的专用 Chrome 窗口登录已有 Google 账号。登录状态保存在工作室设置目录的 `Flow/Profile`，无需填写 API 密钥。不要分享该目录。网页生成可能消耗 Google 账号额度，服务开放范围和界面以账号实际显示为准。请只提交有权使用的材料。

工作室只在指定的创作页面识别到唯一的音乐或音效描述框、内容为空且发送按钮明确时尝试提交一次，不会自动重试或确认购买。只有网页明确提供本次任务标识、完成状态、唯一结果和唯一下载选项，工作室才会尝试下载。网页布局变化、要求确认或有多个版本时，请在**原任务标签页**中完成操作。可点悬浮提示里的「复制描述」。如果登录后跳到同一服务的另一个页面，请先确认是目标创作页面，再点「接收此页音频」并下载。工作室不会在跳转后的其他路径自动发送描述。请保持工作室运行至导入完成。关闭任务窗口可取消，等待上限约 14 分钟，同一设置目录一次只运行一个任务。工作室不扫描系统下载文件夹。

一次只接收一个 WAV、MP3、M4A 或 OGG 文件，视频和 ZIP 不会入库。单个文件上限 64 MiB，项目音频库上限 256 个文件、合计 256 MiB。以上为入库限制，浏览器的临时下载可能更大。支持 8–192 kHz、单声道或双声道。配乐不超过 10 分钟和 57,600,000 个声道采样，音效不超过 5 秒和 480,000 个声道采样。超限时不自动裁剪。完整接收到的音频原件在「工具设置 → 打开生成日志」下的 `Runs/任务目录/result.*`，可先另存再清理。通过校验后自动写入 `audio/bgm-001.*` 或 `audio/sfx-001.*`，遇到已有名称自动换号。工作台会刷新并选中资源，设计实验室会定位文件。脚本如何使用见[脚本游戏的音频](station-05.md#脚本游戏的音频)。

### 安装网页组件

安装桌面版 Google Chrome、Node.js 20 或更新版本。进入实际使用的工作室设置目录，在终端执行一次以下命令。不要在游戏项目目录安装。组件由当前用户维护，应用升级后可以继续使用。

```sh
npm install --prefix ./Flow --no-fund --no-audit --ignore-scripts --no-package-lock playwright-core@1.66.1
```

CLI 和 MCP 的 `generate` 接受 `{"kind":"music","prompt":"原创游戏配乐描述"}` 或 `{"kind":"sfx","prompt":"音效描述"}`，同样会打开可见窗口。请在用户发起相应任务后调用。不要传入 `source`。结果返回 `file`、`key`、`kind` 和 `provider`。用 `assets` 查看音频资源名。如果旧工程的音频目录存在冲突，`audioError` 会说明原因，原图片和模型列表仍可读取。

开发者可将 `NODE_PATH` 指向测试用的 `node_modules`，运行 `node scripts/check-flow-audio.cjs /path/to/op-nova`。测试使用独立的 Chrome 配置和内存中的本地素材，无需登录。

## 本机 Blender 建模

在「模型调度 → 分配规则 → 3D 建模」选择 **Blender + Codex** 并加入顺序。若只允许这条路径，移除该项以外的优先项、关闭「自动补位」。这条组合仅在明确选择后使用。图片生成和游戏策划的设置互相独立。命令行 `schedule` 接受同一规则。

```json
{"op":"configure","kind":"model","rule":{"auto":false,"priority":[{"provider":"Blender + Codex","model":""}]}}
```

工作室先检查 Blender 与 Codex。macOS 依次查找 `~/Applications/Blender.app` 与 `/Applications/Blender.app`，各平台也查找命令行 `blender`。非标准安装可设置 `STATION_CAT_BLENDER`，值为可执行文件的绝对路径。指定路径无效时停止使用该组合。本机实测版本为 Blender 4.5 LTS。需要已登录的 Codex CLI，停用 Codex 也会停用这条路径。

在 3D 页输入建模描述，按需选择图片或旧版 OP 部件作参考，也可在 3D 项目的制作队列中生成。建模任务的描述和所选参考交给 Codex，使用其账号额度。工作室校验返回的数据，随后用内置脚本在本机独立的 Blender 后台进程中创建场景。支持长方体、球、圆柱、圆锥、圆环与胶囊体，以及颜色、金属度、粗糙度和自发光。适合静态道具和原型，不自动绑定骨骼或生成动画。

生成的 `.glb` 通过校验后自动导入当前项目，队列会为有对应角色的任务关联素材。用「工具设置 → 打开生成日志」进入 `Runs`，每次任务的 `Blender/model.blend` 可继续在 Blender 中编辑。命令行结果中的 `file` 是项目素材名，`blender` 是源文件路径。源文件和本次参考、回复一起留在本机任务目录，不随项目备份，请在清理日志前另存需要保留的源文件。修改源文件后可重新导出未压缩的 GLB 并拖入项目。

## 制作队列

在制作清单点「调度制作」，勾选本次要生成的任务。预览不会生成内容。点击「开始制作」后，独立素材可由同一个工具并行生成。队列支持 1–5 路并发，默认 2 路，每完成一项立即补入下一项。不同任务使用独立的输出目录。素材阶段结束后，选中的战斗要求合并成一份草稿。已完成项在本轮中自动取消勾选，失败项可单独重试。工坊不会自动应用脚本或打包。

![队列预览](screenshots/queue.png)

「执行记录」列出项目最近 60 次调度的任务名、候选、结果和耗时。记录保存在项目的 `.forge/dispatch`。各工具原始运行日志在用户配置目录的 `Runs` 下，可能包含提示词和创作内容。

## CLI 与 MCP

通过 `schedule` 的 `configure` 操作可以写入优先顺序。任务名是 `plan`、`text`、`image`、`model` 和 `battle`。自定义策划工具复用声明为 text 的接入。原来的 `select` 会将指定模型移到该类首位。以下示例将战斗脚本限制在两个工具内。

```json
{"op":"configure","kind":"battle","rule":{"auto":false,"priority":[{"provider":"Codex","model":""},{"provider":"OpenCode","model":""}]},"workers":2,"retry":true}
```

`{"op":"queue","indices":[0,2]}` 预览第一项和第三项。改用 `batch` 才实际执行。省略 indices 表示整个清单。单项 `generate` 和 `game` 的 `plan` 都遵循同一套规则。

## 接入外部工具

「开发者工具 → 自动发现 ACP」会列出本机程序。选择可信程序后，工坊使用 [ACP 会话协议](https://agentclientprotocol.com/protocol/v1/session-setup) 握手并读取模型。登录需先在对应 CLI 完成。自定义启动项位于用户配置目录的 `acp.json`，名称需以「 · ACP」结尾。工坊接收文字回复，不批准 ACP 发起的文件或终端权限请求。

可在 `tools.json` 中声明 CLI 或 MCP 程序。请只配置可信命令，程序会以当前用户身份运行。示例中的路径需要按实际安装位置修改。

```json
[
  {"name":"本地绘图","kind":"image","command":"/path/to/render","args":["--json"],"models":["studio"]},
  {"name":"建模服务","kind":"model","command":"/path/to/server","args":["--stdio"],"tool":"make_model"}
]
```

`kind` 可取 text、image、model 或 battle。有 tool 字段时调用 stdio MCP 工具，否则向 CLI 的标准输入发送一个 JSON 对象。两者均收到 kind、model、prompt、brief、reference、output_dir。返回值可用 MCP structuredContent 或首个文本块。图片和外部模型可返回任务目录内的 file，策划和战斗返回相应 JSON。
