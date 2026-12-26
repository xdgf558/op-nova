// ============================================================================
// Module 03: Complete Arcade Simulation, AI, 6 Bosses, Endless, Daily, Save & Challenges
// ============================================================================

function beijingDateId() {
  const sec = Math.floor(Date.now() / 1000) + 28800;
  const d = new Date(sec * 1000);
  const y = d.getUTCFullYear(), m = d.getUTCMonth() + 1, dd = d.getUTCDate();
  return { id: y * 10000 + m * 100 + dd, month: y * 100 + m, str: `${y}-${String(m).padStart(2,"0")}-${String(dd).padStart(2,"0")}` };
}

function dailySpecToday() {
  const dt = beijingDateId();
  const h = Math.abs((dt.id * 2654435761) | 0) % 2147483647;
  const mut = DAILY_MUTATORS[h % DAILY_MUTATORS.length];
  const camp = 1 + (Math.floor(h / 13) % 6);
  const miss = 2 + (Math.floor(h / 37) % 4);
  const seed = Math.floor(h / 97) % 65536;
  const waves = mut.id === "swarm_rush" ? ["srls","rsbr","rrbm","rhlr"] : ["sslb","hlmr","bhst","hbmr"];
  return { dateId: dt.id, dateStr: dt.str, mutator: mut, mutatorId: mut.id, campaign: camp, mission: miss, seed, waves };
}

function defaultSave() {
  const dt = beijingDateId();
  return {
    checkpoint: 1, coins: 80, tank: "scout",
    ownedTanks: { scout: true },
    levels: { fire: 0, armor: 0, engine: 0 },
    research: {
      missile: { turn: 0, splash: 0, cooldown: 0 },
      pulse: { radius: 0, damage: 0, cooldown: 0 },
      flame: { core: 0, range: 0, burn: 0 },
      mine: { core: 0, count: 0, blast: 0 },
      rail: { core: 0, beam: 0, charge: 0 },
      drone: { core: 0, rate: 0, guard: 0 },
    },
    firstClear: {},
    beatenChallenges: {},
    ownedSkins: {},
    skin: "default",
    season: { month: dt.month, points: 0, claimedMask: 0, sorties: 0, wins: 0 },
    endlessBestWave: 0, endlessBestScore: 0, bestCombo: 0,
    dailyClearedDates: {},
    lastOwnChallenge: null,
    settings: { musicOn: true, sfxOn: true, musicVol: 0.55, sfxVol: 0.75, musicMode: "auto", musicTrack: "bgm_lobby", shake: true, autoAim: true },
  };
}

function checksum36(body) {
  const B36 = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
  let acc = 173;
  for (let i = 0; i < body.length; i++) acc = (acc * 37 + body.charCodeAt(i) * (i + 12)) % 1296;
  return B36[Math.floor(acc / 36)] + B36[acc % 36];
}
const TANK_CODE_MAP = { scout: "1", flame: "2", mine: "3", rail: "4", drone: "5" };
const CODE_TANK_MAP = { "1": "scout", "2": "flame", "3": "mine", "4": "rail", "5": "drone" };

function encodeChallenge(camp, miss, tank, timeSec, combo, seed) {
  const tc = TANK_CODE_MAP[tank] || "1";
  const body = `SF3-${clamp(camp,1,6)}${clamp(miss,1,6)}-${tc}-${clamp(Math.round(timeSec),1,999)}-${clamp(Math.round(combo),0,99)}-${(seed & 0xffff).toString(16).toUpperCase().padStart(4,"0")}`;
  return `#${body}-${checksum36(body)}#`;
}

function parseChallenge(raw) {
  if (!raw || typeof raw !== "string") return null;
  const m = raw.toUpperCase().match(/#(SF3-(\d)(\d)-([1-5])-(\d+)-(\d+)-([0-9A-F]{4}))-([0-9A-Z]{2})#/);
  if (!m) return null;
  if (checksum36(m[1]) !== m[8]) return null;
  const camp = +m[2], miss = +m[3], tank = CODE_TANK_MAP[m[4]];
  if (camp < 1 || camp > 6 || miss < 1 || miss > 6 || !tank) return null;
  const code = `#${m[1]}-${m[8]}#`;
  return { code, campaign: camp, mission: miss, tank, targetTime: +m[5], targetCombo: +m[6], seed: parseInt(m[7], 16) };
}

function createSim(g) {
  const sv = defaultSave();
  try {
    const raw = g.load("starfall_3d_v1");
    if (raw) {
      const parsed = JSON.parse(raw);
      if (parsed && typeof parsed === "object") {
        Object.assign(sv, parsed);
        sv.levels = Object.assign({ fire: 0, armor: 0, engine: 0 }, parsed.levels || {});
        sv.ownedTanks = Object.assign({ scout: true }, parsed.ownedTanks || {});
        sv.settings = Object.assign(defaultSave().settings, parsed.settings || {});
        sv.research = Object.assign(defaultSave().research, parsed.research || {});
        sv.season = Object.assign(defaultSave().season, parsed.season || {});
        const dt = beijingDateId();
        if (sv.season.month !== dt.month) {
          sv.season = { month: dt.month, points: 0, claimedMask: 0, sorties: 0, wins: 0 };
        }
      }
    }
  } catch (_) {}

  const sim = {
    sv,
    screen: "lobby", // lobby | battle | campaign | workshop | store | season | challenge | settings
    seasonTab: "pass",
    settingsTab: "audio",
    selectedCamp: 1,
    previewTank: sv.tank,
    researchWeapon: "missile",
    notice: "",
    noticeTimer: 0,
    chParsed: null,
    chPresetIndex: 0,

    // Active run state
    mode: "ready", // ready | battle | paused | chip_pick | won | lost
    campaignIndex: 1, missionIndex: 1, mapIndex: 1, cycle: 1, stage: 1,
    missionMode: "annihilate",
    endless: null, daily: null, challenge: null, challengeResult: null,
    savedTank: null,
    rng: 1337, runSeed: 1337,
    obstacles: [], zones: [], enemies: [], bullets: [], mortars: [], meteors: [],
    mines: [], pickups: [], drops: [], fx: [], popups: [], drones: [], lavaPools: [],
    beacon: null, beaconLost: false, captureZone: null, capturesDone: 0, captureGoal: 3,
    wave: 1, waveCount: 2, waveWait: 0, kills: 0, goal: 6, pressure: 0,
    timeLimit: 90, remaining: 90, timedOut: false, elapsed: 0,
    odEnergy: 0, combo: 0, comboTimer: 0, maxCombo: 0, comboBonus: 0, dropCoins: 0, bonusCoins: 0,
    reward: 0, firstClearReward: 0, dailyFirstReward: 0, seasonGain: 0,
    revived: false, shake: 0, swarmTimer: 0, meteorTimer: 4.5, pickupTimer: 9, pickupSpawned: 0,
    buffs: { repair: 0, overdrive: 0, shield: 0 },
    player: null,
    tank: sv.tank,
    skin: sv.skin,
    weaponTier: 0,
    curBgm: "",
    persist() {
      this.sv.tank = this.savedTank || this.tank;
      this.sv.skin = this.skin;
      g.save("starfall_3d_v1", this.sv);
    },
    toast(msg) { this.notice = msg; this.noticeTimer = 3.2; },
  };

  function syncAudioSettings() {
    const s = sim.sv.settings;
    g.setVolumes(s.musicOn ? s.musicVol : 0, s.sfxOn ? s.sfxVol : 0);
    const desired = s.musicMode === "manual"
      ? s.musicTrack
      : (sim.screen === "battle" ? (BIOMES[sim.mapIndex - 1] || BIOMES[0]).bgm : "bgm_lobby");
    if (s.musicOn) g.bgm(desired, s.musicVol);
    else g.bgm("", 0);
  }
  sim.syncAudio = syncAudioSettings;

  function rand() {
    sim.rng = (sim.rng * 1103515245 + 12345) & 0x7fffffff;
    return sim.rng / 0x80000000;
  }
  function chipLv(id) { return (sim.endless && sim.endless.chips[id]) || 0; }
  function dailyMut() { return sim.daily ? sim.daily.mutatorId : null; }
  function rVal(w, k) {
    const l = (sim.sv.research[w] && sim.sv.research[w][k]) || 0;
    if (w === "missile") return k === "turn" ? 4.5 + 0.9 * l : k === "splash" ? (l ? 22 + 12 * l : 0) : 2.4 - 0.25 * l;
    if (w === "pulse") return k === "radius" ? 86 + 12 * l : k === "damage" ? 1.25 + 0.25 * l : 4.2 - 0.45 * l;
    if (w === "flame") return k === "core" ? 1 + 0.16 * l : k === "range" ? [116 + 12 * l, 0.44 + 0.05 * l] : [2 + 0.5 * l, 3 + 1.0 * l];
    if (w === "mine") return k === "core" ? 48 + 8 * l : k === "count" ? [10 + 2 * l, 1.1 - 0.09 * l] : 54 + 7 * l;
    if (w === "rail") return k === "core" ? 1.60 + 0.25 * l : k === "beam" ? [14 + 4 * l, 1 + 0.14 * l] : 1.0 - 0.12 * l;
    if (w === "drone") return k === "core" ? [2 + (l >= 3 ? 2 : l >= 1 ? 1 : 0), 0.46 + 0.12 * l] : k === "rate" ? [0.68 - 0.10 * l, 260 + 28 * l] : [1 + 0.28 * l, 8 + 1.5 * l];
    return 0;
  }
  sim.rVal = rVal;

  function calcPlayerStats() {
    const def = TANK_BY_ID[sim.tank] || TANKS[0];
    const lv = sim.sv.levels;
    const totalMods = lv.fire + lv.armor + lv.engine;
    sim.weaponTier = sim.tank === "scout" ? (totalMods >= 4 ? 2 : totalMods >= 2 ? 1 : 0) : 0;
    const glass = dailyMut() === "glass_cannon";
    const maxHp = Math.round((112 + lv.armor * 24) * def.armor * (glass ? 0.5 : 1.0));
    const dmg = Math.round((22 + lv.fire * 3.4) * def.fire * (glass ? 2.5 : 1.0));
    const speed = Math.round((134 + lv.engine * 10) * def.speed * (dailyMut() === "turbo" ? 1.85 : 1.0));
    const reload = Math.max(0.24, 0.50 - lv.fire * 0.025);
    const sLv = chipLv("kill_shield");
    const shieldMax = sLv > 0 ? Math.round(maxHp * (0.45 + 0.15 * sLv)) : 0;
    if (!sim.player) {
      sim.player = { x: 365, y: 338, a: -0.95, aim: -0.95, r: 15, hp: maxHp, maxHp, damage: dmg, speed, reload, cd: 0, missileCd: 0, pulseCd: 0, chipMissileCd: 0, mineCd: 0, flameTick: 0, flash: 0, recoil: 0, shield: 0, shieldHp: 0, shieldMax, novaCd: 0, vx: 0, vy: 0, stealthed: false, onIce: false };
    } else {
      const ratio = sim.player.maxHp > 0 ? sim.player.hp / sim.player.maxHp : 1;
      sim.player.maxHp = maxHp;
      sim.player.hp = Math.min(maxHp, Math.max(1, Math.round(maxHp * ratio)));
      sim.player.damage = dmg;
      sim.player.speed = speed;
      sim.player.reload = reload;
      sim.player.shieldMax = shieldMax;
    }
  }
  sim.calcPlayerStats = calcPlayerStats;

  function addFx(kind, x, y, life, extra) {
    sim.fx.push(Object.assign({ kind, x, y, life, maxLife: life, a: 0 }, extra || {}));
  }
  function addPopup(x, y, text, col) {
    sim.popups.push({ x, y, text, col: col || "#ffd026", life: 0.95, maxLife: 0.95 });
  }
  function addOd(amount) {
    if (sim.mode !== "battle") return;
    const mult = dailyMut() === "overcharge" ? 3.0 : 1.0;
    const prev = sim.odEnergy;
    sim.odEnergy = Math.min(100, prev + amount * mult);
    if (prev < 100 && sim.odEnergy >= 100) {
      addPopup(sim.player.x, sim.player.y - 26, "OD 大招就绪!", "#ffd026");
      g.sfx("odReady", 1.0);
    }
  }
  function explode(x, y, big, radius) {
    addFx(big ? "barrelBoom" : "boom", x, y, big ? 0.85 : 0.62, { radius: radius || (big ? 88 : 44) });
    const n = big ? 8 : 5;
    for (let i = 0; i < n; i++) addFx("debris", x, y, 0.45 + i * 0.04, { a: (i / n) * Math.PI * 2 + sim.elapsed });
  }

  function buildMap(mapIndex, missionIdx) {
    const idx = clamp(mapIndex, 1, 6) - 1;
    const obs = MAP_TERRAIN[idx].map((v) => ({
      x: v[0], y: v[1], r: v[2], kind: v[3], hp: v[3] === "crate" ? 3 : 999, maxHp: 3, flash: 0,
    }));
    const bSet = BARREL_SETS[idx];
    const bCount = missionIdx >= 3 ? bSet.length : Math.min(3, bSet.length);
    for (let i = 0; i < bCount; i++) {
      obs.push({ x: bSet[i][0], y: bSet[i][1], r: 14, kind: "barrel", hp: 1, maxHp: 1, flash: 0 });
    }
    const zones = ZONE_SETS[idx].map((z) => Object.assign({}, z));
    return { obs, zones };
  }

  function spawnExtraBarrels(count) {
    for (let n = 0; n < count; n++) {
      for (let t = 0; t < 16; t++) {
        const x = 90 + rand() * (ARENA_W - 180), y = 76 + rand() * (ARENA_H - 152);
        if (dist2(x, y, 365, 338) < 95 * 95) continue;
        if (sim.obstacles.some((o) => dist2(x, y, o.x, o.y) < (o.r + 34) * (o.r + 34))) continue;
        sim.obstacles.push({ x, y, r: 14, kind: "barrel", hp: 1, maxHp: 1, flash: 0 });
        break;
      }
    }
  }

  function spawnEnemy(kind, x, y, summoned) {
    const sp = ENEMY_SPECS[kind] || ENEMY_SPECS.line;
    let hp = Math.round(sp.hp * (1 + sim.pressure * 0.14));
    let spd = sp.speed * (dailyMut() === "turbo" ? 1.85 : 1.0);
    let r = sp.r, bossName = "", bossCol = null, bossAbility = null;
    if (kind === "boss") {
      const bi = BOSSES[(sim.endless ? (sim.endless.bossCamp || 1) : sim.campaignIndex) - 1] || BOSSES[5];
      hp = Math.round(bi.hp * (1 + sim.pressure * 0.16));
      spd = bi.speed;
      r = bi.r;
      bossName = bi.name;
      bossCol = bi.col;
      bossAbility = bi.ability;
    }
    if (dailyMut() === "glass_cannon") hp = Math.max(12, Math.round(hp * 0.5));
    sim.enemies.push({
      kind, x, y, r, hp, maxHp: hp, speed: spd, a: Math.atan2(338 - y, 365 - x), aim: Math.atan2(338 - y, 365 - x),
      cd: 0.7 + rand() * 0.8, flash: 0, recoil: 0, burn: 0, burnTick: 0, slow: 0,
      summoned: !!summoned, bossName, bossCol, bossAbility, phase: 1,
      abilityCd: 3.2, shieldHp: bossAbility === "shield" ? Math.round(hp * 0.35) : 0,
      fuse: null, healTarget: null, strafeDir: rand() > 0.5 ? 1 : -1,
    });
  }

  function endlessWaveSpec(wave) {
    const isBoss = wave % 5 === 0;
    const pool = wave === 1 ? ["l","b","h","r","s"] : wave <= 3 ? ["l","b","h","r","m","t"] : ["h","r","m","t","b","h","l"];
    let count = Math.min(13, 4 + wave);
    let letters = [];
    if (isBoss) { letters = ["B","m","r","t"]; count = Math.max(6, Math.min(10, count)); }
    else if (wave === 1) { letters = ["h","r"]; }
    while (letters.length < count) letters.push(pool[Math.floor(rand() * pool.length)]);
    const base = Math.max(32, 46 - Math.floor((wave - 1) * 0.7));
    return {
      letters: letters.join(""), isBoss,
      bossCamp: 1 + ((Math.floor(wave / 5) - 1 + 6) % 6),
      pressure: Math.min(45, 2 + Math.floor((wave - 1) * 1.3)),
      timeLimit: isBoss ? base + 18 : base,
    };
  }

  function deployWave() {
    let letters = "sss";
    if (sim.endless) {
      const sp = endlessWaveSpec(sim.endless.wave);
      sim.pressure = sp.pressure;
      sim.endless.isBoss = sp.isBoss;
      sim.endless.bossCamp = sp.bossCamp;
      sim.endless.reviveAdded = 0;
      sim.timeLimit = sp.timeLimit;
      sim.remaining = sp.timeLimit;
      sim.timedOut = false;
      letters = sp.letters;
    } else if (sim.daily) {
      letters = sim.daily.waves[sim.wave - 1] || sim.daily.waves[0];
    } else {
      const waves = CAMPAIGN_WAVES[sim.campaignIndex - 1][sim.missionIndex - 1];
      letters = waves[sim.wave - 1] || waves[0];
    }
    const used = new Set();
    for (let i = 0; i < letters.length; i++) {
      const kind = KIND_MAP[letters[i]] || "line";
      let best = -1, bestScore = -1;
      for (let off = 0; off < PORTS.length; off++) {
        const j = (sim.mapIndex + sim.wave * 2 + i * 3 + off) % PORTS.length;
        if (used.has(j)) continue;
        const p = PORTS[j];
        let sc = dist2(p[0], p[1], sim.player.x, sim.player.y);
        if (sim.beacon) sc = Math.min(sc, dist2(p[0], p[1], sim.beacon.x, sim.beacon.y));
        if (sc > bestScore) { bestScore = sc; best = j; }
      }
      if (best < 0) best = i % PORTS.length;
      used.add(best);
      spawnEnemy(kind, PORTS[best][0], PORTS[best][1], false);
    }
  }

  function resetBattle(startImmediately) {
    if (sim.challenge) {
      sim.endless = null; sim.daily = null;
      sim.campaignIndex = sim.challenge.campaign;
      sim.missionIndex = sim.challenge.mission;
      sim.mapIndex = sim.campaignIndex;
      sim.stage = (sim.campaignIndex - 1) * 6 + sim.missionIndex;
      sim.pressure = Math.min(8, sim.campaignIndex - 1);
      sim.runSeed = sim.challenge.seed;
      if (!sim.savedTank) sim.savedTank = sim.tank;
      sim.tank = sim.challenge.tank;
      sim.challengeResult = null;
    } else if (sim.endless) {
      if (sim.savedTank) { sim.tank = sim.savedTank; sim.savedTank = null; }
      sim.campaignIndex = 6; sim.missionIndex = 1; sim.mapIndex = 6;
      sim.stage = sim.sv.checkpoint;
      sim.pressure = 2;
      sim.runSeed = (Date.now() ^ 0x5f3759df) & 0xffff;
      sim.endless = { wave: 1, clearedWaves: 0, score: 0, speedBonus: 0, chips: {}, choices: null, rerolledWave: 0, reviveAdded: 0, isBoss: false, bossCamp: 1 };
    } else if (sim.daily) {
      if (sim.savedTank) { sim.tank = sim.savedTank; sim.savedTank = null; }
      sim.campaignIndex = sim.daily.campaign;
      sim.missionIndex = sim.daily.mission;
      sim.mapIndex = sim.campaignIndex;
      sim.stage = sim.sv.checkpoint;
      sim.pressure = Math.min(6, sim.campaignIndex - 1);
      sim.runSeed = sim.daily.seed;
    } else {
      if (sim.savedTank) { sim.tank = sim.savedTank; sim.savedTank = null; }
      sim.stage = sim.sv.checkpoint;
      const tours = Math.floor((sim.stage - 1) / 6);
      sim.missionIndex = 1 + ((sim.stage - 1) % 6);
      sim.campaignIndex = 1 + (tours % 6);
      sim.mapIndex = sim.campaignIndex;
      sim.cycle = 1 + Math.floor(tours / 6);
      sim.pressure = Math.min(8, tours);
      sim.runSeed = (Date.now() + sim.stage * 131) & 0xffff;
    }
    sim.rng = sim.runSeed || 1337;
    const { obs, zones } = buildMap(sim.mapIndex, sim.missionIndex);
    sim.obstacles = obs; sim.zones = zones;
    if (dailyMut() === "barrel_fest") spawnExtraBarrels(12);

    sim.missionMode = sim.endless ? "endless" : sim.daily ? "daily" : MISSION_MODES[sim.campaignIndex - 1][sim.missionIndex - 1];
    sim.enemies = []; sim.bullets = []; sim.mortars = []; sim.meteors = [];
    sim.mines = []; sim.pickups = []; sim.drops = []; sim.fx = []; sim.popups = [];
    sim.drones = []; sim.lavaPools = [];
    sim.beacon = null; sim.beaconLost = false;
    sim.captureZone = null; sim.capturesDone = 0; sim.captureGoal = 3;
    sim.wave = 1; sim.waveWait = 0; sim.kills = 0; sim.elapsed = 0;
    sim.odEnergy = 0; sim.combo = 0; sim.comboTimer = 0; sim.maxCombo = 0; sim.comboBonus = 0;
    sim.dropCoins = 0; sim.bonusCoins = 0; sim.reward = 0; sim.firstClearReward = 0; sim.dailyFirstReward = 0; sim.seasonGain = 0;
    sim.revived = false; sim.shake = 0; sim.swarmTimer = 0; sim.meteorTimer = 4.5;
    sim.pickupSpawned = 0; sim.pickupTimer = dailyMut() === "supply_rain" ? 3.0 : 8.0;
    sim.buffs = { repair: 0, overdrive: 0, shield: 0 };

    if (sim.endless) {
      sim.waveCount = 9999; sim.goal = 0;
    } else if (sim.daily) {
      sim.waveCount = sim.daily.waves.length;
      sim.goal = sim.daily.waves.reduce((a, w) => a + w.length, 0);
      sim.timeLimit = 150; sim.remaining = 150;
    } else {
      const ws = CAMPAIGN_WAVES[sim.campaignIndex - 1][sim.missionIndex - 1];
      sim.waveCount = ws.length;
      sim.goal = ws.reduce((a, w) => a + w.length, 0);
      sim.timeLimit = Math.min(180, 60 + 5 * sim.goal); sim.remaining = sim.timeLimit;
    }
    sim.timedOut = false;

    if (sim.missionMode === "defend") {
      const bhp = 260 + sim.pressure * 40;
      sim.beacon = { x: 130, y: 255, r: 20, hp: bhp, maxHp: bhp, flash: 0 };
      sim.obstacles = sim.obstacles.filter((o) => dist2(o.x, o.y, 130, 255) >= 48 * 48);
    } else if (sim.missionMode === "capture") {
      const pt = CAPTURE_SPOTS[sim.mapIndex - 1][0];
      sim.captureZone = { x: pt[0], y: pt[1], r: 66, progress: 0, contested: false, idx: 0 };
    }

    sim.player = null;
    calcPlayerStats();
    if (sim.tank === "drone") {
      const cnt = rVal("drone", "core")[0];
      for (let k = 0; k < cnt; k++) sim.drones.push({ ang: (k / cnt) * Math.PI * 2, x: sim.player.x, y: sim.player.y, cd: 0.25 * (k + 1), berserk: false });
    }
    deployWave();
    sim.mode = startImmediately ? "battle" : "ready";
    if (startImmediately) sim.screen = "battle";
    syncAudioSettings();
  }
  sim.resetBattle = resetBattle;

  // Obstacle & movement collision helpers
  function moveUnit(u, dx, dy) {
    u.x = clamp(u.x + dx, 24, ARENA_W - 24);
    u.y = clamp(u.y + dy, 24, ARENA_H - 24);
    for (const o of sim.obstacles) {
      const d2 = dist2(u.x, u.y, o.x, o.y), minD = u.r + o.r;
      if (d2 < minD * minD && d2 > 1e-4) {
        const d = Math.sqrt(d2);
        u.x += ((u.x - o.x) / d) * (minD - d);
        u.y += ((u.y - o.y) / d) * (minD - d);
      }
    }
    for (const z of sim.zones) {
      if (z.kind === "water") {
        const d2 = dist2(u.x, u.y, z.x, z.y), minD = u.r + z.r;
        if (d2 < minD * minD && d2 > 1e-4) {
          const d = Math.sqrt(d2);
          u.x += ((u.x - z.x) / d) * (minD - d);
          u.y += ((u.y - z.y) / d) * (minD - d);
        }
      }
    }
    u.x = clamp(u.x, 24, ARENA_W - 24);
    u.y = clamp(u.y, 24, ARENA_H - 24);
  }

  function finishBattle(won) {
    if (sim.mode === "won" || sim.mode === "lost") return;
    if (sim.endless) won = false;
    if (won && (sim.beaconLost || (sim.beacon && sim.beacon.hp <= 0))) won = false;
    sim.mode = won ? "won" : "lost";
    // Vacuum remaining drops on win/endless
    if (won || sim.endless) {
      for (const d of sim.drops) { sim.dropCoins += d.value; sim.bonusCoins += d.value; }
      sim.drops = [];
    }
    sim.bullets = []; sim.mortars = []; sim.meteors = [];
    sim.sv.season.sorties += 1;
    if (won) sim.sv.season.wins += 1;
    sim.sv.bestCombo = Math.max(sim.sv.bestCombo || 0, sim.maxCombo);

    if (sim.endless) {
      const cw = sim.endless.clearedWaves;
      sim.endless.score = Math.floor(cw * 200 + sim.kills * 15 + sim.maxCombo * 20 + sim.endless.speedBonus);
      sim.reward = clamp(Math.floor(cw * 22 + sim.kills * 2 + sim.bonusCoins), 6, 680);
      sim.seasonGain = Math.min(240, cw * 15 + Math.floor(sim.kills * 1.5));
      sim.sv.endlessBestWave = Math.max(sim.sv.endlessBestWave || 0, cw);
      sim.sv.endlessBestScore = Math.max(sim.sv.endlessBestScore || 0, sim.endless.score);
    } else if (sim.daily) {
      sim.reward = won ? (36 + sim.kills * 2 + sim.bonusCoins + sim.comboBonus) : (6 + sim.kills * 2);
      sim.seasonGain = won ? 35 : 10;
      const dk = String(sim.daily.dateId);
      if (won && !sim.sv.dailyClearedDates[dk]) {
        sim.sv.dailyClearedDates[dk] = true;
        sim.dailyFirstReward = 180;
        sim.seasonGain += 80;
      }
    } else if (sim.challenge) {
      sim.reward = won ? (24 + sim.kills * 2 + sim.bonusCoins) : 6;
      sim.seasonGain = won ? 25 : 8;
      const myTime = Math.max(1, Math.round(sim.elapsed));
      const beatT = myTime < sim.challenge.targetTime;
      const beatC = sim.maxCombo > sim.challenge.targetCombo;
      const beaten = won && (beatT || beatC);
      let bounty = 0;
      if (beaten && !sim.sv.beatenChallenges[sim.challenge.code]) {
        sim.sv.beatenChallenges[sim.challenge.code] = true;
        bounty = 120;
      }
      sim.challengeResult = { beaten, bounty, myTime, myCombo: sim.maxCombo };
      sim.reward += bounty;
    } else {
      sim.reward = won ? (28 + sim.kills + Math.min(sim.stage, 15) * 3 + sim.bonusCoins + sim.comboBonus) : (4 + sim.kills * 2);
      sim.seasonGain = won ? (28 + sim.kills) : (8 + Math.floor(sim.kills * 0.5));
      if (won) {
        if (sim.missionIndex === 6 && !sim.sv.firstClear[String(sim.campaignIndex)]) {
          sim.sv.firstClear[String(sim.campaignIndex)] = true;
          sim.firstClearReward = FIRST_CLEAR_BONUS[sim.campaignIndex - 1] || 300;
        }
        sim.sv.checkpoint = Math.max(sim.sv.checkpoint, Math.min(72, sim.stage + 1));
        const code = encodeChallenge(sim.campaignIndex, sim.missionIndex, sim.tank, sim.elapsed, sim.maxCombo, sim.runSeed);
        sim.sv.lastOwnChallenge = { code, campaign: sim.campaignIndex, mission: sim.missionIndex, tank: sim.tank, timeSec: Math.max(1, Math.round(sim.elapsed)), combo: sim.maxCombo, seed: sim.runSeed };
      }
    }
    sim.sv.coins = Math.min(99999999, sim.sv.coins + sim.reward + sim.firstClearReward + sim.dailyFirstReward);
    sim.sv.season.points += sim.seasonGain;
    sim.persist();
    g.sfx(won ? "win" : "lose", 1.0);
  }

  function hitEnemyObj(target, dmg, noOd) {
    const idx = sim.enemies.indexOf(target);
    if (idx < 0) return;
    const e = sim.enemies[idx];
    let dealt = dmg;
    if (e.shieldHp > 0) {
      const absorb = Math.min(e.shieldHp, dealt);
      e.shieldHp -= absorb;
      dealt -= absorb;
    }
    e.hp -= dealt;
    e.flash = 0.14;
    if (!noOd) addOd(3.5);
    if (e.hp <= 0) {
      sim.enemies.splice(idx, 1);
      explode(e.x, e.y, e.kind === "heavy" || e.kind === "boss");
      if (sim.sv.settings.shake) sim.shake = Math.max(sim.shake, e.kind === "boss" ? 0.55 : 0.22);
      if (!e.summoned) sim.kills += 1;
      if (e.kind === "rusher") {
        addFx("barrelBoom", e.x, e.y, 0.45, { radius: 60 });
        addPopup(e.x, e.y - 16, "拦截引爆!", "#ff9933");
        const near = sim.enemies.filter((o) => dist2(o.x, o.y, e.x, e.y) <= (60 + o.r) * (60 + o.r));
        for (const o of near) hitEnemyObj(o, 40, true);
      }
      sim.combo = sim.comboTimer > 0 ? sim.combo + 1 : 1;
      sim.comboTimer = 5.0;
      sim.maxCombo = Math.max(sim.maxCombo, sim.combo);
      if (sim.combo >= 2) {
        const bns = sim.combo >= 5 ? 6 : sim.combo >= 3 ? 3 : 1;
        sim.comboBonus += bns;
        addPopup(e.x, e.y - 22, "COMBO ×" + sim.combo, sim.combo >= 5 ? "#ff4d54" : sim.combo >= 3 ? "#ffd026" : "#00c6ff");
      }
      const mLv = chipLv("magnet2x");
      const val = Math.round((sim.combo >= 5 ? 4 : sim.combo >= 3 ? 3 : 2) * (mLv > 0 ? 1.5 + 0.5 * mLv : 1) * (dailyMut() === "supply_rain" ? 2 : 1));
      const cnt = e.kind === "boss" ? 8 : 3;
      for (let k = 0; k < cnt; k++) {
        const a = (k / cnt) * Math.PI * 2 + rand();
        sim.drops.push({ x: e.x, y: e.y, vx: Math.cos(a) * 85, vy: Math.sin(a) * 85, age: 0, value: val, seed: rand() * 6.28 });
      }
      addOd(e.kind === "boss" ? 40 : 16);
      const sLv = chipLv("kill_shield");
      if (sLv > 0 && sim.player.shieldMax > 0) {
        sim.player.shieldHp = Math.min(sim.player.shieldMax, sim.player.shieldHp + Math.round(sim.player.maxHp * (0.05 + 0.05 * sLv)));
      }
      if (chipLv("lava_pool") > 0) sim.lavaPools.push({ x: e.x, y: e.y, r: 48 + chipLv("lava_pool") * 10, life: 5.0 });
      g.sfx("kill", 0.9, 1 + Math.min(0.5, sim.combo * 0.06));
    }
  }

  function detonateProp(o) {
    const idx = sim.obstacles.indexOf(o);
    if (idx < 0) return;
    sim.obstacles.splice(idx, 1);
    if (o.kind === "barrel") {
      explode(o.x, o.y, true, 96);
      if (sim.sv.settings.shake) sim.shake = Math.max(sim.shake, 0.45);
      addPopup(o.x, o.y - 18, "高爆殉爆!", "#ff6633");
      g.sfx("barrel", 1.0);
      const hitE = sim.enemies.filter((e) => dist2(e.x, e.y, o.x, o.y) <= (98 + e.r) * (98 + e.r));
      for (const e of hitE) hitEnemyObj(e, 92, false);
      const hitP = sim.obstacles.filter((p) => (p.kind === "barrel" || p.kind === "crate") && dist2(p.x, p.y, o.x, o.y) <= (98 + p.r) * (98 + p.r));
      for (const p of hitP) detonateProp(p);
    } else if (o.kind === "crate") {
      explode(o.x, o.y, false, 36);
      for (let k = 0; k < 3; k++) sim.drops.push({ x: o.x, y: o.y, vx: (rand() - 0.5) * 90, vy: (rand() - 0.5) * 90, age: 0, value: 4, seed: rand() * 6 });
      g.sfx("boom", 0.7);
    }
  }

  function damagePlayer(dmg) {
    const p = sim.player;
    if (!p || p.shield > 0 || sim.mode !== "battle") return;
    let raw = dmg * (dailyMut() === "glass_cannon" ? 2.5 : 1.0);
    const nLv = chipLv("hit_nova");
    if (nLv > 0 && p.novaCd <= 0) {
      p.novaCd = Math.max(1.6, 2.6 - 0.35 * nLv);
      const nr = 125 + (nLv - 1) * 30;
      addFx("empWave", p.x, p.y, 0.55, { radius: nr });
      addPopup(p.x, p.y - 24, "反震力场!", "#00c6ff");
      const near = sim.enemies.filter((e) => dist2(e.x, e.y, p.x, p.y) <= (nr + e.r) * (nr + e.r));
      for (const e of near) { hitEnemyObj(e, p.damage * (1.2 + 0.4 * nLv), true); e.slow = 1.6; }
    }
    if (p.shieldHp > 0) {
      const ab = Math.min(p.shieldHp, raw);
      p.shieldHp -= ab; raw -= ab;
    }
    if (raw > 0) {
      p.hp = Math.max(0, p.hp - raw);
      p.flash = 0.16;
      if (sim.sv.settings.shake) sim.shake = Math.max(sim.shake, 0.25);
      g.sfx("hurt", 0.9);
      if (p.hp <= 0) finishBattle(false);
    }
  }

  function damageBeacon(dmg) {
    if (!sim.beacon || sim.beaconLost || sim.mode !== "battle") return;
    sim.beacon.hp = Math.max(0, sim.beacon.hp - dmg);
    sim.beacon.flash = 0.22;
    addPopup(sim.beacon.x, sim.beacon.y - 24, "信标 -" + Math.round(dmg), "#ff4d54");
    g.sfx("hurt", 0.8);
    if (sim.beacon.hp <= 0) {
      sim.beaconLost = true;
      explode(sim.beacon.x, sim.beacon.y, true, 110);
      finishBattle(false);
    }
  }

  function shoot(u, enemy, kind) {
    const a = u.aim;
    const mut = dailyMut();
    let speed = enemy ? 132 : 410;
    let damage = enemy ? (9 + sim.pressure * 1.15) : u.damage;
    let wings = 0, spread = 0.16, bounces = mut === "ricochet2" ? 2 : 0, pierceLeft = 0;
    if (enemy) {
      if (u.kind === "line") speed = 170;
      else if (u.kind === "heavy") { speed = 112; damage += 7; }
      else if (u.kind === "burst") wings = 1;
      else if (u.kind === "boss") { wings = u.phase; damage += 4; }
    } else if (kind === "missile") {
      speed = 260; damage *= 1.55;
      wings = chipLv("missile_salvo"); spread = 0.22;
    } else if (kind === "pulse") {
      speed = 320; damage *= rVal("pulse", "damage");
    } else {
      bounces += chipLv("ricochet");
      const sLv = chipLv("split3");
      if (sLv > 0) { wings = sLv >= 3 ? 2 : 1; spread = 0.17; }
      pierceLeft = chipLv("pierce");
      if (pierceLeft > 0) damage *= 1 + 0.15 * pierceLeft;
    }
    if (mut === "turbo") speed *= 1.4;
    for (let j = -wings; j <= wings; j++) {
      const ang = a + j * spread;
      sim.bullets.push({
        x: u.x + Math.cos(ang) * 16, y: u.y + Math.sin(ang) * 16,
        vx: Math.cos(ang) * speed, vy: Math.sin(ang) * speed,
        enemy, kind: kind || "bolt", life: (enemy ? 4.8 : 2.5) + bounces * 0.8,
        damage: (!enemy && j !== 0 && !kind) ? damage * 0.72 : damage, bounces, pierceLeft, hitSet: new Set(),
      });
    }
    u.recoil = 1.0;
    addFx("muzzle", u.x + Math.cos(a) * 20, u.y + Math.sin(a) * 20, 0.12, { a });
    if (!enemy) g.sfx("shot", 0.75);
  }

  function fireRail(isSuper) {
    const p = sim.player;
    const a = p.aim, dx = Math.cos(a), dy = Math.sin(a);
    const x1 = p.x + dx * 20, y1 = p.y + dy * 20;
    const x2 = x1 + dx * 960, y2 = y1 + dy * 960;
    const [bw, armorB] = rVal("rail", "beam");
    const halfW = isSuper ? 42 : bw;
    const dmg = p.damage * rVal("rail", "core") * (isSuper ? 2.2 : 1.0) * (1 + 0.15 * chipLv("pierce"));
    addFx("railBeam", x1, y1, isSuper ? 0.56 : 0.30, { x2, y2, width: halfW });
    p.recoil = 1.0;
    g.sfx("rail", 1.0);
    if (sim.sv.settings.shake) sim.shake = Math.max(sim.shake, isSuper ? 0.45 : 0.18);
    // Snapshot enemies & props along beam segment!
    const segD2 = (px, py) => {
      const t = clamp(((px - x1) * dx + (py - y1) * dy) / 960, 0, 1);
      return dist2(x1 + dx * t * 960, y1 + dy * t * 960, px, py);
    };
    const hitE = sim.enemies.filter((e) => segD2(e.x, e.y) <= (halfW + e.r) * (halfW + e.r));
    for (const e of hitE) {
      const extra = (e.kind === "heavy" || e.kind === "boss") ? armorB : 1;
      hitEnemyObj(e, dmg * extra, isSuper);
    }
    const hitP = sim.obstacles.filter((o) => (o.kind === "crate" || o.kind === "barrel") && segD2(o.x, o.y) <= (halfW + o.r) * (halfW + o.r));
    for (const o of hitP) detonateProp(o);
  }

  function triggerOD() {
    if (sim.mode !== "battle" || sim.odEnergy < 100) return false;
    sim.odEnergy = 0;
    const p = sim.player, t = sim.tank;
    p.shield = Math.max(p.shield, 2.2);
    if (sim.sv.settings.shake) sim.shake = Math.max(sim.shake, 0.45);
    addPopup(p.x, p.y - 30, TANK_BY_ID[t].ultName + "!", TANK_BY_ID[t].ultCol);
    if (t === "scout") {
      moveUnit(p, Math.cos(p.aim) * 110, Math.sin(p.aim) * 110);
      addFx("empWave", p.x, p.y, 0.5, { radius: 95 });
      for (let k = -2; k <= 2; k++) {
        const ang = p.aim + k * 0.24;
        sim.bullets.push({ x: p.x, y: p.y, vx: Math.cos(ang) * 270, vy: Math.sin(ang) * 270, enemy: false, kind: "missile", life: 3.0, damage: p.damage * 1.8, bounces: 0, pierceLeft: 0, hitSet: new Set() });
      }
      g.sfx("rail", 1.0, 1.2);
    } else if (t === "flame") {
      addFx("barrelBoom", p.x, p.y, 0.72, { radius: 175 });
      const near = sim.enemies.filter((e) => dist2(e.x, e.y, p.x, p.y) <= 185 * 185);
      for (const e of near) { hitEnemyObj(e, p.damage * 3.0, true); e.burn = 4.0; }
      g.sfx("barrel", 1.0);
    } else if (t === "mine") {
      addFx("empWave", p.x, p.y, 0.65, { radius: 220 });
      for (let k = 0; k < 5; k++) {
        const a = (k / 5) * Math.PI * 2;
        sim.mines.push({ x: clamp(p.x + Math.cos(a) * 58, 30, ARENA_W - 30), y: clamp(p.y + Math.sin(a) * 58, 30, ARENA_H - 30), life: 22, r: rVal("mine", "blast"), dmg: rVal("mine", "core") * 1.4 });
      }
      for (const e of sim.enemies) e.slow = 3.2;
      g.sfx("pickup", 1.0, 0.7);
    } else if (t === "rail") {
      fireRail(true);
    } else if (t === "drone") {
      sim.swarmTimer = rVal("drone", "guard")[1];
      for (let k = 0; k < 3; k++) sim.drones.push({ ang: k * 2.1, x: p.x, y: p.y, cd: 0.1, berserk: true });
      addFx("empWave", p.x, p.y, 0.55, { radius: 135 });
      g.sfx("odReady", 1.0, 1.3);
    }
    return true;
  }
  sim.triggerOD = triggerOD;

  function rollChips(avoidIds) {
    const avoid = new Set(avoidIds || []);
    const hull = sim.tank;
    const pool = ENDLESS_CHIPS.filter((c) => {
      if (chipLv(c.id) >= c.maxLv) return false;
      if (c.id === "ricochet" && (hull === "flame" || hull === "rail")) return false;
      return true;
    });
    const pref = pool.filter((c) => !avoid.has(c.id));
    const src = pref.length >= 3 ? pref : pool;
    const copy = src.slice();
    const out = [];
    while (out.length < 3 && copy.length > 0) {
      const idx = Math.floor(rand() * copy.length);
      const c = copy.splice(idx, 1)[0];
      out.push(Object.assign({}, c, { nextLv: chipLv(c.id) + 1 }));
    }
    return out;
  }

  sim.pickChip = function (idx) {
    if (!sim.endless || sim.mode !== "chip_pick" || !sim.endless.choices) return;
    const ch = sim.endless.choices[idx];
    if (!ch) return;
    sim.endless.chips[ch.id] = Math.min(ch.maxLv, chipLv(ch.id) + 1);
    sim.endless.choices = null;
    calcPlayerStats();
    sim.player.hp = Math.min(sim.player.maxHp, sim.player.hp + Math.round(sim.player.maxHp * 0.16));
    if (ch.id === "kill_shield") sim.player.shieldHp = Math.min(sim.player.shieldMax, sim.player.shieldHp + Math.round(sim.player.maxHp * 0.2));
    sim.endless.wave += 1;
    sim.wave = sim.endless.wave;
    deployWave();
    sim.mode = "battle";
    g.sfx("upgrade", 1.0);
  };

  sim.rerollChips = function () {
    if (!sim.endless || sim.mode !== "chip_pick" || sim.endless.rerolledWave === sim.endless.wave) return;
    const avoid = (sim.endless.choices || []).map((c) => c.id);
    sim.endless.rerolledWave = sim.endless.wave;
    sim.endless.choices = rollChips(avoid);
    g.sfx("pickup", 0.9);
  };

  sim.reviveRun = function () {
    if (sim.mode !== "lost" || sim.revived) return false;
    sim.revived = true;
    const prevRem = Math.max(0, sim.remaining);
    const nextRem = Math.max(prevRem, 30);
    if (sim.endless) sim.endless.reviveAdded += nextRem - prevRem;
    sim.remaining = nextRem;
    sim.timedOut = false;
    sim.player.hp = sim.player.maxHp;
    sim.player.shield = 2.8;
    if (sim.beacon) { sim.beacon.hp = sim.beacon.maxHp; sim.beaconLost = false; }
    for (const e of sim.enemies) { e.cd = Math.max(e.cd, 2.0); e.fuse = null; }
    sim.mode = "battle";
    addFx("empWave", sim.player.x, sim.player.y, 0.65, { radius: 140 });
    g.sfx("odReady", 1.0);
    return true;
  };

  function stepBattle(dt, dx, dy, aimWorld, fire) {
    if (sim.mode !== "battle") return;
    sim.elapsed += dt;
    sim.shake = Math.max(0, sim.shake - dt * 1.8);
    if (sim.comboTimer > 0) { sim.comboTimer -= dt; if (sim.comboTimer <= 0) sim.combo = 0; }
    for (const k of ["repair","overdrive","shield"]) if (sim.buffs[k] > 0) sim.buffs[k] = Math.max(0, sim.buffs[k] - dt);

    sim.remaining = Math.max(0, sim.remaining - dt);
    if (sim.remaining <= 0) { sim.timedOut = true; finishBattle(false); return; }

    // Update EM laser gates & Starfall Keep meteors
    for (const z of sim.zones) {
      if (z.kind === "gate") {
        const cyc = (sim.elapsed + (z.phase || 0)) % 7.5;
        z.state = cyc < 3.4 ? "closed" : cyc < 4.5 ? "warn" : "open";
      }
    }
    if (sim.mapIndex === 6) {
      sim.meteorTimer -= dt;
      if (sim.meteorTimer <= 0) {
        sim.meteorTimer = 5.5 + rand() * 3.0;
        sim.meteors.push({ x: 140 + rand() * (ARENA_W - 280), y: 90 + rand() * (ARENA_H - 180), r: 62, t: 2.1, maxT: 2.1 });
      }
    }
    for (let i = sim.meteors.length - 1; i >= 0; i--) {
      const m = sim.meteors[i];
      m.t -= dt;
      if (m.t <= 0) {
        sim.meteors.splice(i, 1);
        explode(m.x, m.y, true, m.r);
        g.sfx("barrel", 0.9);
        const hitE = sim.enemies.filter((e) => dist2(e.x, e.y, m.x, m.y) <= (m.r + e.r) * (m.r + e.r));
        for (const e of hitE) hitEnemyObj(e, 85, true);
        if (dist2(sim.player.x, sim.player.y, m.x, m.y) <= (m.r + sim.player.r) * (m.r + sim.player.r)) damagePlayer(28);
      }
    }

    // Tactical supply pickups
    const maxPk = dailyMut() === "supply_rain" ? 8 : 3;
    sim.pickupTimer -= dt;
    if (sim.pickupTimer <= 0 && sim.pickupSpawned < maxPk) {
      sim.pickupTimer = dailyMut() === "supply_rain" ? 5.0 : 12.0;
      sim.pickupSpawned += 1;
      const kinds = ["repair","overdrive","shield","supply","strike"];
      sim.pickups.push({ kind: kinds[Math.floor(rand() * kinds.length)], x: 140 + rand() * (ARENA_W - 280), y: 90 + rand() * (ARENA_H - 180), life: 20 });
    }
    const p = sim.player;
    for (let i = sim.pickups.length - 1; i >= 0; i--) {
      const pk = sim.pickups[i];
      pk.life -= dt;
      if (pk.life <= 0) { sim.pickups.splice(i, 1); continue; }
      if (dist2(p.x, p.y, pk.x, pk.y) <= (p.r + 22) * (p.r + 22)) {
        sim.pickups.splice(i, 1);
        g.sfx("pickup", 1.0);
        if (pk.kind === "repair") { p.hp = Math.min(p.maxHp, p.hp + Math.round(p.maxHp * 0.35)); addPopup(p.x, p.y - 24, "紧急抢修!", "#40e088"); }
        else if (pk.kind === "overdrive") { sim.buffs.overdrive = 7; addPopup(p.x, p.y - 24, "引擎超载!", "#ffd026"); }
        else if (pk.kind === "shield") { p.shield = 5; addPopup(p.x, p.y - 24, "能量护盾!", "#00c6ff"); }
        else if (pk.kind === "supply") { sim.bonusCoins += 20; addPopup(p.x, p.y - 24, "零件 +20", "#ffd026"); }
        else if (pk.kind === "strike") {
          addPopup(p.x, p.y - 24, "轨道空袭!", "#ff4d54");
          const tgts = sim.enemies.slice(0, 3);
          for (const e of tgts) { addFx("orbital", e.x, e.y, 0.7); hitEnemyObj(e, 110, false); }
        }
      }
    }

    // Player terrain effects & movement
    p.stealthed = false; p.onIce = dailyMut() === "frost_drift";
    let inSand = false;
    for (const z of sim.zones) {
      if (z.kind === "brush" && dist2(p.x, p.y, z.x, z.y) <= z.r * z.r) p.stealthed = true;
      else if (z.kind === "quicksand" && dist2(p.x, p.y, z.x, z.y) <= z.r * z.r) inSand = true;
      else if (z.kind === "ice" && dist2(p.x, p.y, z.x, z.y) <= z.r * z.r) p.onIce = true;
    }
    const len = Math.hypot(dx, dy);
    if (len > 1) { dx /= len; dy /= len; }
    let spd = p.speed * (sim.buffs.overdrive > 0 ? 1.32 : 1.0) * (inSand ? 0.58 : p.onIce ? 1.28 : 1.0);
    if (p.onIce) {
      const k = 1 - Math.exp(-3.5 * dt);
      p.vx += (dx * spd - p.vx) * k;
      p.vy += (dy * spd - p.vy) * k;
      if (Math.hypot(p.vx, p.vy) > 4) { p.a = Math.atan2(p.vy, p.vx); moveUnit(p, p.vx * dt, p.vy * dt); }
    } else if (len > 0.05) {
      p.a = Math.atan2(dy, dx);
      moveUnit(p, dx * spd * dt, dy * spd * dt);
    }

    // Aiming (Auto-Aim nearest enemy OR manual cursor)
    if (sim.sv.settings.autoAim && !aimWorld && sim.enemies.length > 0) {
      let best = null, bd = Infinity;
      for (const e of sim.enemies) { const d = dist2(p.x, p.y, e.x, e.y); if (d < bd) { bd = d; best = e; } }
      if (best) p.aim = Math.atan2(best.y - p.y, best.x - p.x);
    } else if (aimWorld) {
      p.aim = Math.atan2(aimWorld.y - p.y, aimWorld.x - p.x);
    }

    p.cd = Math.max(0, p.cd - dt);
    p.missileCd = Math.max(0, p.missileCd - dt);
    p.pulseCd = Math.max(0, p.pulseCd - dt);
    p.chipMissileCd = Math.max(0, p.chipMissileCd - dt);
    p.mineCd = Math.max(0, p.mineCd - dt);
    p.flash = Math.max(0, p.flash - dt);
    p.recoil = Math.max(0, p.recoil - dt * 7);
    p.shield = Math.max(0, p.shield - dt);
    p.novaCd = Math.max(0, p.novaCd - dt);

    // Player weapon fire
    if (fire) {
      const cdMult = sim.buffs.overdrive > 0 ? 0.65 : 1.0;
      if (sim.tank === "flame") {
        p.flameTick -= dt;
        if (p.flameTick <= 0) {
          p.flameTick = 0.14 * cdMult;
          const [reach, cone] = rVal("flame", "range");
          const [bSecs, bDmg] = rVal("flame", "burn");
          const fDmg = p.damage * 0.42 * rVal("flame", "core");
          addFx("flameJet", p.x, p.y, 0.16, { a: p.aim, reach });
          g.sfx("flame", 0.7);
          const hitE = sim.enemies.filter((e) => {
            const d2 = dist2(p.x, p.y, e.x, e.y);
            if (d2 > (reach + e.r) * (reach + e.r)) return false;
            let da = Math.abs(Math.atan2(e.y - p.y, e.x - p.x) - p.aim);
            if (da > Math.PI) da = Math.PI * 2 - da;
            return da <= cone;
          });
          for (const e of hitE) { hitEnemyObj(e, fDmg, false); e.burn = Math.max(e.burn, bSecs); e.burnDmg = bDmg; }
          const hitP = sim.obstacles.filter((o) => (o.kind === "crate" || o.kind === "barrel") && dist2(p.x, p.y, o.x, o.y) <= (reach + o.r) * (reach + o.r));
          for (const o of hitP) {
            let da = Math.abs(Math.atan2(o.y - p.y, o.x - p.x) - p.aim);
            if (da > Math.PI) da = Math.PI * 2 - da;
            if (da <= cone) { o.hp -= 1; o.flash = 0.12; if (o.hp <= 0) detonateProp(o); }
          }
        }
      } else if (sim.tank === "rail") {
        if (p.cd <= 0) { fireRail(false); p.cd = rVal("rail", "charge") * cdMult; }
      } else {
        if (p.cd <= 0) { shoot(p, false); p.cd = p.reload * (sim.tank === "drone" ? 1.22 : 1.0) * cdMult; }
        if (sim.tank === "scout" && sim.weaponTier >= 1 && p.missileCd <= 0 && sim.enemies.length > 0) {
          shoot(p, false, "missile"); p.missileCd = rVal("missile", "cooldown") * cdMult;
        }
        if (sim.tank === "scout" && sim.weaponTier >= 2 && p.pulseCd <= 0) {
          shoot(p, false, "pulse"); p.pulseCd = rVal("pulse", "cooldown") * cdMult;
        }
      }
      if (chipLv("missile_salvo") > 0 && (sim.tank !== "scout" || sim.weaponTier < 1) && p.chipMissileCd <= 0 && sim.enemies.length > 0) {
        shoot(p, false, "missile");
        p.chipMissileCd = Math.max(1.5, 3.4 - 0.6 * chipLv("missile_salvo"));
      }
    }

    // Automatic mines (Mine hull or Mine Chain chip)
    if ((sim.tank === "mine" || chipLv("mine_chain") > 0) && len > 0.1 && p.mineCd <= 0) {
      const [cap, gap] = rVal("mine", "count");
      if (sim.mines.length < cap + chipLv("mine_chain") * 3) {
        sim.mines.push({ x: p.x, y: p.y, life: 22, r: rVal("mine", "blast"), dmg: rVal("mine", "core") });
        p.mineCd = gap;
      }
    }

    // Autonomous 3D Drones (Drone Carrier hull)
    if (sim.swarmTimer > 0) {
      sim.swarmTimer -= dt;
      if (sim.swarmTimer <= 0) sim.drones = sim.drones.filter((d) => !d.berserk);
    }
    const [dGap, dRng] = rVal("drone", "rate");
    const dMult = rVal("drone", "core")[1];
    for (let i = 0; i < sim.drones.length; i++) {
      const dr = sim.drones[i];
      dr.ang += dt * (dr.berserk ? 3.8 : 2.1);
      const rad = dr.berserk ? 52 : 38;
      dr.x = p.x + Math.cos(dr.ang) * rad;
      dr.y = p.y + Math.sin(dr.ang) * rad;
      dr.cd -= dt;
      if (dr.cd <= 0 && sim.enemies.length > 0) {
        let best = null, bd = dRng * dRng;
        for (const e of sim.enemies) { const d = dist2(dr.x, dr.y, e.x, e.y); if (d < bd) { bd = d; best = e; } }
        if (best) {
          dr.cd = dr.berserk ? dGap * 0.5 : dGap;
          const ang = Math.atan2(best.y - dr.y, best.x - dr.x);
          sim.bullets.push({ x: dr.x, y: dr.y, vx: Math.cos(ang) * 380, vy: Math.sin(ang) * 380, enemy: false, kind: "bolt", life: 1.5, damage: p.damage * dMult, bounces: 0, pierceLeft: 0, hitSet: new Set() });
        }
      }
    }

    // Capture zone progress
    if (sim.missionMode === "capture" && sim.captureZone) {
      const cz = sim.captureZone;
      const inZone = dist2(p.x, p.y, cz.x, cz.y) <= cz.r * cz.r;
      const eIn = sim.enemies.some((e) => dist2(e.x, e.y, cz.x, cz.y) <= cz.r * cz.r);
      cz.contested = inZone && eIn;
      if (inZone && !eIn) cz.progress = Math.min(1, cz.progress + dt * 0.28);
      if (cz.progress >= 1) {
        sim.capturesDone += 1;
        addFx("orbital", cz.x, cz.y, 0.85);
        addPopup(cz.x, cz.y - 26, `据点占领 ${sim.capturesDone}/${sim.captureGoal} · 轨道轰炸!`, "#00e4ff");
        g.sfx("rail", 1.0, 0.75);
        const blasted = sim.enemies.filter((e) => dist2(e.x, e.y, cz.x, cz.y) <= 240 * 240);
        for (const e of blasted) hitEnemyObj(e, 140, false);
        if (sim.capturesDone >= sim.captureGoal) { finishBattle(true); return; }
        const pts = CAPTURE_SPOTS[sim.mapIndex - 1];
        const nextIdx = (cz.idx + 1) % pts.length;
        sim.captureZone = { x: pts[nextIdx][0], y: pts[nextIdx][1], r: 66, progress: 0, contested: false, idx: nextIdx };
      }
    }

    // Enemy AI & Specialist Abilities
    const aiSnap = sim.enemies.slice();
    for (const e of aiSnap) {
      if (sim.mode !== "battle" || !sim.enemies.includes(e)) continue;
      e.flash = Math.max(0, e.flash - dt);
      e.recoil = Math.max(0, e.recoil - dt * 6);
      e.slow = Math.max(0, e.slow - dt);
      e.cd -= dt;
      if (e.burn > 0) {
        e.burn -= dt; e.burnTick -= dt;
        if (e.burnTick <= 0) { e.burnTick = 0.5; hitEnemyObj(e, e.burnDmg || 4, true); if (!sim.enemies.includes(e)) continue; }
      }
      const spd = e.speed * (e.slow > 0 ? 0.45 : 1.0);
      const tgt = (sim.beacon && (e.kind === "rusher" || e.kind === "scout")) ? sim.beacon : p;
      const dxE = tgt.x - e.x, dyE = tgt.y - e.y, dE = Math.hypot(dxE, dyE) || 1;
      e.aim = Math.atan2(dyE, dxE);
      e.healTarget = null;

      if (e.kind === "rusher") {
        e.a = e.aim;
        moveUnit(e, (dxE / dE) * spd * dt, (dyE / dE) * spd * dt);
        if (dE <= e.r + tgt.r + 18 && e.fuse == null) e.fuse = 0.65;
        if (e.fuse != null) {
          e.fuse -= dt;
          if (e.fuse <= 0) {
            const idx = sim.enemies.indexOf(e);
            if (idx >= 0) sim.enemies.splice(idx, 1);
            explode(e.x, e.y, true, 70);
            g.sfx("barrel", 0.9);
            if (dist2(e.x, e.y, p.x, p.y) <= 72 * 72) damagePlayer(28);
            if (sim.beacon && dist2(e.x, e.y, sim.beacon.x, sim.beacon.y) <= 72 * 72) damageBeacon(42);
            continue;
          }
        }
      } else if (e.kind === "medic") {
        let hurt = null, bestRatio = 0.96;
        for (const o of sim.enemies) {
          if (o === e || o.kind === "medic") continue;
          const rt = o.hp / o.maxHp;
          if (rt < bestRatio && dist2(e.x, e.y, o.x, o.y) < 220 * 220) { bestRatio = rt; hurt = o; }
        }
        if (hurt) {
          e.healTarget = hurt;
          hurt.hp = Math.min(hurt.maxHp, hurt.hp + (12 + sim.pressure * 1.4) * dt);
          const hx = hurt.x - e.x, hy = hurt.y - e.y, hd = Math.hypot(hx, hy) || 1;
          if (hd > 85) { e.a = Math.atan2(hy, hx); moveUnit(e, (hx / hd) * spd * dt, (hy / hd) * spd * dt); }
        } else if (dE > 180) {
          e.a = e.aim; moveUnit(e, (dxE / dE) * spd * dt, (dyE / dE) * spd * dt);
        }
      } else if (e.kind === "mortar") {
        if (dE < 170) { e.a = e.aim + Math.PI; moveUnit(e, -(dxE / dE) * spd * dt, -(dyE / dE) * spd * dt); }
        else if (dE > 360) { e.a = e.aim; moveUnit(e, (dxE / dE) * spd * dt, (dyE / dE) * spd * dt); }
        if (e.cd <= 0 && (!p.stealthed || dE < 150)) {
          e.cd = 3.2;
          sim.mortars.push({ sx: e.x, sy: e.y, tx: p.x + (rand() - 0.5) * 44, ty: p.y + (rand() - 0.5) * 44, r: 46, t: 1.55, maxT: 1.55, dmg: 22 + sim.pressure * 2 });
        }
      } else {
        if (e.kind === "boss") {
          e.phase = e.hp < e.maxHp * 0.35 ? 3 : e.hp < e.maxHp * 0.7 ? 2 : 1;
          e.abilityCd -= dt;
          if (e.abilityCd <= 0) {
            e.abilityCd = Math.max(2.6, 4.6 - e.phase * 0.5);
            if (e.bossAbility === "mortar" || e.bossAbility === "apex") {
              for (let k = 0; k < 2; k++) sim.mortars.push({ sx: e.x, sy: e.y, tx: p.x + (rand() - 0.5) * 80, ty: p.y + (rand() - 0.5) * 80, r: 48, t: 1.5, maxT: 1.5, dmg: 24 });
            } else if (e.bossAbility === "summon" && sim.enemies.length < 7) {
              spawnEnemy("rusher", e.x + 28, e.y, true);
              addPopup(e.x, e.y - 26, "释放自爆兵!", "#ff5c47");
            } else if (e.bossAbility === "shield") {
              e.shieldHp = Math.round(e.maxHp * 0.25);
              addPopup(e.x, e.y - 26, "冰晶护盾!", "#6cd4ff");
            } else {
              shoot(e, true);
            }
          }
        }
        const wantD = e.kind === "heavy" ? 175 : 225;
        let mx = 0, my = 0;
        if (dE > wantD + 30) { mx = dxE / dE; my = dyE / dE; }
        else if (dE < wantD - 45) { mx = -dxE / dE; my = -dyE / dE; }
        else { mx = (-dyE / dE) * e.strafeDir * 0.65; my = (dxE / dE) * e.strafeDir * 0.65; }
        e.a = Math.atan2(my, mx);
        moveUnit(e, mx * spd * dt, my * spd * dt);
        const detRange = p.stealthed ? 135 : 520;
        if (e.cd <= 0 && dE <= detRange) {
          shoot(e, true);
          e.cd = e.kind === "boss" ? Math.max(0.85, 1.75 - e.phase * 0.25) : e.kind === "heavy" ? 2.1 : 1.55;
        }
      }
    }

    // Mines detonation & lava pools
    for (let i = sim.mines.length - 1; i >= 0; i--) {
      const m = sim.mines[i];
      m.life -= dt;
      if (m.life <= 0) { sim.mines.splice(i, 1); continue; }
      if (sim.enemies.some((e) => dist2(e.x, e.y, m.x, m.y) <= (e.r + 16) * (e.r + 16))) {
        sim.mines.splice(i, 1);
        explode(m.x, m.y, true, m.r);
        g.sfx("barrel", 0.9);
        const near = sim.enemies.filter((e) => dist2(e.x, e.y, m.x, m.y) <= (m.r + e.r) * (m.r + e.r));
        for (const e of near) hitEnemyObj(e, m.dmg, false);
      }
    }
    for (let i = sim.lavaPools.length - 1; i >= 0; i--) {
      const lp = sim.lavaPools[i];
      lp.life -= dt;
      if (lp.life <= 0) { sim.lavaPools.splice(i, 1); continue; }
      for (const e of sim.enemies.slice()) {
        if (dist2(e.x, e.y, lp.x, lp.y) <= (lp.r + e.r) * (lp.r + e.r)) {
          hitEnemyObj(e, 14 * dt, true); e.slow = Math.max(e.slow, 0.3);
        }
      }
    }

    // Mortars impact
    for (let i = sim.mortars.length - 1; i >= 0; i--) {
      const m = sim.mortars[i];
      m.t -= dt;
      if (m.t <= 0) {
        sim.mortars.splice(i, 1);
        explode(m.x || m.tx, m.y || m.ty, true, m.r);
        g.sfx("boom", 0.85);
        if (dist2(p.x, p.y, m.tx, m.ty) <= (m.r + p.r) * (m.r + p.r)) damagePlayer(m.dmg);
        if (sim.beacon && dist2(sim.beacon.x, sim.beacon.y, m.tx, m.ty) <= (m.r + sim.beacon.r) * (m.r + sim.beacon.r)) damageBeacon(m.dmg);
      }
    }

    // Projectiles update & collisions
    for (let i = sim.bullets.length - 1; i >= 0; i--) {
      const b = sim.bullets[i];
      b.life -= dt;
      if (b.life <= 0) { sim.bullets.splice(i, 1); continue; }
      if (!b.enemy && b.kind === "missile" && sim.enemies.length > 0) {
        let best = null, bd = Infinity;
        for (const e of sim.enemies) { const d = dist2(b.x, b.y, e.x, e.y); if (d < bd) { bd = d; best = e; } }
        if (best) {
          let a = Math.atan2(b.vy, b.vx), des = Math.atan2(best.y - b.y, best.x - b.x);
          let diff = ((des - a + Math.PI * 3) % (Math.PI * 2)) - Math.PI;
          const step = rVal("missile", "turn") * dt;
          a += clamp(diff, -step, step);
          const sp = Math.hypot(b.vx, b.vy);
          b.vx = Math.cos(a) * sp; b.vy = Math.sin(a) * sp;
        }
      }
      b.x += b.vx * dt; b.y += b.vy * dt;
      // Wall bounce
      if (b.x < 18 || b.x > ARENA_W - 18) {
        if (b.bounces > 0) { b.vx = -b.vx; b.bounces--; b.x = clamp(b.x, 18, ARENA_W - 18); }
        else { sim.bullets.splice(i, 1); continue; }
      }
      if (b.y < 18 || b.y > ARENA_H - 18) {
        if (b.bounces > 0) { b.vy = -b.vy; b.bounces--; b.y = clamp(b.y, 18, ARENA_H - 18); }
        else { sim.bullets.splice(i, 1); continue; }
      }
      // Obstacles
      let removed = false;
      for (const o of sim.obstacles.slice()) {
        if (dist2(b.x, b.y, o.x, o.y) <= (o.r + 5) * (o.r + 5)) {
          if (o.kind === "barrel" || o.kind === "crate") {
            o.hp -= 1; o.flash = 0.14;
            if (o.hp <= 0) detonateProp(o);
            if (!b.enemy && b.pierceLeft > 0) b.pierceLeft--;
            else { sim.bullets.splice(i, 1); removed = true; }
          } else if (b.bounces > 0) {
            const nx = b.x - o.x, ny = b.y - o.y, nl = Math.hypot(nx, ny) || 1;
            const dot = (b.vx * nx + b.vy * ny) / nl;
            b.vx -= (2 * dot * nx) / nl; b.vy -= (2 * dot * ny) / nl;
            b.bounces--;
          } else {
            sim.bullets.splice(i, 1); removed = true;
          }
          break;
        }
      }
      if (removed) continue;

      if (b.enemy) {
        if (dist2(b.x, b.y, p.x, p.y) <= (p.r + 5) * (p.r + 5)) {
          sim.bullets.splice(i, 1); damagePlayer(b.damage); continue;
        }
        if (sim.beacon && dist2(b.x, b.y, sim.beacon.x, sim.beacon.y) <= (sim.beacon.r + 6) * (sim.beacon.r + 6)) {
          sim.bullets.splice(i, 1); damageBeacon(b.damage * 1.1); continue;
        }
      } else {
        for (const e of sim.enemies.slice()) {
          if (b.hitSet.has(e)) continue;
          if (dist2(b.x, b.y, e.x, e.y) <= (e.r + 6) * (e.r + 6)) {
            b.hitSet.add(e);
            hitEnemyObj(e, b.damage, false);
            if (b.kind === "pulse") {
              const pr = rVal("pulse", "radius");
              addFx("empWave", b.x, b.y, 0.4, { radius: pr });
              for (const o of sim.enemies.filter((k) => k !== e && dist2(k.x, k.y, b.x, b.y) <= pr * pr)) hitEnemyObj(o, b.damage * 0.7, false);
            } else if (b.kind === "missile" && rVal("missile", "splash") > 0) {
              const sr = rVal("missile", "splash");
              for (const o of sim.enemies.filter((k) => k !== e && dist2(k.x, k.y, b.x, b.y) <= sr * sr)) hitEnemyObj(o, b.damage * 0.5, false);
            }
            if (b.pierceLeft > 0) b.pierceLeft--;
            else { sim.bullets.splice(i, 1); break; }
          }
        }
      }
    }

    // Magnetic drops & VFX & popups
    for (let i = sim.drops.length - 1; i >= 0; i--) {
      const d = sim.drops[i];
      d.age += dt;
      d.x += d.vx * dt; d.y += d.vy * dt;
      d.vx *= 0.90; d.vy *= 0.90;
      const magR = chipLv("magnet2x") > 0 ? 280 : 165;
      const dd = dist2(d.x, d.y, p.x, p.y);
      if (d.age > 0.2 && dd < magR * magR) {
        const l = Math.sqrt(dd) || 1;
        d.x += ((p.x - d.x) / l) * 340 * dt;
        d.y += ((p.y - d.y) / l) * 340 * dt;
      }
      if (dd < (p.r + 14) * (p.r + 14)) {
        sim.dropCoins += d.value; sim.bonusCoins += d.value;
        sim.drops.splice(i, 1);
      }
    }
    for (const o of sim.obstacles) if (o.flash > 0) o.flash = Math.max(0, o.flash - dt);
    if (sim.beacon && sim.beacon.flash > 0) sim.beacon.flash = Math.max(0, sim.beacon.flash - dt);
    for (let i = sim.fx.length - 1; i >= 0; i--) { sim.fx[i].life -= dt; if (sim.fx[i].life <= 0) sim.fx.splice(i, 1); }
    for (let i = sim.popups.length - 1; i >= 0; i--) { sim.popups[i].life -= dt; if (sim.popups[i].life <= 0) sim.popups.splice(i, 1); }

    // Check wave clear / victory
    if (sim.mode !== "battle") return;
    const liveMain = sim.enemies.filter((e) => !e.summoned).length;
    if (liveMain === 0 && sim.missionMode !== "capture") {
      if (sim.endless) {
        const origRem = Math.max(0, sim.remaining - (sim.endless.reviveAdded || 0));
        const spdPts = Math.floor(origRem) * 4;
        sim.endless.speedBonus += spdPts;
        sim.endless.clearedWaves += 1;
        sim.endless.score = Math.floor(sim.endless.clearedWaves * 200 + sim.kills * 15 + sim.maxCombo * 20 + sim.endless.speedBonus);
        sim.bullets = []; sim.mortars = [];
        if (sim.endless.clearedWaves % CHIP_INTERVAL === 0) {
          const ch = rollChips();
          if (ch.length > 0) {
            sim.endless.choices = ch;
            sim.mode = "chip_pick";
            g.sfx("win", 1.0);
            return;
          }
        }
        p.hp = Math.min(p.maxHp, p.hp + Math.round(p.maxHp * 0.08));
        addPopup(p.x, p.y - 30, `第 ${sim.endless.clearedWaves} 波突破!` + (spdPts > 0 ? ` 速清+${spdPts}` : ""), "#00e4ff");
        sim.endless.wave += 1;
        sim.wave = sim.endless.wave;
        deployWave();
      } else if (sim.wave < sim.waveCount) {
        sim.waveWait += dt;
        if (sim.waveWait >= 1.4) { sim.waveWait = 0; sim.wave += 1; deployWave(); addPopup(p.x, p.y - 26, `第 ${sim.wave}/${sim.waveCount} 波敌军来袭!`, "#ffd026"); }
      } else {
        finishBattle(true);
      }
    } else if (sim.missionMode === "capture" && sim.enemies.length === 0) {
      sim.waveWait += dt;
      if (sim.waveWait >= 2.8) {
        sim.waveWait = 0;
        if (sim.wave < sim.waveCount) { sim.wave += 1; deployWave(); }
        else { spawnEnemy("scout", PORTS[0][0], PORTS[0][1], true); spawnEnemy("rusher", PORTS[2][0], PORTS[2][1], true); }
      }
    }
  }
  sim.stepBattle = stepBattle;

  resetBattle(false);
  return sim;
}
