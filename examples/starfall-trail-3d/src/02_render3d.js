// ============================================================================
// Module 02: 3D Stylized Miniature Diorama Renderer (Tabletop + Tanks + Bosses + VFX)
// ============================================================================

// Helper: convert 2D angle (0=+X, +PI/2=+Y/+Z) into 3D Y-axis yaw where local +Z is forward, or +X is forward.
// With our YXZ compose: Ry(yaw) maps (1,0,0) -> (cos(yaw), 0, -sin(yaw))!
// So to align local +X along 2D angle `ang` = (cos(ang), sin(ang)) in XZ, yaw = -ang!
const yawFor = (ang) => -ang;
const BIOME_MAPS = ["map_01_pine", "map_02_amber", "map_03_mistwater", "map_04_frost", "map_05_quarry", "map_06_starfall"];
const TANK_GLB = {
  scout: { hull: "tank_scout_hull", turret: "tank_scout_turret", ty: 0.62, tx: 0.02 },
  flame: { hull: "tank_flame_hull", turret: "tank_flame_turret", ty: 0.63, tx: 0.02 },
  mine:  { hull: "tank_mine_hull",  turret: "tank_mine_turret",  ty: 0.64, tx: 0.02 },
  rail:  { hull: "tank_rail_hull",  turret: "tank_rail_turret",  ty: 0.58, tx: -0.04 },
  drone: { hull: "tank_drone_hull", turret: "tank_drone_turret", ty: 0.65, tx: 0.20 },
  enemy: { hull: "enemy_tank_hull", turret: "enemy_tank_turret", ty: 0.61, tx: 0.00 },
  boss:  { hull: "boss_tank_hull",  turret: "boss_tank_turret",  ty: 0.84, tx: -0.04 },
};

function drawMiniatureTank(g, x, z, bodyAng, aimAng, tankId, opts) {
  const o = opts || {};
  const sc = o.scale || 1.0;
  const gold = !!o.gold;
  const flash = (o.flash || 0) > 0;
  const byaw = yawFor(bodyAng);
  const tyaw = yawFor(aimAng);
  const cb = Math.cos(bodyAng), sb = Math.sin(bodyAng);
  const ca = Math.cos(aimAng), sa = Math.sin(aimAng);
  const recoil = (o.recoil || 0) * 0.20 * sc;
  const bob = o.bob || 0;
  const baseY = (o.y != null ? o.y : 0.045) + bob;

  // Use sculpted Blender GLB Hull + Independent Rotating GLB Turret when loaded!
  const spec = TANK_GLB[o.glbKey || tankId] || TANK_GLB.scout;
  if (g.modelReady && g.modelReady(spec.hull) && g.modelReady(spec.turret)) {
    const mOpt = {
      tint: o.tint || (o.stealthed ? "#ffffff99" : "#ffffffff"),
      flash,
      gold,
    };
    g.model(spec.hull, x, baseY, z, sc, byaw, 0, 0, mOpt);
    const tx = x + cb * spec.tx * sc - ca * recoil;
    const tz = z + sb * spec.tx * sc - sa * recoil;
    g.model(spec.turret, tx, baseY + spec.ty * sc, tz, sc, tyaw, 0, 0, mOpt);

    if ((o.shieldHp || 0) > 0 || (o.shieldTimer || 0) > 0) {
      g.sphere(x, baseY + 0.58 * sc, z, 1.12 * sc, "#00dcff38", { emissive: 0.75, noShadow: true });
      g.ring3d(x, baseY + 0.10 * sc, z, 1.15 * sc, 0.06 * sc, "#00e8ffaa", o.clock || 0, 0, 0, { emissive: 0.9, noShadow: true });
    }
    if (o.odReady) {
      g.ring3d(x, baseY + 0.06, z, 1.10 * sc + Math.sin((o.clock || 0) * 8) * 0.08, 0.05, "#ffd026cc", (o.clock || 0) * 2, 0, 0, { emissive: 1.0, noShadow: true });
    }
    return;
  }

  const stealthAlpha = o.stealthed ? "88" : "ff";
  const def = TANK_BY_ID[tankId] || TANKS[0];
  const bodyCol = flash ? "#ffffff" : (gold ? "#f6c644" : (o.bodyCol || def.bodyCol));
  const turretCol = flash ? "#ffffff" : (gold ? "#ffe070" : (o.turretCol || def.turretCol));
  const accentCol = flash ? "#ffe880" : (gold ? "#fff1a8" : (o.accentCol || def.accentCol));
  const darkCol = gold ? "#2b2416" : (o.darkCol || def.darkCol);
  const metalHull = gold ? 0.92 : (tankId === "rail" ? 0.55 : 0.30);
  const metalGun = gold ? 0.95 : 0.72;
  const hullOpt = { metal: metalHull };
  const gunOpt = { metal: metalGun };

  // 1. Dual armored tracks (left & right pods along body perpendicular)
  const trackOff = 0.52 * sc;
  const trackLen = 1.24 * sc;
  const trackH = 0.30 * sc;
  const trackW = 0.28 * sc;
  for (const side of [-1, 1]) {
    const tx = x - sb * trackOff * side;
    const tz = z + cb * trackOff * side;
    g.box(tx, 0.16 * sc + bob, tz, trackLen, trackH, trackW, "#1c222e" + stealthAlpha, byaw, 0, 0, { metal: 0.25 });
    // Armored skirt plate over track
    g.box(tx, 0.34 * sc + bob, tz, trackLen * 0.94, 0.10 * sc, trackW * 1.08, darkCol + stealthAlpha, byaw, 0, 0, hullOpt);
  }

  // 2. Main beveled chassis hull
  const hullL = (tankId === "rail" ? 1.38 : tankId === "mine" ? 1.24 : 1.18) * sc;
  const hullW = (tankId === "mine" || tankId === "drone" ? 0.96 : 0.84) * sc;
  g.box(x, 0.36 * sc + bob, z, hullL, 0.34 * sc, hullW, bodyCol + stealthAlpha, byaw, 0, 0, hullOpt);
  // Sloped front glacis plate
  g.box(x + cb * 0.46 * sc, 0.42 * sc + bob, z + sb * 0.46 * sc, 0.36 * sc, 0.24 * sc, hullW * 0.92, accentCol + stealthAlpha, byaw, 0, -0.35, hullOpt);
  // Rear engine deck & dual glowing exhaust vents
  g.box(x - cb * 0.44 * sc, 0.44 * sc + bob, z - sb * 0.44 * sc, 0.34 * sc, 0.22 * sc, hullW * 0.84, darkCol + stealthAlpha, byaw, 0, 0, hullOpt);

  // Hull-specific chassis hardware
  if (tankId === "flame") {
    // Twin pressurized orange fuel tanks on sides
    for (const side of [-1, 1]) {
      const fx = x - cb * 0.26 * sc - sb * 0.56 * sc * side;
      const fz = z - sb * 0.26 * sc + cb * 0.56 * sc * side;
      g.cylinder(fx, 0.48 * sc + bob, fz, 0.16 * sc, 0.58 * sc, "#ff7626" + stealthAlpha, byaw, 0, Math.PI * 0.5, { metal: 0.45 });
    }
  } else if (tankId === "mine") {
    // Rear mine drum roller + EM glow ring
    const mx = x - cb * 0.64 * sc, mz = z - sb * 0.64 * sc;
    g.cylinder(mx, 0.36 * sc + bob, mz, 0.20 * sc, 0.72 * sc, "#39e5ff" + stealthAlpha, byaw, Math.PI * 0.5, 0, { emissive: 0.4, metal: 0.6 });
  } else if (tankId === "drone") {
    // Carrier flight deck + gold border rails
    g.box(x, 0.54 * sc + bob, z, hullL * 0.88, 0.08 * sc, hullW * 1.12, "#2a183f" + stealthAlpha, byaw, 0, 0, { metal: 0.5 });
    g.ring3d(x, 0.60 * sc + bob, z, 0.44 * sc, 0.04 * sc, accentCol + stealthAlpha, byaw, 0, 0, { emissive: 0.6 });
  }

  // 3. Independent rotating 3D Turret + Weapon System
  const ty = 0.68 * sc + bob;
  if (tankId === "rail") {
    // Sleek angular sniper turret + twin parallel superconducting cyan rail barrels
    g.box(x - ca * 0.08 * sc, ty, z - sa * 0.08 * sc, 0.84 * sc, 0.30 * sc, 0.66 * sc, turretCol + stealthAlpha, tyaw, 0, 0, hullOpt);
    g.box(x - ca * 0.12 * sc, ty + 0.18 * sc, z - sa * 0.12 * sc, 0.52 * sc, 0.10 * sc, 0.34 * sc, "#00e8ff" + stealthAlpha, tyaw, 0, 0, { emissive: 0.85 });
    const blen = 1.18 * sc;
    for (const side of [-1, 1]) {
      const rx = x + ca * (0.58 * sc - recoil) - sa * 0.13 * sc * side;
      const rz = z + sa * (0.58 * sc - recoil) + ca * 0.13 * sc * side;
      g.box(rx, ty + 0.02 * sc, rz, blen, 0.11 * sc, 0.09 * sc, "#dce9f8" + stealthAlpha, tyaw, 0, 0, gunOpt);
    }
    // Glowing plasma core between twin rails
    g.box(x + ca * (0.52 * sc - recoil), ty + 0.02 * sc, z + sa * (0.52 * sc - recoil), blen * 0.82, 0.06 * sc, 0.08 * sc, "#00f0ff", tyaw, 0, 0, { emissive: 1.0, noShadow: true });
  } else if (tankId === "flame") {
    // Rounded heavy drum turret + wide brass flamethrower shroud
    g.cylinder(x, ty, z, 0.42 * sc, 0.34 * sc, turretCol + stealthAlpha, tyaw, 0, 0, hullOpt);
    g.cylinder(x + ca * (0.50 * sc - recoil), ty + 0.02 * sc, z + sa * (0.50 * sc - recoil), 0.14 * sc, 0.68 * sc, "#d49b38" + stealthAlpha, tyaw, 0, Math.PI * 0.5, gunOpt);
    g.cylinder(x + ca * (0.82 * sc - recoil), ty + 0.02 * sc, z + sa * (0.82 * sc - recoil), 0.19 * sc, 0.18 * sc, "#ff5522" + stealthAlpha, tyaw, 0, Math.PI * 0.5, { emissive: 0.75 });
  } else if (tankId === "drone") {
    // Command radar dome + pulsing spire
    g.cylinder(x, ty + 0.04 * sc, z, 0.38 * sc, 0.26 * sc, turretCol + stealthAlpha, tyaw, 0, 0, hullOpt);
    g.sphere(x, ty + 0.22 * sc, z, 0.20 * sc, accentCol, { emissive: 0.7 });
    g.cylinder(x + ca * (0.46 * sc - recoil), ty + 0.02 * sc, z + sa * (0.46 * sc - recoil), 0.09 * sc, 0.54 * sc, "#eef4ff", tyaw, 0, Math.PI * 0.5, gunOpt);
  } else {
    // Classic armored turret (Scout / Mine / Bosses)
    g.box(x - ca * 0.04 * sc, ty, z - sa * 0.04 * sc, 0.72 * sc, 0.32 * sc, 0.64 * sc, turretCol + stealthAlpha, tyaw, 0, 0, hullOpt);
    // Commander cupola hatch
    g.cylinder(x - ca * 0.14 * sc, ty + 0.20 * sc, z - sa * 0.14 * sc, 0.17 * sc, 0.10 * sc, accentCol + stealthAlpha, tyaw, 0, 0, hullOpt);
    // Main gun barrel
    const bLen = (o.heavyBarrel ? 0.96 : 0.84) * sc;
    const bRad = (o.heavyBarrel ? 0.12 : 0.09) * sc;
    g.cylinder(x + ca * (0.56 * sc - recoil), ty + 0.02 * sc, z + sa * (0.56 * sc - recoil), bRad, bLen, "#c8d4e6" + stealthAlpha, tyaw, 0, Math.PI * 0.5, gunOpt);
    // Muzzle brake
    g.cylinder(x + ca * (0.96 * sc - recoil), ty + 0.02 * sc, z + sa * (0.96 * sc - recoil), bRad * 1.38, 0.16 * sc, darkCol + stealthAlpha, tyaw, 0, Math.PI * 0.5, gunOpt);
    // Scout side missile pods when unlocked
    if (tankId === "scout" && (o.weaponTier || 0) >= 1) {
      for (const side of [-1, 1]) {
        const px = x - ca * 0.06 * sc - sa * 0.42 * sc * side;
        const pz = z - sa * 0.06 * sc + ca * 0.42 * sc * side;
        g.box(px, ty + 0.08 * sc, pz, 0.44 * sc, 0.18 * sc, 0.18 * sc, "#233048", tyaw, 0, 0, gunOpt);
        g.sphere(px + ca * 0.22 * sc, ty + 0.08 * sc, pz + sa * 0.22 * sc, 0.07 * sc, "#ff5544", { emissive: 0.8 });
      }
    }
  }

  // Energy shield bubble / OD ready aura
  if ((o.shieldHp || 0) > 0 || (o.shieldTimer || 0) > 0) {
    g.sphere(x, 0.58 * sc, z, 1.05 * sc, "#00dcff38", { emissive: 0.75, noShadow: true });
    g.ring3d(x, 0.14 * sc, z, 1.08 * sc, 0.06 * sc, "#00e8ffaa", o.clock || 0, 0, 0, { emissive: 0.9, noShadow: true });
  }
  if (o.odReady) {
    g.ring3d(x, 0.09, z, 1.02 * sc + Math.sin((o.clock || 0) * 8) * 0.08, 0.05, "#ffd026cc", (o.clock || 0) * 2, 0, 0, { emissive: 1.0, noShadow: true });
  }
}

function drawEnemy3D(g, e, clock) {
  const x = wx(e.x), z = wz(e.y);
  const sp = ENEMY_SPECS[e.kind] || ENEMY_SPECS.line;
  const flash = (e.flash || 0) > 0;
  const sc = e.kind === "boss" ? 1.55 : e.kind === "heavy" ? 1.18 : e.kind === "scout" || e.kind === "rusher" ? 0.78 : 0.94;
  const col = flash ? "#ffffff" : (e.bossCol || sp.col);
  const dark = sp.dark;

  if (e.kind === "rusher") {
    // High-speed wedge suicide rover with pulsing crimson core bomb!
    const by = yawFor(e.a);
    const pulse = 0.5 + 0.5 * Math.sin(clock * (e.fuse != null ? 26 : 10));
    g.box(x, 0.24, z, 0.92, 0.26, 0.68, flash ? "#ffffff" : "#3a1720", by, 0, 0, { metal: 0.35 });
    g.box(x, 0.42, z, 0.66, 0.20, 0.52, flash ? "#ffffff" : "#d92b3a", by, 0, 0);
    g.sphere(x, 0.60, z, 0.26 + pulse * 0.08, pulse > 0.5 ? "#ffea40" : "#ff2233", { emissive: 0.95 });
    if (e.fuse != null) {
      g.ring3d(x, 0.08, z, 1.85 * (1 - e.fuse * 0.5), 0.06, "#ff3344cc", clock * 4, 0, 0, { emissive: 1.0, noShadow: true });
    }
    return;
  }

  if (e.kind === "medic") {
    // Emerald support medic tank using sculpted enemy/scout chassis with spinning green cross dish
    drawMiniatureTank(g, x, z, e.a, e.aim, "scout", {
      glbKey: "enemy", tint: "#7cffb8ff",
      scale: 0.88, flash, bodyCol: "#e6f5ee", turretCol: "#36d482", accentCol: "#ffffff", darkCol: "#1a4232",
    });
    const ay = clock * 3.2;
    g.box(x, 1.08, z, 0.42, 0.10, 0.12, "#40ff98", ay, 0, 0, { emissive: 0.95 });
    g.box(x, 1.08, z, 0.12, 0.10, 0.42, "#40ff98", ay, 0, 0, { emissive: 0.95 });
    return;
  }

  if (e.kind === "mortar") {
    // Stubby armored artillery with sculpted GLB hull + angled high-elevation mortar tube
    drawMiniatureTank(g, x, z, e.a, e.aim, "mine", {
      glbKey: "mine", tint: "#ff85ccff",
      scale: 0.90, flash,
    });
    return;
  }

  // Standard / Heavy / Burst / Giant Boss tank (Sculpted Blender Enemy & Boss Dreadnought GLBs!)
  const isBoss = e.kind === "boss";
  const enemyTint = isBoss ? "#ffffffff"
    : e.kind === "heavy" ? "#d6b8a0ff"
    : e.kind === "burst" ? "#ffb070ff"
    : e.kind === "scout" ? "#ff9860ff"
    : "#ffffffff";
  drawMiniatureTank(g, x, z, e.a, e.aim, isBoss ? "boss" : "enemy", {
    glbKey: isBoss ? "boss" : "enemy",
    tint: enemyTint,
    scale: isBoss ? 1.28 : sc, flash, heavyBarrel: e.kind === "heavy" || isBoss,
    bodyCol: col, turretCol: col, accentCol: isBoss ? "#ffd026" : "#ff9b42", darkCol: dark,
    recoil: e.recoil || 0,
  });

  if (isBoss) {
    // Boss golden command ring & frost shield dome if active
    g.ring3d(x, 0.10, z, 1.78, 0.06, "#ff4d54cc", clock * 2.2, 0, 0, { emissive: 0.95, noShadow: true });
    if ((e.shieldHp || 0) > 0) {
      g.sphere(x, 0.96, z, 1.92, "#6ce0ff44", { emissive: 0.75, noShadow: true });
    }
  }
  if ((e.burn || 0) > 0) {
    g.sphere(x, 0.95 * sc, z, 0.26 + Math.sin(clock * 18) * 0.06, "#ff7822cc", { emissive: 1.0, noShadow: true });
  }
}

function drawDioramaWorld(g, sim, clock, cameraMode) {
  const b = BIOMES[(sim.mapIndex || 1) - 1] || BIOMES[0];

  // Dynamic camera: dramatic low-angle turntable in Lobby/Store, crisp tactical tabletop in Battle!
  const shX = sim.shake > 0 ? Math.sin(clock * 73) * sim.shake * 0.45 : 0;
  const shZ = sim.shake > 0 ? Math.cos(clock * 61) * sim.shake * 0.35 : 0;
  if (cameraMode === "lobby" || cameraMode === "store") {
    const orbit = clock * 0.38;
    const rad = cameraMode === "store" ? 6.4 : 7.8;
    const tx = cameraMode === "store" ? -1.4 : -0.6;
    g.camera(tx + Math.cos(orbit) * rad, 4.6, Math.sin(orbit) * rad, tx, 0.65, 0, 40);
  } else {
    // Crisp high-readability 3D miniature tabletop view centered gently on arena with subtle player follow!
    const px = sim.player ? wx(sim.player.x) : 0;
    const pz = sim.player ? wz(sim.player.y) : 0;
    const fx = px * 0.20, fz = pz * 0.22;
    g.camera(fx + shX, 20.8, fz + 15.8 + shZ, fx, 0, fz + 0.5, 44);
  }
  g.light(b.light[0], b.light[1], b.light[2], b.amb, b.fog, 72);

  // 1. Miniature Tabletop Plinth + Hand-Painted 6-Biome Overhead Terrain Map (receives 2048 PCF soft shadows!)
  g.box(0, -0.78, 0, 31.4, 1.32, 18.4, b.rim, 0, 0, 0, { metal: 0.35 });
  g.box(0, -0.06, 0, 30.2, 0.16, 17.2, b.floorA, 0, 0, 0, { noShadow: true });
  const mapKey = BIOME_MAPS[(sim.mapIndex || 1) - 1] || BIOME_MAPS[0];
  if (g.groundTex) {
    g.groundTex(mapKey, 0, 0.045, 0, 30.2, 17.2);
  } else {
    const tileW = 3.0, tileD = 2.83;
    for (let gx = 0; gx < 10; gx++) {
      for (let gz = 0; gz < 6; gz++) {
        if ((gx + gz) % 2 === 0) continue;
        g.box(-13.5 + gx * tileW, 0.03, -7.08 + gz * tileD, tileW - 0.06, 0.02, tileD - 0.06, b.floorB, 0, 0, 0, { noShadow: true });
      }
    }
  }

  // Raised perimeter guardrail frame with glowing biome corner pylons
  g.box(0, 0.24, -8.72, 30.8, 0.52, 0.42, b.rim, 0, 0, 0, { metal: 0.4 });
  g.box(0, 0.24, 8.72, 30.8, 0.52, 0.42, b.rim, 0, 0, 0, { metal: 0.4 });
  g.box(-15.22, 0.24, 0, 0.42, 0.52, 17.4, b.rim, 0, 0, 0, { metal: 0.4 });
  g.box(15.22, 0.24, 0, 0.42, 0.52, 17.4, b.rim, 0, 0, 0, { metal: 0.4 });
  for (const [cx, cz] of [[-15.2, -8.7], [15.2, -8.7], [-15.2, 8.7], [15.2, 8.7]]) {
    g.box(cx, 0.65, cz, 0.62, 0.88, 0.62, "#1c2438", 0, 0, 0, { metal: 0.5 });
    g.box(cx, 1.15, cz, 0.44, 0.14, 0.44, b.accent, 0, 0, 0, { emissive: 0.9 });
  }

  // Lobby / Store showcase mode: render sculpted Blender GLB tank on elevated turntable right on the hand-painted diorama!
  if (cameraMode === "lobby" || cameraMode === "store") {
    const showTank = cameraMode === "store" ? sim.previewTank : sim.tank;
    const tx = cameraMode === "store" ? -1.4 : -0.6;
    g.cylinder(tx, 0.18, 0, 2.55, 0.28, "#1b243b", 0, 0, 0, { metal: 0.6 });
    g.ring3d(tx, 0.33, 0, 2.48, 0.05, b.accent, clock * 0.5, 0, 0, { emissive: 0.85, noShadow: true });
    g.ring3d(tx, 0.33, 0, 1.92, 0.04, "#ffd02699", -clock * 0.8, 0, 0, { emissive: 0.75, noShadow: true });
    const tankRot = -clock * 0.35;
    const turretRot = tankRot + Math.sin(clock * 1.1) * 0.45;
    drawMiniatureTank(g, tx, 0, tankRot, turretRot, showTank, {
      y: 0.32,
      scale: 1.72,
      gold: sim.skin === "starfall_gold",
      weaponTier: sim.weaponTier,
      clock,
    });
    if (showTank === "drone") {
      for (let d = 0; d < 3; d++) {
        const a = clock * 2.2 + (d * Math.PI * 2) / 3;
        const dx = tx + Math.cos(a) * 2.45, dz = Math.sin(a) * 2.45;
        const dy = 1.62 + Math.sin(clock * 4 + d) * 0.12;
        if (g.modelReady && g.modelReady("drone_unit")) {
          g.model("drone_unit", dx, dy, dz, 1.35, -a, 0, 0);
        } else {
          g.box(dx, dy, dz, 0.44, 0.14, 0.44, "#e6a4ff", -a, 0, 0, { metal: 0.6 });
          g.sphere(dx, dy, dz, 0.14, "#ffd84a", { emissive: 0.9 });
        }
      }
    }
    // Decorative diorama trees & rocks in background for depth
    for (let i = 0; i < Math.min(8, sim.obstacles.length); i++) {
      const o = sim.obstacles[i];
      if (dist2(o.x, o.y, 450, 255) < 160 * 160) continue;
      drawObstacle3D(g, o, b, clock);
    }
    return;
  }

  // 2. Biome Interactive Zones — translucent rings & organic shrub clusters so hand-painted map art shines through!
  for (const z of sim.zones || []) {
    if (z.kind === "brush") {
      const x = wx(z.x), zz = wz(z.y), r = z.r * SCALE3D;
      g.ring3d(x, 0.08, zz, r, 0.03, "#32c266bb", 0, 0, 0, { emissive: 0.45, noShadow: true });
      for (let k = 0; k < 6; k++) {
        const a = k * 1.05 + 0.3;
        const ox = x + Math.cos(a) * r * 0.48, oz = zz + Math.sin(a) * r * 0.48;
        g.sphere(ox, 0.24 + (k % 2) * 0.08, oz, 0.36 + (k % 2) * 0.07, k % 2 === 0 ? "#287c42" : "#3ba456");
      }
      g.sphere(x, 0.34, zz, 0.44, "#2f8f4c");
    } else if (z.kind === "quicksand") {
      const x = wx(z.x), zz = wz(z.y), r = z.r * SCALE3D;
      g.ring3d(x, 0.085, zz, r, 0.035, "#e6a442dd", clock * 1.1, 0, 0, { emissive: 0.4, noShadow: true });
      g.ring3d(x, 0.09, zz, r * 0.62, 0.03, "#a86824cc", -clock * 1.8, 0, 0, { noShadow: true });
      g.ring3d(x, 0.095, zz, r * 0.30, 0.025, "#6d401ccc", clock * 2.4, 0, 0, { noShadow: true });
    } else if (z.kind === "water") {
      const x = wx(z.x), zz = wz(z.y), r = z.r * SCALE3D;
      g.ring3d(x, 0.085, zz, r, 0.035, "#26c4ffdd", 0, 0, 0, { emissive: 0.65, noShadow: true });
      g.ring3d(x, 0.09, zz, r * (0.62 + 0.14 * Math.sin(clock * 2.5)), 0.025, "#a8f2ffcc", 0, 0, 0, { emissive: 0.75, noShadow: true });
    } else if (z.kind === "ice") {
      const x = wx(z.x), zz = wz(z.y), r = z.r * SCALE3D;
      g.ring3d(x, 0.085, zz, r, 0.035, "#42d4ffdd", clock * 0.6, 0, 0, { emissive: 0.65, noShadow: true });
      g.ring3d(x, 0.09, zz, r * 0.72, 0.025, "#c6f4ffbb", -clock * 0.9, 0, 0, { emissive: 0.5, noShadow: true });
    } else if (z.kind === "gate") {
      const x1 = wx(z.x1), z1 = wz(z.y1), x2 = wx(z.x2), z2 = wz(z.y2);
      g.cylinder(x1, 0.65, z1, 0.26, 1.30, "#2c3448", 0, 0, 0, { metal: 0.6 });
      g.cylinder(x2, 0.65, z2, 0.26, 1.30, "#2c3448", 0, 0, 0, { metal: 0.6 });
      const closed = z.state === "closed";
      const warn = z.state === "warn";
      const lamp = closed ? "#ff3844" : (warn ? "#ffd026" : "#40e088");
      g.sphere(x1, 1.38, z1, 0.18, lamp, { emissive: 0.95 });
      g.sphere(x2, 1.38, z2, 0.18, lamp, { emissive: 0.95 });
      if (closed || warn) {
        const mx = (x1 + x2) * 0.5, mz = (z1 + z2) * 0.5;
        const len = Math.hypot(x2 - x1, z2 - z1);
        const ang = Math.atan2(z2 - z1, x2 - x1);
        g.box(mx, 0.62, mz, len, closed ? 0.55 : 0.12, closed ? 0.18 : 0.08, closed ? "#ff3344bb" : "#ffd02688", yawFor(ang), 0, 0, { emissive: 1.0, noShadow: true });
      }
    }
  }

  // 3. Tactical Mission Objectives (Star Core Beacon / Flag Capture Zone)
  if (sim.beacon) {
    const bx = wx(sim.beacon.x), bz = wz(sim.beacon.y);
    const fl = (sim.beacon.flash || 0) > 0;
    g.cylinder(bx, 0.25, bz, 0.92, 0.42, "#24314a", 0, 0, 0, { metal: 0.6 });
    g.box(bx, 1.15 + Math.sin(clock * 3) * 0.10, bz, 0.58, 1.15, 0.58, fl ? "#ff4d54" : "#00dcff", clock * 1.1, 0.35, 0.35, { emissive: 0.85, metal: 0.5 });
    g.ring3d(bx, 0.12, bz, 1.25, 0.06, fl ? "#ff4d54cc" : "#40e088cc", -clock * 1.8, 0, 0, { emissive: 0.95, noShadow: true });
  }
  if (sim.captureZone) {
    const cz = sim.captureZone;
    const cx = wx(cz.x), czp = wz(cz.y), cr = cz.r * SCALE3D;
    const col = cz.contested ? "#ffd026" : "#00d8ff";
    g.ring3d(cx, 0.10, czp, cr, 0.08, col + "dd", clock * 1.4, 0, 0, { emissive: 0.95, noShadow: true });
    if (cz.progress > 0.01) {
      g.cylinder(cx, 0.08 + cz.progress * 2.2, czp, cr * 0.35, cz.progress * 4.4, "#00e4ff55", 0, 0, 0, { emissive: 0.9, noShadow: true });
    }
  }

  // 4. Ground Lava Pools, Scorch Marks, Mines, Pickups, Magnetic Loot Drops
  for (const lp of sim.lavaPools || []) {
    g.cylinder(wx(lp.x), 0.06, wz(lp.y), lp.r * SCALE3D, 0.05, "#ff5818cc", 0, 0, 0, { emissive: 0.95, noShadow: true });
  }
  for (const m of sim.mines || []) {
    const mx = wx(m.x), mz = wz(m.y);
    g.cylinder(mx, 0.12, mz, 0.24, 0.12, "#2a2844", 0, 0, 0, { metal: 0.5 });
    const blink = Math.sin(clock * 12 + m.x) > 0;
    g.sphere(mx, 0.22, mz, 0.09, blink ? "#ff3344" : "#38e4ff", { emissive: 0.95 });
  }
  for (const pk of sim.pickups || []) {
    const px = wx(pk.x), pz = wz(pk.y);
    const col = pk.kind === "repair" ? "#40e088" : pk.kind === "shield" ? "#00c6ff" : pk.kind === "overdrive" ? "#ffd026" : pk.kind === "strike" ? "#ff4d54" : "#c680ff";
    g.ring3d(px, 0.10, pz, 0.72, 0.04, col + "bb", clock * 2.2, 0, 0, { emissive: 0.9, noShadow: true });
    g.box(px, 0.44 + Math.sin(clock * 4.2 + pk.x) * 0.12, pz, 0.52, 0.52, 0.52, col, clock * 1.8, 0.3, 0, { emissive: 0.45, metal: 0.4 });
  }
  for (const d of sim.drops || []) {
    g.box(wx(d.x), 0.26 + Math.sin(clock * 7 + d.seed) * 0.08, wz(d.y), 0.22, 0.22, 0.22, "#ffd83b", clock * 4 + d.seed, 0.5, 0.5, { emissive: 0.75, metal: 0.85, noShadow: true });
  }

  // 5. 3D Obstacles (Trees, Rocks, Breakable Crates, Explosive Red Oil Barrels)
  for (const o of sim.obstacles || []) {
    drawObstacle3D(g, o, b, clock);
  }

  // 6. Player 3D Tank + Autonomous Orbiting 3D Drones
  if (sim.player && sim.player.hp > 0) {
    const p = sim.player;
    drawMiniatureTank(g, wx(p.x), wz(p.y), p.a, p.aim, sim.tank, {
      scale: 1.0,
      gold: sim.skin === "starfall_gold",
      flash: p.flash,
      recoil: p.recoil,
      stealthed: p.stealthed,
      shieldHp: p.shieldHp,
      shieldTimer: p.shield,
      weaponTier: sim.weaponTier,
      odReady: (sim.odEnergy || 0) >= 100,
      clock,
    });
    for (const dr of sim.drones || []) {
      const dx = wx(dr.x), dz = wz(dr.y);
      const dy = 1.32 + Math.sin(clock * 6 + dr.ang) * 0.10;
      if (g.modelReady && g.modelReady("drone_unit")) {
        g.model("drone_unit", dx, dy, dz, 1.12, -dr.ang, 0, 0, { gold: !!dr.berserk });
      } else {
        const dCol = dr.berserk ? "#ffd83b" : "#dd7aff";
        g.box(dx, dy, dz, 0.38, 0.10, 0.38, dCol, -dr.ang, 0, 0, { emissive: 0.5, metal: 0.6 });
        g.sphere(dx, dy + 0.06, dz, 0.11, "#ffffff", { emissive: 0.95, noShadow: true });
      }
    }
  }

  // 7. 3D Enemies + Medic 3D Green Heal Beams
  for (const e of sim.enemies || []) {
    drawEnemy3D(g, e, clock);
    if (e.kind === "medic" && e.healTarget) {
      const x1 = wx(e.x), z1 = wz(e.y), x2 = wx(e.healTarget.x), z2 = wz(e.healTarget.y);
      const len = Math.hypot(x2 - x1, z2 - z1);
      if (len > 0.2) {
        const ang = Math.atan2(z2 - z1, x2 - x1);
        g.box((x1 + x2) * 0.5, 0.72, (z1 + z2) * 0.5, len, 0.09, 0.09, "#42ff9acc", yawFor(ang), 0, 0, { emissive: 1.0, noShadow: true });
      }
    }
  }

  // 8. 3D Projectiles, Parabolic Mortars & Falling Meteors
  for (const bl of sim.bullets || []) {
    const bx = wx(bl.x), bz = wz(bl.y);
    const col = bl.enemy ? "#ff3b48" : (bl.kind === "missile" ? "#ffd026" : bl.kind === "pulse" ? "#00e8ff" : "#fff278");
    const rad = bl.kind === "missile" ? 0.24 : bl.kind === "pulse" ? 0.26 : (bl.enemy ? 0.20 : 0.19);
    g.sphere(bx, 0.66, bz, rad, col, { emissive: 1.0, noShadow: true });
    g.sphere(bx, 0.66, bz, rad * 1.48, (bl.enemy ? "#ff404855" : "#ffe87048"), { emissive: 0.9, noShadow: true });
  }
  for (const mt of sim.mortars || []) {
    const t = clamp(1 - mt.t / Math.max(0.01, mt.maxT), 0, 1);
    const sx = lerp(mt.sx, mt.tx, t), sy = lerp(mt.sy, mt.ty, t);
    const arcY = 0.7 + Math.sin(t * Math.PI) * 5.2;
    g.sphere(wx(sx), arcY, wz(sy), 0.22, "#ff7040", { emissive: 0.9 });
    const mr = mt.r * SCALE3D;
    g.ring3d(wx(mt.tx), 0.10, wz(mt.ty), mr, 0.05, "#ff3344dd", clock * 3, 0, 0, { emissive: 1.0, noShadow: true });
    g.ring3d(wx(mt.tx), 0.11, wz(mt.ty), mr * Math.max(0.08, 1 - t), 0.04, "#ffd026dd", -clock * 3, 0, 0, { emissive: 1.0, noShadow: true });
  }
  for (const met of sim.meteors || []) {
    const t = clamp(1 - met.t / Math.max(0.01, met.maxT), 0, 1);
    const mr = met.r * SCALE3D;
    g.ring3d(wx(met.x), 0.11, wz(met.y), mr, 0.06, "#c864ffdd", clock * 2.5, 0, 0, { emissive: 1.0, noShadow: true });
    const fallY = (1 - t) * 18.0 + 0.5;
    g.sphere(wx(met.x), fallY, wz(met.y), 0.68, "#ff6828", { emissive: 0.95 });
  }

  // 9. 3D Explosions, Rail Beams, Flame Cones, Orbital Strikes & Debris
  for (const f of sim.fx || []) {
    const p = clamp(1 - f.life / Math.max(0.01, f.maxLife), 0, 1);
    const inv = 1 - p;
    const fx = wx(f.x), fz = wz(f.y);
    if (f.kind === "boom" || f.kind === "barrelBoom") {
      const r = (f.radius ? f.radius * SCALE3D : 1.15) * (0.35 + p * 0.85);
      g.sphere(fx, 0.55 + p * 0.55, fz, r * 0.58 * inv, "#ffea68dd", { emissive: 1.0, noShadow: true });
      g.sphere(fx, 0.45 + p * 0.85, fz, r * 0.72 * inv, "#ff5c22aa", { emissive: 0.9, noShadow: true });
      g.ring3d(fx, 0.14, fz, r, 0.08 * inv, "#ff9933cc", p * 3, 0, 0, { emissive: 0.95, noShadow: true });
    } else if (f.kind === "railBeam") {
      const x2 = wx(f.x2), z2 = wz(f.y2);
      const len = Math.hypot(x2 - fx, z2 - fz);
      const ang = Math.atan2(z2 - fz, x2 - fx);
      const bw = Math.max(0.14, (f.width || 14) * SCALE3D * 0.55) * inv;
      g.box((fx + x2) * 0.5, 0.68, (fz + z2) * 0.5, len, bw, bw, "#00f0ffee", yawFor(ang), 0, 0, { emissive: 1.0, noShadow: true });
      g.box((fx + x2) * 0.5, 0.68, (fz + z2) * 0.5, len, bw * 0.45, bw * 0.45, "#ffffff", yawFor(ang), 0, 0, { emissive: 1.0, noShadow: true });
    } else if (f.kind === "flameJet") {
      const ca = Math.cos(f.a), sa = Math.sin(f.a);
      const reach = (f.reach || 110) * SCALE3D;
      for (let k = 1; k <= 4; k++) {
        const frac = k / 4;
        g.sphere(fx + ca * reach * frac, 0.62, fz + sa * reach * frac, (0.20 + frac * 0.34) * inv, k < 3 ? "#ffe650cc" : "#ff5518aa", { emissive: 1.0, noShadow: true });
      }
    } else if (f.kind === "orbital") {
      g.cylinder(fx, 7.5, fz, 1.35 * inv, 15.0, "#00e8ffaa", 0, 0, 0, { emissive: 1.0, noShadow: true });
      g.ring3d(fx, 0.16, fz, 3.6 * p, 0.12 * inv, "#66f2ffdd", clock * 4, 0, 0, { emissive: 1.0, noShadow: true });
    } else if (f.kind === "empWave") {
      const r = (f.radius || 120) * SCALE3D * (0.25 + p * 0.85);
      g.ring3d(fx, 0.22, fz, r, 0.10 * inv, "#00e4ffcc", p * 4, 0, 0, { emissive: 1.0, noShadow: true });
    } else if (f.kind === "debris") {
      const d = p * 1.45;
      const dx = fx + Math.cos(f.a) * d, dz = fz + Math.sin(f.a) * d;
      const dy = Math.max(0.12, 0.4 + Math.sin(p * Math.PI) * 1.4);
      g.box(dx, dy, dz, 0.16 * inv, 0.16 * inv, 0.16 * inv, "#ffaa44", p * 8, p * 6, 0, { emissive: 0.7, noShadow: true });
    } else if (f.kind === "muzzle") {
      g.sphere(fx, 0.68, fz, 0.28 * inv, "#fff388dd", { emissive: 1.0, noShadow: true });
    }
  }
}

function drawObstacle3D(g, o, biome, clock) {
  const x = wx(o.x), z = wz(o.y), r = o.r * SCALE3D;
  const fl = (o.flash || 0) > 0;
  const has = g.modelReady;
  if (o.kind === "pine") {
    if (has && has("prop_pine")) {
      const tint = biome.id === 4 ? "#bceeff" : biome.id === 2 ? "#e8b468" : biome.id === 5 || biome.id === 6 ? "#9ca0b8" : "#ffffff";
      g.model("prop_pine", x, 0.04, z, r * 1.18, o.x * 0.13, 0, 0, { tint: tint + "ff" });
      return;
    }
    g.cylinder(x, 0.32, z, r * 0.24, 0.64, "#5c3d28", 0, 0, 0);
    g.cone(x, 0.85, z, r * 0.96, 1.05, biome.propCol, 0, 0, 0);
    g.cone(x, 1.38, z, r * 0.74, 0.88, biome.propCol, 0.5, 0, 0);
    g.cone(x, 1.82, z, r * 0.48, 0.68, biome.accent, 1.0, 0, 0);
  } else if (o.kind === "rock") {
    if (has && has("prop_rock")) {
      g.model("prop_rock", x, 0.04, z, r * 1.48, o.x * 0.21 + o.y * 0.11, 0, 0, { tint: biome.rockCol + "ff" });
      return;
    }
    g.box(x, r * 0.46, z, r * 1.65, r * 0.96, r * 1.50, biome.rockCol, o.x * 0.1, 0.14, 0.1);
    g.box(x + r * 0.22, r * 0.72, z - r * 0.18, r * 0.92, r * 0.62, r * 0.88, biome.rockCol, o.y * 0.1 + 0.6, -0.1, 0.15);
  } else if (o.kind === "crate") {
    const wob = fl ? Math.sin(clock * 50) * 0.16 : 0;
    if (has && has("prop_crate")) {
      g.model("prop_crate", x, 0.04, z, r * 1.42, wob + (o.x % 4) * 0.18, 0, 0, { flash: fl });
      return;
    }
    const s = r * 1.62;
    g.box(x, s * 0.50, z, s, s * 0.92, s, fl ? "#ffffff" : "#b87a3d", wob, 0, 0);
    g.box(x, s * 0.97, z, s * 1.04, 0.10, s * 1.04, fl ? "#fff2a0" : "#875324", wob, 0, 0);
    g.box(x, s * 0.50, z, s * 1.05, 0.12, s * 0.24, "#ffd026", wob, 0, 0);
  } else if (o.kind === "barrel") {
    if (has && has("prop_barrel")) {
      g.model("prop_barrel", x, 0.04, z, r * 2.15, o.x * 0.3, 0, 0, { flash: fl });
      return;
    }
    const s = r * 1.02;
    g.cylinder(x, 0.52, z, s, 1.02, fl ? "#ffffff" : "#e62e38", 0, 0, 0, { metal: 0.45 });
    g.cylinder(x, 0.52, z, s * 1.04, 0.22, "#f8fafc", 0, 0, 0);
    g.cylinder(x, 1.05, z, s * 0.88, 0.06, "#ffd026", 0, 0, 0, { emissive: 0.5 });
  }
}
