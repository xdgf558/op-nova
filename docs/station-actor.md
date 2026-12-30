# 站猫版 0.4 · 敌人和营地伙伴

每个角色实例独立记录位置、动作冷却和巡逻进度。关卡负责选目标、结算伤害、扣除材料和发放物品。相同配置可创建多个实例，离开关卡时保留各自的快照。

## 让敌人追击

下面的函数接收已加载的地图、角色出生点和敌人配置 ID。创建一次后，每个模拟步调用一次返回的函数。失去目标时传入 null。

```js
function createEnemy(station, world, enemyId, spawn) {
  const spec = station.catalog.get("enemies", enemyId);
  const unit = station.actor(spec, spawn);
  return function advance(dt, target) {
    const result = unit.tick(dt, { world, target });
    if (result.action?.type === "attack") {
      target.hp = Math.max(0, target.hp - result.action.damage);
    }
    return result;
  };
}
```

`dt` 以秒计，建议使用固定步长 1/60。坐标均用 `{x,y}`，速度单位为地图单位每秒。出生点和巡逻点须设在可走区域。敌人只对当前目标行动。要实现潜行，游戏在发现玩家后再传入目标。若一直传入玩家坐标，敌人会主动绕过障碍接近玩家。

在步开始时已进入射程、视线畅通且冷却结束，敌人才产生 `attack`。每步最多一次移动或一次事件，恢复后台页面时不会补发多次攻击。移动前检查路径，绕障搜索间隔至少 0.25 秒，未找到路时原地等待重试。动态遮挡物出现时重新核对缓存的拐点。

## 使用营地伙伴

从 `station.catalog.get("npcs", id)` 取得配置后，使用相同的 `station.actor(spec, spawn)` 创建实例。NPC 默认速度为 2，互动距离由 `input.reach` 控制，默认 1.5。调用时每步传入 `world`，其他字段按需传入。

| 角色 | 每步的输入 | 输出 |
| --- | --- | --- |
| 商人 | 附近可见的玩家作为 target，按下 interact | trade，附首句对话 text |
| 其他 NPC | 同上 | talk，附首句对话 text |
| 医生 | target 为伤员，assist 为 true | 接近后触发 heal |
| 工程师 | target 为受损设施旁可走的维修点，assist 为 true | 接近后触发 repair |
| 警卫、侦察兵 | patrol 为坐标数组 | 循环巡逻，无路线时留守 |
| 警卫、侦察兵 | target 为威胁，threat 为 true | 视线畅通时停下并触发 alert |

对话和交易只响应按下的第一步，松开后可再次触发。警报、治疗和维修的冷却为 1 秒，优先于交互。若每夜只允许抢修一次，游戏处理首个 repair 后要关闭 assist 并单独保存次数。模块不直接改动目标、背包或平台权益。

## 保存与恢复

`unit.snapshot()` 返回冻结的 JSON 快照，包含配置 ID、类型、位置、状态、冷却、巡逻索引、按键状态、待走拐点及路线重试时间。按地图 ID 和独立的角色实例 ID 归档。重新创建相同配置的实例后，调用 `unit.restore(saved)`。两者返回的 `action` 都为 null，避免重复结算。地图与巡逻路线由关卡保存，若地图更新后该位置已被占据，读档时应先迁移到可走位置。

在仓库根目录运行 `node scripts/station/actor.cjs` 可验证五种 NPC、敌人攻击、绕墙和读档连续性。
