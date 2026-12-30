# OP Nova 站猫版 · Web 游戏接入

0.4 的内容包、地图编辑器、角色与存档示例见 [站猫版 0.4](station-04.md)。本页的基础接口保持兼容。

`0.3.0-stationcat.1` 在脚本项目的 Web 导出器里加入自适应画面、世界精灵、资源按需加载和 Toy 接口。原生编辑器、微信导出和回合制项目仍走各自的运行路径。未配置 `web.json` 的脚本项目仍使用固定画幅、预载全部图片和模型，不连接 Toy。

## 新建一个可移植的项目

在脚本项目根目录创建 `web.json`。下面的配置假定项目已有 `textures/crew.webp`、`web/sim.js` 和 `web/view.js`。

```json
{
  "layout": "responsive",
  "platform": "none",
  "lazyAssets": true,
  "preload": { "images": ["crew"], "models": [] },
  "scripts": ["sim.js", "view.js"],
  "preview": true
}
```

将可复用的模拟逻辑放在 `web/sim.js`。在 `web/view.js` 中定义 `drawWorld(dt,input,g)`。主脚本保留原生预览所需的首帧。

```js
function frame(dt, input, g) {
  g.camera(0, 8, 12, 0, 0, 0, 45);
  g.box(0, -.1, 0, 18, .2, 18, "#405052");
  if (g.isWeb) drawWorld(dt, input, g);
  else g.box(0, 1, 0, 1, 2, 1, "#ffab46");
}
```

```js
// web/view.js
function drawWorld(dt, input, g) {
  g.box(0, .6, 1, 3, 1.2, .3, "#596957");
  g.sprite3d("crew", 0, 0, 0, 1.2, 2, { uv: [0, 0, .25, .25] });
  const {safeArea, halfScreen} = g.viewport;
  g.text(halfScreen ? "半屏" : "全屏", safeArea.left + 30, safeArea.top + 36, 22);
}
```

在项目界面打包 Web，或从引擎根目录运行以下命令。

```sh
cargo build --release --locked
target/release/op-nova --project "/path/to/project" package '{"target":"web"}'
```

- 线上使用 `Builds/web-*/Web.zip`。本地通过 HTTP 打开同级 `Web/` 可检查真实资源请求。局部贴图或 GLB 可能被浏览器的本地文件策略拦截。
- 配置 `preview: true` 时，在 ZIP **旁边**生成 `Preview.html`，可直接双击。它内嵌脚本、贴图、声音和模型，适合离线检查交互。它会一次读入完整文件，不能用来测首屏网络传输。自行编写的外部请求不会自动转为离线资源。
- `web.json` 最大 64 KiB。附加脚本均为 UTF-8 经典脚本，按清单顺序加载，共享页面全局作用域。脚本路径相对 `web/`，各段使用英文字母、数字、下划线、连字符和内部点号，后缀为 `.js`。禁止父目录、符号链接、重复项和外部 URL。最多 128 个文件，合计 8 MiB。只列可信代码。
- 原生 QuickJS 只检查主脚本，仍限制 512 KiB。主脚本用 `g.isWeb` 隔开浏览器逻辑。3D 预览首帧需同时提供相机和几何体。迁移旧项目时逐个移入模块，避免重复声明、第二个主循环或依赖旧 DOM 的初始化。

## 视口与输入

`layout: "fixed"` 保留原始宽高比。`"responsive"` 铺满容器，保持设计短边的逻辑长度，长边随容器变化。每帧读取 `g.width`、`g.height` 或 `g.viewport`。触控、HUD 和投影都使用逻辑坐标。

- `g.viewport` 返回只读快照，包含逻辑尺寸、`cssWidth`、`cssHeight`、`dpr`（上限 2）、`halfScreen` 和逻辑单位的 `safeArea.{top,right,bottom,left}`。平台状态优先，缺少平台信号时按小屏尺寸判断。游戏决定如何收起控件、调整镜头及静音。
- 在调用 `g.camera` 后，使用 `g.project(x,y,z)` 定位头顶标记，使用 `g.unprojectY(input.mx,input.my,0)` 获取地面坐标。画幅变化、失焦和页面隐藏会清空按住状态。

## 素材与绘制

- 图片从已绑定的项目图片或 `textures/` 加载，模型来自 `models/*.glb`。目录文件按去除最后一个扩展名后的名称引用。同类资源名必须唯一。音频支持 OGG、WAV、MP3 和 M4A，实际解码取决于浏览器。
- 启用 `lazyAssets` 后，`preload` 只指定首批请求，不阻塞主循环。首次绘制或调用 `g.imageReady(key)`、`g.modelReady(key)` 也会发起加载。同一资源只发起一个并发请求。对所有地图逐帧查询 ready 会提前加载全部地图。
- `g.assets.status("images", key)` 和 `g.assets.status("models", key)` 不触发请求，返回 `missing`、`idle`、`loading`、`ready` 或 `error`。切换区域时可 `await g.assets.preload({images:["yard"],models:["gate"]})`。失败后由游戏显式调用 preload 重试，避免每帧重复请求。
- `g.sprite3d(key,x,y,z,w,h,{uv,flipX})` 绘制朝向相机的世界精灵，底边中点为脚底，尺寸使用世界单位。可选的 `uv` 为左上角起算的归一化 `[u,v,width,height]`，默认整图。透明度低于 0.5 的像素丢弃，其余写入深度，适用于角色、物资和树木。精灵本身不投射动态阴影。半透明烟雾、粒子需单独设计。界面继续用 `g.sprite`。
- 主相机和光源独立剔除画面之外的网格。WebGL 2 按连续同网格对象合批，每批最多 24 个实例，超过会分批。透明几何体保持顺序。WebGL 1 使用逐个绘制。相邻同图集世界精灵共用绘制，按 256 个分批。先集中绘制同类物体，避免打断批次。

## Toy 接口

仅在目标平台设置 `"platform": "toy"`。游戏或宿主负责提供 `window.toy`，引擎会识别延迟注入和对象切换。运行时不下载 SDK，不自动提交成绩、写入存档、发放权益或打开支付页面。

- `g.platform.available("getChargeUnlock")` 只表示方法存在。先按 SDK 的约定检查 `isSupport` 和响应，再由游戏决定权益。只在鉴权成功时展示已解锁状态。
- `await g.platform.call(method, payload)` 保留 SDK 的参数、调用对象和原始响应。允许的方法包括 `isSupport`、`getContainerState`、`getCloudStorage`、`setCloudStorage`、`getRankList`、`submitScore`、`getAuthorRelation`、`getChargeUnlock`、`openChargePanel`、`navigate`。不可用、调用异常或超过 8 秒会拒绝 Promise。超时不代表平台没有执行，先读回再决定是否重试。
- `const off = g.platform.subscribe("onChargeUnlockChange", refresh)` 注册事件，调用 `off()` 取消本地订阅。另支持 `onPageClose` 和 `onContainerChange`。收到充电变化后重新查询真实授权。切换容器时引擎自行更新安全区。
- 保留各游戏现有存档键、排行榜编号、库存校验及冲突处理。跨设备权益领取仍需游戏侧校验。上线前用平台预览和真机复核。

## 回归测试

准备 `playwright-core`、Chrome 和匹配的 Playwright WebKit，在引擎根目录运行。脚本将创建隔离测试项目并调用构建好的引擎。Toy 使用本地替身。

```sh
cargo test --release --locked
node scripts/check-station-web.cjs target/release/op-nova
```
