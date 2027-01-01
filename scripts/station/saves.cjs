"use strict";
const assert = require("node:assert/strict");
const { makeSaves } = require("../../native/browser/station/saves.js");

const key = "station";
let raw = null, writes = 0;
const storage = {
  getItem(k) { assert.equal(k, key); return raw; },
  setItem(k, text) { assert.equal(k, key); writes++; raw = text; },
};
const legacy = { day: 6, dens: [{ found: true }, {}, { boss: false }] };
const migrations = {
  0(d) {
    d.dens = Object.fromEntries(d.dens.map((state, i) => ["b" + (i + 1), state]));
    return d;
  },
  1(d) { d.dens.b4 = { visited: false }; return d; },
};
function validate(d) {
  return Number.isInteger(d.day) && d.day > 0 && typeof d.dens?.b4?.visited === "boolean";
}
const opts = { version: 2, migrations, validate, storage, key };
const slot = makeSaves(opts);
const snapshot = JSON.stringify(legacy);
const current = { version: 2, data: { day: 6, dens: {
  b1: { found: true }, b2: {}, b3: { boss: false }, b4: { visited: false },
} } };
assert.equal(slot.load(), null);
assert.deepEqual(slot.migrate(legacy), current);
assert.deepEqual(slot.migrate({ version: 0, data: legacy }), current);
assert.equal(JSON.stringify(legacy), snapshot);
assert.deepEqual(slot.migrate(current), current);
const detached = makeSaves({ version: 2, migrations, validate });
assert.deepEqual(detached.migrate(snapshot), current);
assert.throws(() => detached.load());
assert.throws(() => detached.save(current.data));
raw = snapshot;
assert.deepEqual(slot.load(), current);
assert.equal(raw, snapshot);
assert.equal(writes, 0);
const result = slot.save(current.data);
assert.deepEqual(result, current);
assert.equal(writes, 1);
result.data.dens.b1.found = false;
assert.deepEqual(slot.load(), current);
assert.equal(current.data.dens.b1.found, true);

for (const damaged of [
  "", "{", "null", "false", "[]", '"oops"', '{"version":2}', '{"version":-1,"data":{}}',
  '{"version":1.5,"data":{}}', '{"version":"2","data":{}}', '{"version":2,"data":{}}',
  JSON.stringify({ version: 3, data: current.data }), JSON.stringify({ ...current, unexpected: 1 }),
]) {
  raw = damaged;
  assert.throws(() => slot.load());
  assert.throws(() => slot.save(current.data));
  assert.equal(raw, damaged);
}
raw = snapshot;
for (const overrides of [
  { migrations: { 0: migrations[0] } },
  { migrations: Object.create(migrations) },
  { migrations: { ...migrations, 1: () => { throw Error("migration"); } } },
  { migrations: { ...migrations, 1: async d => d } },
  { validate: () => 1 }, { validate: async () => true },
]) {
  const bad = makeSaves({ ...opts, ...overrides });
  assert.throws(() => bad.load());
  assert.throws(() => bad.save(current.data));
}
const recursive = {};
recursive.self = recursive;
for (const extra of [
  undefined, NaN, Infinity, new Date(), new Set(), new Array(2), recursive, () => 1,
  { get x() { assert.fail("getter called"); } }, { toJSON() { assert.fail("toJSON called"); } },
]) assert.throws(() => slot.save({ ...current.data, extra }), TypeError);
assert.throws(() => slot.save({ ...current.data, day: -1 }));
assert.equal(writes, 1);
assert.equal(raw, snapshot);
for (const method of ["getItem", "setItem"]) {
  const failure = Error(method);
  const faulty = makeSaves({ ...opts, storage: { ...storage, [method]() { throw failure; } } });
  assert.throws(() => faulty.save(current.data), error => error === failure);
  assert.equal(raw, snapshot);
}
assert.throws(() => makeSaves({ ...opts, version: -1 }));
assert.throws(() => makeSaves({ version: 0 }));
const zero = makeSaves({ version: 0, validate: () => true });
const special = zero.migrate('{"__proto__":{"safe":true},"day":1}');
assert.equal(special.data.safe, undefined);
assert.deepEqual(special.data.__proto__, { safe: true });
assert.equal(writes, 1);
assert.throws(() => makeSaves({ ...opts, validate: async () => true }).save(current.data), /synchronous/);
assert.throws(() => makeSaves({ ...opts, migrations: { 0: async () => { throw Error("not sync"); } } }).migrate(legacy), /synchronous/);
assert.throws(() => makeSaves({ ...opts, storage: { getItem: () => null, setItem: () => false } }).save(current.data), /refused/);
{
  let value=null;
  const options={...opts,storage:{getItem(){return value;},setItem(k,s){value=s;}}};
  const first=makeSaves(options,true), second=makeSaves(options,true);
  assert.equal(first.load(),null);
  assert.equal(second.load(),null);
  first.save(current.data);
  const prior=value;
  assert.throws(()=>second.save({...current.data,day:7}),/changed/);
  assert.equal(value,prior);
  assert.deepEqual(second.load(),current);
  second.save({...current.data,day:8});
  second.save({...current.data,day:9});
  assert.throws(()=>first.save(current.data),/changed/);
  value=null;
  assert.throws(()=>second.save(current.data),/changed/);
  assert.equal(value,null);
}
console.log("Save migration, fourth bunker, JSON isolation, previous save and failure checks passed.");
