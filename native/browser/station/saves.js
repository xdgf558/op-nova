"use strict";

// One synchronous storage slot. Migration is pure with respect to storage:
// the game chooses when a loaded save is ready to replace its predecessor.
function makeSaves({ version, migrations = {}, validate, storage, key }) {
  const validVersion = n => Number.isSafeInteger(n) && n >= 0;
  const own = (obj, k) => Object.prototype.hasOwnProperty.call(obj, k);
  if (!validVersion(version)) throw new TypeError("Invalid save version");
  if (typeof validate !== "function") throw new TypeError("Missing save validator");
  if (!migrations || typeof migrations !== "object") throw new TypeError("Invalid migrations");

  // JSON.stringify silently drops undefined, converts NaN to null, and runs
  // toJSON hooks. Accept only JSON trees and detach each callback's input.
  function copy(value, ancestors = new Set()) {
    if (value === null || typeof value === "boolean" || typeof value === "string") return value;
    if (Number.isFinite(value)) return value;
    if (typeof value !== "object") throw new TypeError("Invalid JSON in save");
    if (ancestors.has(value)) throw new TypeError("Cyclic save data");
    const array = Array.isArray(value);
    const proto = Object.getPrototypeOf(value);
    if (!array && proto !== null && Object.getPrototypeOf(proto) !== null) {
      throw new TypeError("Expected plain JSON save data");
    }
    ancestors.add(value);
    const entries = [];
    for (const k of Reflect.ownKeys(value)) {
      if (array && k === "length") continue;
      const d = Object.getOwnPropertyDescriptor(value, k);
      if (typeof k !== "string" || !d.enumerable || !own(d, "value") ||
          (array && k !== String(entries.length))) {
        throw new TypeError("Invalid JSON property in save");
      }
      entries.push([k, copy(d.value, ancestors)]);
    }
    ancestors.delete(value);
    if (array && value.length !== entries.length) throw new TypeError("Sparse array in save");
    return array ? entries.map(pair => pair[1]) : Object.fromEntries(entries);
  }

  function sync(result) {
    if (result && typeof result.then === "function") {
      Promise.resolve(result).catch(() => {});
      throw new TypeError("Save callbacks must be synchronous");
    }
    return result;
  }

  function checked(data) {
    // A validator should only inspect its argument. A mistaken mutation must
    // neither change the returned value nor become part of the saved bytes.
    if (sync(validate(copy(data))) !== true) throw new Error("Invalid save data for version " + version);
    return { version, data };
  }

  function migrate(raw) {
    const parsed = copy(typeof raw === "string" ? JSON.parse(raw) : raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
      throw new TypeError("Invalid save envelope");
    }
    let from = 0, data = parsed;
    if (own(parsed, "version")) {
      from = parsed.version;
      if (!validVersion(from) || !own(parsed, "data") || Object.keys(parsed).length !== 2) {
        throw new TypeError("Invalid save envelope");
      }
      if (from > version) throw new Error("Future save version " + from);
      data = parsed.data;
    }
    for (; from < version; from++) {
      if (!own(migrations, from) || typeof migrations[from] !== "function") {
        throw new Error("Missing save migration from version " + from);
      }
      const upgrade = migrations[from];
      data = copy(sync(upgrade(data)));
    }
    return checked(data);
  }

  function load() {
    if (!storage || typeof key !== "string" || !key.trim()) {
      throw new Error("Save storage and a non-empty key are required");
    }
    const raw = sync(storage.getItem(key));
    // Empty strings, truncated JSON and corrupt envelopes must block a write.
    return raw === null ? null : migrate(raw);
  }

  function save(data) {
    const next = checked(copy(data));
    const encoded = JSON.stringify(next);
    load(); // Re-read just before committing, even if the caller loaded earlier.
    if (sync(storage.setItem(key, encoded)) === false) throw new Error("Save write refused");
    return next;
  }

  return Object.freeze({ migrate, load, save });
}

if (typeof module !== "undefined" && module.exports) module.exports = { makeSaves };
