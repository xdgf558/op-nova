"use strict";

// The exporter runs this same validator in QuickJS before writing any game files.
// Keep the format independent of the DOM, the renderer and any host SDK.
function makeCatalog(packs) {
  const names = ["maps", "weapons", "enemies", "npcs", "rewards"];
  const byType = new Map(names.map(key => [key, new Map()]));
  const links = [], loaded = new Set();
  const fail = (path, why) => { throw new TypeError(path + ": " + why); };
  const array = (a, path, max = 4096) => {
    if (!Array.isArray(a) || a.length > max) fail(path, "expected array, at most " + max);
    return a;
  };
  const fields = (v, path, allowed) => {
    if (!v || typeof v !== "object" || Array.isArray(v)) fail(path, "expected object");
    for (const k of Object.keys(v)) {
      if (!allowed.includes(k)) fail(path + "." + k, "unknown field");
    }
    if ("data" in v && (!v.data || typeof v.data !== "object" || Array.isArray(v.data))) {
      fail(path + ".data", "expected object");
    }
  };
  const id = (value, path, seen) => {
    if (typeof value !== "string" || !/^[a-zA-Z][a-zA-Z0-9_-]{0,47}$/.test(value) ||
        value === "prototype" || value === "constructor") fail(path, "invalid id");
    if (seen?.has(value)) fail(path, "duplicate id " + value);
    seen?.add(value);
  };
  const label = (s, path, cap = 80) => {
    if (typeof s !== "string" || !s.trim() || s.length > cap) fail(path, "invalid text");
  };
  const positive = (v, path, integer = false) => {
    if (!Number.isFinite(v) || v <= 0 || (integer && !Number.isSafeInteger(v))) {
      fail(path, integer ? "expected positive integer" : "expected positive number");
    }
  };
  const link = (table, ref, path) => {
    id(ref, path);
    links.push({table, ref, path});
  };
  function xy(x, y, path, bounds) {
    if (!Number.isFinite(x) || !Number.isFinite(y) || Math.max(Math.abs(x), Math.abs(y)) > 100000) {
      fail(path, "invalid coordinate");
    }
    if (bounds && (x < bounds[0] || y < bounds[1] || x > bounds[2] || y > bounds[3])) {
      fail(path, "outside map bounds");
    }
  }
  function rect(a, path, bounds) {
    if (!Array.isArray(a) || a.length !== 4) fail(path, "expected [left,top,right,bottom]");
    xy(a[0], a[1], path, bounds);
    xy(a[2], a[3], path, bounds);
    if (a[0] >= a[2] || a[1] >= a[3]) fail(path, "empty or inverted rectangle");
  }
  function validateMap(m, path) {
    rect(m.bounds, path + ".bounds");
    const seen = new Set();
    array(m.blocks, path + ".blocks", 512).forEach((b, i) => {
      const p = path + ".blocks[" + i + "]";
      fields(b, p, ["id", "rect", "kind", "data"]);
      id(b.id, p + ".id", seen);
      rect(b.rect, p + ".rect", m.bounds);
      if ("kind" in b && !["wall", "building", "rock"].includes(b.kind)) fail(p, "unknown block kind");
    });
    function free(x, y, p) {
      xy(x, y, p, m.bounds);
      const hit = m.blocks.find(({rect: [l,t,r,b]}) => l <= x && x <= r && t <= y && y <= b);
      if (hit) fail(p, "inside block " + hit.id);
    }
    if (!Array.isArray(m.spawn) || m.spawn.length !== 2) fail(path + ".spawn", "expected [x,y]");
    free(...m.spawn, path + ".spawn");
    const types = new Map([["npc","npcs"], ["enemy","enemies"], ["loot","rewards"]]);
    array(m.points, path + ".points").forEach((point, i) => {
      const p = path + ".points[" + i + "]";
      fields(point, p, ["id", "kind", "x", "y", "ref", "target", "data"]);
      id(point.id, p + ".id", seen);
      free(point.x, point.y, p);
      if (point.kind === "portal") link("maps", point.target, p + ".target");
      else if (types.has(point.kind)) link(types.get(point.kind), point.ref, p + ".ref");
      else if (point.kind !== "marker") fail(p, "unknown point kind");
      if ("ref" in point && !types.has(point.kind)) fail(p, "unexpected ref");
      if ("target" in point && point.kind !== "portal") fail(p, "unexpected target");
    });
  }
  const columns = {
    maps: ["bounds", "spawn", "blocks", "points"],
    weapons: ["damage", "cooldown", "range", "capacity", "ammo"],
    enemies: ["hp", "speed", "damage", "range", "cooldown", "reward"],
    npcs: ["role", "dialogue", "speed"],
    rewards: ["items", "weapon"],
  };
  function entry(kind, row, path) {
    fields(row, path, ["id","name","data", ...columns[kind]]);
    id(row.id, path + ".id");
    const table = byType.get(kind);
    if (table.has(row.id)) fail(path, "duplicate " + kind + " id " + row.id);
    table.set(row.id, row);
    path += "(" + row.id + ")";
    label(row.name, path + ".name");
    if (kind === "maps") validateMap(row, path);
    if (kind === "weapons" || kind === "enemies") {
      for (const k of ["damage", "cooldown", "range"]) positive(row[k], path + "." + k);
      if (kind === "enemies") {
        positive(row.hp, path + ".hp");
        positive(row.speed, path + ".speed");
        if ("reward" in row) link("rewards", row.reward, path + ".reward");
      } else {
        if ("capacity" in row) positive(row.capacity, path + ".capacity", true);
        if ("ammo" in row) id(row.ammo, path + ".ammo");
      }
    }
    if (kind === "npcs") {
      if (!["guard","scout","medic","engineer","trader"].includes(row.role)) fail(path, "unknown role");
      if ("speed" in row) positive(row.speed, path + ".speed");
      if ("dialogue" in row) array(row.dialogue, path + ".dialogue").forEach((s, i) => label(s, path + ".dialogue[" + i + "]", 1024));
    }
    if (kind === "rewards") {
      const seen = new Set();
      array(row.items, path + ".items").forEach((item, i) => {
        const p = path + ".items[" + i + "]";
        fields(item, p, ["id", "qty"]);
        id(item.id, p + ".id", seen);
        positive(item.qty, p + ".qty", true);
      });
      if ("weapon" in row) link("weapons", row.weapon, path + ".weapon");
      else if (!row.items.length) fail(path, "empty reward");
    }
  }
  function freeze(value) {
    if (value && typeof value === "object") {
      Object.values(value).forEach(freeze);
      Object.freeze(value);
    }
    return value;
  }
  if (!array(packs, "content", 64).length) fail("content", "no packs");
  const copy = JSON.parse(JSON.stringify(packs, (key, v) => {
    if (typeof v === "number" && !Number.isFinite(v)) fail(key, "non-finite number");
    return v;
  }));
  copy.forEach((pack, i) => {
    const path = "content[" + i + "]";
    fields(pack, path, ["schema","id","data", ...names]);
    if (pack.schema !== 1) fail(path, "expected schema 1");
    id(pack.id, path + ".id", loaded);
    for (const kind of names) if (kind in pack) {
      const p = path + "(" + pack.id + ")." + kind;
      array(pack[kind], p).forEach((row, index) => entry(kind, row, p + "[" + index + "]"));
    }
  });
  for (const {table, ref, path} of links) {
    if (!byType.get(table).has(ref)) fail(path, "unknown " + table + " reference " + ref);
  }
  freeze(copy);
  const lists = new Map([...byType].map(([k,m]) => [k, Object.freeze([...m.values()])]));
  return Object.freeze({
    packs: Object.freeze([...loaded]),
    list(key) { if (!lists.has(key)) fail(key, "unknown table"); return lists.get(key); },
    get(key, id) {
      const row = byType.get(key)?.get(id);
      if (!row) fail(key, "unknown id " + id);
      return row;
    },
  });
}

if (typeof module !== "undefined" && module.exports) module.exports = {makeCatalog};
