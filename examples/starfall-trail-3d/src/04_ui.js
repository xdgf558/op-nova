// ============================================================================
// Module 04: Tactical Command Center UI, Safe-Area 1280x720 HUD & Main Loop
// V3.2: Top 68px Host Clearance Zone (clears Bilibili Toy landscape top chrome!)
// ============================================================================

let sim = null;
let clock = 0;
let clickZones = [];
const TOP_SAFE = 68; // Dedicated top clearance so Bilibili Toy floating buttons NEVER block UI!

function addBtn(g, x, y, w, h, label, opts, onClick) {
  const o = opts || {};
  const style = o.style || "dark";
  const r = o.r != null ? o.r : 8;
  const hover = o.mx >= x && o.mx <= x + w && o.my >= y && o.my <= y + h;
  const disabled = style === "disabled";
  let fillA = "#18233df2", fillB = "#10182cf0", border = "#3a4d78", textCol = "#f4f7ff";
  if (style === "primary") {
    fillA = hover ? "#ffe154" : "#ffd026"; fillB = hover ? "#f5be18" : "#eab010"; border = "#0e1526"; textCol = "#0e1526";
  } else if (style === "cyan") {
    fillA = hover ? "#28dbff" : "#00c6ff"; fillB = hover ? "#00b5eb" : "#009fd4"; border = "#0e1526"; textCol = "#0a1324";
  } else if (style === "danger") {
    fillA = hover ? "#ff686e" : "#ff4d54"; fillB = hover ? "#e83b42" : "#d63038"; border = "#0e1526"; textCol = "#ffffff";
  } else if (style === "lime") {
    fillA = hover ? "#58eb9a" : "#3ad480"; fillB = hover ? "#34c778" : "#26b065"; border = "#0e1526"; textCol = "#0a1a14";
  } else if (style === "navActive") {
    fillA = "#ffd026"; fillB = "#f0b414"; border = "#ffd026"; textCol = "#0e1526";
  } else if (disabled) {
    fillA = "#1d2436cc"; fillB = "#161c2acc"; border = "#2e374f"; textCol = "#7d8aa8";
  } else if (hover) {
    fillA = "#233254f5"; fillB = "#182440f5"; border = "#00c6ff";
  }
  g.rect(x, y + 3, w, h, "#05091480", r);
  g.gradient(x, y, w, h, fillA, fillB, 90, r);
  g.strokeRect(x, y, w, h, border, r, style === "primary" ? 2.4 : 1.6);
  if (label) {
    g.text(label, x + w * 0.5, y + h * 0.5 + 1, o.size || 15, textCol, "center", 700);
  }
  if (!disabled && onClick) {
    clickZones.push({ x, y, w, h, fn: onClick });
  }
}

function drawBadge(g, x, y, w, h, label, bg, fg, size) {
  g.rect(x, y, w, h, bg, 6);
  g.text(label, x + w * 0.5, y + h * 0.5 + 0.5, size || 12, fg || "#ffffff", "center", 700);
}

function drawProgressBar(g, x, y, w, h, ratio, fill, bg) {
  g.rect(x, y, w, h, bg || "#0b1120", h * 0.5);
  const fw = Math.max(0, Math.min(w, w * clamp(ratio, 0, 1)));
  if (fw > 1) g.rect(x, y, fw, h, fill, h * 0.5);
  g.strokeRect(x, y, w, h, "#2c3d63", h * 0.5, 1.2);
}

function drawTopBar(g, i) {
  const by = TOP_SAFE; // y = 68..120 (clears Bilibili Toy top-left & top-right floating buttons!)
  g.gradient(20, by, W - 40, 52, "#0b1224f2", "#0f1a33eb", 90, 12);
  g.strokeRect(20, by, W - 40, 52, "#00c6ff66", 12, 1.5);
  // Brand crest
  g.text("铁履逐星", 38, by + 20, 22, "#ffffff", "left", 800, "#0b1224", 3);
  g.text("STARFALL 3D · V3.2", 39, by + 40, 9.5, "#00c6ff", "left", 700);

  const navs = [
    ["lobby", "战区"],
    ["campaign", "战役"],
    ["workshop", "工坊"],
    ["store", "商城"],
    ["season", "战令"],
    ["challenge", "战书"],
    ["settings", "设置"],
  ];
  for (let idx = 0; idx < navs.length; idx++) {
    const [id, name] = navs[idx];
    const act = sim.screen === id;
    addBtn(g, 244 + idx * 96, by + 7, 88, 38, name, { style: act ? "navActive" : "dark", size: 14, mx: i.mx, my: i.my }, () => {
      if (sim.screen === "battle" && sim.mode === "battle") sim.mode = "paused";
      sim.screen = id;
      if (id === "store") sim.previewTank = sim.tank;
      if (id === "campaign") sim.selectedCamp = sim.campaignIndex;
      sim.syncAudio();
      g.sfx("click", 0.7);
    });
  }

  // Right status: Parts balance + Quick Audio Toggle
  g.rect(W - 306, by + 8, 174, 36, "#14203cf0", 8);
  g.strokeRect(W - 306, by + 8, 174, 36, "#ffd02699", 8, 1.5);
  g.text("零件", W - 290, by + 26, 13, "#9bb0d9", "left", 600);
  g.text(String(sim.sv.coins), W - 144, by + 26, 18, "#ffd026", "right", 800);

  const mOn = sim.sv.settings.musicOn;
  addBtn(g, W - 120, by + 8, 86, 36, mOn ? "音效 开" : "音效 关", { style: mOn ? "dark" : "danger", size: 12.5, mx: i.mx, my: i.my }, () => {
    sim.sv.settings.musicOn = !sim.sv.settings.musicOn;
    sim.sv.settings.sfxOn = sim.sv.settings.musicOn;
    sim.persist();
    sim.syncAudio();
  });
}

function drawLobbyUI(g, i) {
  const b = BIOMES[sim.mapIndex - 1] || BIOMES[0];
  const def = TANK_BY_ID[sim.tank] || TANKS[0];
  const mId = MISSION_MODES[sim.campaignIndex - 1][sim.missionIndex - 1];
  const mInfo = MODE_META[mId] || MODE_META.annihilate;
  const lv = sim.sv.levels.fire + sim.sv.levels.armor + sim.sv.levels.engine + 1;
  const topY = TOP_SAFE + 64; // y = 132

  // Left-Top Campaign Title Banner (crisp tactical frosted-slate card over 3D diorama)
  g.gradient(22, topY, 492, 128, "#0b1224e0", "#0e1830c8", 95, 14);
  g.strokeRect(22, topY, 492, 128, b.accent + "77", 14, 1.5);
  drawBadge(g, 36, topY + 12, 168, 24, `第 ${sim.cycle} 周目 · 战区 0${sim.campaignIndex}`, "#182646f2", "#ffd026", 12);
  drawBadge(g, 212, topY + 12, 92, 24, mInfo.name, mInfo.col, "#0c1426", 12);
  g.text(b.name, 36, topY + 60, 34, "#ffffff", "left", 800, "#0b1224", 4);
  g.text(`${b.en} · ${b.terrain} · 3D 微缩实景沙盘`, 38, topY + 90, 13, "#cde0ff", "left", 600);
  g.text(`地貌机制：${b.hazard} — ${b.tip}`, 38, topY + 111, 11.5, b.accent, "left", 700);

  // Bottom-Left 5-Tank Live 3D Turntable Switch Dock
  const dockY = H - 100;
  for (let idx = 0; idx < TANKS.length; idx++) {
    const tk = TANKS[idx];
    const owned = !!sim.sv.ownedTanks[tk.id];
    const act = sim.tank === tk.id;
    const x = 24 + idx * 124;
    const hover = i.mx >= x && i.mx <= x + 116 && i.my >= dockY && i.my <= dockY + 80;
    g.gradient(x, dockY, 116, 80, act ? "#1f355ef5" : hover ? "#192948ee" : "#101a30e6", "#0b1222e6", 90, 10);
    g.strokeRect(x, dockY, 116, 80, act ? "#ffd026" : owned ? "#395282" : "#28334d", 10, act ? 2.6 : 1.5);
    g.rect(x + 12, dockY + 10, 92, 6, tk.bodyCol, 3);
    g.text(tk.name, x + 58, dockY + 33, 14.5, act ? "#ffd026" : "#ffffff", "center", 700);
    g.text(owned ? (act ? "当前出战" : tk.code) : `${tk.price} 零件`, x + 58, dockY + 56, 11.5, owned ? (act ? "#40e088" : "#9bb2dc") : "#00c6ff", "center", 600);
    clickZones.push({
      x, y: dockY, w: 116, h: 80, fn: () => {
        if (owned) { sim.tank = tk.id; sim.calcPlayerStats(); sim.persist(); g.sfx("upgrade", 0.7); }
        else { sim.previewTank = tk.id; sim.screen = "store"; g.sfx("click", 0.7); }
      }
    });
  }

  // Far-Right Tactical Command Card + Bold Yellow Launch CTA + Endless/Daily (cleanly within y=132..696!)
  const rx = W - 386, rw = 362;
  g.panel(rx, topY, rw, 294, "#00c6ff", 14);
  g.text(def.name, rx + 20, topY + 30, 23, "#ffffff", "left", 800);
  drawBadge(g, rx + rw - 88, topY + 16, 68, 26, `LV.${String(lv).padStart(2,"0")}`, "#0c1529", "#ffd026", 12.5);
  if (sim.sv.ownedSkins.starfall_gold) {
    const gOn = sim.skin === "starfall_gold";
    addBtn(g, rx + rw - 178, topY + 15, 82, 28, gOn ? "鎏金中" : "换鎏金", { style: gOn ? "primary" : "dark", size: 12, mx: i.mx, my: i.my }, () => {
      sim.skin = gOn ? "default" : "starfall_gold"; sim.persist(); g.sfx("upgrade", 0.8);
    });
  }
  g.text(`${def.code} · ${def.role} · 大招「${def.ultName}」`, rx + 20, topY + 58, 12.5, "#8cb0e6", "left", 600);

  const stats = [
    ["火力", sim.player.damage, 3 + sim.sv.levels.fire, "#ff5c54"],
    ["防护", sim.player.maxHp, 4 + sim.sv.levels.armor, "#00c6ff"],
    ["机动", sim.player.speed, 5 + sim.sv.levels.engine, "#ffd026"],
  ];
  for (let s = 0; s < stats.length; s++) {
    const sy = topY + 88 + s * 44;
    g.text(stats[s][0], rx + 20, sy, 13.5, "#dbe7ff", "left", 700);
    g.text(String(stats[s][1]), rx + rw - 20, sy, 14.5, "#ffffff", "right", 800);
    drawProgressBar(g, rx + 20, sy + 15, rw - 40, 10, Math.min(1, stats[s][2] / 12), stats[s][3]);
  }
  addBtn(g, rx + 20, topY + 232, 154, 46, "战车改装", { style: "dark", size: 14.5, mx: i.mx, my: i.my }, () => { sim.screen = "workshop"; g.sfx("click", 0.7); });
  addBtn(g, rx + 188, topY + 232, 154, 46, "专属技能树", { style: "cyan", size: 14.5, mx: i.mx, my: i.my }, () => {
    sim.researchWeapon = sim.tank === "scout" ? "missile" : sim.tank;
    sim.screen = "workshop"; g.sfx("click", 0.7);
  });

  // Giant Primary Launch CTA
  const ctaY = topY + 306; // y = 438
  addBtn(g, rx, ctaY, rw, 86, "", { style: "primary", r: 14, mx: i.mx, my: i.my }, () => {
    sim.endless = null; sim.daily = null; sim.challenge = null;
    sim.resetBattle(true);
    g.sfx("odReady", 0.85);
  });
  g.text("出击！", rx + 66, ctaY + 43, 30, "#0d1526", "center", 900);
  g.text(`${b.name}  0${sim.missionIndex}/06`, rx + 136, ctaY + 30, 17.5, "#0d1526", "left", 800);
  g.text(`开始 3D 行动 · ${mInfo.name}`, rx + 136, ctaY + 58, 13, "#263656", "left", 700);

  // Endless Starfall + Daily Spec-Ops Launchers
  const modeY = ctaY + 98; // y = 536
  const endOpen = sim.sv.checkpoint >= 7;
  const dSpec = dailySpecToday();
  const dDone = !!sim.sv.dailyClearedDates[String(dSpec.dateId)];
  addBtn(g, rx, modeY, 174, 58, endOpen ? "无尽星潮" : "无尽 (通关1区)", { style: endOpen ? "cyan" : "dark", size: 14, mx: i.mx, my: i.my }, () => {
    if (!endOpen) { sim.toast("通关第 1 战区全部 6 关解锁无尽星潮（也可先在战书试驾！）"); return; }
    sim.daily = null; sim.challenge = null; sim.endless = { wave: 1 };
    sim.resetBattle(true); g.sfx("odReady", 0.9);
  });
  addBtn(g, rx + 188, modeY, 174, 58, dDone ? "每日特勤 ✓" : "每日特勤", { style: dDone ? "lime" : "danger", size: 14, mx: i.mx, my: i.my }, () => {
    sim.endless = null; sim.challenge = null; sim.daily = dailySpecToday();
    sim.resetBattle(true); g.sfx("odReady", 0.9);
  });
  addBtn(g, rx, modeY + 70, rw, 42, "战书约战 · 免费试驾高阶 3D 战车", { style: "dark", size: 13.5, mx: i.mx, my: i.my }, () => {
    sim.screen = "challenge"; g.sfx("click", 0.7);
  });
}

function drawBattleHUD(g, i) {
  const p = sim.player;
  const b = BIOMES[sim.mapIndex - 1] || BIOMES[0];
  const hy = TOP_SAFE; // y = 68..112 — 100% clear of Bilibili Toy top-left & top-right buttons!

  // Top floating tactical HUD strip (clean, compact, completely unoccluded)
  g.panel(20, hy, 260, 44, "#40e088", 10);
  const hpRatio = p.hp / Math.max(1, p.maxHp);
  drawProgressBar(g, 34, hy + 11, 146, 14, hpRatio, hpRatio <= 0.3 ? "#ff4d54" : hpRatio <= 0.6 ? "#ffd026" : "#40e088");
  if (p.shieldHp > 0) drawProgressBar(g, 34, hy + 28, 146, 6, p.shieldHp / Math.max(1, p.shieldMax), "#00e4ff");
  g.text(`${Math.ceil(p.hp)}/${p.maxHp}`, 266, hy + 22, 13.5, "#ffffff", "right", 800);

  // Countdown Timer pill
  const sec = Math.ceil(sim.remaining);
  g.gradient(292, hy, 130, 44, sec <= 10 ? "#ff4d54" : "#ffd026", sec <= 10 ? "#d63038" : "#eab010", 90, 10);
  g.text(`${sim.endless ? "本波 " : "剩余 "}${String(Math.floor(sec / 60)).padStart(2,"0")}:${String(sec % 60).padStart(2,"0")}`, 357, hy + 22, 14.5, sec <= 10 ? "#ffffff" : "#0e1526", "center", 800);

  // Mission / Wave / Boss objective pill
  g.panel(434, hy, 294, 44, "#00c6ff", 10);
  const boss = sim.enemies.find((e) => e.kind === "boss");
  let objTxt = `击破目标  ${sim.kills} / ${sim.goal}`;
  if (boss) objTxt = `${boss.bossName || "首领"}  HP ${Math.ceil((boss.hp / boss.maxHp) * 100)}%`;
  else if (sim.endless) objTxt = `无尽 第 ${sim.endless.wave} 波 · 得分 ${sim.endless.score}`;
  else if (sim.missionMode === "defend" && sim.beacon) objTxt = `信标 ${Math.ceil(sim.beacon.hp)} · 击破 ${sim.kills}/${sim.goal}`;
  else if (sim.missionMode === "capture" && sim.captureZone) objTxt = `夺旗 ${sim.capturesDone}/${sim.captureGoal} (${Math.floor(sim.captureZone.progress * 100)}%)`;
  g.text(objTxt, 581, hy + 22, 14.5, boss ? "#ff686e" : "#ffffff", "center", 800);

  // Biome & Mode tag pill
  g.panel(740, hy, 232, 44, b.accent, 10);
  const modeTag = sim.endless ? `无尽星潮 · 第 ${sim.endless.wave} 波`
    : sim.daily ? `特勤 · ${sim.daily.mutator.name}`
    : sim.challenge ? `战书 · <${sim.challenge.targetTime}s / ×${sim.challenge.targetCombo}`
    : `${MODE_META[sim.missionMode].short} · ${b.name} 0${sim.missionIndex}`;
  g.text(modeTag, 856, hy + 22, 13, b.accent, "center", 700);

  // Combo pill
  if (sim.combo >= 2) {
    drawBadge(g, 984, hy + 4, 134, 36, `COMBO ×${sim.combo}`, sim.combo >= 5 ? "#ff4d54" : "#ffd026", sim.combo >= 5 ? "#ffffff" : "#0e1526", 14.5);
  }
  addBtn(g, W - 144, hy, 124, 44, sim.mode === "paused" ? "继续" : "暂停 [P]", { style: sim.mode === "paused" ? "primary" : "dark", size: 14, mx: i.mx, my: i.my }, () => {
    sim.mode = sim.mode === "paused" ? "battle" : "paused";
    g.sfx("click", 0.7);
  });

  // World-space projected HP bars & damage/COMBO popups!
  for (const e of sim.enemies) {
    if (e.hp < e.maxHp || e.kind === "boss") {
      const sp = g.project(wx(e.x), e.kind === "boss" ? 1.85 : 1.25, wz(e.y));
      if (sp.depth > 0.5) {
        const bw = e.kind === "boss" ? 76 : 40;
        g.rect(sp.x - bw * 0.5, sp.y - 6, bw, 6, "#0b1120cc", 3);
        g.rect(sp.x - bw * 0.5, sp.y - 6, bw * clamp(e.hp / e.maxHp, 0, 1), 6, e.kind === "boss" ? "#ffd026" : "#ff4d54", 3);
      }
    }
  }
  for (const pop of sim.popups) {
    const sp = g.project(wx(pop.x), 1.45 + (1 - pop.life / pop.maxLife) * 1.1, wz(pop.y));
    if (sp.depth > 0.5) {
      g.text(pop.text, sp.x, sp.y, 15, pop.col, "center", 800, "#0b1120", 3);
    }
  }

  // Bottom bar: Control hint + Interactive Glowing OD Ultimate Button
  g.panel(20, H - 56, 540, 42, "#3a4d78", 8);
  g.text("WASD 移动 · SPACE / 鼠标开火 · E 释放大招 · 触屏拖动即可移动射击", 36, H - 35, 13, "#c4d6f5", "left", 600);

  const odReady = sim.odEnergy >= 100;
  const def = TANK_BY_ID[sim.tank] || TANKS[0];
  addBtn(g, W - 296, H - 64, 276, 50, odReady ? `★ OD 就绪 · ${def.ultName} [E]` : `OD 充能 ${Math.floor(sim.odEnergy)}% · ${def.ultShort}`, {
    style: odReady ? "primary" : "dark", size: 15, r: 10, mx: i.mx, my: i.my
  }, () => sim.triggerOD());

  // Virtual touch joystick ring if touch active
  if (i.touch && i.touch.length > 0) {
    const t = i.touch[0];
    g.ring(t.sx, t.sy, 46, "#ffffff66", 2.5);
    g.circle(t.x, t.y, 20, "#ffd026bb");
  }

  // Pause Modal
  if (sim.mode === "paused") {
    g.rect(0, 0, W, H, "#0a0f1ecc", 0);
    g.panel(W * 0.5 - 210, H * 0.5 - 108, 420, 236, "#ffd026", 16);
    g.text("行动暂停", W * 0.5, H * 0.5 - 60, 28, "#ffffff", "center", 800);
    g.text("3D 战术沙盘已冻结，可随时恢复作战或撤回大厅。", W * 0.5, H * 0.5 - 14, 14, "#a8bddf", "center", 600);
    addBtn(g, W * 0.5 - 178, H * 0.5 + 42, 166, 50, "撤回大厅", { style: "dark", size: 15, mx: i.mx, my: i.my }, () => {
      sim.endless = null; sim.daily = null; sim.challenge = null;
      sim.screen = "lobby"; sim.resetBattle(false);
    });
    addBtn(g, W * 0.5 + 12, H * 0.5 + 42, 166, 50, "继续行动", { style: "primary", size: 15, mx: i.mx, my: i.my }, () => { sim.mode = "battle"; });
  }

  // Endless Chip 3-Choose-1 Overlay
  if (sim.mode === "chip_pick" && sim.endless && sim.endless.choices) {
    g.rect(0, 0, W, H, "#080d1bd8", 0);
    g.text(`无尽星潮 · 第 ${sim.endless.clearedWaves} 波芯片强化`, W * 0.5, 118, 28, "#ffd026", "center", 800, "#090f1d", 4);
    g.text("选择 1 枚战场芯片永久强化本局构筑（按 1 / 2 / 3 或点击卡片）", W * 0.5, 152, 14.5, "#b8cef2", "center", 600);
    const chs = sim.endless.choices;
    const cw = 310, gap = 24, sx = (W - (cw * chs.length + gap * (chs.length - 1))) * 0.5;
    for (let idx = 0; idx < chs.length; idx++) {
      const c = chs[idx], x = sx + idx * (cw + gap), y = 188;
      g.panel(x, y, cw, 310, c.col, 14);
      drawBadge(g, x + 20, y + 20, 86, 26, c.arch, c.col, "#0c1426", 12.5);
      drawBadge(g, x + cw - 78, y + 20, 58, 26, `LV.${c.nextLv}`, "#0c1529", "#ffd026", 12.5);
      g.text(c.name, x + 20, y + 84, 24, "#ffffff", "left", 800);
      g.text(c.desc.slice(0, 18), x + 20, y + 132, 14, "#c8daf6", "left", 600);
      if (c.desc.length > 18) g.text(c.desc.slice(18), x + 20, y + 158, 14, "#c8daf6", "left", 600);
      addBtn(g, x + 20, y + 236, cw - 40, 52, `选择 [${idx + 1}]`, { style: "primary", size: 15.5, mx: i.mx, my: i.my }, () => sim.pickChip(idx));
    }
    const canReroll = sim.endless.rerolledWave !== sim.endless.wave;
    addBtn(g, W * 0.5 - 140, 536, 280, 48, canReroll ? "免费战术重随（本波限 1 次）" : "本波已重随", { style: canReroll ? "cyan" : "disabled", size: 14.5, mx: i.mx, my: i.my }, () => sim.rerollChips());
  }

  // Victory / Defeat Result Modal
  if (sim.mode === "won" || sim.mode === "lost") {
    g.rect(0, 0, W, H, "#080d1bd4", 0);
    const mw = 580, mh = sim.mode === "lost" && !sim.revived ? 420 : 364;
    const mx = (W - mw) * 0.5, my = Math.max(TOP_SAFE + 12, (H - mh) * 0.5 + 14);
    g.panel(mx, my, mw, mh, sim.mode === "won" ? "#ffd026" : "#ff4d54", 16);
    const title = sim.endless ? `无尽星潮 · 止步第 ${sim.endless.wave} 波`
      : sim.challenge ? (sim.challengeResult && sim.challengeResult.beaten ? "战书破纪录！赏金 +120" : sim.mode === "won" ? "战书通关 · 未破纪录" : "战书挑战失败")
      : sim.daily ? (sim.mode === "won" ? `每日特勤通关 · ${sim.daily.mutator.name}` : "每日特勤失败")
      : (sim.mode === "won" ? (sim.missionIndex === 6 ? "战区首领击破 · 新战区解锁！" : "3D 行动胜利！") : (sim.beaconLost ? "星核信标被摧毁" : sim.timedOut ? "行动时间已到" : "战车失去动力"));
    g.text(title, mx + 26, my + 42, 24, sim.mode === "won" ? "#ffd026" : "#ff686e", "left", 800);

    const tiles = sim.endless
      ? [["通过波次", `${sim.endless.clearedWaves} 波`], ["综合得分", String(sim.endless.score)], ["获得零件", `+${sim.reward}`]]
      : [["本局击破", `${sim.kills} 辆`], ["战令积分", `+${sim.seasonGain}`], ["获得零件", `+${sim.reward + sim.firstClearReward + sim.dailyFirstReward}`]];
    for (let t = 0; t < 3; t++) {
      const tx = mx + 26 + t * 180;
      g.rect(tx, my + 78, 168, 66, "#0d162be8", 10);
      g.strokeRect(tx, my + 78, 168, 66, "#2c416b", 10, 1.4);
      g.text(tiles[t][0], tx + 14, my + 98, 12.5, "#8da4cf", "left", 600);
      g.text(tiles[t][1], tx + 14, my + 124, 21, t === 2 ? "#ffd026" : "#ffffff", "left", 800);
    }

    let note = sim.firstClearReward > 0 ? `恭喜首通第 ${sim.campaignIndex} 战区，额外获赠 +${sim.firstClearReward} 零件！`
      : sim.dailyFirstReward > 0 ? `今日特勤首通达成，额外获赠 +${sim.dailyFirstReward} 零件与 +80 战令分！`
      : sim.maxCombo >= 2 ? `最高连杀 COMBO ×${sim.maxCombo} · 战绩已自动保存至本地设备。`
      : "可前往战车工坊强化火力装甲，或复制战书发 B站评论区约战！";
    g.rect(mx + 26, my + 160, mw - 52, 48, "#162442e8", 8);
    g.text(note, mx + 40, my + 184, 13.5, "#dbe9ff", "left", 600);

    addBtn(g, mx + 26, my + 224, 166, 48, "返回大厅", { style: "dark", size: 14.5, mx: i.mx, my: i.my }, () => {
      sim.endless = null; sim.daily = null; sim.challenge = null;
      sim.screen = "lobby"; sim.resetBattle(false);
    });
    if (sim.mode === "won" && sim.sv.lastOwnChallenge) {
      addBtn(g, mx + 206, my + 224, 166, 48, "复制 B站战书", { style: "cyan", size: 14.5, mx: i.mx, my: i.my }, () => {
        const c = sim.sv.lastOwnChallenge;
        g.copy(`【铁履逐星3D·战书】我在${BIOMES[c.campaign-1].name} 0${c.mission}关驾驶${TANK_BY_ID[c.tank].name} ${c.timeSec}秒清场(×${c.combo}连杀)！复制接招免费试驾同款3D战车：${c.code}`);
        sim.toast("战书码已复制！快发到 B站评论区让观众接招！");
      });
    } else {
      addBtn(g, mx + 206, my + 224, 166, 48, "战车工坊", { style: "cyan", size: 14.5, mx: i.mx, my: i.my }, () => {
        sim.endless = null; sim.daily = null; sim.challenge = null;
        sim.screen = "workshop"; sim.resetBattle(false);
      });
    }
    addBtn(g, mx + 386, my + 224, 168, 48, sim.mode === "won" ? "下一关 →" : "再次出击", { style: "primary", size: 15, mx: i.mx, my: i.my }, () => {
      if (sim.daily) sim.daily = dailySpecToday();
      sim.resetBattle(true);
    });

    if (sim.mode === "lost" && !sim.revived) {
      addBtn(g, mx + 26, my + 288, mw - 52, 50, "⚡ 紧急纳米修复 · 免费原地续命再战（每局 1 次）", { style: "danger", size: 15, mx: i.mx, my: i.my }, () => sim.reviveRun());
      g.text("B站 Toy 零广告爽玩特供：每局可免费满血/满信标续命 1 次，保留全部已装芯片！", mx + mw * 0.5, my + 360, 12.5, "#8da4cf", "center", 600);
    } else {
      g.text("提示：按 R 键可快速重开本局，按 Esc 返回整备大厅。", mx + mw * 0.5, my + 310, 12.5, "#8da4cf", "center", 600);
    }
  }
}

function drawSubScreen(g, i) {
  const base = TOP_SAFE + 60; // y = 128 — sits cleanly under TopBar (y=68..120)!

  if (sim.screen === "store") {
    const tk = TANK_BY_ID[sim.previewTank] || TANKS[0];
    const owned = !!sim.sv.ownedTanks[tk.id];
    const eq = sim.tank === tk.id;
    g.gradient(24, base + 4, 430, 88, "#0b1224e0", "#0e1830c8", 95, 14);
    g.strokeRect(24, base + 4, 430, 88, tk.bodyCol + "88", 14, 1.5);
    g.text(tk.name, 40, base + 36, 32, "#ffffff", "left", 800);
    g.text(`${tk.code} · ${tk.role} · 实时 3D 微缩展示台`, 40, base + 70, 13, "#46dcff", "left", 700);
    g.gradient(24, H - 72, 690, 48, "#0b1224e4", "#0e1830d0", 90, 10);
    g.strokeRect(24, H - 72, 690, 48, "#3a4d78aa", 10, 1.4);
    g.text(tk.desc, 40, H - 48, 14.5, "#eef4ff", "left", 600);

    const rx = W - 454, rw = 426;
    g.panel(rx, base + 4, rw, 566, "#ffd026", 14);
    g.text("战车商城 · 全部 5 款 3D 战车共享改装进度", rx + 20, base + 32, 16.5, "#ffd026", "left", 800);
    for (let idx = 0; idx < TANKS.length; idx++) {
      const t = TANKS[idx], y = base + 56 + idx * 72;
      const sel = sim.previewTank === t.id, ow = !!sim.sv.ownedTanks[t.id];
      addBtn(g, rx + 20, y, rw - 40, 62, "", { style: sel ? "navActive" : "dark", r: 10, mx: i.mx, my: i.my }, () => { sim.previewTank = t.id; g.sfx("click", 0.7); });
      g.rect(rx + 34, y + 15, 12, 32, t.bodyCol, 4);
      g.text(`${t.name}  (${t.code})`, rx + 58, y + 23, 15.5, sel ? "#0e1526" : "#ffffff", "left", 800);
      g.text(`${t.role} · 大招：${t.ultName}`, rx + 58, y + 44, 12, sel ? "#253452" : "#96add6", "left", 600);
      g.text(ow ? (sim.tank === t.id ? "出战中" : "已拥有") : `${t.price} 零件`, rx + rw - 36, y + 31, 14, sel ? "#0e1526" : ow ? "#40e088" : "#ffd026", "right", 800);
    }
    const ctaLabel = eq ? "当前正在出战" : owned ? `立即装备 · ${tk.name}` : `购入 ${tk.name} · ${tk.price} 零件`;
    addBtn(g, rx + 20, base + 426, rw - 40, 50, ctaLabel, { style: eq ? "disabled" : owned ? "cyan" : sim.sv.coins >= tk.price ? "primary" : "dark", size: 15.5, mx: i.mx, my: i.my }, () => {
      if (owned) { sim.tank = tk.id; sim.calcPlayerStats(); sim.persist(); sim.toast(`已切换出战：${tk.name}`); g.sfx("upgrade", 0.9); }
      else if (sim.sv.coins >= tk.price) {
        sim.sv.coins -= tk.price; sim.sv.ownedTanks[tk.id] = true; sim.tank = tk.id;
        sim.calcPlayerStats(); sim.persist(); sim.toast(`购入成功并已装备：${tk.name}！`); g.sfx("win", 0.9);
      } else { sim.toast(`零件不足，还差 ${tk.price - sim.sv.coins} 零件`); }
    });
    addBtn(g, rx + 20, base + 488, rw - 40, 44, "返回战区大厅", { style: "dark", size: 14, mx: i.mx, my: i.my }, () => { sim.screen = "lobby"; });
    return;
  }

  // Dim backdrop for full-panel tactical pages (below TopBar)
  g.rect(0, base - 4, W, H - base + 4, "#090f1ed8", 0);

  if (sim.screen === "campaign") {
    g.text("逐星战役图鉴 · 6 大 3D 主题战区 × 36 关", 36, base + 22, 23, "#ffffff", "left", 800);
    const unlockedC = Math.min(6, 1 + Math.floor((sim.sv.checkpoint - 1) / 6));
    for (let c = 1; c <= 6; c++) {
      const b = BIOMES[c - 1], sel = sim.selectedCamp === c, open = c <= unlockedC;
      addBtn(g, 36 + (c - 1) * 204, base + 44, 194, 56, "", { style: sel ? "navActive" : "dark", mx: i.mx, my: i.my }, () => { sim.selectedCamp = c; sim.mapIndex = c; g.sfx("click", 0.7); });
      g.text(`0${c} ${b.name}`, 50 + (c - 1) * 204, base + 64, 15, sel ? "#0e1526" : "#ffffff", "left", 800);
      g.text(open ? (c === sim.campaignIndex ? "当前战区" : "已解锁") : "未解锁", 50 + (c - 1) * 204, base + 85, 11.5, sel ? "#253452" : open ? "#40e088" : "#8094bd", "left", 600);
    }
    const bi = BIOMES[sim.selectedCamp - 1], boss = BOSSES[sim.selectedCamp - 1];
    const py = base + 114, ph = H - py - 18; // y=242..702 (h=460)
    g.panel(36, py, 540, ph, bi.accent, 14);
    g.text(`${bi.name} · ${bi.en}`, 60, py + 38, 25, "#ffffff", "left", 800);
    drawBadge(g, 60, py + 64, 150, 26, `专属地貌：${bi.hazard}`, "#0c1529", bi.accent, 12);
    drawBadge(g, 220, py + 64, 180, 26, `关底 Boss：${boss.name}`, "#ff4d54", "#ffffff", 12);
    const fcDone = !!sim.sv.firstClear[String(sim.selectedCamp)];
    drawBadge(g, 410, py + 64, 142, 26, fcDone ? "首通礼已领 ✓" : `首通 +${FIRST_CLEAR_BONUS[sim.selectedCamp - 1]}`, "#142440", fcDone ? "#40e088" : "#ffd026", 12);
    g.text("地貌说明：" + bi.tip, 60, py + 124, 14, "#dbe9ff", "left", 600);
    g.text(`首领特性：${boss.name}（${boss.tag} · 基础耐久 ${boss.hp}）`, 60, py + 158, 14, "#ff9988", "left", 700);
    g.text("点击右侧任意已解锁战区即可返回大厅直接出击推进进度。", 60, py + 196, 13, "#8da4cf", "left", 600);
    addBtn(g, 60, py + ph - 70, 492, 50, "返回当前战区立即出击", { style: "primary", size: 15.5, mx: i.mx, my: i.my }, () => { sim.screen = "lobby"; sim.resetBattle(false); });

    g.panel(598, py, 646, ph, "#00c6ff", 14);
    g.text(`第 ${sim.selectedCamp} 战区 · 6 场战术行动档案`, 622, py + 34, 19, "#ffffff", "left", 800);
    for (let m = 1; m <= 6; m++) {
      const stg = (sim.selectedCamp - 1) * 6 + m;
      const done = sim.sv.checkpoint > stg, cur = sim.sv.checkpoint === stg;
      const mInfo = MODE_META[MISSION_MODES[sim.selectedCamp - 1][m - 1]];
      const ry = py + 62 + (m - 1) * 62;
      g.rect(622, ry, 598, 52, cur ? "#ffd026" : done ? "#192948" : "#10192e", 10);
      drawBadge(g, 634, ry + 13, 58, 26, mInfo.short, mInfo.col, "#0c1426", 12);
      g.text(`0${m}  ${MISSION_NAMES[sim.selectedCamp - 1][m - 1]}`, 708, ry + 26, 15, cur ? "#0e1526" : "#ffffff", "left", 800);
      const wCnt = CAMPAIGN_WAVES[sim.selectedCamp - 1][m - 1].length;
      g.text(`${wCnt} 波 · ${cur ? "当前目标" : done ? "已通关 ✓" : "待命"}`, 1204, ry + 26, 13, cur ? "#c72c34" : done ? "#40e088" : "#8094bd", "right", 700);
    }
  } else if (sim.screen === "workshop") {
    g.text("战车工坊与专属技能树", 36, base + 22, 23, "#ffffff", "left", 800);
    const py = base + 46, ph = H - py - 18; // y=174..702 (h=528)
    g.panel(36, py, 560, ph, "#ffd026", 14);
    g.text("全战车共享核心改装（最高 LV.8）", 60, py + 32, 17.5, "#ffd026", "left", 800);
    const rows = [
      ["fire", "主炮改良", "单发威力 +3.4 · 装填提速", "#ff5c54"],
      ["armor", "装甲强化", "最大耐久 +24", "#00c6ff"],
      ["engine", "引擎调校", "战车机动 +10", "#ffd026"],
    ];
    for (let idx = 0; idx < rows.length; idx++) {
      const [key, name, desc, col] = rows[idx], y = py + 60 + idx * 144;
      const lv = sim.sv.levels[key], cost = lv < 8 ? (18 + idx * 4) + 12 * lv : null;
      g.rect(60, y, 512, 128, "#101a32", 12);
      g.strokeRect(60, y, 512, 128, col + "66", 12, 1.5);
      g.text(`${name}  LV.${lv}/8`, 80, y + 32, 18.5, "#ffffff", "left", 800);
      g.text(desc, 80, y + 60, 13.5, "#9bb2dc", "left", 600);
      drawProgressBar(g, 80, y + 88, 310, 14, lv / 8, col);
      addBtn(g, 408, y + 38, 146, 50, cost ? `升级 · ${cost}` : "已满级", { style: cost && sim.sv.coins >= cost ? "primary" : cost ? "dark" : "disabled", size: 14.5, mx: i.mx, my: i.my }, () => {
        if (!cost) return;
        if (sim.sv.coins < cost) { sim.toast("零件不足，出击可快速获取！"); return; }
        sim.sv.coins -= cost; sim.sv.levels[key] += 1; sim.calcPlayerStats(); sim.persist();
        sim.toast(`${name} 升至 LV.${sim.sv.levels[key]}！`); g.sfx("upgrade", 1.0);
      });
    }

    g.panel(616, py, 628, ph, "#00c6ff", 14);
    g.text("副武装与战车专属技能树", 640, py + 32, 17.5, "#00c6ff", "left", 800);
    const wTabs = [["missile","星隼弹"],["pulse","震环"],["flame","喷火"],["mine","布雷"],["rail","磁轨"],["drone","僚机"]];
    for (let t = 0; t < wTabs.length; t++) {
      const [wid, wname] = wTabs[t];
      addBtn(g, 640 + t * 98, py + 56, 90, 34, wname, { style: sim.researchWeapon === wid ? "navActive" : "dark", size: 13, mx: i.mx, my: i.my }, () => { sim.researchWeapon = wid; g.sfx("click", 0.7); });
    }
    const nodes = RESEARCH_TREES[sim.researchWeapon] || RESEARCH_TREES.missile;
    const rowData = sim.sv.research[sim.researchWeapon];
    for (let n = 0; n < nodes.length; n++) {
      const nd = nodes[n], y = py + 106 + n * 132;
      const lv = rowData[nd.key] || 0;
      const locked = nd.req && (rowData[nd.req] || 0) < 1;
      const price = lv < nd.cap ? (nd.req ? 22 : 16) + 12 * lv : null;
      g.rect(640, y, 580, 118, "#101a32", 12);
      g.strokeRect(640, y, 580, 118, "#2c416b", 12, 1.5);
      g.text(`${nd.name}  LV.${lv}/${nd.cap}`, 660, y + 32, 17.5, "#ffffff", "left", 800);
      g.text(nd.desc, 660, y + 60, 13.5, "#9bb2dc", "left", 600);
      drawProgressBar(g, 660, y + 86, 360, 12, lv / nd.cap, "#00c6ff");
      const btnLbl = !price ? "已满级" : locked ? "需先升核心" : `强化 · ${price}`;
      addBtn(g, 1044, y + 34, 158, 50, btnLbl, { style: (!price || locked) ? "disabled" : sim.sv.coins >= price ? "cyan" : "dark", size: 14, mx: i.mx, my: i.my }, () => {
        if (!price || locked) return;
        if (sim.sv.coins < price) { sim.toast("零件不足！"); return; }
        sim.sv.coins -= price; rowData[nd.key] = lv + 1; sim.persist();
        sim.toast(`${nd.name} 强化至 LV.${lv + 1}！`); g.sfx("upgrade", 1.0);
      });
    }
  } else if (sim.screen === "season") {
    g.text("月度战令（12 档）& 每日特勤突变", 36, base + 22, 23, "#ffffff", "left", 800);
    addBtn(g, 500, base + 6, 160, 36, "12 档月度战令", { style: sim.seasonTab === "pass" ? "navActive" : "dark", size: 14, mx: i.mx, my: i.my }, () => { sim.seasonTab = "pass"; });
    addBtn(g, 672, base + 6, 160, 36, "今日每日特勤", { style: sim.seasonTab === "daily" ? "navActive" : "dark", size: 14, mx: i.mx, my: i.my }, () => { sim.seasonTab = "daily"; });

    if (sim.seasonTab === "pass") {
      const pts = sim.sv.season.points;
      const sy = base + 52; // y = 180
      g.panel(36, sy, W - 72, 82, "#ffd026", 12);
      g.text(`当前月度战令积分：${pts} / 1400`, 60, sy + 28, 19, "#ffd026", "left", 800);
      g.text("满级 12 档永久解锁「星陨鎏金涂装」全 5 战车 3D 金属鎏金特效！", 60, sy + 58, 13, "#b8cef2", "left", 600);
      drawProgressBar(g, 560, sy + 28, 420, 16, pts / 1400, "#ffd026");
      addBtn(g, W - 260, sy + 18, 200, 46, "一键领取全部可领", { style: "primary", size: 14.5, mx: i.mx, my: i.my }, () => {
        let got = 0, cnt = 0, gotSkin = false;
        for (let idx = 0; idx < SEASON_TIERS.length; idx++) {
          const bit = 1 << idx, tier = SEASON_TIERS[idx];
          if (pts >= tier.goal && !(sim.sv.season.claimedMask & bit)) {
            sim.sv.season.claimedMask |= bit; got += tier.reward; cnt++;
            if (tier.skin) { sim.sv.ownedSkins[tier.skin] = true; sim.skin = tier.skin; gotSkin = true; }
          }
        }
        if (cnt > 0) {
          sim.sv.coins += got; sim.persist();
          sim.toast(gotSkin ? `领取 ${cnt} 档 +${got} 零件并永久解锁「星陨鎏金涂装」！` : `一键领取 ${cnt} 档：+${got} 零件！`);
          g.sfx("win", 1.0);
        } else sim.toast("暂无可领取档位，继续出击积累战令积分！");
      });
      // 12-tier 4x3 grid (y = 276..696)
      for (let idx = 0; idx < SEASON_TIERS.length; idx++) {
        const tier = SEASON_TIERS[idx], col = idx % 4, row = Math.floor(idx / 4);
        const x = 36 + col * 304, y = sy + 96 + row * 140;
        const bit = 1 << idx, claimed = !!(sim.sv.season.claimedMask & bit), canClaim = pts >= tier.goal && !claimed;
        g.panel(x, y, 292, 128, canClaim ? "#ffd026" : claimed ? "#40e088" : "#2c416b", 12);
        drawBadge(g, x + 16, y + 12, 62, 24, `第 ${idx + 1} 档`, tier.skin ? "#ffd026" : "#0c1529", tier.skin ? "#0e1526" : "#00c6ff", 11.5);
        g.text(tier.name, x + 88, y + 24, 15, "#ffffff", "left", 800);
        g.text(`${tier.goal} 分 · +${tier.reward} 零件${tier.skin ? " + 鎏金涂装" : ""}`, x + 16, y + 54, 12.5, tier.skin ? "#ffd026" : "#a8c0e6", "left", 600);
        addBtn(g, x + 16, y + 76, 260, 38, claimed ? "已领取 ✓" : canClaim ? "立即领取" : `还差 ${Math.max(0, tier.goal - pts)} 分`, { style: claimed ? "lime" : canClaim ? "primary" : "disabled", size: 13.5, mx: i.mx, my: i.my }, () => {
          if (!canClaim) return;
          sim.sv.season.claimedMask |= bit; sim.sv.coins += tier.reward;
          if (tier.skin) { sim.sv.ownedSkins[tier.skin] = true; sim.skin = tier.skin; }
          sim.persist(); sim.toast(`领取第 ${idx + 1} 档：+${tier.reward} 零件！`); g.sfx("upgrade", 1.0);
        });
      }
    } else {
      const sp = dailySpecToday(), done = !!sim.sv.dailyClearedDates[String(sp.dateId)];
      const dy = base + 56;
      g.panel(36, dy, W - 72, 460, sp.mutator.col, 16);
      drawBadge(g, 68, dy + 30, 150, 30, `北京时间 ${sp.dateStr}`, "#0c1529", "#00c6ff", 13);
      drawBadge(g, 232, dy + 30, 110, 30, sp.mutator.tag, sp.mutator.col, "#0e1526", 13);
      g.text(`今日特勤词条：${sp.mutator.name}`, 68, dy + 100, 32, "#ffffff", "left", 800);
      g.text(sp.mutator.desc, 68, dy + 148, 16.5, "#dbe9ff", "left", 600);
      g.text(`作战战区：${BIOMES[sp.campaign - 1].name} 0${sp.mission} 关 · 4 波特种混编`, 68, dy + 194, 15, "#ffd026", "left", 700);
      g.text(done ? "今日首通礼已领取 ✓（可重复挑战刷手感）" : "今日首通奖励：+180 零件 · +80 月度战令积分", 68, dy + 234, 15, done ? "#40e088" : "#00c6ff", "left", 700);
      addBtn(g, 68, dy + 308, 360, 62, "立即出击每日特勤！", { style: "primary", size: 18, mx: i.mx, my: i.my }, () => {
        sim.endless = null; sim.challenge = null; sim.daily = dailySpecToday(); sim.resetBattle(true); g.sfx("odReady", 0.9);
      });
    }
  } else if (sim.screen === "challenge") {
    g.text("战书约战台 · 同种子公平竞技 & 免费试驾 3D 战车", 36, base + 22, 23, "#ffffff", "left", 800);
    const py = base + 48, ph = H - py - 18; // y=176..702 (h=526)
    g.panel(36, py, 640, ph, "#ffd026", 14);
    g.text("官方教官战书（未解锁高阶战车也可免费试驾！）", 60, py + 34, 17.5, "#ffd026", "left", 800);
    for (let idx = 0; idx < PRESET_CHALLENGES.length; idx++) {
      const pc = PRESET_CHALLENGES[idx], y = py + 64 + idx * 144;
      const code = encodeChallenge(pc.campaign, pc.mission, pc.tank, pc.targetTime, pc.targetCombo, pc.seed);
      const beaten = !!sim.sv.beatenChallenges[code];
      g.rect(60, y, 592, 128, "#101a32", 12);
      g.strokeRect(60, y, 592, 128, beaten ? "#40e088" : "#2c416b", 12, 1.5);
      g.text(pc.label, 80, y + 32, 17.5, "#ffffff", "left", 800);
      g.text(pc.sub + ` · 目标 <${pc.targetTime}s 或 ×${pc.targetCombo} 连杀`, 80, y + 60, 13.5, "#9bb2dc", "left", 600);
      g.text(beaten ? "已破纪录 ✓" : "首次破纪录赏金 +120 零件", 80, y + 92, 13, beaten ? "#40e088" : "#ffd026", "left", 700);
      addBtn(g, 466, y + 40, 166, 48, "立即接招试驾", { style: "primary", size: 14.5, mx: i.mx, my: i.my }, () => {
        sim.endless = null; sim.daily = null;
        sim.challenge = { code, campaign: pc.campaign, mission: pc.mission, tank: pc.tank, targetTime: pc.targetTime, targetCombo: pc.targetCombo, seed: pc.seed };
        sim.resetBattle(true); g.sfx("odReady", 0.9);
      });
    }

    g.panel(698, py, 546, ph, "#00c6ff", 14);
    g.text("我的战书 · 一键复制发 B站评论区约战", 722, py + 34, 17.5, "#00c6ff", "left", 800);
    const mine = sim.sv.lastOwnChallenge;
    if (mine) {
      g.rect(722, py + 68, 498, 138, "#101a32", 12);
      g.text(`战区：${BIOMES[mine.campaign-1].name} 0${mine.mission} 关 · ${TANK_BY_ID[mine.tank].name}`, 742, py + 100, 16, "#ffffff", "left", 800);
      g.text(`我的纪录：${mine.timeSec} 秒清场 · 最高连杀 ×${mine.combo}`, 742, py + 130, 14.5, "#ffd026", "left", 700);
      g.text(mine.code, 742, py + 168, 15, "#00e4ff", "left", 700);
      addBtn(g, 722, py + 226, 498, 52, "复制战书分享文案（发 B站评论区 / 群聊）", { style: "cyan", size: 15, mx: i.mx, my: i.my }, () => {
        g.copy(`【铁履逐星3D·战书】我在${BIOMES[mine.campaign-1].name} 0${mine.mission}关驾驶${TANK_BY_ID[mine.tank].name} ${mine.timeSec}秒清场(×${mine.combo}连杀)！打开游戏接招免费试驾同款3D战车：${mine.code}`);
        sim.toast("战书文案已复制到剪贴板！");
      });
    } else {
      g.rect(722, py + 68, 498, 120, "#101a32", 12);
      g.text("赢得任意 1 场主线战役后，将自动生成你的专属 #SF3 战书码！", 742, py + 128, 14, "#9bb2dc", "left", 600);
    }
    addBtn(g, 722, py + 304, 498, 52, "输入好友战书码接招（粘贴弹窗）", { style: "dark", size: 14.5, mx: i.mx, my: i.my }, () => {
      if (typeof window !== "undefined" && window.prompt) {
        const raw = window.prompt("粘贴好友发来的 #SF3-...# 战书消息或战书码：", "");
        const parsed = parseChallenge(raw);
        if (parsed) {
          sim.endless = null; sim.daily = null; sim.challenge = parsed;
          sim.resetBattle(true); g.sfx("odReady", 0.9);
        } else if (raw) sim.toast("未识别到有效 #SF3-...# 战书码，请确认复制完整。");
      }
    });
  } else if (sim.screen === "settings") {
    g.text("游戏设置 · 铁履逐星 V3.2 (OP Nova 3D)", 36, base + 22, 23, "#ffffff", "left", 800);
    const stTabs = [["audio","音乐与原声电台"],["control","操作与画面"],["changelog","版本更新说明"]];
    for (let t = 0; t < stTabs.length; t++) {
      addBtn(g, 36 + t * 184, base + 46, 174, 38, stTabs[t][1], { style: sim.settingsTab === stTabs[t][0] ? "navActive" : "dark", size: 14, mx: i.mx, my: i.my }, () => { sim.settingsTab = stTabs[t][0]; });
    }
    const s = sim.sv.settings;
    const py = base + 96, ph = H - py - 18; // y=224..702 (h=478)
    if (sim.settingsTab === "audio") {
      g.panel(36, py, W - 72, ph, "#00c6ff", 14);
      g.text(`背景音乐（BGM）：${s.musicOn ? Math.round(s.musicVol * 100) + "%" : "静音"}`, 64, py + 38, 17, "#ffffff", "left", 800);
      addBtn(g, 420, py + 20, 90, 36, s.musicOn ? "已开启" : "已静音", { style: s.musicOn ? "lime" : "danger", size: 13.5, mx: i.mx, my: i.my }, () => { s.musicOn = !s.musicOn; sim.persist(); sim.syncAudio(); });
      addBtn(g, 526, py + 20, 60, 36, "-15%", { style: "dark", size: 13, mx: i.mx, my: i.my }, () => { s.musicVol = clamp(s.musicVol - 0.15, 0, 1); sim.persist(); sim.syncAudio(); });
      addBtn(g, 596, py + 20, 60, 36, "+15%", { style: "dark", size: 13, mx: i.mx, my: i.my }, () => { s.musicVol = clamp(s.musicVol + 0.15, 0, 1); s.musicOn = true; sim.persist(); sim.syncAudio(); });

      g.text(`战斗音效（SFX）：${s.sfxOn ? Math.round(s.sfxVol * 100) + "%" : "静音"}`, 64, py + 94, 17, "#ffffff", "left", 800);
      addBtn(g, 420, py + 76, 90, 36, s.sfxOn ? "已开启" : "已静音", { style: s.sfxOn ? "lime" : "danger", size: 13.5, mx: i.mx, my: i.my }, () => { s.sfxOn = !s.sfxOn; sim.persist(); sim.syncAudio(); });
      addBtn(g, 526, py + 76, 60, 36, "-15%", { style: "dark", size: 13, mx: i.mx, my: i.my }, () => { s.sfxVol = clamp(s.sfxVol - 0.15, 0, 1); sim.persist(); sim.syncAudio(); });
      addBtn(g, 596, py + 76, 60, 36, "+15%", { style: "dark", size: 13, mx: i.mx, my: i.my }, () => { s.sfxVol = clamp(s.sfxVol + 0.15, 0, 1); s.sfxOn = true; sim.persist(); sim.syncAudio(); });

      g.text("7 首定制战区原声电台（点击即可点歌循环播放）", 64, py + 154, 16, "#ffd026", "left", 800);
      addBtn(g, W - 260, py + 136, 180, 36, s.musicMode === "auto" ? "当前：随战区自动切换" : "切回随战区自动切换", { style: s.musicMode === "auto" ? "primary" : "dark", size: 13, mx: i.mx, my: i.my }, () => {
        s.musicMode = "auto"; sim.persist(); sim.syncAudio();
      });
      for (let t = 0; t < TRACKS.length; t++) {
        const tr = TRACKS[t], col = t % 4, row = Math.floor(t / 4);
        const sel = s.musicMode === "manual" && s.musicTrack === tr.id;
        addBtn(g, 64 + col * 290, py + 188 + row * 80, 276, 66, `${sel ? "▶ " : ""}${tr.name} · ${tr.tag}`, { style: sel ? "navActive" : "dark", size: 14, mx: i.mx, my: i.my }, () => {
          s.musicOn = true; s.musicMode = "manual"; s.musicTrack = tr.id; sim.persist(); sim.syncAudio();
        });
      }
    } else if (sim.settingsTab === "control") {
      g.panel(36, py, W - 72, ph, "#ffd026", 14);
      g.text("3D 镜头震动反馈", 64, py + 44, 18, "#ffffff", "left", 800);
      g.text("油桶连爆、OD 爆发技、陨石坠落与受击时触发立体镜头震动。", 64, py + 74, 13.5, "#9bb2dc", "left", 600);
      addBtn(g, W - 210, py + 32, 124, 44, s.shake ? "已开启" : "已关闭", { style: s.shake ? "lime" : "dark", size: 14.5, mx: i.mx, my: i.my }, () => { s.shake = !s.shake; sim.persist(); });

      g.text("自动瞄准辅助", 64, py + 136, 18, "#ffffff", "left", 800);
      g.text("开启时自动锁定最近敌军；按住鼠标左键可随时精准手动指向射击。", 64, py + 166, 13.5, "#9bb2dc", "left", 600);
      addBtn(g, W - 210, py + 124, 124, 44, s.autoAim ? "已开启" : "已关闭", { style: s.autoAim ? "lime" : "dark", size: 14.5, mx: i.mx, my: i.my }, () => { s.autoAim = !s.autoAim; sim.persist(); });

      g.text("键位与操作速查", 64, py + 230, 18, "#ffd026", "left", 800);
      g.text("• WASD / 方向键：控制 3D 战车移动与冰面惯性漂移", 64, py + 268, 14.5, "#dbe9ff", "left", 600);
      g.text("• SPACE / 鼠标左键：主炮开火 / 鼠标实时定点指向瞄准", 64, py + 300, 14.5, "#dbe9ff", "left", 600);
      g.text("• E / Q / 大招按钮：OD 能量满 100% 释放专属爆发大招", 64, py + 332, 14.5, "#dbe9ff", "left", 600);
      g.text("• P / ESC：暂停战斗    ·    1 / 2 / 3：无尽星潮芯片快选", 64, py + 364, 14.5, "#dbe9ff", "left", 600);
    } else {
      for (let idx = 0; idx < CHANGELOG.length; idx++) {
        const rel = CHANGELOG[idx], y = py + idx * 158;
        g.panel(36, y, W - 72, 146, idx === 0 ? "#ffd026" : "#00c6ff", 12);
        drawBadge(g, 56, y + 14, 66, 26, rel.version, idx === 0 ? "#ffd026" : "#0c1529", idx === 0 ? "#0e1526" : "#00c6ff", 13);
        g.text(rel.title, 136, y + 27, 16.5, "#ffffff", "left", 800);
        g.text(rel.date, W - 64, y + 27, 13, idx === 0 ? "#ffd026" : "#8da4cf", "right", 700);
        for (let j = 0; j < rel.items.length; j++) {
          g.text("• " + rel.items[j], 56, y + 62 + j * 26, 13, "#d8e6ff", "left", 500);
        }
      }
    }
  }
}

// ============================================================================
// OP Nova Real-Time Entry Point: frame(dt, input, g)
// ============================================================================
function frame(dt, i, g) {
  if (!sim) sim = createSim(g);
  clock += dt;
  clickZones = [];

  if (sim.noticeTimer > 0) {
    sim.noticeTimer -= dt;
    if (sim.noticeTimer <= 0) sim.notice = "";
  }

  // Global keyboard shortcuts
  if (i.hit.escape) {
    if (sim.screen === "battle" && (sim.mode === "battle" || sim.mode === "paused")) {
      sim.mode = sim.mode === "paused" ? "battle" : "paused";
    } else if (sim.screen !== "lobby") {
      sim.screen = "lobby"; sim.syncAudio();
    }
  }
  if (sim.screen === "battle") {
    if (i.hit.p && (sim.mode === "battle" || sim.mode === "paused")) sim.mode = sim.mode === "paused" ? "battle" : "paused";
    if (i.hit.r && (sim.mode === "won" || sim.mode === "lost")) sim.resetBattle(true);
    if (sim.mode === "chip_pick") {
      if (i.hit["1"]) sim.pickChip(0);
      else if (i.hit["2"]) sim.pickChip(1);
      else if (i.hit["3"]) sim.pickChip(2);
    }
    if (sim.mode === "battle") {
      if (i.hit.e || i.hit.q) sim.triggerOD();
      let dx = (i.down.d || i.down.right ? 1 : 0) - (i.down.a || i.down.left ? 1 : 0);
      let dy = (i.down.s || i.down.down ? 1 : 0) - (i.down.w || i.down.up ? 1 : 0);
      let fire = !!(i.down.space || i.down.mouse || i.fire);
      let aimWorld = null;
      if (i.touch && i.touch.length > 0) {
        const t = i.touch[0];
        if (t.sx < W - 300 && t.sy > TOP_SAFE + 48) {
          dx = clamp((t.x - t.sx) / 42, -1, 1);
          dy = clamp((t.y - t.sy) / 42, -1, 1);
          fire = true;
        }
      } else if (i.down.mouse && i.my > TOP_SAFE + 48 && i.my < H - 66) {
        // Project cursor cleanly onto Y=0.65 battle plane in 3D!
        const wp = g.unprojectY(i.mx, i.my, 0.65);
        aimWorld = { x: wp.x / SCALE3D + ARENA_W * 0.5, y: wp.z / SCALE3D + ARENA_H * 0.5 };
      }
      sim.stepBattle(dt, dx, dy, aimWorld, fire);
    }
  }

  // 1. Render 3D Stylized Miniature Diorama World FIRST!
  const camMode = sim.screen === "battle" ? "battle" : sim.screen === "store" ? "store" : "lobby";
  drawDioramaWorld(g, sim, clock, camMode);

  // 2. Render Crisp HiDPI 2D Tactical Command Overlay
  if (sim.screen === "battle") {
    drawBattleHUD(g, i);
  } else {
    drawTopBar(g, i);
    if (sim.screen === "lobby") drawLobbyUI(g, i);
    else drawSubScreen(g, i);
  }

  // Floating toast banner
  if (sim.notice) {
    g.rect(W * 0.5 - 260, H - 96, 520, 40, "#0d162cf2", 10);
    g.strokeRect(W * 0.5 - 260, H - 96, 520, 40, "#ffd026", 10, 1.8);
    g.text(sim.notice, W * 0.5, H - 76, 14, "#ffd026", "center", 700);
  }

  // Dispatch pointer clicks to topmost matching UI button
  if (i.click) {
    for (let k = clickZones.length - 1; k >= 0; k--) {
      const z = clickZones[k];
      if (i.mx >= z.x && i.mx <= z.x + z.w && i.my >= z.y && i.my <= z.y + z.h) {
        z.fn();
        break;
      }
    }
  }
}
