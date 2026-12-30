"use strict";

const assert = require("node:assert/strict");
const { makePower, connectStation } = require("../../native/browser/station/services.js");

async function powerTests() {
  let id = {}, listener, stop = 0, supported = true, answer;
  const calls = [];
  const platform = {
    identity: () => id,
    available: name => ["isSupport", "getChargeUnlock", "onChargeUnlockChange"].includes(name),
    subscribe(name, fn) {
      assert.equal(name, "onChargeUnlockChange");
      listener = fn;
      return () => stop++;
    },
    call(name, data) {
      if (name === "isSupport") {
        assert.equal(data, "getChargeUnlock");
        return supported;
      }
      assert.equal(name, "getChargeUnlock");
      calls.push(data.minPrice);
      return answer(data.minPrice);
    },
  };
  const power = makePower(platform);
  const denied = (r, status) => assert.deepEqual(r, { status, unlocked: false });
  assert.equal(listener, undefined);
  denied(await makePower().check(600), "unsupported");
  for (const invalid of [-1, 0, "600", 1.2, null]) denied(await power.check(invalid), "failed");
  supported = false;
  denied(await power.check(600), "unsupported");
  supported = {};
  denied(await power.check(600), "failed");
  assert.deepEqual(calls, []);
  supported = true;
  const ok = flag => ({ status: "ok", data: { unlocked: flag } });
  answer = price => ok(price === 600);
  const a = power.check(600);
  assert.equal(a, power.check(600));
  const b = power.check(3000);
  assert.deepEqual(await a, { status: "unlocked", unlocked: true });
  assert(Object.isFrozen(await a));
  denied(await b, "locked");
  assert.deepEqual(calls, [600, 3000]);
  for (const [reply, status] of [[ok(1), "failed"], [{}, "failed"], [null, "failed"],
    [{status: "not_logged_in"}, "login"], [{status: "unsupported"}, "unsupported"],
    [{status: "denied", data: { unlocked: true }}, "login"]]) {
    answer = () => reply;
    denied(await power.check(600), status);
  }
  answer = () => { throw Error("timeout"); };
  denied(await power.check(600), "failed");
  let resolve;
  answer = () => new Promise(done => { resolve = done; });
  const old = power.check(600);
  await Promise.resolve();
  id = {};
  resolve(ok(true));
  denied(await old, "invalidated");
  const changed = power.check(600);
  await Promise.resolve();
  listener(ok(true));
  denied(await changed, "invalidated");
  resolve(ok(true));
  const fresh = power.check(600);
  await Promise.resolve();
  assert.equal(power.check(600), fresh);
  resolve(ok(false));
  denied(await fresh, "locked");
  const switching = power.check(600);
  power.invalidate();
  denied(await switching, "invalidated");
  const last = power.check(600);
  power.dispose();
  power.dispose();
  denied(await last, "invalidated");
  denied(await power.check(600), "invalidated");
  assert.equal(stop, 1);
}

async function stationTests() {
  let push, off = 0, stops = 0;
  const messages = [];
  const station = connectStation({
    worldId: "north",
    subscribe(fn) { push = fn; return () => off++; },
    send(request) {
      return new Promise((resolve, reject) => messages.push({ request, resolve, reject }));
    },
    disconnect() { stops++; },
  });
  const applied = [];
  const cancel = station.subscribe(s => applied.push(s.revision));
  const packet = revision => ({ revision, worldId: "north", state: { inventory: [10] } });
  const intent = id => ({ id, type: "move", payload: { x: 22 } });
  assert.equal(station.snapshot, null);
  assert.equal(messages.length, 0);
  const initial = packet(0);
  push(initial);
  initial.state.inventory[0] = 99;
  assert(Object.isFrozen(station.snapshot.state.inventory));
  assert.equal(station.snapshot.state.inventory[0], 10);
  for (const bad of [null, {}, packet(1.2), packet(-1), packet("1"), { ...packet(3), state: null },
    { ...packet(3), state: { x: NaN } }, { ...packet(3), state: { toJSON: () => [] } }]) assert.throws(() => push(bad));
  assert.equal(station.snapshot.revision, 0);
  await assert.rejects(station.send(intent("")));
  const req = intent("a");
  const a = station.send(req);
  assert.equal(a, station.send(intent("a")));
  req.payload.x = 90;
  await assert.rejects(station.send(req), /Conflicting/);
  const b = station.send(intent("b"));
  await Promise.resolve();
  assert.equal(messages.length, 2);
  assert.deepEqual(messages[0].request, { ...intent("a"), worldId: "north", baseRevision: 0 });
  assert.equal(station.snapshot.revision, 0);
  messages[1].resolve(packet(3));
  assert.equal((await b).revision, 3);
  messages[0].resolve(packet(2));
  assert.equal(await a, null);
  push(packet(3));
  push({ ...packet(4), worldId: "south" });
  assert.deepEqual(applied, [0, 3]);
  cancel();
  push(packet(4));
  assert.deepEqual(applied, [0, 3]);
  assert.equal(station.snapshot.revision, 4);
  const failed = station.send(intent("c"));
  await Promise.resolve();
  messages[2].reject(Error("offline"));
  await assert.rejects(failed, /offline/);
  const retry = station.send(intent("c"));
  await Promise.resolve();
  station.disconnect();
  station.disconnect();
  messages[3].resolve(packet(5));
  assert.equal(await retry, null);
  push(packet(6));
  assert.equal(station.snapshot, null);
  await assert.rejects(station.send(intent("d")), /disconnected/);
  assert.deepEqual([off, stops], [1, 1]);
}

(async () => {
  await powerTests();
  await stationTests();
  console.log("PASS Station services: entitlement checks, identity races, snapshots, intent replay and disconnection");
})().catch(error => { console.error(error); process.exitCode = 1; });
