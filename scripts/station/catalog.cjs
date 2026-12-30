"use strict";
const assert = require("node:assert/strict");
const {makeCatalog} = require("../../native/browser/station/catalog.js");
const {makeWorld} = require("../../native/browser/station/world.js");
const {makeActor} = require("../../native/browser/station/actor.js");
const camp = require("../../examples/station-04/content/camp.json");
const deep = require("../../examples/station-04/content/bunker.json");
const copy = x => JSON.parse(JSON.stringify(x));
const source = copy(camp);
const catalog = makeCatalog([deep,source]);
source.maps[0].points[0].x++;
assert.deepEqual(catalog.get("maps","camp"),camp.maps[0]);
assert.throws(() => catalog.list("maps")[0].points.push({}),TypeError);
assert.equal(catalog.list("weapons").length,2);
assert.throws(() => catalog.get("maps","unknown"),/unknown/);
assert.throws(() => makeCatalog([camp]),/bunker4/);
assert.throws(() => makeCatalog([camp,deep,camp]),/duplicate/);
for (const mutate of [
  p => p.maps[0].blocks[0].rect[0] = -1,
  p => p.maps[0].spawn = [98,100],
  p => p.maps[0].points[0].x = Infinity,
  p => p.maps[0].points[0].id = "cover",
  p => p.maps[0].points[1].ref = "removed",
  p => p.npcs[0].role = "other",
  p => p.weapons[0].id = "constructor",
  p => p.weapons[0].cooldown = 0,
  p => p.weapons[0].damge = 3,
  p => p.rewards[0].items[0].qty = 0.5,
  p => p.rewards[0].weapon = "missing",
  p => p.weapons.push(deep.weapons[0]),
]) {
  const p = copy(camp);
  mutate(p);
  assert.throws(() => makeCatalog([p,deep]), TypeError);
}
const world = makeWorld(catalog,"bunker4");
assert.equal(world.portal("return").id,"camp");
assert.throws(() => world.portal("crate"),RangeError);
const a = {x:166,y:396}, b = {x:805,y:423};
assert(!world.clear(a,b));
assert(world.blocked(324,139));
assert(!world.blocked(323.999,139));
assert(world.move(a,640,0).x < 324);
assert.deepEqual(world.move(a,-300,0),{x:0,y:396});
assert.deepEqual(world.near(b,30).map(p=>p.id),["crate"]);
function route(w,start,end) {
  const path = w.route(start,end);
  let last = {x:start.x,y:start.y};
  for (const point of path) {
    assert(w.clear(last,point));
    last = point;
  }
  assert.deepEqual(last,{x:end.x,y:end.y});
  if (path.length) path[0].x = -1; // Returned points are detached.
}
for (const m of catalog.list("maps")) {
  const w = makeWorld(catalog,m.id);
  for (const p of m.points) for (const q of m.points) route(w,p,q);
}
route(world,a,b);
route(world,b,a);
const split = copy(deep);
split.maps[0].blocks = [{id:"thin",rect:[400,0,400.001,640]}];
const divided = makeWorld(makeCatalog([camp,split]),"bunker4");
assert.deepEqual(divided.route(a,b),[]);
assert(divided.move(a,650,0).x < 400);
split.maps[0].blocks[0].rect = [300,240,960,270];
const u = makeWorld(makeCatalog([camp,split]),"bunker4");
route(u,{x:520,y:220},{x:620,y:280});
const enemy = makeActor(catalog.get("enemies","crawler"),world.map.points[1]);
let hits = 0;
for (let i=0;i<1200;i++) {
  const s = enemy.tick(1/60,{world,target:a});
  assert(!world.blocked(s.x,s.y));
  if (s.action?.type === "attack") { hits++; assert(world.clear(s,a)); }
}
assert(hits > 0);
console.log("PASS catalog validation, linked maps, collision, paths and pursuit on the example maps");
