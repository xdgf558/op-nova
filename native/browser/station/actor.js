"use strict";

// One catalog entry can spawn many actors. Health, hostility, item transfers
// and effects belong to the game. Only tick() emits an event, never restore().
function makeActor(spec, spawn) {
  const { id, role, speed = 2 } = spec;
  const enemy = role === undefined;
  const sentry = role === "guard" || role === "scout";
  const aid = role === "medic" ? "heal" : role === "engineer" ? "repair" : null;
  const positive = n => Number.isFinite(n) && n > 0;
  const point = p => p && Number.isFinite(p.x) && Number.isFinite(p.y);
  const pos = p => Object.freeze({ x: p.x, y: p.y });
  const distance = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
  if (!point(spawn) || !positive(speed) || (enemy
    ? ![spec.range, spec.damage, spec.cooldown].every(positive)
    : !sentry && !aid && role !== "trader")) throw new TypeError("Invalid actor or spawn");
  const kind = role || "enemy";
  const states = ["idle", "guard", "patrol", "chase", "attack", "assist", "talk", "trade", "alert"];
  let place = pos(spawn), state = sentry ? "guard" : "idle";
  let cooldown = 0, index = 0, held = false, waypoint = null, retry = 0;

  function snapshot() {
    return Object.freeze({ id, kind, ...place, state, cooldown, index, held, waypoint, retry, action: null });
  }
  function restore(s) {
    if (!point(s) || s.id !== id || s.kind !== kind || !states.includes(s.state) ||
        !Number.isSafeInteger(s.index) || s.index < 0 || typeof s.held !== "boolean" ||
        !Number.isFinite(s.cooldown) || s.cooldown < 0 || !Number.isFinite(s.retry) ||
        s.retry < 0 || s.retry > 0.25 || !(s.waypoint === null || point(s.waypoint))) {
      throw new TypeError("Invalid actor snapshot");
    }
    place = pos(s);
    waypoint = s.waypoint && pos(s.waypoint);
    ({ state, cooldown, index, held, retry } = s);
    return snapshot();
  }

  function tick(dt, { world, target, patrol = [], interact = false, assist = false,
                      threat = false, reach = 1.5 }) {
    if (!Number.isFinite(dt) || dt < 0 || !positive(reach) || !Array.isArray(patrol) ||
        (target != null && !point(target)) || world.blocked(place.x, place.y)) {
      throw new TypeError("Invalid actor step or position");
    }
    if (!dt) return snapshot();
    const watch = sentry && patrol.length ? patrol[index % patrol.length] : null;
    if (sentry && patrol.length && !point(watch)) throw new TypeError("Invalid patrol point");
    cooldown = Math.max(0, cooldown - dt);
    retry = Math.max(0, retry - dt);
    const pressed = interact && !held;
    held = !!interact;
    const visible = target && world.clear(place, target);
    const near = visible && distance(place, target) <= (enemy ? spec.range : reach);
    let goal, event;
    if (enemy && target) {
      state = near ? "attack" : "chase";
      if (!near) goal = target;
      else if (cooldown <= 1e-9) {
        event = { type: "attack", damage: spec.damage };
        cooldown = spec.cooldown;
      }
    } else if (sentry && threat && visible) {
      state = "alert";
      if (!cooldown) { event = { type: "alert" }; cooldown = 1; }
    } else if (aid && assist && target) {
      state = "assist";
      if (!near) goal = target;
      else if (!cooldown) { event = { type: aid }; cooldown = 1; }
    } else if (!enemy && interact && near) {
      state = role === "trader" ? "trade" : "talk";
      if (pressed) event = { type: state, text: spec.dialogue?.[0] || "" };
    } else if (watch) {
      state = "patrol";
      if (distance(place, watch) < 1e-6) index = (index + 1) % patrol.length;
      else goal = watch;
    } else {
      state = sentry ? "guard" : "idle";
    }

    // One movement segment per tick. Check cached corners against live cover.
    // Unreachable and moving targets share a four-searches/second budget.
    if (!goal) waypoint = null;
    else {
      const direct = goal === target ? visible : world.clear(place, goal);
      if (direct) waypoint = null;
      else if (!retry) {
        const next = world.route(place, goal)[0];
        waypoint = next ? pos(next) : null;
        retry = 0.25;
      }
      const next = direct ? goal : waypoint;
      if (next && (direct || world.clear(place, next))) {
        const length = distance(place, next);
        if (length > 0) {
          const t = Math.min(1, speed * dt / length);
          const to = world.move(place, (next.x - place.x) * t, (next.y - place.y) * t);
          if (point(to) && !world.blocked(to.x, to.y) && world.clear(place, to)) place = pos(to);
        }
        if (waypoint && distance(place, waypoint) < 1e-6) waypoint = null;
      }
    }
    const view = snapshot();
    return event ? Object.freeze({ ...view, action: Object.freeze(event) }) : view;
  }
  return Object.freeze({ tick, snapshot, restore });
}

if (typeof module !== "undefined" && module.exports) module.exports = { makeActor };
