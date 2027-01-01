"use strict";
// Offline rules and input regression for the editable script, no DOM required.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const load = new Function('"use strict";\n' +
  fs.readFileSync(require.resolve("../../examples/harbor-shift/main.js"), "utf8") +
  "\nreturn {frame,replay,PORTS,MOVES,GOAL,RESTOCK};");

const { replay, PORTS, MOVES, GOAL, RESTOCK } = load();
assert.equal(replay([3, 3]), null);
assert.equal(replay([4]), null);
// Enumerate the subsets of ports. All pickups may be done before shipping,
// so the minimum cost of each subset is the sum of the three deficits and
// its delivery count. Also run each candidate through the actual solver.
const wins = [];
for (let mask = 0; mask < 2 ** PORTS.length; mask++) {
  const need = [-1, -1, -1], ship = [], picks = [];
  let total = 0;
  PORTS.forEach((p, i) => {
    if (!(mask & (1 << i))) return;
    ship.push(i + 3);
    total += p.pay;
    p.need.forEach((n, k) => need[k] += n);
  });
  need.forEach((n, k) => {
    for (let i = 0; i < n; i += RESTOCK) picks.push(k);
  });
  const actions = picks.concat(ship);
  assert.equal(replay(actions).coins, total);
  if (actions.length <= MOVES && total >= GOAL) wins.push(total);
}
assert.equal(wins.length, 10);
assert.equal(Math.max(...wins), 113);

function session(raw, writable = true) {
  const { frame } = load();
  const text = [], sounds = [], writes = [], end = [];
  const g = {
    width: 1280, height: 720, capabilities: { audio: true, persistentSaves: true },
    text(label, x, y) { text.push({label, x, y}); },
    load(key) { assert.equal(key, "harbor"); return raw; },
    save(key, data) {
      assert.equal(key, "harbor");
      writes.push(JSON.stringify(data));
      return writable;
    },
    sfx(key) { sounds.push(key); },
    finish(ok, summary, language, restart) { end.push({ok, summary, language, restart}); },
  };
  for (const key of ["rect","strokeRect","gradient","circle","ring","line","poly"]) {
    g[key] = (...args) => args.flat().forEach(x => assert(typeof x === "string" || Number.isFinite(x)));
  }
  const step = (key, pt) => {
    text.length = 0;
    frame(1 / 60, {hit: key ? {[key]:true} : {}, click: !!pt, mx:pt?.x || 0, my:pt?.y || 0}, g);
    return text;
  };
  const find = label => {
    const pt = text.find(item => item.label === label);
    assert(pt, JSON.stringify({label, text}));
    return pt;
  };
  step();
  return { g, find, step, text, sounds, writes, end };
}

const s = session(null);
s.step("w"); // short stock, no cost
s.find("还缺 鲜鱼 ×1");
s.step("u");
assert.deepEqual(s.writes, []);
s.step("q");
s.step("q");
assert.deepEqual(s.sounds, ["ship"]);
s.step("m");
s.step("2");
s.step("u");
s.step("m");
s.step("l");
s.step("2");
assert.deepEqual(s.sounds, ["ship", "load"]);
const restored = session(s.writes.at(-1));
restored.find("Harbor Shift");
restored.find("12 / 90");
restored.find("Moves  10");
const safeArea = {left: 24, top: 33, right: 41, bottom: 17};
const cases = [[390,844], [844,390], [1280,720], [720,1280], [440,440], [390,300], [1280,1024]];
for (const [width, height] of cases) {
  Object.assign(restored.g, {width, height, viewport:{safeArea}});
  restored.step("right");
  restored.find("2 / 2");
  restored.step("left");
  for (const {label,x,y} of restored.text) {
    assert(x >= safeArea.left && x <= width-safeArea.right && y >= safeArea.top &&
      y <= height-safeArea.bottom, JSON.stringify({label,x,y,width,height}));
  }
  restored.step(null,restored.find("Tea  +2"));
  restored.find("Moves  9");
  restored.step(null,restored.find("Undo  U"));
  restored.find("Moves  10");
}
for (const bad of ["{", "null", "[]", ...[
  {v: 2}, {best: -3}, {best: 500}, {actions:[3,3]}, {actions:[4]}, {actions:[-1]}, {page:2},
  {actions:Array(12).fill(0)}, {actions:"0"}, {muted: 0}, {lang:"unknown"},
].map(changes => JSON.stringify({...JSON.parse(s.writes.at(-1)), ...changes}))]) {
  const damaged = session(bad);
  damaged.step("q");
  damaged.find("旧存档已保留 · 本局不保存");
  assert.equal(damaged.writes.length, 0);
}
const blocked = session(null, false);
for (let i=0; i<12; i++) blocked.step("1");
assert.deepEqual(blocked.end, [{ok:false, summary:"0 / 90  ·  未保存", language:"zh", restart:"session"}]);
console.log("Harbor Shift: 64 contract sets, 10 winners, best 113, safe areas, undo and save recovery passed.");
