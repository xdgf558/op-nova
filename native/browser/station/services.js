"use strict";

// An eligibility response is a point-in-time read. Never cache it as ownership.
function makePower(platform) {
  const pending = new Map();
  let off, identity, disposed = false;
  const result = status => Object.freeze({ status, unlocked: status === "unlocked" });
  function invalidate() {
    for (const ticket of pending.values()) ticket.finish(result("invalidated"));
    pending.clear();
  }

  async function query(price, ticket) {
    const current = () => pending.get(price) === ticket && platform.identity() === identity;
    let status = "failed";
    try {
      const supported = await platform.call("isSupport", "getChargeUnlock");
      if (!current()) return;
      if (supported !== true) status = supported === false ? "unsupported" : "failed";
      else {
        const response = await platform.call("getChargeUnlock", { minPrice: price });
        if (response?.status === "ok") {
          const unlocked = response.data?.unlocked;
          if (typeof unlocked === "boolean") status = unlocked ? "unlocked" : "locked";
        } else if (response?.status === "unsupported") status = "unsupported";
        else if (["denied", "unauthorized", "not_logged_in"].includes(response?.status)) status = "login";
      }
    } catch {
      // A failed capability check or timeout grants nothing.
    } finally {
      try {
        if (!current()) status = "invalidated";
      } catch {
        status = "failed";
      }
      if (pending.get(price) === ticket) pending.delete(price);
      ticket.finish(result(status));
    }
  }

  function check(minPrice) {
    if (disposed) return Promise.resolve(result("invalidated"));
    if (!Number.isSafeInteger(minPrice) || minPrice <= 0) return Promise.resolve(result("failed"));
    try {
      const id = platform?.identity?.();
      if (id !== identity) {
        invalidate();
        identity = id;
      }
      if (id == null || !platform.available("getChargeUnlock") || !platform.available("isSupport")) {
        return Promise.resolve(result("unsupported"));
      }
      // Toy notifications refer to the last queried tier. They invalidate all
      // pending checks but cannot unlock any particular tier.
      if (!off && platform.available("onChargeUnlockChange")) {
        off = platform.subscribe("onChargeUnlockChange", invalidate);
      }
      const existing = pending.get(minPrice);
      if (existing) return existing.promise;
      const ticket = {};
      ticket.promise = new Promise(resolve => { ticket.finish = resolve; });
      pending.set(minPrice, ticket);
      query(minPrice, ticket);
      return ticket.promise;
    } catch {
      return Promise.resolve(result("failed"));
    }
  }

  function dispose() {
    if (disposed) return;
    disposed = true;
    invalidate();
    off?.();
  }
  return Object.freeze({ check, invalidate, dispose });
}

// The host supplies an already authenticated transport for exactly one world.
// Both replies and pushed full snapshots pass the same monotonic revision gate.
function connectStation(transport) {
  const worldId = transport?.worldId;
  const token = v => typeof v === "string" && v.trim().length > 0;
  if (!token(worldId) || typeof transport.send !== "function" || typeof transport.subscribe !== "function") {
    throw new TypeError("Expected a worldId, send and subscribe");
  }
  let closed = false, snapshot = null;
  const listeners = new Set(), pending = new Map();

  function copy(value) {
    if (!value || typeof value !== "object" || Array.isArray(value)) throw new TypeError("Expected JSON object");
    const json = JSON.stringify(value, function (key, v) {
      if (this[key] !== v) throw new TypeError("Lossy station JSON");
      if (v === null || typeof v === "string" || typeof v === "boolean" || Number.isFinite(v)) return v;
      if (typeof v === "object" && (Array.isArray(v) || Object.prototype.toString.call(v) === "[object Object]")) {
        return v;
      }
      throw new TypeError("Invalid station JSON");
    });
    return JSON.parse(json, (_, v) => Object.freeze(v));
  }

  function accept(packet) {
    if (closed) return null;
    if (!token(packet?.worldId)) throw new TypeError("Missing snapshot worldId");
    if (packet.worldId !== worldId) return null;
    const revision = packet.revision;
    if (!Number.isSafeInteger(revision) || revision < 0) throw new TypeError("Invalid snapshot revision");
    if (snapshot && revision <= snapshot.revision) return null;
    const next = Object.freeze({ worldId, revision, state: copy(packet.state) });
    snapshot = next;
    for (const fn of listeners) {
      if (snapshot !== next || closed) break;
      fn(next);
    }
    return next;
  }
  const off = transport.subscribe(accept);
  if (typeof off !== "function") throw new TypeError("Transport must provide an unsubscribe function");

  function subscribe(fn) {
    if (closed) throw new Error("Station disconnected");
    if (typeof fn !== "function") throw new TypeError("Expected a snapshot listener");
    listeners.add(fn);
    return () => listeners.delete(fn);
  }
  function send(intent) {
    if (closed) return Promise.reject(new Error("Station disconnected"));
    try {
      const { id, type, payload } = intent;
      if (!token(id) || !token(type)) throw new TypeError("Invalid intent id or type");
      const data = copy(payload);
      const same = pending.get(id);
      if (same) {
        if (same.type !== type || JSON.stringify(same.data) !== JSON.stringify(data)) {
          throw new Error("Conflicting intent id");
        }
        return same.promise;
      }
      const request = Object.freeze({ worldId, id, type, payload: data, baseRevision: snapshot?.revision ?? null });
      const promise = Promise.resolve().then(() => {
        if (closed) throw new Error("Station disconnected");
        return transport.send(request);
      }).then(accept).finally(() => pending.delete(id));
      pending.set(id, { type, data, promise });
      return promise;
    } catch (err) {
      return Promise.reject(err);
    }
  }
  function disconnect() {
    if (closed) return;
    closed = true;
    listeners.clear();
    pending.clear();
    snapshot = null;
    try { off(); } finally { transport.disconnect?.(); }
  }
  return Object.freeze({ send, subscribe, disconnect, get snapshot() { return snapshot; } });
}

if (typeof module !== "undefined" && module.exports) module.exports = { makePower, connectStation };
