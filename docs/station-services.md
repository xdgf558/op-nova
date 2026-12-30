# Station 0.4 · 包月权益与联机接口

## 在游戏内查询包月资格

配置了内容包的 Web 项目可通过 `g.station.power` 使用这组接口。B 站项目需设置 `web.json` 的 `platform` 为 `toy`，并由宿主提供 Toy SDK。引擎只在游戏主动查询时检查资格。不要在每帧调用。

```js
async function inspectWardrobe(g) {
  const result = await g.station.power.check(600); // 单位为分，600 即 6 元
  if (result.unlocked) return "展示黑金套装";
  if (result.status === "login") return "请先登录";
  if (result.status === "locked") return "当前档位未解锁";
  return "暂时无法核实，请稍后重试";
}
```

`check(minPrice)` 接受正整数分，返回 Promise。结果为冻结的 `{status, unlocked}`。只有 SDK 明确支持查询并返回 `status: "ok"` 与布尔值 `data.unlocked: true` 时，状态才为 `unlocked`。其余状态均为未解锁。

| 状态 | 原因 |
| --- | --- |
| locked | 平台明确返回未解锁 |
| login | 平台拒绝授权或需要登录 |
| unsupported | 缺少宿主、接口或平台支持 |
| failed | 参数错误、超时、异常或回包格式错误 |
| invalidated | 查询期间身份或权益发生变化，或查询器已关闭 |

同一请求处理中，相同门槛复用同一个 Promise。不同档位分别查询，查询完成后不保留资格。SDK 变更事件会使进行中的查询失效。收到通知后重新查询当前档位，切勿将通知内容直接用于发放奖励。SDK 实例更换时引擎会核对身份标记。如果宿主在原 SDK 对象上切换账号，游戏应立即调用 `power.invalidate()`，清除界面上已展示的资格，重新查询。项目退出时调用 `power.dispose()` 退订并永久停止该查询器。

此模块不会开启支付、写入库存或自动发奖。月度领取台账、游戏奖励规则和敏感操作的可信身份校验仍由各项目负责。

## 接入已有的多人服务

`g.station.connect(transport)` 接受游戏提供的传输对象。引擎本身不发起网络连接，未包含托管服务。每个连接固定到一个世界。服务端须完成登录鉴权、世界权限校验、校验玩家动作和命令去重。

```js
async function join(g, transport, drawState, commandId) {
  const session = g.station.connect(transport);
  const stop = session.subscribe(snapshot => drawState(snapshot.state));
  try {
    if (session.snapshot) drawState(session.snapshot.state);
    await session.send({ id: commandId, type: "move", payload: { x: 22, y: 4 } });
    return session;
  } catch (error) {
    stop();
    session.disconnect();
    throw error;
  }
}
```

- `transport.worldId` 为非空字符串。`transport.subscribe(receive)` 注册推送并返回退订函数。可选的 `transport.disconnect()` 应同步释放网络资源。离开世界时调用 `session.disconnect()` 即可停止后续推送和发送。
- `transport.send({worldId,id,type,payload,baseRevision})` 返回完整快照或其 Promise。首次发送时未收到快照，基线版本为 null。请求中相同的 ID、动作和 JSON 内容共用一个 Promise，冲突则拒绝。重试必须使用同一个命令 ID，服务端负责已完成命令和跨设备的幂等性。超时、取消与重连策略由传输层处理。
- 响应和推送均采用 `{worldId,revision,state}`。版本为非负安全整数，payload 与 state 为可序列化的普通 JSON 对象。仅接受当前世界严格递增的完整快照，不做增量合并或本地预测。业务字段校验由项目完成。
- `session.snapshot` 初始为 null。每次接受快照后按订阅顺序通知监听器，返回的快照为冻结副本。单个监听器可用 `session.subscribe(fn)` 返回的函数提前退订。监听器应自行处理内部异常。
- `session.send` 收到有效更新时返回新快照。落后、重复、串房或断开后的迟到回复返回 null。无效输入和传输异常会拒绝 Promise。推送格式错误时接收函数同步抛错，传输层应捕获并记录。

在引擎根目录执行 `node --unhandled-rejections=strict scripts/station/services.cjs` 即可使用本地模拟对象验收。测试不会连接真实账号。
