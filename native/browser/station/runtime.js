"use strict";

// The browser build wraps all Station modules in a single private scope.
// Existing non-Nova hosts may load this same station.js and call create().
function createStation(packs, platform) {
  const catalog = makeCatalog(packs);
  const worlds = new Map();
  function world(id) {
    if (!worlds.has(id)) worlds.set(id, makeWorld(catalog, id));
    return worlds.get(id);
  }
  return Object.freeze({
    catalog, world, actor: makeActor, saves: makeSaves,
    power: makePower(platform), connect: connectStation,
  });
}
globalThis.OPStation = Object.freeze({
  version: "0.4.0-stationcat.1", catalog: makeCatalog, create: createStation,
});
