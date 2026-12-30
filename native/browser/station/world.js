"use strict";

// Point navigation on an immutable map. Rectangles include their edges.
// Use expanded rectangles for characters that require additional clearance.
function makeWorld(catalog, mapId) {
  const map = catalog.get("maps", mapId);
  const [left, top, right, bottom] = map.bounds;
  const rects = map.blocks.map(b => b.rect);
  const clamp = (n, lo, hi) => Math.max(lo, Math.min(hi, n));
  const blocked = (x, y) => !Number.isFinite(x) || !Number.isFinite(y) ||
    x < left || x > right || y < top || y > bottom ||
    rects.some(r => x >= r[0] && y >= r[1] && x <= r[2] && y <= r[3]);
  // Slab intersection, including tangents. Never skip thin walls on a long step.
  function clear(a, b) {
    if (blocked(a.x, a.y) || blocked(b.x, b.y)) return false;
    const dx = b.x - a.x, dy = b.y - a.y;
    for (const r of rects) {
      let enter = 0, exit = 1;
      if (dx === 0) {
        if (a.x < r[0] || a.x > r[2]) continue;
      } else {
        const x1 = (r[0] - a.x) / dx, x2 = (r[2] - a.x) / dx;
        enter = Math.max(enter, Math.min(x1, x2));
        exit = Math.min(exit, Math.max(x1, x2));
      }
      if (enter > exit) continue;
      if (dy === 0) {
        if (a.y < r[1] || a.y > r[3]) continue;
      } else {
        const y1 = (r[1] - a.y) / dy, y2 = (r[3] - a.y) / dy;
        enter = Math.max(enter, Math.min(y1, y2));
        exit = Math.min(exit, Math.max(y1, y2));
      }
      if (enter <= exit) return false;
    }
    return true;
  }
  function move(a, dx, dy) {
    if (blocked(a.x, a.y) || !Number.isFinite(dx) || !Number.isFinite(dy)) {
      throw new RangeError("Invalid movement in " + mapId);
    }
    const b = {x:clamp(a.x + dx, left, right), y:clamp(a.y + dy, top, bottom)};
    if (clear(a, b)) return b;
    let lo = 0, hi = 1, last = {x:a.x, y:a.y};
    for (let i = 0; i < 24; i++) {
      const t = (lo + hi) / 2;
      const p = {x:a.x + (b.x - a.x) * t, y:a.y + (b.y - a.y) * t};
      if (clear(a, p)) { lo = t; last = p; } else hi = t;
    }
    return last;
  }

  // Split free space at obstacle edges. Adjacent cells share a passable
  // vertical interval. Build this graph once, only for nontrivial routes.
  let cells;
  function build() {
    const sorted = rects.slice().sort((a,b) => a[1] - b[1]);
    const xs = [...new Set([left,right,...rects.flatMap(r => [r[0],r[2]])])].sort((a,b) => a-b);
    cells = [];
    let prev = [];
    for (let i = 1; i < xs.length; i++) {
      const l = xs[i-1], r = xs[i], next = [];
      const add = (t,b) => { if (b > t) next.push({l,r,t,b,edges:[]}); };
      let y = top;
      for (const box of sorted) {
        if (box[2] <= l || box[0] >= r) continue;
        add(y, box[1]);
        y = Math.max(y, box[3]);
      }
      add(y,bottom);
      for (let j = 0, k = 0; j < prev.length && k < next.length;) {
        const a = prev[j], b = next[k];
        const t = Math.max(a.t,b.t), end = Math.min(a.b,b.b);
        if (end > t) {
          const gate = {x:l, y:(t + end) / 2};
          a.edges.push([b,gate]);
          b.edges.push([a,gate]);
        }
        if (a.b <= b.b) j++;
        if (a.b >= b.b) k++;
      }
      cells.push(...next);
      prev = next;
    }
  }
  function route(a, b) {
    if (blocked(a.x,a.y) || blocked(b.x,b.y) || (a.x === b.x && a.y === b.y)) return [];
    const goal = {x:b.x, y:b.y};
    if (clear(a,b)) return [goal];
    if (!cells) build();
    const cell = p => cells.find(c => c.l <= p.x && p.x <= c.r && c.t <= p.y && p.y <= c.b);
    const start = cell(a), end = cell(b);
    if (!start || !end) return [];
    const queue = [start], seen = new Map([[start,null]]);
    for (let i = 0; i < queue.length && !seen.has(end); i++) {
      const current = queue[i];
      for (const [neighbor,gate] of current.edges) {
        if (seen.has(neighbor)) continue;
        seen.set(neighbor, [current,gate]);
        queue.push(neighbor);
      }
    }
    if (!seen.has(end)) return [];
    const path = [goal];
    for (let c = end; c !== start;) {
      const [parent,gate] = seen.get(c);
      // A U-turn can enter and exit on the same edge of this cell.
      // Stay inside it instead of sliding along the closed obstacle edge.
      if (!clear(path[path.length-1], gate)) {
        path.push({x:(c.l+c.r)/2, y:(c.t+c.b)/2});
      }
      path.push({...gate});
      c = parent;
    }
    if (!clear(a,path[path.length-1])) {
      path.push({x:(start.l+start.r)/2, y:(start.t+start.b)/2});
    }
    path.reverse();
    const result = [];
    let last = a;
    for (let i = 0; i < path.length; i++) {
      if (i + 1 < path.length && clear(last,path[i+1])) continue;
      if (!clear(last,path[i])) return [];
      result.push(path[i]);
      last = path[i];
    }
    return result;
  }
  function near(p, radius) {
    return map.points.filter(q => Math.hypot(p.x-q.x,p.y-q.y) <= radius && clear(p,q));
  }
  function portal(id) {
    const point = map.points.find(p => p.id === id && p.kind === "portal");
    if (!point) throw new RangeError("Unknown portal " + id);
    return catalog.get("maps", point.target);
  }
  return Object.freeze({map, blocked, clear, move, route, near, portal});
}

if (typeof module !== "undefined" && module.exports) module.exports = {makeWorld};
