"use strict";

// The browser build wraps all Station modules in a single private scope.
// Existing non-Nova hosts may load this same station.js and call create().
function createStation(packs, platform, savePrefix = "") {
  const catalog = makeCatalog(packs);
  const worlds = new Map();
  function world(id) {
    if (!worlds.has(id)) worlds.set(id, makeWorld(catalog, id));
    return worlds.get(id);
  }
  // Keep standalone hosts and legacy projects on their original keys.
  function saves(options) {
    const key = options?.key;
    if (!savePrefix || typeof key !== "string" || !key.trim()) return makeSaves(options);
    return makeSaves({...options, key: savePrefix + key}, true);
  }
  return Object.freeze({
    catalog, world, actor: makeActor, saves,
    power: makePower(platform), connect: connectStation,
  });
}
globalThis.OPStation = Object.freeze({
  version: "0.5.0-stationcat.1", catalog: makeCatalog, create: createStation,
});
