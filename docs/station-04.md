# OP Nova 0.4 · 站猫版

这一版为脚本项目的 **Web 导出和单文件预览** 增加内容包。游戏可以使用固定编号组织地图、武器、角色和奖励。原有 0.3 项目无需改动。没有配置 `web.json.content` 的项目不会打入 `station.js` 或创建 `g.station`。原生编辑器里的 3D 示意画面、微信和原生游戏导出沿用原有运行时。

## 试玩信号回收

单独打开 `Preview.html` 即可离线试玩。点「叶青 · 医疗」对话，点「急救箱」补给，再点「四号地堡」。角色会自动绕墙，在视线和射程允许时开火。取得脉冲步枪后返回哨站。通关提示消失后可点左下角再玩一次。演示有独立的本地存档，浏览器禁止存储时可继续临时试玩。

用随包的 Mac 应用导出新项目，先在应用所在目录执行下列命令。使用源码构建时可把第一行换成 `nova="$PWD/target/release/op-nova"`。

```sh
nova="$PWD/OP Nova 站猫版.app/Contents/MacOS/op-nova"
"$nova" --version
"$nova" --project "$PWD/我的游戏" demo station
```

命令会在「我的游戏」下新建一个独立目录。把返回的 `project` 路径填入下一条命令。

```sh
"$nova" --project "/完整路径/Station-04-编号" package '{"target":"web"}'
```

| 返回字段 | 用途 |
| --- | --- |
| `path` | Web.zip，交给网页宿主的游戏包 |
| `folder` | 已解开的网页目录，含可单独加载的 station.js |
| `preview` | Preview.html，含本地资源的离线试玩页 |
| `mapEditor` | StationMap.html，带本次地图配置的离线工坊 |

只有开启预览且内容包中至少有一张地图时才生成工坊。两个 HTML 都放在 Web.zip 之外。导出只写本地文件，未接入上传或送审。

## 从旧项目开始

在现有 `web.json` 中增加 `content`，保留已有脚本、平台和预加载声明。示例的目录结构见 [四号地堡](../examples/station-04)。

```json
{
  "layout": "responsive",
  "platform": "none",
  "preview": true,
  "scripts": ["scene.js", "demo.js"],
  "content": ["camp.json", "bunker.json"]
}
```

`scripts` 相对 `web/`，`content` 相对 `content/`。最多 64 个 JSON 包，总计 2 MiB。路径使用英文字母、数字、短横线、下划线和点，允许子目录。不能穿越目录、指向符号链接或重用文件路径。打包时由内嵌 QuickJS 检查数据及跨包引用，数据随 game.js 交付，无需运行时请求 JSON。

每个包至少有 `schema: 1` 和 `id`。编号以英文字母开头，最多 48 位，允许字母、数字、短横线和下划线，避开 `constructor` 和 `prototype`。同一张表中编号跨包唯一。显示名可以随时改。任意附加属性放进 `data` 对象。

| 配置表 | 每行都有 id 和 name，还包括 |
| --- | --- |
| maps | bounds、spawn、blocks 和 points。矩形为左、上、右、下，出生点为 x、y 数组 |
| weapons | damage、cooldown、range，可填 capacity 和 ammo |
| enemies | hp、speed、damage、range、cooldown，可填奖励编号 reward |
| npcs | role 为 medic、engineer、guard、trader 或 scout，可填 speed、dialogue 数组 |
| rewards | items 为物品 id 和正整数 qty 的数组，可填武器编号 weapon |

地图内的障碍和点位共享一组唯一编号。障碍带 `rect`，可指定 wall、building 或 rock。点位带 x、y 和 kind。portal 的 target 指向地图，enemy、npc、loot 的 ref 指向对应表，marker 只做标记。矩形边界也会阻挡移动。通用物品编号由游戏解释。地图、角色和武器配置本身不会自动修改玩家库存。

## 用工坊改图

打开 `StationMap.html`，选地图，拖动点位或绘制障碍。传送门可以引用另一个包的地图。导出每个改动过的内容包，按原文件名放回项目的 `content/` 后重新打包。示例的 `deep.json` 对应 `bunker.json`。工坊保存的是打开时的配置快照，编辑后不会自动覆盖源文件。操作细节见 [工坊说明](../tools/station-map/README.md)。

拆包时可以先加独立地图，再在入口包增加传送点。可选包被移除时也要移除指向它的入口。示例任务只实现了营地和四号地堡的交互规则，自定义地图的美术和任务触发由游戏实现。

## 运行时

```js
const api = g.station;
const world = api.world("camp");
const weapon = api.catalog.get("weapons", "carbine");
const actor = api.actor(api.catalog.get("npcs", "medic"), {x:258, y:310});
const path = world.route({x:404, y:398}, {x:742, y:305});
const destination = world.portal("lift").id;
```

已有网页游戏可按顺序加载导出的 `station.js` 和游戏脚本，用 `OPStation.create([camp, bunker], platform)` 创建同样的接口。这里的 camp 和 bunker 是解析后的对象。查询本地地图无需提供 platform。查看 [角色行为及动作事件](station-actor.md) 和 [权益查询及联机接口](station-services.md)。

- `catalog.list(table)` 和 `catalog.get(table, id)` 提供只读配置。错误引用会给出表名或路径。
- `world.blocked(x,y)` 检查点，`clear(a,b)` 检查整段，`move(a,dx,dy)` 受阻时停在碰撞前。移动结果是新对象。
- `route(a,b)` 的结果不含起点。已到达或不可达时为空。首次需要绕路时按障碍边缘分区，之后复用通行关系。需要角色半径时由关卡预留间距或扩张障碍。路径按可通行区域查找，不保证距离最短。
- `near(p,radius)` 返回视线可达的点位。传送条件、动画、资产生命周期、子弹消耗和战利品由游戏处理。

## 迁移旧存档

先用从旧版本导出的副本验收，明确编号和原始顺序的映射。下面的例子假定旧存档里有 `run.dens` 三个条目，原字段全部保留。后续按编号读写新表。重排配置时不要重新计算历史顺序。

```js
const slot = g.station.saves({
  version: 2, key: "example.station.slot", storage: window.localStorage,
  migrations: {
    0(d) {
      const keys = ["bunker1","bunker2","bunker3"];
      if (d.run.dens.length !== keys.length) throw Error("旧地堡数量不符");
      d.run.densById = Object.fromEntries(keys.map((key,i) => [key, d.run.dens[i]]));
      return d;
    },
    1(d) {
      d.run.densById.bunker4 ??= {clear:false};
      return d;
    }
  },
  validate: d => typeof d.run?.densById?.bunker4?.clear === "boolean"
});
const current = slot.load();
if (current) {
  // 游戏成功恢复并到达存档点后，才显式调用 slot.save(current.data)。
}
```

无顶层 version 的旧对象按第 0 版处理。已有业务字段 version 时先将副本封装为 `{version:0,data:old}` 传入 `slot.migrate`。不要向旧槽位直接写新格式。版本升级逐步执行同步函数。读取和迁移只返回副本，显式保存前会重读并校验原槽位。未来版本、不可解析的内容、缺失的迁移步骤及写入失败会抛错。不要在异常分支覆盖旧档。

跨设备领取、并发冲突、反作弊和资格签发仍需要有权决定状态的远端服务。示例未连接真实 Toy 账号。联机模块仅接收上层提供的传输接口，测试用模拟快照验证版本顺序和断线清理。

## 源码验收

按仓库准备说明取得固定依赖后，执行以下检查。浏览器测试需要 playwright-core、Chrome 和 Playwright WebKit。

```sh
cargo test --locked
cargo build --release --locked
for test in scripts/station/*.cjs; do node --unhandled-rejections=strict "$test" || exit 1; done
node scripts/check-runtime.cjs target/release/op-nova
node scripts/check-station-web.cjs target/release/op-nova
node scripts/check-station-04.cjs target/release/op-nova
node tools/station-map/check.cjs
```

Apple Silicon 的独立打包命令为 `OP_NOVA_STATIONCAT=1 bash scripts/bundle.sh`。产物在 `out/stationcat-0.4.0/`，使用本地临时签名。
