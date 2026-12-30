"use strict";
const assert = require("node:assert/strict");
const { makeActor } = require("../../native/browser/station/actor.js");
const { makeCatalog } = require("../../native/browser/station/catalog.js");
const entries = makeCatalog([{
  id: "crew", schema: 1,
  enemies: [{ id: "runner", name: "Runner", hp: 3, speed: 2, range: 1, damage: 7, cooldown: 0.5 }],
  npcs: ["medic", "engineer", "scout", "guard", "trader"].map(role => ({
    id: role, name: role, role, dialogue: ["Hello"],
  })),
}]);
const start = Object.freeze({ x: 0, y: 0 });
const target = Object.freeze({ x: 2, y: 0, hp: 20 });
const enemy = entries.get("enemies", "runner");
const npc = role => makeActor(entries.get("npcs", role), start);
const world = {
  clear() { return true; },
  blocked() { return false; },
  move(p, dx, dy) { return { x: p.x + dx, y: p.y + dy }; },
  route() { assert.fail("unexpected pathfinding"); },
};
const chase = makeActor(enemy, start);
const update = dt => chase.tick(dt, { world, target });
assert.equal(update(0.5).state, "chase");
const hit = update(0.1);
assert.deepEqual(hit.action, { type: "attack", damage: 7 });
assert.ok(Object.isFrozen(hit) && Object.isFrozen(hit.action));
assert.equal(update(0).action, null);
assert.equal(update(0.4).action, null);
assert.equal(update(0.1).action.damage, 7);
assert.equal(update(999).action.damage, 7); // no burst after a suspended frame
assert.equal(target.hp, 20);
const before = chase.snapshot();
assert.throws(() => update(-1));
assert.throws(() => update(NaN));
assert.throws(() => chase.restore({ ...before, id: "other" }));
assert.deepEqual(before, chase.snapshot());

// A short wall separates two actors within attack range. The first segment
// must go up, the second across. Restoring preserves pending routes and timing.
let searches = 0;
const wall = {
  ...world,
  blocked(x, y) { return x === 1 && y < 1; },
  clear(a, b) {
    return !(Math.min(a.x, b.x) <= 1 && Math.max(a.x, b.x) >= 1 && Math.min(a.y, b.y) < 1);
  },
  route(p) {
    searches++;
    return p.y < 1 ? [{ x: 0, y: 1 }, { x: 2, y: 1 }, target] : [{ x: 2, y: 1 }, target];
  },
};
const spec = { ...enemy, range: 3 };
const a = makeActor(spec, start);
const b = makeActor(spec, start);
const next = unit => unit.tick(1 / 60, { world: wall, target });
const first = next(a);
assert.equal(first.action, null);
assert(first.y > 0 && first.x === 0 && Object.isFrozen(first.waypoint));
assert.deepEqual(b.restore(JSON.parse(JSON.stringify(first))), first);
let hits = 0;
for (let i = 0; i < 180; i++) {
  const previous = a.snapshot(), current = next(a);
  assert.deepEqual(current, next(b));
  assert(wall.clear(previous, current));
  if (current.action) {
    hits++;
    assert(wall.clear(current, target));
    assert.equal(b.restore(current).action, null);
  }
}
assert(hits > 0 && searches <= 10);
const sealed = { ...wall, route() { searches++; return []; } };
searches = 0;
const stuck = makeActor(spec, start);
for (let i = 0; i < 60; i++) assert.equal(stuck.tick(1 / 60, { world: sealed, target }).action, null);
assert(searches <= 4);
assert.equal(stuck.snapshot().x, 0);

const close = { world, target: { x: 1, y: 0 }, interact: true };
const seller = npc("trader");
assert.deepEqual(seller.tick(0.1, close).action, { type: "trade", text: "Hello" });
assert.equal(seller.tick(0.1, close).action, null);
seller.tick(0.1, { world });
assert.equal(seller.tick(0.1, close).action.type, "trade");
assert.equal(npc("guard").tick(0.1, close).action.type, "talk");
for (const role of ["guard", "scout"]) {
  const sentry = npc(role);
  assert.equal(sentry.tick(0.1, { world }).state, "guard");
  assert.equal(sentry.tick(0.2, { world, patrol: [target, start] }).x, 0.4);
  assert.equal(sentry.tick(0.1, { world: wall, target, threat: true }).action, null);
  assert.equal(sentry.tick(0.1, { world, target, threat: true }).action.type, "alert");
}
for (const [role, type] of [["medic", "heal"], ["engineer", "repair"]]) {
  const helper = npc(role), request = { world, target, assist: true };
  assert.equal(helper.tick(0.25, request).action, null);
  assert.equal(helper.tick(0.1, request).action.type, type);
  assert.equal(helper.tick(0.1, request).action, null);
  assert.equal(helper.tick(1, request).action.type, type);
}
console.log("PASS station actors: chase, cover, path budget, continuity, patrol, alerts, dialogue and assistance");
