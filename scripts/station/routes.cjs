"use strict";
const assert = require("node:assert/strict");
const {makeCatalog} = require("../../native/browser/station/catalog.js");
const {makeWorld} = require("../../native/browser/station/world.js");

// With integer walls, free unit cells sharing an edge form an independent
// connectivity oracle. Corner-only contact is closed, just like the walls.
let seed = 2026;
function random(n) {
  seed = (Math.imul(1664525,seed) + 1013904223) >>> 0;
  return Math.floor(seed / 4294967296 * n);
}
let reachable = 0, isolated = 0;
for (let test = 0; test < 120; test++) {
  const blocks = Array.from({length:10}, (_,i) => {
    const x = random(14), y = random(14);
    return {id:"m"+i, rect:[x,y,Math.min(14,x+1+random(6)),Math.min(14,y+1+random(6))]};
  });
  const points = [];
  for (let x=.5; x<14; x++) for (let y=.5; y<14; y++) {
    if (!blocks.some(({rect:[a,b,c,d]}) => x>=a && x<=c && y>=b && y<=d)) points.push({x,y});
  }
  if (points.length < 2) continue;
  const map = {id:"map",name:"test",bounds:[0,0,14,14],blocks,points:[],spawn:[points[0].x,points[0].y]};
  const world = makeWorld(makeCatalog([{id:"p",schema:1,maps:[map]}]),"map");
  const island = new Map();
  for (const first of points) {
    if (island.has(first)) continue;
    const queue = [first];
    island.set(first,first);
    for (const a of queue) for (const b of points) {
      if (!island.has(b) && Math.abs(a.x-b.x)+Math.abs(a.y-b.y)===1) {
        queue.push(b);
        island.set(b,first);
      }
    }
  }
  for (let i=0; i<40; i++) {
    const from = points[random(points.length)], to = points[random(points.length)];
    const path = world.route(from,to);
    let pos = from;
    for (const step of path) {
      assert(world.clear(pos,step));
      pos = step;
    }
    const expected = island.get(from) === island.get(to);
    if (expected) reachable++;
    else isolated++;
    assert.equal(pos.x===to.x && pos.y===to.y,expected,JSON.stringify({test,from,to,blocks,path}));
  }
}
assert(reachable > 0 && isolated > 0);
console.log("Seeded paths matched grid connectivity:",reachable,"reachable,",isolated,"isolated");
