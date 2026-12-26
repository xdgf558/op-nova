#!/usr/bin/env python3
"""
Build a TapTap Play Recommendation-Grade bundle for 《铁履逐星 3D》 (V3.1):
- First-screen transfer <= 0.90 MiB (smooth tier < 1.0 MiB):
  core runtime + Pine Creek map + 7 core Demo Blender GLBs loaded up front;
  remaining 12 GLBs, 5 biome maps, and 7 BGM .ogg tracks placed under packs/
  and fetched lazily AFTER ready + human takeover!
- True live 3D auto-playing AI Demo (ai: true, takeover: "fresh") with crisp
  screen-space moving white touch indicator, zero demo save writes, natural ~18s
  loop, and instant fresh human takeover straight into 3D combat.
- Full-viewport 100% WebGL2 fill (zero letterboxing on 320x568 portrait, 390x844
  mobile, foldable, and 1280x720+ desktop) + dedicated portrait 1:1 CSS-pixel HUD
  & dynamic host safe-area insets.
- Clean sandbox storage via window.name feedStore + postMessage("store").
- Preserves .taptap-play.json binding to existing game u-tea35zprkx.
- All 14 TapTap Play platform locales + modelCredits + 600x800 3:4 cover.
"""
import json
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent
OP_NOVA = ROOT.parent.parent
DST = OP_NOVA / "out" / "taptap-play-starfall3d"
BUILD_WEB = None

# Existing live TapTap Play project binding (NEVER create a duplicate game!)
DEFAULT_PROJECT_BINDING = {
    "api": "https://play.taptap.com/api/xd/",
    "game": "u-tea35zprkx",
    "code": "tbq2fj",
    "url": "https://play.taptap.com/p/tbq2fj-starfall-trail-3-d",
    "base": "bae201c19bc82d797586",
}

# Locate latest exported Web directory from op-nova
builds_dir = ROOT / "Builds"
if builds_dir.is_dir():
    cands = sorted(builds_dir.glob("web-*/Web"), key=lambda p: p.stat().st_mtime, reverse=True)
    if cands:
        BUILD_WEB = cands[0]

CORE_GLBS = {
    "tank_scout_hull.glb",
    "tank_scout_turret.glb",
    "enemy_tank_hull.glb",
    "enemy_tank_turret.glb",
    "prop_barrel.glb",
    "prop_pine.glb",
    "prop_rock.glb",
}
CORE_TEXTURES = {"map_01_pine.jpg"}

# 14 platform locale _meta entries (all strictly within TapTap Play width limits)
LOCALES = {
    "zh-CN": {
        "title": "铁履逐星 3D",
        "desc": "手绘厚涂×精雕3D微缩坦克射击！5款战车36关、无尽星潮与每日特勤",
        "hint": "拖动摇杆或WASD移动，点击开火，E键大招",
        "tags": ["坦克", "3D射击", "肉鸽", "微缩战棋"],
        "howto": [
            "WASD或触屏拖动移动战车，点击或空格发射主炮",
            "引爆红油桶连锁清场，能量满按E释放战术大招",
            "征战36关四大模式，挑战无尽星潮与每日特勤",
        ],
    },
    "en": {
        "title": "Starfall Trail 3D",
        "desc": "Stylized 3D miniature tank action! 5 tanks, 36 stages, roguelite endless & daily ops.",
        "hint": "Drag or WASD to move, tap to shoot, E for ult",
        "tags": ["Tank", "3D Shooter", "Roguelite", "Diorama"],
        "howto": [
            "Move with WASD or drag joystick, tap or Space to fire",
            "Detonate red barrels and press E at 100% OD for ultimate",
            "Conquer 36 stages, 6 bosses, Endless mode and Daily Ops",
        ],
    },
    "zh-TW": {
        "title": "鐵履逐星 3D",
        "desc": "手繪厚塗×精雕3D微縮坦克射擊！5款戰車36關、無盡星潮與每日特勤",
        "hint": "拖動搖桿或WASD移動，點擊開火，E鍵大招",
        "tags": ["坦克", "3D射擊", "肉鴿", "微縮戰棋"],
        "howto": [
            "WASD或觸控拖動移動戰車，點擊或空白鍵發射主砲",
            "引爆紅油桶連鎖清場，能量滿按E釋放戰術大招",
            "征戰36關四大模式，挑戰無盡星潮與每日特勤",
        ],
    },
    "ja": {
        "title": "星追う戦車 3D",
        "desc": "手描き風3Dミニチュア戦車シューティング！5種の戦車で全36ステージと無尽モードに挑戦",
        "hint": "ドラッグ/WASDで移動、タップ射撃、Eで必殺技",
        "tags": ["戦車", "3D撃つ", "ローグ", "ジオラマ"],
        "howto": [
            "WASDまたはドラッグで戦車を操作しタップで射撃",
            "赤いドラム缶を爆破しエネルギー満タンでE必殺技",
            "全36ステージ・6ボス・無尽モードに挑戦しよう",
        ],
    },
    "ko": {
        "title": "별빛 탱크 3D",
        "desc": "핸드페인팅 3D 미니어처 탱크 슈팅! 5종 탱크로 36스테이지와 무한 모드에 도전하세요",
        "hint": "드래그/WASD 이동, 탭 사격, E 궁극기",
        "tags": ["탱크", "3D슈팅", "로그라이트", "미니어처"],
        "howto": [
            "WASD 또는 드래그로 탱크를 조종하고 탭으로 사격",
            "드럼통을 폭파하고 게이지 충전 시 E 키로 궁극기 발동",
            "36개 스테이지와 6종 보스, 무한 모드에 도전하세요",
        ],
    },
    "es": {
        "title": "Starfall Trail 3D",
        "desc": "Acción de tanques 3D en miniatura: 5 tanques, 36 niveles, modo infinito y misiones diarias.",
        "hint": "Arrastra o WASD para mover, toca para disparar",
        "tags": ["Tanques", "3D", "Roguelite", "Acción"],
        "howto": [
            "Muévete con WASD o joystick táctil y toca para disparar",
            "Detona barriles rojos y pulsa E para activar tu habilidad",
            "Supera 36 niveles, 6 jefes y el modo infinito",
        ],
    },
    "fr": {
        "title": "Starfall Trail 3D",
        "desc": "Action de chars 3D miniatures : 5 chars, 36 niveaux, mode infini roguelite et défis du jour.",
        "hint": "Glisser/WASD pour bouger, toucher pour tirer",
        "tags": ["Char", "Tir 3D", "Roguelite", "Diorama"],
        "howto": [
            "Déplacez le char avec WASD ou le joystick et tirez",
            "Faites exploser les barils et appuyez sur E pour l'ultime",
            "Triomphez de 36 niveaux, 6 boss et du mode infini",
        ],
    },
    "de": {
        "title": "Starfall Trail 3D",
        "desc": "3D-Miniatur-Panzeraction: 5 Panzer, 36 Level, Roguelite-Endlosmodus und Tagesmissionen.",
        "hint": "Ziehen/WASD zum Fahren, Tippen zum Schießen",
        "tags": ["Panzer", "3D-Action", "Roguelite", "Diorama"],
        "howto": [
            "Steuere mit WASD oder Touch-Joystick und schieße per Tipp",
            "Sprenge rote Fässer und nutze E für die Spezialfähigkeit",
            "Meistere 36 Level, 6 Bosse und den Endlosmodus",
        ],
    },
    "pt-BR": {
        "title": "Starfall Trail 3D",
        "desc": "Ação de tanques 3D em miniatura! 5 tanques, 36 fases, modo infinito roguelite e missões diárias.",
        "hint": "Arraste ou WASD para mover, toque para atirar",
        "tags": ["Tanque", "Tiro 3D", "Roguelite", "Ação"],
        "howto": [
            "Mova com WASD ou joystick e toque para disparar",
            "Exploda barris vermelhos e aperte E para o golpe supremo",
            "Vença 36 fases, 6 chefes e o modo infinito",
        ],
    },
    "ru": {
        "title": "Starfall Trail 3D",
        "desc": "3D-экшен миниатюрных танков: 5 танков, 36 уровней, рогалик-бесконечный режим и боссы.",
        "hint": "WASD или свайп — езда, клик — огонь, E — ульта",
        "tags": ["Танки", "3D-шутер", "Рогалик", "Экшен"],
        "howto": [
            "Управляйте танком WASD или джойстиком, стреляйте кликом",
            "Взрывайте красные бочки и жмите E для суператаки",
            "Пройдите 36 уровней, 6 боссов и бесконечный режим",
        ],
    },
    "id": {
        "title": "Starfall Trail 3D",
        "desc": "Aksi tank miniatur 3D! 5 tank unik, 36 level, mode roguelite tanpa batas & misi harian.",
        "hint": "Geser/WASD bergerak, ketuk tembak, E jurus",
        "tags": ["Tank", "Tembak 3D", "Roguelite", "Aksi"],
        "howto": [
            "Gerakkan tank dengan WASD atau joystick, ketuk untuk menembak",
            "Ledakkan barel merah dan tekan E saat energi penuh",
            "Taklukkan 36 level, 6 bos, dan mode tanpa batas",
        ],
    },
    "th": {
        "title": "Starfall Trail 3D",
        "desc": "เกมยิงรถถังจิ๋ว 3D สไตล์วาดมือ! 5 รถถัง 36 ด่าน โหมดไร้สิ้นสุดและภารกิจรายวัน",
        "hint": "ลากหรือ WASD เพื่อเดิน แตะยิง กด E ท่าไม้ตาย",
        "tags": ["รถถัง", "ยิง 3D", "โร้กไลท์", "แอ็กชัน"],
        "howto": [
            "บังคับรถถังด้วย WASD หรือลากจอยสติ๊ก แตะเพื่อยิง",
            "ยิงถังน้ำมันแดงให้ระเบิด และกด E เมื่อพลังเต็ม",
            "พิชิต 36 ด่าน 6 บอส และโหมดเอาชีวิตรอดไร้สิ้นสุด",
        ],
    },
    "vi": {
        "title": "Starfall Trail 3D",
        "desc": "Bắn xe tăng mô hình 3D vẽ tay! 5 xe tăng, 36 màn chơi, chế độ vô tận và nhiệm vụ ngày.",
        "hint": "Kéo hoặc WASD di chuyển, chạm bắn, E chiêu cuối",
        "tags": ["Xe tăng", "Bắn 3D", "Roguelite", "Hành động"],
        "howto": [
            "Di chuyển bằng WASD hoặc cần kéo, chạm để bắn pháo",
            "Bắn nổ thùng dầu đỏ và nhấn E khi đầy năng lượng",
            "Chinh phục 36 màn chơi, 6 trùm và chế độ vô tận",
        ],
    },
    "ar": {
        "title": "Starfall Trail 3D",
        "desc": "أكشن دبابات ثلاثية الأبعاد! 5 دبابات و36 مرحلة ووضع لا نهائي ومهام يومية.",
        "hint": "اسحب أو WASD للحركة، انقر للإطلاق، E للضربة",
        "tags": ["دبابات", "تصويب 3D", "أكشن", "بقاء"],
        "howto": [
            "حرّك الدبابة بـ WASD أو السحب وانقر لإطلاق النار",
            "فجّر البراميل الحمراء واضغط E عند امتلاء الطاقة",
            "تجاوز 36 مرحلة و6 زعماء والوضع اللانهائي",
        ],
    },
}


TAPTAP_HOST_JS = r"""// TapTap Play Feed Host Protocol, Safe-Area, Sandbox Save & Live 3D AI Demo Bridge
(function () {
  "use strict";
  const IN_FEED = !!(window.parent && window.parent !== window);
  const send = (type, data) => {
    if (!IN_FEED) return;
    try {
      window.parent.postMessage(Object.assign({ __g: 1, type }, data || {}), "*");
    } catch (_) {}
  };

  // Sandbox-safe persistence via window.name feedStore + host store message (zero raw browser storage!)
  let store = {};
  try {
    const parsed = window.name ? JSON.parse(window.name) : null;
    if (parsed && parsed.feedStore && typeof parsed.feedStore === "object") {
      store = Object.assign({}, parsed.feedStore);
    }
  } catch (_) {}

  const hostBridge = {
    inFeed: IN_FEED,
    mode: IN_FEED ? "ai" : "human",
    run: true,
    muted: IN_FEED,
    visit: 0,
    safe: { top: 0, bottom: 0, right: 0 },
    packsLoaded: false,
    readySent: false,
    onModeChange: null,
    onRunChange: null,
    onMuteChange: null,
    onSafeChange: null,
    onRestartDemo: null,
    onLoadPacks: null,
    getState: null,

    save(k, v) {
      if (this.mode === "ai") return true; // Demo NEVER writes player save!
      store[k] = String(v);
      send("store", { data: store });
      return true;
    },
    load(k) {
      return Object.prototype.hasOwnProperty.call(store, k) ? store[k] : null;
    },
    notifyReady(stateObj) {
      if (this.readySent) return;
      this.readySent = true;
      send("ready", Object.assign({
        score: 0, best: 0, round: 1, label: "铁履逐星 3D", over: false, inPlay: true,
        audio: this.muted ? "suspended" : "running", personalScore: 0,
      }, stateObj || {}));
    },
    notifyActivity(action, level) {
      if (this.mode !== "human") return;
      const payload = { visit: this.visit, changed: true, input_action: action || "move" };
      if (level != null) payload.level = level;
      send("activity", payload);
    },
    notifyRound(score, result) {
      if (this.mode !== "human") return;
      send("round", { score: Math.max(0, Math.round(score || 0)), visit: this.visit, result: result || "completed" });
    },
    triggerPacks() {
      if (this.packsLoaded) return;
      this.packsLoaded = true;
      if (this.onLoadPacks) this.onLoadPacks();
    },
  };
  window.__TAPTAP_HOST__ = hostBridge;

  // Forward feed swipe/navigation keys cleanly
  window.addEventListener("keydown", (e) => {
    if (!IN_FEED) return;
    if (e.key === "PageUp" || e.key === "PageDown" || (hostBridge.mode === "ai" && (e.key === "ArrowUp" || e.key === "ArrowDown"))) {
      send("key", { key: e.key });
    }
  });

  window.addEventListener("message", (e) => {
    const m = e.data;
    if (!m || !m.__h || e.source !== window.parent) return;
    if (m.type === "init") {
      if (m.safe) {
        hostBridge.safe = { top: m.safe.top || 0, bottom: m.safe.bottom || 0, right: m.safe.right || 0 };
        if (hostBridge.onSafeChange) hostBridge.onSafeChange(hostBridge.safe);
      }
      if (typeof m.muted === "boolean") {
        hostBridge.muted = m.muted;
        if (hostBridge.onMuteChange) hostBridge.onMuteChange(hostBridge.muted);
      }
      if (m.mode === "human" || m.mode === "ai") {
        hostBridge.mode = m.mode;
        if (m.mode === "human") hostBridge.triggerPacks();
        if (hostBridge.onModeChange) hostBridge.onModeChange(m.mode);
      }
    } else if (m.type === "run") {
      hostBridge.run = !!m.on;
      if (m.visit != null) hostBridge.visit = m.visit;
      if (hostBridge.onRunChange) hostBridge.onRunChange(hostBridge.run);
    } else if (m.type === "mode") {
      const next = m.mode === "human" ? "human" : "ai";
      hostBridge.mode = next;
      if (next === "human") hostBridge.triggerPacks();
      if (hostBridge.onModeChange) hostBridge.onModeChange(next);
    } else if (m.type === "safe" && m.safe) {
      hostBridge.safe = { top: m.safe.top || 0, bottom: m.safe.bottom || 0, right: m.safe.right || 0 };
      if (hostBridge.onSafeChange) hostBridge.onSafeChange(hostBridge.safe);
    } else if (m.type === "mute") {
      hostBridge.muted = !!m.muted;
      if (hostBridge.onMuteChange) hostBridge.onMuteChange(hostBridge.muted);
    } else if (m.type === "unlock") {
      if (hostBridge.onMuteChange) hostBridge.onMuteChange(hostBridge.muted, true);
    } else if (m.type === "restart") {
      if (hostBridge.onRestartDemo) hostBridge.onRestartDemo();
    }
  });

  // 500ms Heartbeat required by TapTap Play feed host
  setInterval(() => {
    if (!hostBridge.readySent) return;
    if (!hostBridge.run) return;
    const st = hostBridge.getState ? hostBridge.getState() : {};
    send("state", Object.assign({
      score: 0, best: 0, round: 1, label: "铁履逐星 3D", over: false, inPlay: true,
      audio: hostBridge.muted ? "suspended" : "running", personalScore: 0,
    }, st));
  }, 500);
})();
"""


# Live 3D AI Demo + Portrait 1:1 CSS-pixel Battle HUD + Takeover + Activity/Round hooks
AI_DEMO_WRAPPER = r"""
// ===== TapTap Play Recommendation Live 3D AI Demo, Portrait HUD & Seamless Takeover =====
const __host = window.__TAPTAP_HOST__ || { inFeed: false, mode: "human", run: true, muted: false, safe: { top: 0, bottom: 0, right: 0 } };
let __demoTimer = 0;
let __demoStarted = false;
let __demoRound = 1;
let __humanScore = 0;
let __humanBest = 0;
let __activityCooldown = 0;
let __lastModeSettled = null;
let __demoDot = { x: 84, y: 500 };
let __screenClickZones = [];

function __addScreenBtn(g, x, y, w, h, label, opts, onClick) {
  const o = opts || {};
  const style = o.style || "dark";
  const r = o.r != null ? o.r : 10;
  const disabled = style === "disabled";
  let fillA = "#18233df2", fillB = "#10182cf0", border = "#3a4d78", textCol = "#f4f7ff";
  if (style === "primary") {
    fillA = "#ffd026"; fillB = "#eab010"; border = "#0e1526"; textCol = "#0e1526";
  } else if (style === "cyan") {
    fillA = "#00c6ff"; fillB = "#009fd4"; border = "#0e1526"; textCol = "#0a1324";
  } else if (style === "danger") {
    fillA = "#ff4d54"; fillB = "#d63038"; border = "#0e1526"; textCol = "#ffffff";
  } else if (disabled) {
    fillA = "#1d2436cc"; fillB = "#161c2acc"; border = "#2e374f"; textCol = "#8a98b8";
  }
  g.rect(x, y + 2, w, h, "#05091480", r);
  g.gradient(x, y, w, h, fillA, fillB, 90, r);
  g.strokeRect(x, y, w, h, border, r, style === "primary" ? 2.2 : 1.5);
  if (label) {
    g.text(label, x + w * 0.5, y + h * 0.5 + 0.5, o.size || 14, textCol, "center", 700);
  }
  if (!disabled && onClick) {
    __screenClickZones.push({ x, y, w, h, fn: onClick });
  }
}

function __startDemoRound() {
  if (!sim) return;
  sim.endless = null;
  sim.daily = null;
  sim.challenge = null;
  sim.campaignIndex = 1;
  sim.missionIndex = 1;
  sim.mapIndex = 1;
  sim.tank = "scout";
  sim.skin = "default";
  sim.resetBattle(true);
  // Bring first wave slightly closer to center so action ignites within 0.5s!
  if (sim.player) { sim.player.x = 340; sim.player.y = 265; }
  for (let k = 0; k < sim.enemies.length; k++) {
    const e = sim.enemies[k];
    e.x = 540 + (k % 2) * 110;
    e.y = 175 + k * 78;
  }
  __demoTimer = 0;
  __demoStarted = true;
}

function __startFreshHumanRound() {
  if (!sim) return;
  sim.endless = null;
  sim.daily = null;
  sim.challenge = null;
  sim.campaignIndex = 1;
  sim.missionIndex = 1;
  sim.mapIndex = 1;
  sim.resetBattle(true);
  __lastModeSettled = null;
  __humanScore = 0;
}

__host.onModeChange = (m) => {
  if (!sim) return;
  if (m === "ai") __startDemoRound();
  else __startFreshHumanRound();
};
__host.onRestartDemo = () => {
  if (__host.mode === "ai") __startDemoRound();
};
__host.getState = () => {
  const s = sim ? (sim.kills * 100 + Math.floor(sim.maxCombo * 25)) : 0;
  if (__host.mode === "human") {
    __humanScore = Math.max(__humanScore, s);
    __humanBest = Math.max(__humanBest, __humanScore);
  }
  const inPlay = !!(sim && sim.screen === "battle" && sim.mode === "battle");
  return {
    score: __host.mode === "human" ? __humanScore : s,
    best: __humanBest,
    round: __demoRound,
    label: sim && sim.screen === "battle" ? ("击破 " + sim.kills + "/" + (sim.goal || 10)) : "铁履逐星 3D",
    over: !!(sim && (sim.mode === "won" || sim.mode === "lost")),
    inPlay,
    audio: __host.muted ? "suspended" : "running",
    personalScore: __host.mode === "human" ? __humanScore : 0,
  };
};

// Wrap sim.persist so Demo NEVER writes player save!
function __guardDemoPersist() {
  if (!sim || sim.__demoGuarded) return;
  sim.__demoGuarded = true;
  const origPersist = sim.persist.bind(sim);
  sim.persist = function () {
    if (__host.mode === "ai") return;
    origPersist();
  };
}

// Crisp 1:1 CSS-pixel Portrait Battle HUD (320x568 ~ 480x960 phones, 100% inside safe area!)
function __drawPortraitBattleHUD(g, i, vp) {
  const p = sim.player;
  const vw = vp.vw, vh = vp.vh;
  const sf = vp.safe || { top: 0, bottom: 0, right: 0 };
  const topY = Math.max(10, sf.top + 8);
  const leftPad = __host.inFeed ? 54 : 12; // Clear top-left host X button!
  const rightPad = Math.max(12, sf.right + 10);
  const barW = Math.max(200, vw - leftPad - rightPad);

  g.screenSpace(true);

  // World-space projected enemy HP bars & COMBO popups in crisp CSS pixels!
  for (const e of sim.enemies) {
    if (e.hp < e.maxHp || e.kind === "boss") {
      const sp = g.projectPx(wx(e.x), e.kind === "boss" ? 1.85 : 1.25, wz(e.y));
      if (sp.depth > 0.5) {
        const bw = e.kind === "boss" ? 64 : 34;
        g.rect(sp.x - bw * 0.5, sp.y - 5, bw, 5, "#0b1120cc", 2.5);
        g.rect(sp.x - bw * 0.5, sp.y - 5, bw * clamp(e.hp / e.maxHp, 0, 1), 5, e.kind === "boss" ? "#ffd026" : "#ff4d54", 2.5);
      }
    }
  }
  for (const pop of sim.popups) {
    const sp = g.projectPx(wx(pop.x), 1.45 + (1 - pop.life / pop.maxLife) * 1.1, wz(pop.y));
    if (sp.depth > 0.5) {
      g.text(pop.text, sp.x, sp.y, 13, pop.col, "center", 800, "#0b1120", 2.5);
    }
  }

  // Row 1: Compact frosted top combat HUD strip
  const pauseW = 42, rowH = 36;
  const infoW = barW - pauseW - 8;
  g.gradient(leftPad, topY, infoW, rowH, "#0d162be8", "#0a1122e0", 90, 10);
  g.strokeRect(leftPad, topY, infoW, rowH, "#00c6ff66", 10, 1.3);

  // HP Bar (left half of pill)
  const hpW = Math.max(66, Math.floor(infoW * 0.42));
  const hpR = p.hp / Math.max(1, p.maxHp);
  g.rect(leftPad + 10, topY + 11, hpW, 12, "#090f1d", 6);
  g.rect(leftPad + 10, topY + 11, Math.max(2, hpW * clamp(hpR, 0, 1)), 12, hpR <= 0.3 ? "#ff4d54" : hpR <= 0.6 ? "#ffd026" : "#40e088", 6);
  g.text(`${Math.ceil(p.hp)}`, leftPad + 10 + hpW * 0.5, topY + 17.5, 10.5, "#0b1224", "center", 800);

  // Kills + Timer (right half of pill)
  const sec = Math.ceil(sim.remaining);
  const tStr = `${String(Math.floor(sec / 60)).padStart(2, "0")}:${String(sec % 60).padStart(2, "0")}`;
  const kStr = sim.endless ? `W${sim.endless.wave}` : `${sim.kills}/${sim.goal || 10}`;
  g.text(`击破 ${kStr}`, leftPad + hpW + 18, topY + 18, 12, "#ffffff", "left", 800);
  g.text(tStr, leftPad + infoW - 10, topY + 18, 12, sec <= 10 ? "#ff686e" : "#ffd026", "right", 800);

  __addScreenBtn(g, leftPad + infoW + 8, topY, pauseW, rowH, sim.mode === "paused" ? "▶" : "❚❚", { style: sim.mode === "paused" ? "primary" : "dark", size: 13, r: 10 }, () => {
    sim.mode = sim.mode === "paused" ? "battle" : "paused";
    g.sfx("click", 0.7);
  });

  // Combo badge below top bar if active
  if (sim.combo >= 2) {
    const cw = 112;
    g.rect(vw * 0.5 - cw * 0.5, topY + rowH + 8, cw, 26, sim.combo >= 5 ? "#ff4d54ee" : "#ffd026ee", 8);
    g.text(`COMBO ×${sim.combo}`, vw * 0.5, topY + rowH + 21.5, 13, sim.combo >= 5 ? "#ffffff" : "#0e1526", "center", 800);
  }

  // Bottom Safe Action Dock (Joystick hint left + Big tactile OD Ultimate right!)
  const botY = vh - Math.max(18, sf.bottom + 14) - 54;
  const odReady = sim.odEnergy >= 100;
  const def = TANK_BY_ID[sim.tank] || TANKS[0];
  const odW = Math.min(138, Math.floor(vw * 0.36));
  const odX = vw - rightPad - odW;
  __addScreenBtn(g, odX, botY, odW, 50, odReady ? `★ ${def.ultShort}` : `大招 ${Math.floor(sim.odEnergy)}%`, {
    style: odReady ? "primary" : "dark", size: 13.5, r: 12,
  }, () => sim.triggerOD());

  // Subtle drag hint pill on bottom-left (only when no touch is active)
  if (!i.touchesPx || i.touchesPx.length === 0) {
    const hW = Math.min(156, odX - 24);
    if (hW >= 100) {
      g.rect(14, botY + 10, hW, 30, "#0b1224aa", 15);
      g.strokeRect(14, botY + 10, hW, 30, "#ffffff38", 15, 1);
      g.text("拖动移动 · 自动瞄射", 14 + hW * 0.5, botY + 25.5, 11.5, "#d8e6ff", "center", 700);
    }
  } else {
    const t = i.touchesPx[0];
    g.ring(t.sx, t.sy, 42, "#ffffff66", 2.2);
    g.circle(t.x, t.y, 17, "#ffd026cc");
  }

  // Portrait Pause Modal
  if (sim.mode === "paused") {
    g.rect(0, 0, vw, vh, "#080d1bcc", 0);
    const cw = Math.min(vw - 36, 320), ch = 228;
    const cx = (vw - cw) * 0.5, cy = (vh - ch) * 0.5;
    g.gradient(cx, cy, cw, ch, "#131c33f5", "#0b1121f2", 90, 16);
    g.strokeRect(cx, cy, cw, ch, "#ffd02688", 16, 1.8);
    g.text("行动暂停", vw * 0.5, cy + 40, 22, "#ffffff", "center", 800);
    g.text("3D 微缩战场已暂停", vw * 0.5, cy + 72, 13, "#a8bddf", "center", 600);
    __addScreenBtn(g, cx + 20, cy + 104, cw - 40, 48, "继续行动", { style: "primary", size: 15, r: 10 }, () => { sim.mode = "battle"; });
    __addScreenBtn(g, cx + 20, cy + 164, cw - 40, 44, "重新开局", { style: "dark", size: 14, r: 10 }, () => { sim.resetBattle(true); });
  }

  // Portrait Victory / Defeat Result Card
  if (sim.mode === "won" || sim.mode === "lost") {
    g.rect(0, 0, vw, vh, "#080d1bd4", 0);
    const canRevive = sim.mode === "lost" && !sim.revived;
    const cw = Math.min(vw - 32, 336), ch = canRevive ? 320 : 262;
    const cx = (vw - cw) * 0.5, cy = (vh - ch) * 0.5;
    g.gradient(cx, cy, cw, ch, "#131c33f6", "#0b1121f5", 90, 16);
    g.strokeRect(cx, cy, cw, ch, sim.mode === "won" ? "#ffd026aa" : "#ff4d54aa", 16, 2);
    g.text(sim.mode === "won" ? "行动胜利！" : "战车失能", vw * 0.5, cy + 36, 22, sim.mode === "won" ? "#ffd026" : "#ff686e", "center", 800);

    const tileW = (cw - 48) / 3;
    const tiles = [["击破", `${sim.kills}`], ["战令", `+${sim.seasonGain}`], ["零件", `+${sim.reward + sim.firstClearReward + sim.dailyFirstReward}`]];
    for (let k = 0; k < 3; k++) {
      const tx = cx + 16 + k * (tileW + 8);
      g.rect(tx, cy + 62, tileW, 56, "#0d162be8", 8);
      g.strokeRect(tx, cy + 62, tileW, 56, "#2c416b", 8, 1.2);
      g.text(tiles[k][0], tx + tileW * 0.5, cy + 80, 11.5, "#8da4cf", "center", 600);
      g.text(tiles[k][1], tx + tileW * 0.5, cy + 102, 17, k === 2 ? "#ffd026" : "#ffffff", "center", 800);
    }

    __addScreenBtn(g, cx + 16, cy + 136, cw - 32, 48, sim.mode === "won" ? "下一关 →" : "再次出击", { style: "primary", size: 15.5, r: 10 }, () => {
      if (sim.daily) sim.daily = dailySpecToday();
      sim.resetBattle(true);
    });
    if (canRevive) {
      __addScreenBtn(g, cx + 16, cy + 196, cw - 32, 46, "⚡ 纳米修复 · 原地满血续命", { style: "danger", size: 14, r: 10 }, () => sim.reviveRun());
      __addScreenBtn(g, cx + 16, cy + 254, cw - 32, 42, "切换战车 / 战区大厅", { style: "dark", size: 13.5, r: 10 }, () => { sim.screen = "lobby"; sim.resetBattle(false); });
    } else {
      __addScreenBtn(g, cx + 16, cy + 196, cw - 32, 44, "战车整备大厅", { style: "dark", size: 14, r: 10 }, () => { sim.screen = "lobby"; sim.resetBattle(false); });
    }
  }

  g.screenSpace(false);
}

function frame(dt, i, g) {
  if (!sim) {
    sim = createSim(g);
    __guardDemoPersist();
    if (__host.inFeed && __host.mode === "ai") {
      __startDemoRound();
    } else if (!__host.inFeed) {
      __host.triggerPacks();
    }
  }
  __guardDemoPersist();

  // Report ready on very first rendered frame (fast startup!)
  if (!__host.readySent) {
    __host.notifyReady(__host.getState());
  }

  const vp = g.viewport ? g.viewport() : { vw: W, vh: H, portrait: false, safe: { top: 0, bottom: 0, right: 0 } };
  __screenClickZones = [];

  // Host pause (run: false): render frozen 3D frame without advancing simulation
  if (!__host.run) {
    const camMode = sim.screen === "battle" ? "battle" : sim.screen === "store" ? "store" : "lobby";
    drawDioramaWorld(g, sim, clock, camMode);
    if (sim.screen === "battle") {
      if (vp.portrait) __drawPortraitBattleHUD(g, i, vp);
      else drawBattleHUD(g, i);
    } else {
      drawTopBar(g, i);
      if (sim.screen === "lobby") drawLobbyUI(g, i);
      else drawSubScreen(g, i);
    }
    return;
  }

  // Live 3D Auto-Playing AI Demo in feed!
  if (__host.inFeed && __host.mode === "ai") {
    if (!__demoStarted || sim.screen !== "battle") {
      __startDemoRound();
    }
    __demoTimer += dt;
    // Natural round loop (~18s or clear/defeat) -> clean restart with fresh wave
    if (sim.mode === "won" || sim.mode === "lost" || __demoTimer > 18.0) {
      __demoRound += 1;
      __startDemoRound();
    }

    // Autonomous AI tank steering, shell dodging & red barrel / enemy targeting
    const p = sim.player;
    let vx = Math.cos(__demoTimer * 1.05) * 0.78;
    let vz = Math.sin(__demoTimer * 1.35) * 0.68;
    if (p.x < 220) vx = 0.92;
    if (p.x > 680) vx = -0.92;
    if (p.y < 145) vz = 0.85;
    if (p.y > 370) vz = -0.85;
    for (const b of sim.bullets) {
      if (!b.enemy) continue;
      const d = Math.hypot(p.x - b.x, p.y - b.y);
      if (d < 115) {
        vx += ((p.y - b.y) / (d || 1)) * 1.45;
        vz -= ((p.x - b.x) / (d || 1)) * 1.45;
      }
    }
    let aimTarget = null, bestD = 1e9;
    for (const e of sim.enemies) {
      const d = Math.hypot(e.x - p.x, e.y - p.y);
      if (d < bestD) { bestD = d; aimTarget = e; }
    }
    for (const o of sim.obstacles) {
      if (o.kind !== "barrel") continue;
      for (const e of sim.enemies) {
        if (Math.hypot(o.x - e.x, o.y - e.y) < 140) { aimTarget = o; break; }
      }
    }
    if (sim.odEnergy >= 100) sim.triggerOD();

    const mag = Math.hypot(vx, vz) || 1;
    const dx = vx / mag, dy = vz / mag;
    const aimWorld = aimTarget ? { x: aimTarget.x, y: aimTarget.y } : null;

    // Step real 3D battle simulation!
    clock += dt;
    clickZones = [];
    sim.stepBattle(dt, dx, dy, aimWorld, !!aimTarget);
    drawDioramaWorld(g, sim, clock, "battle");

    // Crisp 1:1 screen-space Demo touch indicator (white thumb dot + ring inside safe area, ZERO menus!)
    g.screenSpace(true);
    const sf = vp.safe || { top: 0, bottom: 0, right: 0 };
    const jcx = Math.min(vp.vw * 0.28, 92);
    const jcy = vp.vh - Math.max(36, sf.bottom + 36) - 48;
    const tx = jcx + dx * 32;
    const ty = jcy + dy * 32;
    __demoDot.x = lerp(__demoDot.x, tx, Math.min(1, dt * 10));
    __demoDot.y = lerp(__demoDot.y, ty, Math.min(1, dt * 10));
    g.ring(jcx, jcy, 40, "#ffffff66", 2.2);
    g.circle(__demoDot.x, __demoDot.y, 14, "#ffffffe6");
    g.ring(__demoDot.x, __demoDot.y, 20, "#ffffff88", 1.8);
    if (aimTarget && g.projectPx) {
      const ap = g.projectPx(wx(aimTarget.x), 0.7, wz(aimTarget.y));
      if (ap.depth > 0.5 && ap.x > 16 && ap.x < vp.vw - 16 && ap.y > 16 && ap.y < vp.vh - 16) {
        g.ring(ap.x, ap.y, 16 + Math.sin(clock * 14) * 3, "#ffd026cc", 2);
      }
    }
    g.screenSpace(false);
    return;
  }

  // Human play mode!
  if (vp.portrait && sim.screen === "battle") {
    clock += dt;
    clickZones = [];
    if (sim.noticeTimer > 0) {
      sim.noticeTimer -= dt;
      if (sim.noticeTimer <= 0) sim.notice = "";
    }
    if (i.hit.escape || i.hit.p) {
      if (sim.mode === "battle" || sim.mode === "paused") sim.mode = sim.mode === "paused" ? "battle" : "paused";
    }
    if (i.hit.r && (sim.mode === "won" || sim.mode === "lost")) sim.resetBattle(true);
    if (sim.mode === "battle") {
      if (i.hit.e || i.hit.q) sim.triggerOD();
      let dx = (i.down.d || i.down.right ? 1 : 0) - (i.down.a || i.down.left ? 1 : 0);
      let dy = (i.down.s || i.down.down ? 1 : 0) - (i.down.w || i.down.up ? 1 : 0);
      let fire = !!(i.down.space || i.down.mouse || i.fire);
      let aimWorld = null;
      if (i.touchesPx && i.touchesPx.length > 0) {
        const t = i.touchesPx[0];
        if (t.sy > (vp.safe.top || 0) + 52) {
          dx = clamp((t.x - t.sx) / 36, -1, 1);
          dy = clamp((t.y - t.sy) / 36, -1, 1);
          fire = true;
        }
      } else if (i.down.mouse && g.unprojectYPx && i.py > (vp.safe.top || 0) + 52) {
        const wp = g.unprojectYPx(i.px, i.py, 0.65);
        aimWorld = { x: wp.x / SCALE3D + ARENA_W * 0.5, y: wp.z / SCALE3D + ARENA_H * 0.5 };
      }
      sim.stepBattle(dt, dx, dy, aimWorld, fire);
    }
    drawDioramaWorld(g, sim, clock, "battle");
    __drawPortraitBattleHUD(g, i, vp);
    if (i.click) {
      for (let k = __screenClickZones.length - 1; k >= 0; k--) {
        const z = __screenClickZones[k];
        if (i.px >= z.x && i.px <= z.x + z.w && i.py >= z.y && i.py <= z.y + z.h) {
          z.fn();
          break;
        }
      }
    }
  } else {
    __origFrame(dt, i, g);
  }

  // Emit TapTap Play activity & round settlement events
  __activityCooldown = Math.max(0, __activityCooldown - dt);
  if (sim.screen === "battle" && sim.mode === "battle" && __activityCooldown <= 0) {
    const moved = !!(i.down.w || i.down.a || i.down.s || i.down.d || i.down.up || i.down.down || i.down.left || i.down.right || (i.touch && i.touch.length > 0) || (i.touchesPx && i.touchesPx.length > 0));
    if (moved || i.fire) {
      __host.notifyActivity(i.fire ? "shot" : "move", (sim.campaignIndex - 1) * 6 + sim.missionIndex);
      __activityCooldown = 0.8;
    }
  }
  if (sim.screen === "battle" && (sim.mode === "won" || sim.mode === "lost")) {
    if (__lastModeSettled !== sim.mode) {
      __lastModeSettled = sim.mode;
      const sc = sim.kills * 100 + Math.floor(sim.maxCombo * 25);
      __host.notifyRound(sc, sim.mode === "won" ? "win" : "loss");
    }
  } else {
    __lastModeSettled = null;
  }
}
"""


def main() -> None:
    if not BUILD_WEB or not BUILD_WEB.is_dir():
        raise SystemExit("Run op-nova package web first so Builds/web-*/Web exists!")

    # Preserve existing .taptap-play.json binding (or restore known u-tea35zprkx binding)
    proj_file = DST / ".taptap-play.json"
    saved_project = None
    if proj_file.exists():
        saved_project = proj_file.read_text(encoding="utf-8")

    if DST.exists():
        shutil.rmtree(DST)
    DST.mkdir(parents=True, exist_ok=True)
    if saved_project is not None:
        proj_file.write_text(saved_project, encoding="utf-8")
    else:
        proj_file.write_text(json.dumps(DEFAULT_PROJECT_BINDING, indent=2) + "\n", encoding="utf-8")

    (DST / "models").mkdir()
    (DST / "textures").mkdir()
    (DST / "packs" / "models").mkdir(parents=True)
    (DST / "packs" / "textures").mkdir(parents=True)
    (DST / "packs" / "audio").mkdir(parents=True)
    (DST / "locales").mkdir()

    # Copy core web runtime files
    for fname in ["index.html", "screen.css", "webgl_player.js", "game.js"]:
        shutil.copy2(BUILD_WEB / fname, DST / fname)

    # Split models & textures into Core (first screen <= 0.9 MiB) vs Packs (post-ready lazy!)
    core_models = {}
    pack_models = {}
    for p in sorted((BUILD_WEB / "models").glob("*.glb")):
        if p.name in CORE_GLBS:
            shutil.copy2(p, DST / "models" / p.name)
            core_models[p.stem] = f"./models/{p.name}"
        else:
            shutil.copy2(p, DST / "packs" / "models" / p.name)
            pack_models[p.stem] = f"./packs/models/{p.name}"

    core_images = {}
    pack_images = {}
    for p in sorted((BUILD_WEB / "textures").glob("*.jpg")):
        if p.name in CORE_TEXTURES:
            shutil.copy2(p, DST / "textures" / p.name)
            core_images[p.stem] = f"./textures/{p.name}"
        else:
            shutil.copy2(p, DST / "packs" / "textures" / p.name)
            pack_images[p.stem] = f"./packs/textures/{p.name}"

    pack_audio = {}
    for p in sorted((BUILD_WEB / "audio").glob("*.ogg")):
        shutil.copy2(p, DST / "packs" / "audio" / p.name)
        pack_audio[p.stem] = f"./packs/audio/{p.name}"

    # Write split project_assets.js (core loaded up front; packs/ loaded ONLY on demand after takeover!)
    (DST / "project_assets.js").write_text(
        "window.OP_SCRIPT_ASSETS = "
        + json.dumps({"images": core_images, "audio": {}, "models": core_models}, ensure_ascii=False)
        + ";\nwindow.OP_SCRIPT_PACKS = "
        + json.dumps({"images": pack_images, "audio": pack_audio, "models": pack_models}, ensure_ascii=False)
        + ";\n",
        encoding="utf-8",
    )

    # Write taptap_host.js
    (DST / "taptap_host.js").write_text(TAPTAP_HOST_JS, encoding="utf-8")

    # Inject taptap_host.js into index.html
    html = (DST / "index.html").read_text(encoding="utf-8")
    html = html.replace(
        '<script src="./project_assets.js"></script>',
        '<script src="./taptap_host.js"></script>\n<script src="./project_assets.js"></script>',
    )
    (DST / "index.html").write_text(html, encoding="utf-8")

    # Upgrade screen.css: full 100% viewport fill (zero black letterbox bars!)
    css = (DST / "screen.css").read_text(encoding="utf-8")
    css = css.replace(
        "box-shadow: 0 22px 72px rgba(0, 0, 0, 0.55);",
        "box-shadow: none;",
    )
    (DST / "screen.css").write_text(css, encoding="utf-8")

    # Upgrade webgl_player.js for TapTap Play sandbox:
    # 1. Remove raw browser storage references -> delegate cleanly to __TAPTAP_HOST__
    # 2. Full-viewport 100% WebGL2 canvas (dynamic aspect ratio, zero letterboxing!) + Safe-area HUD + 1:1 CSS screenSpace
    # 3. Lazy load OP_SCRIPT_PACKS (extra GLBs, maps, BGM) ONLY after human takeover
    # 4. Sync Web Audio / BGM mute with __TAPTAP_HOST__.muted & run
    wp = (DST / "webgl_player.js").read_text(encoding="utf-8")

    old_storage = """  // Safe localStorage + Clipboard helpers
  const memStore = Object.create(null);
  function safeSave(key, val) {
    const k = "opnova_v1_" + key;
    const s = typeof val === "string" ? val : JSON.stringify(val);
    memStore[k] = s;
    try { window.localStorage.setItem(k, s); return true; } catch (_) { return false; }
  }
  function safeLoad(key) {
    const k = "opnova_v1_" + key;
    try {
      const v = window.localStorage.getItem(k);
      if (v != null) return v;
    } catch (_) {}
    return memStore[k] != null ? memStore[k] : null;
  }"""
    new_storage = """  // Sandbox-safe persistence via TapTap Play host bridge (window.name feedStore + store message)
  const memStore = Object.create(null);
  function safeSave(key, val) {
    const k = "opnova_v1_" + key;
    const s = typeof val === "string" ? val : JSON.stringify(val);
    memStore[k] = s;
    if (window.__TAPTAP_HOST__) return window.__TAPTAP_HOST__.save(k, s);
    return true;
  }
  function safeLoad(key) {
    const k = "opnova_v1_" + key;
    if (window.__TAPTAP_HOST__) {
      const v = window.__TAPTAP_HOST__.load(k);
      if (v != null) return v;
    }
    return memStore[k] != null ? memStore[k] : null;
  }"""
    assert old_storage in wp, "Storage block mismatch in webgl_player.js"
    wp = wp.replace(old_storage, new_storage)

    old_preload_end = """      // Pre-warm biome ground textures too
      for (const key of Object.keys(assets.images || {})) {
        if (key.startsWith("map_")) getGlTex(key);
      }
    }
    preloadModels();"""
    new_preload_end = """      // Pre-warm core biome ground texture
      for (const key of Object.keys(assets.images || {})) {
        if (key.startsWith("map_")) getGlTex(key);
      }
    }
    preloadModels();
    function loadDeferredPacks() {
      const packs = window.OP_SCRIPT_PACKS || {};
      if (packs.images) {
        Object.assign(assets.images, packs.images);
        for (const key of Object.keys(packs.images)) getGlTex(key);
      }
      if (packs.audio) Object.assign(assets.audio, packs.audio);
      if (packs.models) {
        Object.assign(assets.models, packs.models);
        for (const [role, url] of Object.entries(packs.models)) {
          if (glbModels[role]) continue;
          glbModels[role] = { ready: false, gpu: null };
          fetch(url)
            .then((r) => r.arrayBuffer())
            .then((ab) => {
              glbModels[role].gpu = parseGLBToGPU(ab);
              glbModels[role].ready = true;
            })
            .catch(() => {});
        }
      }
    }
    if (window.__TAPTAP_HOST__) {
      window.__TAPTAP_HOST__.onLoadPacks = loadDeferredPacks;
    }"""
    assert old_preload_end in wp, "preloadModels block mismatch"
    wp = wp.replace(old_preload_end, new_preload_end)

    old_persp = """      const aspect = width / Math.max(1, height);
      const dx = target[0] - eye[0], dy = target[1] - eye[1], dz = target[2] - eye[2];
      const dl = Math.hypot(dx, dy, dz) || 1;
      const up = Math.abs(dy / dl) > 0.999 ? [0, 0, -1] : [0, 1, 0];
      M4.lookAt(matV, eye[0], eye[1], eye[2], target[0], target[1], target[2], up[0], up[1], up[2]);
      M4.perspective(matP, (fov * Math.PI) / 180, aspect, 0.1, 1200);"""
    new_persp = """      const aspect = width / Math.max(1, height);
      const dx = target[0] - eye[0], dy = target[1] - eye[1], dz = target[2] - eye[2];
      const dl = Math.hypot(dx, dy, dz) || 1;
      const up = Math.abs(dy / dl) > 0.999 ? [0, 0, -1] : [0, 1, 0];
      const effFov = aspect < 1.05 ? Math.min(64, fov * (1.12 / Math.max(0.72, aspect))) : fov;
      M4.lookAt(matV, eye[0], eye[1], eye[2], target[0], target[1], target[2], up[0], up[1], up[2]);
      M4.perspective(matP, (effFov * Math.PI) / 180, aspect, 0.1, 1200);"""
    assert old_persp in wp, "perspective block mismatch"
    wp = wp.replace(old_persp, new_persp)

    # Full-viewport stage sizing (zero letterbox bars!) + safe-area aware hudBox
    old_resize = """    function resize() {
      const vw = Math.min(window.innerWidth || W, stageWrap.clientWidth || window.innerWidth || W);
      const vh = Math.min(window.innerHeight || H, stageWrap.clientHeight || window.innerHeight || H);
      const scale = Math.min(vw / W, vh / H);
      const sw = Math.max(1, Math.floor(W * scale));
      const sh = Math.max(1, Math.floor(H * scale));
      stage.style.width = sw + "px";
      stage.style.height = sh + "px";
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      glCanvas.width = Math.max(1, Math.floor(sw * dpr));
      glCanvas.height = Math.max(1, Math.floor(sh * dpr));
      hudCanvas.width = glCanvas.width;
      hudCanvas.height = glCanvas.height;
    }"""
    new_resize = """    let hudBox = { ox: 0, oy: 0, sx: 1, sy: 1, vw: W, vh: H };
    function resize() {
      const vw = Math.max(1, stageWrap.clientWidth || document.documentElement.clientWidth || window.innerWidth || W);
      const vh = Math.max(1, stageWrap.clientHeight || document.documentElement.clientHeight || window.innerHeight || H);
      stage.style.width = vw + "px";
      stage.style.height = vh + "px";
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      glCanvas.width = Math.max(1, Math.floor(vw * dpr));
      glCanvas.height = Math.max(1, Math.floor(vh * dpr));
      hudCanvas.width = glCanvas.width;
      hudCanvas.height = glCanvas.height;
      const sf = (window.__TAPTAP_HOST__ && window.__TAPTAP_HOST__.safe) || { top: 0, bottom: 0, right: 0 };
      const inFeed = !!(window.__TAPTAP_HOST__ && window.__TAPTAP_HOST__.inFeed);
      const padL = (inFeed && vw >= vh) ? 48 : 8;
      const padT = sf.top || 0;
      const padR = sf.right || 0;
      const padB = sf.bottom || 0;
      const aw = Math.max(160, vw - padL - padR);
      const ah = Math.max(160, vh - padT - padB);
      const sc = Math.min(aw / W, ah / H);
      hudBox = {
        ox: padL + (aw - W * sc) * 0.5,
        oy: padT + (ah - H * sc) * 0.5,
        sx: sc, sy: sc, vw, vh,
      };
    }
    if (window.__TAPTAP_HOST__) {
      window.__TAPTAP_HOST__.onSafeChange = resize;
      window.__TAPTAP_HOST__.onMuteChange = (muted, tryUnlock) => {
        if (tryUnlock && !muted) audio.unlock();
        audio.setVolumes(muted ? 0 : 0.55, muted ? 0 : 0.75);
      };
      window.__TAPTAP_HOST__.onRunChange = (on) => {
        if (!on) audio.setVolumes(0, 0);
        else if (!window.__TAPTAP_HOST__.muted) audio.setVolumes(0.55, 0.75);
      };
    }"""
    assert old_resize in wp, "resize block mismatch"
    wp = wp.replace(old_resize, new_resize)

    # Track CSS pixel pointer/touches alongside logical coords for crisp Portrait HUD!
    old_input_obj = """    const input = {
      down: Object.create(null),
      hit: Object.create(null),
      mx: W * 0.5, my: H * 0.5,
      dx: 0, dy: 0,
      fire: false, click: false,
      touch: [],
      isTouch: false,
    };"""
    new_input_obj = """    const input = {
      down: Object.create(null),
      hit: Object.create(null),
      mx: W * 0.5, my: H * 0.5,
      px: W * 0.5, py: H * 0.5,
      dx: 0, dy: 0,
      fire: false, click: false,
      touch: [],
      touchesPx: [],
      isTouch: false,
    };"""
    assert old_input_obj in wp, "input obj mismatch"
    wp = wp.replace(old_input_obj, new_input_obj)

    old_to_logical = """    function toLogical(clientX, clientY) {
      const rect = hudCanvas.getBoundingClientRect();
      return [
        ((clientX - rect.left) / Math.max(1, rect.width)) * W,
        ((clientY - rect.top) / Math.max(1, rect.height)) * H,
      ];
    }

    hudCanvas.addEventListener("pointerdown", (e) => {
      audio.unlock();
      if (e.pointerType === "touch") input.isTouch = true;
      const [lx, ly] = toLogical(e.clientX, e.clientY);
      input.mx = lx; input.my = ly;
      input.click = true;
      input.down.mouse = true;
      input.fire = true;
      if (e.pointerType === "touch") {
        input.touch.push({ id: e.pointerId, sx: lx, sy: ly, x: lx, y: ly });
      }
    });
    hudCanvas.addEventListener("contextmenu", (e) => e.preventDefault());
    window.addEventListener("pointermove", (e) => {
      const [lx, ly] = toLogical(e.clientX, e.clientY);
      input.dx += lx - input.mx;
      input.dy += ly - input.my;
      input.mx = lx; input.my = ly;
      for (let i = 0; i < input.touch.length; i++) {
        if (input.touch[i].id === e.pointerId) {
          input.touch[i].x = lx; input.touch[i].y = ly;
        }
      }
    });
    window.addEventListener("pointerup", (e) => {
      for (let i = input.touch.length - 1; i >= 0; i--) {
        if (input.touch[i].id === e.pointerId) input.touch.splice(i, 1);
      }
      if (input.touch.length === 0) {
        delete input.down.mouse;
        if (!input.down.space) input.fire = false;
      }
    });
    window.addEventListener("pointercancel", () => {
      input.touch = [];
      delete input.down.mouse;
      if (!input.down.space) input.fire = false;
    });"""
    new_to_logical = """    function toCoords(clientX, clientY) {
      const rect = hudCanvas.getBoundingClientRect();
      const px = clientX - rect.left;
      const py = clientY - rect.top;
      return [
        (px - hudBox.ox) / Math.max(0.01, hudBox.sx),
        (py - hudBox.oy) / Math.max(0.01, hudBox.sy),
        px, py,
      ];
    }

    hudCanvas.addEventListener("pointerdown", (e) => {
      audio.unlock();
      if (e.pointerType === "touch") input.isTouch = true;
      const [lx, ly, px, py] = toCoords(e.clientX, e.clientY);
      input.mx = lx; input.my = ly;
      input.px = px; input.py = py;
      input.click = true;
      input.down.mouse = true;
      input.fire = true;
      if (e.pointerType === "touch") {
        input.touch.push({ id: e.pointerId, sx: lx, sy: ly, x: lx, y: ly });
        input.touchesPx.push({ id: e.pointerId, sx: px, sy: py, x: px, y: py });
      }
    });
    hudCanvas.addEventListener("contextmenu", (e) => e.preventDefault());
    window.addEventListener("pointermove", (e) => {
      const [lx, ly, px, py] = toCoords(e.clientX, e.clientY);
      input.dx += lx - input.mx;
      input.dy += ly - input.my;
      input.mx = lx; input.my = ly;
      input.px = px; input.py = py;
      for (let i = 0; i < input.touch.length; i++) {
        if (input.touch[i].id === e.pointerId) {
          input.touch[i].x = lx; input.touch[i].y = ly;
        }
      }
      for (let i = 0; i < input.touchesPx.length; i++) {
        if (input.touchesPx[i].id === e.pointerId) {
          input.touchesPx[i].x = px; input.touchesPx[i].y = py;
        }
      }
    });
    window.addEventListener("pointerup", (e) => {
      for (let i = input.touch.length - 1; i >= 0; i--) {
        if (input.touch[i].id === e.pointerId) input.touch.splice(i, 1);
      }
      for (let i = input.touchesPx.length - 1; i >= 0; i--) {
        if (input.touchesPx[i].id === e.pointerId) input.touchesPx.splice(i, 1);
      }
      if (input.touch.length === 0) {
        delete input.down.mouse;
        if (!input.down.space) input.fire = false;
      }
    });
    window.addEventListener("pointercancel", () => {
      input.touch = [];
      input.touchesPx = [];
      delete input.down.mouse;
      if (!input.down.space) input.fire = false;
    });"""
    assert old_to_logical in wp, "toLogical block mismatch"
    wp = wp.replace(old_to_logical, new_to_logical)

    # Exact match for createRenderer2D render() + screenSpace command support!
    old_r2d_transform = """    function render(commands, logW, logH, dpr) {
      const cw = canvas.width, ch = canvas.height;
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.clearRect(0, 0, cw, ch);
      const sx = cw / logW, sy = ch / logH;
      ctx.setTransform(sx, 0, 0, sy, 0, 0);

      for (let i = 0; i < commands.length; i++) {
        const c = commands[i];
        const k = c[0];"""
    new_r2d_transform = """    function render(commands, logW, logH, dpr, box) {
      const cw = canvas.width, ch = canvas.height;
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.clearRect(0, 0, cw, ch);
      const applyHudXform = () => {
        if (box) {
          const kx = cw / Math.max(1, box.vw), ky = ch / Math.max(1, box.vh);
          ctx.setTransform(box.sx * kx, 0, 0, box.sy * ky, box.ox * kx, box.oy * ky);
        } else {
          ctx.setTransform(cw / logW, 0, 0, ch / logH, 0, 0);
        }
      };
      applyHudXform();

      for (let i = 0; i < commands.length; i++) {
        const c = commands[i];
        const k = c[0];
        if (k === "screenSpace") {
          if (c[1] && box) {
            ctx.setTransform(cw / Math.max(1, box.vw), 0, 0, ch / Math.max(1, box.vh), 0, 0);
          } else {
            applyHudXform();
          }
          continue;
        }"""
    assert old_r2d_transform in wp, "r2d.render transform mismatch"
    wp = wp.replace(old_r2d_transform, new_r2d_transform)

    # Upgrade camera / project / unprojectY to match exact WebGL2 effFov + full-viewport + screenSpace helpers!
    old_cam_proj = """    function camera(x, y, z, tx, ty, tz, fov = 50) {
      output.push(["camera", x, y, z, tx, ty, tz, fov]);
      const unit = (a, b, c) => { const d = Math.hypot(a, b, c) || 1; return [a/d, b/d, c/d]; };
      const cross = (a, b) => unit(a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]);
      const f = unit(tx - x, ty - y, tz - z);
      const r = cross(f, Math.abs(f[1]) > 0.999 ? [0, 0, -1] : [0, 1, 0]);
      cam = {
        x, y, z, f, r, u: cross(r, f),
        lens: (H * 0.5) / Math.tan((Math.max(18, Math.min(110, fov)) * Math.PI) / 360),
      };
    }
    function project(x, y, z) {
      if (!cam) return { x: W * 0.5, y: H * 0.5, depth: 1, scale: 1 };
      const dot = (v) => (x - cam.x) * v[0] + (y - cam.y) * v[1] + (z - cam.z) * v[2];
      const depth = dot(cam.f);
      const scale = cam.lens / Math.max(0.05, depth);
      return { x: W * 0.5 + dot(cam.r) * scale, y: H * 0.5 - dot(cam.u) * scale, depth, scale };
    }
    function unprojectY(sx, sy, planeY = 0) {
      if (!cam) return { x: 0, z: 0 };
      const rx = (sx - W * 0.5) / cam.lens;
      const ry = (H * 0.5 - sy) / cam.lens;
      const dx = cam.f[0] + cam.r[0] * rx + cam.u[0] * ry;
      const dy = cam.f[1] + cam.r[1] * rx + cam.u[1] * ry;
      const dz = cam.f[2] + cam.r[2] * rx + cam.u[2] * ry;
      if (Math.abs(dy) < 1e-5) return { x: 0, z: 0 };
      const t = (planeY - cam.y) / dy;
      return { x: cam.x + dx * t, z: cam.z + dz * t };
    }"""
    new_cam_proj = """    function camera(x, y, z, tx, ty, tz, fov = 50) {
      output.push(["camera", x, y, z, tx, ty, tz, fov]);
      const unit = (a, b, c) => { const d = Math.hypot(a, b, c) || 1; return [a/d, b/d, c/d]; };
      const cross = (a, b) => unit(a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]);
      const f = unit(tx - x, ty - y, tz - z);
      const r = cross(f, Math.abs(f[1]) > 0.999 ? [0, 0, -1] : [0, 1, 0]);
      const aspect = hudBox.vw / Math.max(1, hudBox.vh);
      const effFov = aspect < 1.05 ? Math.min(64, fov * (1.12 / Math.max(0.72, aspect))) : fov;
      cam = {
        x, y, z, f, r, u: cross(r, f),
        lensPx: (hudBox.vh * 0.5) / Math.tan((Math.max(18, Math.min(110, effFov)) * Math.PI) / 360),
      };
    }
    function projectPx(x, y, z) {
      if (!cam) return { x: hudBox.vw * 0.5, y: hudBox.vh * 0.5, depth: 1, scale: 1 };
      const dot = (v) => (x - cam.x) * v[0] + (y - cam.y) * v[1] + (z - cam.z) * v[2];
      const depth = dot(cam.f);
      const scale = cam.lensPx / Math.max(0.05, depth);
      return { x: hudBox.vw * 0.5 + dot(cam.r) * scale, y: hudBox.vh * 0.5 - dot(cam.u) * scale, depth, scale };
    }
    function project(x, y, z) {
      const p = projectPx(x, y, z);
      return {
        x: (p.x - hudBox.ox) / Math.max(0.01, hudBox.sx),
        y: (p.y - hudBox.oy) / Math.max(0.01, hudBox.sy),
        depth: p.depth,
        scale: p.scale / Math.max(0.01, hudBox.sx),
      };
    }
    function unprojectYPx(px, py, planeY = 0) {
      if (!cam) return { x: 0, z: 0 };
      const rx = (px - hudBox.vw * 0.5) / cam.lensPx;
      const ry = (hudBox.vh * 0.5 - py) / cam.lensPx;
      const dx = cam.f[0] + cam.r[0] * rx + cam.u[0] * ry;
      const dy = cam.f[1] + cam.r[1] * rx + cam.u[1] * ry;
      const dz = cam.f[2] + cam.r[2] * rx + cam.u[2] * ry;
      if (Math.abs(dy) < 1e-5) return { x: 0, z: 0 };
      const t = (planeY - cam.y) / dy;
      return { x: cam.x + dx * t, z: cam.z + dz * t };
    }
    function unprojectY(sx, sy, planeY = 0) {
      return unprojectYPx(hudBox.ox + sx * hudBox.sx, hudBox.oy + sy * hudBox.sy, planeY);
    }"""
    assert old_cam_proj in wp, "camera/project block mismatch"
    wp = wp.replace(old_cam_proj, new_cam_proj)

    # Expose screenSpace, projectPx, unprojectYPx, viewport on gfx
    old_gfx_cam = "      camera, project, unprojectY,"
    new_gfx_cam = """      camera, project, projectPx, unprojectY, unprojectYPx,
      screenSpace: (on) => output.push(["screenSpace", !!on]),
      viewport: () => ({
        vw: hudBox.vw, vh: hudBox.vh, portrait: hudBox.vw < hudBox.vh,
        safe: (window.__TAPTAP_HOST__ && window.__TAPTAP_HOST__.safe) || { top: 0, bottom: 0, right: 0 },
        hudBox,
      }),"""
    assert old_gfx_cam in wp, "gfx camera exports mismatch"
    wp = wp.replace(old_gfx_cam, new_gfx_cam)

    wp = wp.replace(
        "gl.bindTexture(gl.TEXTURE_2D, entry.tex);",
        "gl.activeTexture(gl.TEXTURE0);\n        gl.bindTexture(gl.TEXTURE_2D, entry.tex);",
    )
    wp = wp.replace(
        "r2d.render(output, W, H, window.devicePixelRatio || 1);",
        "r2d.render(output, W, H, window.devicePixelRatio || 1, hudBox);",
    )
    # Respect host muted state in playSfx/playBgm
    wp = wp.replace(
        "if (sfxVol <= 0.001) return;",
        "if (sfxVol <= 0.001 || (window.__TAPTAP_HOST__ && window.__TAPTAP_HOST__.muted)) return;",
    )
    wp = wp.replace(
        "if (!bgmEl) {",
        "if (window.__TAPTAP_HOST__ && window.__TAPTAP_HOST__.mode === 'ai') return;\n      if (!bgmEl) {",
    )
    (DST / "webgl_player.js").write_text(wp, encoding="utf-8")

    # Upgrade game.js:
    # 1. Portrait action-follow 3D camera so tanks & barrels fill vertical phone screens richly!
    # 2. TapTap-native copy (no Bilibili strings in TapTap Play build)
    # 3. Inject Live 3D AI Demo + Portrait HUD + Takeover wrapper
    gjs = (DST / "game.js").read_text(encoding="utf-8")
    old_battle_cam = """    const px = sim.player ? wx(sim.player.x) : 0;
    const pz = sim.player ? wz(sim.player.y) : 0;
    const fx = px * 0.20, fz = pz * 0.22;
    g.camera(fx + shX, 20.8, fz + 15.8 + shZ, fx, 0, fz + 0.5, 44);"""
    new_battle_cam = """    const px = sim.player ? wx(sim.player.x) : 0;
    const pz = sim.player ? wz(sim.player.y) : 0;
    const isPort = g.viewport && g.viewport().portrait;
    if (isPort) {
      const fx = clamp(px * 0.72, -9.2, 9.2), fz = clamp(pz * 0.45, -3.2, 3.2);
      g.camera(fx + shX, 11.6, fz + 7.8 + shZ, fx, 0, fz + 0.15, 46);
    } else {
      const fx = px * 0.20, fz = pz * 0.22;
      g.camera(fx + shX, 20.8, fz + 15.8 + shZ, fx, 0, fz + 0.5, 44);
    }"""
    assert old_battle_cam in gjs, "battle camera block mismatch in game.js"
    gjs = gjs.replace(old_battle_cam, new_battle_cam)

    # Clean platform-specific text for TapTap Play
    gjs = (
        gjs.replace("发 B站评论区 / 群聊", "发社区 / 好友群")
        .replace("发 B站评论区约战", "发社区评论区约战")
        .replace("复制 B站战书", "复制战书码")
        .replace("快发到 B站评论区让观众接招！", "快发给好友或社区让玩家接招！")
        .replace("B站 Toy 零广告爽玩特供：", "紧急救援支援：")
    )

    # On TapTap Play desktop, hudBox already applies host safe.top, so keep TOP_SAFE compact (12px) inside hudBox!
    gjs = gjs.replace("const TOP_SAFE = 68;", "const TOP_SAFE = 12;", 1)

    assert "function frame(dt, i, g) {" in gjs, "function frame not found in game.js"
    gjs = gjs.replace("function frame(dt, i, g) {", "function __origFrame(dt, i, g) {", 1)
    assert "return frame;" in gjs, "return frame; not found in game.js"
    gjs = gjs.replace("return frame;", AI_DEMO_WRAPPER + "\nreturn frame;", 1)
    (DST / "game.js").write_text(gjs, encoding="utf-8")

    # Build crisp compact 600x800 3:4 cover.jpg (< 90 KB so initial transfer stays <= 0.90 MiB!)
    src_shot = Path("/Users/shaola/.gemini/antigravity/brain/30b7d1ac-1ce7-4840-9565-3ed38b4a4cbe/starfall3d_v31_06_pine.png")
    tmp_c = DST / "_tmp_cov.png"
    cov = DST / "cover.jpg"
    subprocess.run(["sips", "--cropOffset", "116", "520", "-c", "520", "390", str(src_shot), "--out", str(tmp_c)], check=True, stdout=subprocess.DEVNULL)
    subprocess.run(["sips", "-z", "800", "600", "-s", "format", "jpeg", "-s", "formatOptions", "80", str(tmp_c), "--out", str(cov)], check=True, stdout=subprocess.DEVNULL)
    tmp_c.unlink(missing_ok=True)

    # Write recommendation-grade game.json (ai: true, takeover: "fresh", staged: true, modelCredits!)
    game_json = {
        "title": "铁履逐星 3D",
        "desc": "手绘厚涂×精雕3D微缩坦克射击！5款战车36关、无尽星潮与每日特勤",
        "hint": "拖动摇杆或WASD移动，点击开火，E键大招",
        "category": "shooter",
        "tags": ["坦克", "3D射击", "肉鸽", "微缩战棋"],
        "howto": [
            "WASD或触屏拖动移动战车，点击或空格发射主炮",
            "引爆红油桶连锁清场，能量满按E释放战术大招",
            "征战36关四大模式，挑战无尽星潮与每日特勤",
        ],
        "inputs": ["tap", "drag", "keyboard", "mouse"],
        "platforms": ["mobile", "desktop"],
        "orientation": "any",
        "cover": "cover.jpg",
        "poster": "#0b1224",
        "mark": "🛡",
        "ai": True,
        "takeover": "fresh",
        "staged": True,
        "devModel": "Gemini 2.5 Pro",
        "modelCredits": [
            {
                "model": "Gemini 2.5 Pro",
                "role": "original",
                "work": "WebGL2 3D engine, Blender GLB asset factory, gameplay & UI",
            }
        ],
        "tokenExceptions": [
            {
                "model": "Gemini 2.5 Pro",
                "version": "v3.1",
                "reason": "no-counter",
            }
        ],
    }
    (DST / "game.json").write_text(json.dumps(game_json, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    # Write all 14 platform locale JSON packs!
    for lang, meta in LOCALES.items():
        (DST / "locales" / f"{lang}.json").write_text(
            json.dumps({"_meta": meta}, ensure_ascii=False, indent=2) + "\n",
            encoding="utf-8",
        )

    print(f"Built recommendation-grade TapTap Play bundle at {DST}")
    print(f"  cover.jpg: {cov.stat().st_size / 1024:.1f} KB")
    print(f"  core GLBs: {len(core_models)}, deferred pack GLBs: {len(pack_models)}, audio packs: {len(pack_audio)}")


if __name__ == "__main__":
    main()
