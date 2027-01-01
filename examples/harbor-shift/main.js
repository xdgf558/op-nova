// Harbor Shift / 潮汐港. This file runs unchanged in the Web and desktop players.
// Edit the rules here. Cargo order is citrus, fish, tea. Each port takes one shipment.
const LANGUAGE = "zh";
const MOVES = 12, GOAL = 90, RESTOCK = 2;
const PORTS = [
  { name: ["晨湾", "Dawn Bay"],    need: [1, 1, 0], pay: 12 },
  { name: ["松岛", "Pine Isle"],   need: [0, 2, 1], pay: 20 },
  { name: ["灯岬", "Light Cape"],  need: [2, 0, 2], pay: 29 },
  { name: ["鸥岩", "Gull Rock"],   need: [1, 3, 0], pay: 27 },
  { name: ["雾洲", "Mist Key"],    need: [0, 1, 3], pay: 28 },
  { name: ["丹礁", "Red Reef"],    need: [3, 0, 1], pay: 26 },
];
const GOODS = [["柑橘", "Citrus"], ["鲜鱼", "Fish"], ["茶叶", "Tea"]];
const ROWS = 3, PAGES = Math.ceil(PORTS.length / ROWS);
let journal, state, time = 0, notice = "", until = 0, canSave = true, saved = true;
const say = (zh, en) => journal.lang === "zh" ? zh : en;

// Save only the choices. Replaying them also implements undo, with a single
// source of truth for stock, payment, and previously delivered orders.
function replay(actions) {
  const stock = [1, 1, 1], delivered = new Set();
  let coins = 0;
  for (const a of actions) {
    if (!Number.isInteger(a) || a < 0 || a >= PORTS.length + 3) return null;
    if (a < 3) {
      stock[a] += RESTOCK;
    } else {
      const id = a - 3, port = PORTS[id];
      if (delivered.has(id) || port.need.some((n, i) => stock[i] < n)) return null;
      port.need.forEach((n, i) => stock[i] -= n);
      coins += port.pay;
      delivered.add(id);
    }
  }
  return { stock, delivered, coins };
}

function resume(g) {
  journal = { v: 1, lang: LANGUAGE, muted: false, best: 0, page: 0, actions: [] };
  if (g.capabilities.mode === "session") {
    journal.lang = g.capabilities.sessionLanguage || LANGUAGE;
    saved = false;
    state = replay([]);
    return;
  }
  const raw = g.load("harbor");
  if (raw !== null) {
    try {
      const j = JSON.parse(raw);
      if (j.v !== 1 || !["en", "zh"].includes(j.lang) || typeof j.muted !== "boolean" ||
          !Number.isSafeInteger(j.best) || j.best < 0 || j.best > PORTS.reduce((n, p) => n + p.pay, 0) ||
          !Number.isInteger(j.page) || j.page < 0 || j.page >= PAGES ||
          !Array.isArray(j.actions) || j.actions.length >= MOVES || !replay(j.actions)) {
        throw Error("Invalid shift");
      }
      journal = j;
    } catch (_) {
      canSave = false; // Leave a damaged or newer slot untouched.
    }
  }
  saved = canSave && g.capabilities.persistentSaves;
  state = replay(journal.actions);
}

function store(g, done) {
  const next = done ? { ...journal, actions: [], page: 0 } : journal;
  saved = canSave && g.save("harbor", next) && g.capabilities.persistentSaves;
}

function message(text) {
  notice = text;
  until = time + 1.6;
}

function act(g, a) {
  if (a === undefined) return;
  until = 0;
  switch (a) {
    case "language": journal.lang = say("en", "zh"); break;
    case "sound": journal.muted = !journal.muted; break;
    case "back": case "next":
      if (PAGES === 1) return;
      journal.page = (journal.page + (a === "next" ? 1 : PAGES - 1)) % PAGES;
      break;
    case "undo":
      if (!journal.actions.length) return;
      journal.actions.pop();
      state = replay(journal.actions);
      message(say("已撤销上次行动", "Last move undone"));
      break;
    default: {
      const actions = journal.actions.concat(a);
      const next = replay(actions);
      if (!next) {
        if (a < 3 || a >= PORTS.length + 3 || state.delivered.has(a - 3)) return;
        const need = PORTS[a - 3].need;
        const missing = need.map((n, i) => n > state.stock[i]
          ? say(...GOODS[i]) + " ×" + (n - state.stock[i]) : "").filter(Boolean);
        message(say("还缺 ", "Need ") + missing.join(" · "));
        return;
      }
      journal.actions = actions;
      state = next;
      if (a < 3) {
        if (!journal.muted) g.sfx("load", 0.48);
        message(say("已补货 · ", "Stocked · ") + say(...GOODS[a]) + "  +" + RESTOCK);
      } else {
        if (!journal.muted) g.sfx("ship", 0.38);
        const port = PORTS[a - 3];
        message(say(...port.name) + say(" 已交付  +", " shipped  +") + port.pay);
      }
    }
  }
  const done = journal.actions.length === MOVES || state.delivered.size === PORTS.length;
  if (done) journal.best = Math.max(state.coins, journal.best);
  store(g, done);
  if (done) {
    const score = state.coins + " / " + GOAL;
    g.finish(state.coins >= GOAL, score + (saved ? say("  ·  最高 ", "  ·  Best ") + journal.best
      : say("  ·  未保存", "  ·  Not saved")), journal.lang, saved ? "snapshot" : "session");
  }
}

// All input and drawing share one fixed layout per orientation, fitted inside
// the host's safe area. A resize changes only the camera, never the shift.
function layout(g, input) {
  const area = g.viewport?.safeArea || { left: 0, top: 0, right: 0, bottom: 0 };
  const w = Math.max(1, g.width - area.left - area.right);
  const h = Math.max(1, g.height - area.top - area.bottom);
  const wide = w > h * 1.05;
  const W = wide ? 1280 : 684;
  const extra = wide ? 0 : Math.max(0, Math.min(96, h * W / w - 1296));
  const H = wide ? 720 : 1296 + extra;
  const scale = Math.min(w / W, h / H);
  const x = area.left + (w - W * scale) / 2, y = area.top + (h - H * scale) / 2;
  const mx = (input.mx - x) / scale, my = (input.my - y) / scale;
  const bx = wide ? 624 : 30, by = wide ? 96 : 674 + extra;
  const gx = wide ? 32 : 30, gy = wide ? 460 : 454 + extra, gw = wide ? 568 : 624;
  const undoY = gy + (wide ? 192 : 183);
  const step = (gw + 14) / 3;
  const controls = [
    ["language", "l", W - 127, 15, 96, 62],
    ["sound", "m", W - 201, 15, 62, 62],
    ["undo", "u", gx + gw - 132, undoY - 29, 132, 58],
    ["back", "left", bx + 376, by + 12, 68, 68],
    ["next", "right", bx + 536, by + 12, 68, 68],
  ];
  for (let i = 0; i < ROWS; i++) {
    const id = journal.page * ROWS + i;
    controls.push([i, String(i + 1), gx + i * step, gy, step - 14, 146]);
    if (id < PORTS.length) controls.push([id + 3, "qwe"[i], bx + 18, by + 94 + i * 166, 588, 154]);
  }
  const hover = controls.find(([, , l, t, width, height]) =>
    mx >= l && mx < l + width && my >= t && my < t + height)?.[0];
  const key = controls.find(([, k]) => input.hit[k]);
  return { wide, W, x, y, scale, bx, by, gx, gy, gw, step, undoY, hover, action: input.click ? hover : key?.[0] };
}

const PAPER = "#fff6de", GOLD = "#ffd079", INK = "#13343e", SEA = "#126b6b";
const MINT = "#80e2c6", PALE = "#c4deda", MUTED = "#73999f";
function brush(g, v, x = 0, y = 0, sx = 1, sy = sx) {
  const z = v.scale, X = a => v.x + (x + a * sx) * z, Y = b => v.y + (y + b * sy) * z;
  const unit = Math.min(sx, sy) * z;
  return {
    rect: (a,b,w,h,c,r=0) => g.rect(X(a),Y(b),w*sx*z,h*sy*z,c,r*unit),
    edge: (a,b,w,h,c,r=0,d=2) => g.strokeRect(X(a),Y(b),w*sx*z,h*sy*z,c,r*unit,d*unit),
    grad: (a,b,w,h,c,e,r=0) => g.gradient(X(a),Y(b),w*sx*z,h*sy*z,c,e,90,r*unit),
    disc: (a,b,r,c) => g.circle(X(a),Y(b),r*unit,c),
    ring: (a,b,r,c,d=2) => g.ring(X(a),Y(b),r*unit,c,d*unit),
    line: (a,b,f,t,c,d=2) => g.line(X(a),Y(b),X(f),Y(t),c,d*unit),
    poly: (points,c) => g.poly(points.map((a,i) => i%2 ? Y(a) : X(a)),c),
    text: (label,a,b,size,c=PAPER,align="left") => g.text(label,X(a),Y(b),size*unit,c,align),
  };
}

function goods(p, id) {
  const {disc, line, poly} = p;
  if (id === 0) {
    disc(0, 3, 22, "#c35d27");
    disc(0, 1, 21, "#ff9749");
    disc(-3, -2, 17, "#ffb244");
    disc(-10, -5, 4, "#fff1a8");
    disc(10, 8, 2, "#ef8029");
    line(0,-14,-3,-24,"#8e4a2a",4);
    poly([0,-16,5,-24,22,-25,17,-17,7,-14],"#198965");
    line(2,-16,15,-22,"#6ec179",2);
  } else if (id === 1) {
    poly([8,0,28,-16,25,0,28,16],"#2394b8");
    poly([-29,0,-22,-11,-12,-15,4,-14,20,0,4,14,-12,15,-22,11],"#41b6d1");
    poly([-27,3,-5,7,16,2,3,14,-12,15,-22,11],"#bbf3ec");
    poly([-10,-12,4,-22,5,-12],"#3685a9");
    poly([-3,1,8,-6,5,5],"#187994");
    disc(-15,-3,4,PAPER);
    disc(-15,-3,2.4,INK);
  } else {
    poly([-17,18,-22,8,-22,-6,-9,-21,1,-2,-3,13],"#238356");
    poly([-14,20,-8,-3,6,-16,25,-20,21,1,7,15],"#55b67a");
    poly([-14,20,25,-20,21,1,7,15],"#27966c");
    line(-21,26,14,-9,"#9bdd89",4);
    line(-13,16,-14,-7,"#8fd475",2);
    line(-2,7,10,5,"#b2db86",2);
  }
}
function coin(p,x,y,r) {
  p.disc(x,y+2,r,"#ba6c29");
  p.disc(x,y,r,"#ffca51");
  p.ring(x,y,r*.74,"#e79432",r*.11);
  p.poly([x,y-r*.55,x+r*.38,y,x,y+r*.55,x-r*.38,y],"#fff2b0");
}
function anchor(p) {
  p.ring(0,-15,6,GOLD,4);
  p.line(0,-9,0,18,GOLD,5);
  p.line(-12,-5,12,-5,GOLD,4);
  for(const s of [-1,1]) {
    p.line(0,18,13*s,12,GOLD,5);
    p.line(13*s,12,19*s,4,GOLD,5);
    p.poly([23*s,0,13*s,4,22*s,12],GOLD);
  }
}

// A small moving postcard. The sky changes as the last ferry approaches.
function harbor(g, v) {
  const h = v.wide ? 298 : v.gy - 218, top = v.wide ? 96 : 154;
  const sx = v.gw / 568, sy = h / 298;
  const p = brush(g,v,v.gx,top,sx,sy);
  const {grad,poly,disc,line,rect,ring} = p;
  const late = journal.actions.length >= MOVES - 3;
  const sea = late ? "#327293" : "#40abab";
  const foam = "#c9f4df", navy = "#17384c", red = "#d74c37", sun = "#ffe9a3";
  grad(0,0,568,180,late ? "#423f80" : "#597d9b",late ? "#ec7b69" : "#ffb083");
  const dy = journal.actions.length * 5;
  disc(392,82+dy,79,"#ffbd651c");
  disc(392,82+dy,60,"#ffcf7333");
  disc(392,82+dy,46,sun);
  for (const [x,y,s] of [[54,75,1],[144,43,.8],[347,99,.62],[449,62,.94]]) {
    const a = x + 12 * Math.sin(time * .12 + y);
    rect(a,y,96*s,6*s,"#ffdab098",4);
    rect(a+15*s,y-6*s,48*s,8*s,"#ffdab06b",6);
    rect(a+28*s,y+11*s,98*s,3*s,"#ffdab090",2);
  }
  poly([0,130,50,111,99,137,167,106,247,148,281,141,317,151,387,119,429,144,
    482,113,568,145,568,181,0,181],"#79667d");
  poly([0,125,80,150,130,142,207,168,360,158,397,160,444,146,460,150,514,124,568,132,
    568,186,0,186],"#455670");
  for(let i=0;i<10;i++) {
    const a = 415 + i*16, height = 15 + i * 2 + i%3 * 5;
    rect(a,179-height,12,height,"#34475d");
    rect(a+2,183-height,3,4,GOLD);
  }
  // The quay and crane.
  const steel = "#273e57";
  rect(493,89,8,91,steel);
  line(466,171,497,92,steel,5);
  line(526,171,497,92,steel,5);
  line(440,109,497,86,steel,3);
  line(535,109,497,86,steel,3);
  line(433,111,539,111,steel,6);
  rect(520,113,17,13,steel);
  rect(482,106,25,18,steel);
  rect(486,111,9,7,GOLD);
  line(445,111,445,139,steel,2);
  rect(440,136,10,6,steel,1);
  for (const a of [539,553]) {
    rect(a,149,12,28,red);
    rect(a,152,12,5,PAPER);
  }
  rect(406,173,162,13,navy);
  grad(0,179,568,119,sea,late ? "#12334c" : "#114c63");
  for (let i=0;i<17;i++) {
    const w = 14+(i*23)%69, a=392+8*Math.sin(i+time*2);
    rect(a-w/2,182+i*6,w,2+i%3,late ? "#f59e766b" : "#ffdf896b",2);
  }
  for (let i=0;i<39;i++) {
    const a = (i*79)%542, b = 185 + (i*57)%107;
    rect(a,b+2*Math.sin(time*1.6+i),8+i%17,1.7,"#beeae463",1);
  }
  for (const [a,b] of [[140,55],[174,74],[283,46],[317,34],[330,61]]) {
    const x = a+19*Math.sin(time*.29+a), y=b+5*Math.sin(time*.84+b);
    const z = y - 4 - 3*Math.sin(time*4.5+a);
    line(x-8,z,x,y,navy,2.3);
    line(x,y,x+8,z,navy,2.3);
  }
  // Light station with striped masonry, balcony and fishing cottages.
  poly([0,158,44,139,95,145,152,174,162,189,0,189],navy);
  poly([38,154,55,68,76,68,93,154],PAPER);
  poly([47,111,51,92,81,92,85,111],red);
  poly([38,154,42,134,89,134,93,154],red);
  poly([69,68,76,68,93,154,77,154],"#72345455");
  rect(43,62,45,9,navy,2);
  rect(51,42,29,20,navy);
  rect(55,46,21,15,GOLD);
  rect(58,46,9,15,PAPER);
  line(65,43,65,22,navy,3);
  poly([44,43,65,26,87,43],red);
  rect(62,74,6,11,navy,2);
  rect(62,116,6,11,navy,2);
  if (late) poly([75,49,221,19,221,88,75,55],"#ffe99c30");
  for (const [a,b] of [[3,142],[79,150],[109,157]]) {
    rect(a,b,32,23,"#ffd099");
    poly([a-3,b,a+16,b-13,a+35,b],red);
    rect(a+5,b+4,7,12,navy);
    rect(a+19,b+4,7,8,"#936441");
  }
  poly([0,162,111,174,164,187,158,194,0,194],"#3b5d59");
  rect(0,194,177,3,"#a4cfb2",1);

  const bob = Math.sin(time*1.7)*3.5;
  const bx = 264 + 9*Math.sin(time*.63);
  const boat = brush(g,v,v.gx+bx*sx,top+(224+bob)*sy,sx,sy);
  boat.line(-34,-45,-34,-127,navy,4);
  boat.line(-34,-100,99,-21,"#513d43",2);
  boat.line(-34,-101,-107,-13,"#513d43",2);
  boat.poly([-34,-126,-68,-119+Math.sin(time*3)*3,-34,-110],"#ec5a3c");
  boat.line(-52,-94,-14,-94,navy,4);
  boat.disc(-34,-128,3,sun);
  boat.rect(-81,-78,17,42,navy,2);
  boat.rect(-81,-71,17,7,GOLD);
  boat.rect(-70,-58,69,45,PAPER,2);
  boat.rect(-73,-65,75,8,red,2);
  for(let i=0;i<4;i++) boat.rect(-64+i*16,-54,12,16,navy,2);
  boat.rect(-74,-34,85,18,"#efad57");
  for(let i=0;i<3;i++) {
    const a = 9+i*29, c=["#f58c48","#50aabc","#48a677"][i];
    boat.rect(a,-41,26,24,c,2);
    boat.rect(a+2,-41,22,3,PAPER);
    boat.line(a+3,-20,a+22,-37,"#40344250",3);
    boat.line(a+3,-37,a+22,-20,"#40344250",3);
  }
  boat.poly([-115,-20,61,-20,89,-29,135,-29,103,15,-92,15],navy);
  boat.poly([-99,5,86,5,119,-9,103,15,-92,15],red);
  boat.line(-114,-20,60,-20,PAPER,4);
  boat.line(60,-20,90,-29,PAPER,4);
  boat.line(90,-29,134,-29,PAPER,4);
  for (const a of [-69,-24,57]) {
    boat.ring(a,-13,10,"#102637",6);
    boat.ring(a,-13,10,"#466071",2);
  }
  boat.disc(100,-13,4,GOLD);
  boat.rect(-102,14,211,3,foam,2);
  for(let i=0;i<9;i++) {
    const a = -140 + i*30;
    boat.rect(a,20+4*Math.sin(time*2+i),12+i*1.4,2.4,"#c3eae4b5",2);
  }
  for(const a of [0,492,538]) {
    rect(a,252,30,46,navy,3);
    rect(a,251,30,7,"#cc8966",3);
    rect(a,262,30,4,"#cfa679",2);
    rect(a,269,30,3,"#cfa679",2);
  }
  line(507,267,532,274,"#dda96e",4);
  line(532,274,550,267,"#dda96e",4);
  rect(0,287,568,11,"#122f41");
  rect(0,285,568,3,"#cb8558");
}

function header(g, v, p) {
  const {rect, text, line, poly} = p;
  anchor(brush(g,v,54,46));
  text(say("潮汐港", "Harbor Shift"),90,46,34);
  text(say("最高  ", "Best  ") + journal.best, v.wide ? 416 : 432,47,22,PALE,"right");
  const mx = v.W - 170;
  rect(mx-31,15,62,62,v.hover === "sound" ? "#336066" : "#1b424f",16);
  poly([mx-15,39,mx-8,39,mx+1,30,mx+1,62,mx-8,53,mx-15,53],PAPER);
  if (journal.muted || !g.capabilities.audio) {
    line(mx+7,40,mx+18,52,PAPER,3);
    line(mx+7,52,mx+18,40,PAPER,3);
  } else {
    line(mx+9,39,mx+13,46,GOLD,3);
    line(mx+13,46,mx+9,53,GOLD,3);
    line(mx+15,34,mx+21,46,GOLD,2);
    line(mx+21,46,mx+15,58,GOLD,2);
  }
  rect(v.W-127,15,96,62,v.hover === "language" ? "#336066" : "#1b424f",16);
  text(say("EN", "中文"),v.W-79,46,24,PAPER,"center");
  const x = v.wide ? 478 : 53, y = v.wide ? 46 : 115;
  coin(p,x,y,20);
  text(state.coins + " / " + GOAL,x+35,y,30,GOLD);
  const left = MOVES - journal.actions.length;
  const a = v.wide ? 679 : 285;
  text(say("剩余行动  ", "Moves  ") + left,a,y,25,left <= 3 ? GOLD : PAPER);
  const dx = (v.W - a - (v.wide ? 400 : 194)) / MOVES;
  for(let i=0;i<MOVES;i++) {
    rect(a+155+i*dx,y-13,dx*.7,26,i < left ? (left <= 3 ? GOLD : MINT) : "#355465",3);
  }
}

function inventory(g, v, p) {
  const {gx, gy, gw, step} = v;
  p.text(say("码头仓库", "Warehouse"),gx,gy-31,28);
  p.text(say("点货物补货", "Tap to stock") + "  +" + RESTOCK,gx+gw,gy-31,22,MINT,"right");
  for (let i=0;i<3;i++) {
    const x = gx+i*step, w=step-14;
    const lit = i === v.hover;
    const color = ["#efae68", "#75cee7", "#7cd5a9"][i];
    p.grad(x,gy,w,146,lit ? "#365f6a" : "#234959",lit ? "#224957" : "#173744",17);
    p.edge(x,gy,w,146,lit ? color : "#37606e",17);
    p.rect(x+10,gy+10,26,26,"#102c3a",7);
    p.text(i+1,x+23,gy+23,17,PALE,"center");
    goods(brush(g,v,x+w*.34,gy+58,1.23),i);
    p.text(state.stock[i],x+w*.72,gy+58,39,PAPER,"center");
    p.text(say(...GOODS[i])+"  +"+RESTOCK,x+w/2,gy+114,23,color,"center");
  }
  const y = v.undoY, undo = journal.actions.length > 0;
  p.rect(gx+gw-132,y-29,132,58,undo && v.hover === "undo" ? "#336066" : "#1b424f",14);
  p.text(say("撤销  U","Undo  U"),gx+gw-66,y,22,undo ? PAPER : MUTED,"center");
  const status = time < until ? notice : say("补货或交付各用 1 次行动", "1 move to stock or ship");
  p.text(status,gx,y,22,time < until ? GOLD : PALE);
}

function orders(g,v) {
  const {bx,by} = v;
  const p = brush(g,v,bx,by);
  p.rect(0,0,624,594,"#e2cca3",21);
  p.rect(0,0,624,589,"#eddcbb",21);
  p.text(say("海运委托", "Shipping orders"),28,46,30,INK);
  for (const dir of [-1,1]) {
    const x = 490 + 80*dir;
    const active = v.hover === (dir === -1 ? "back" : "next");
    p.rect(x-34,12,68,68,active ? "#fff9ed" : "#f9edcf",17);
    p.line(x-4*dir,35,x+7*dir,46,INK,4);
    p.line(x+7*dir,46,x-4*dir,57,INK,4);
  }
  p.text((journal.page+1)+" / "+PAGES,490,46,24,INK,"center");
  for(let i=0;i<ROWS;i++) {
    const id = journal.page*ROWS + i, port = PORTS[id];
    if (!port) continue;
    const y = 94 + i*166, done = state.delivered.has(id);
    const ready = !done && port.need.every((n,k) => state.stock[k] >= n);
    const hover = v.hover === id+3;
    p.rect(18,y+3,588,154,"#d7c29d",14);
    p.rect(18,y,588,154,done ? "#daead6" : PAPER,14);
    if (hover && !done) p.edge(18,y,588,154,ready ? SEA : "#c29262",14,3);
    for (let j=0;j<10;j++) p.rect(398,y+16+j*13,2,7,"#d7c29d");
    for (const b of [y,y+154]) p.disc(399,b,9,"#eddcbb");
    p.text(say(...port.name),43,y+43,28,done ? SEA : INK);
    coin(p,282,y+41,16);
    p.text("+"+port.pay,309,y+42,25,"#8a5315");
    const compact = port.need.every(n => n > 0);
    let x=42;
    port.need.forEach((n,k) => {
      if(!n) return;
      const short = !done && state.stock[k] < n;
      p.rect(x,y+78,compact ? 102 : 150,57,short ? "#f8ddca" : "#d2ebda",13);
      goods(brush(g,v,bx+x+(compact ? 27 : 35),by+y+106,.77),k);
      p.text("× "+n,x+(compact ? 53 : 76),y+106,compact ? 22 : 25,short ? "#963c28" : SEA);
      x+=compact ? 111 : 169;
    });
    const tone = ready ? (hover ? "#0f8175" : SEA) : "#dacbad";
    if (!done) p.rect(419,y+34,166,86,tone,18);
    const color = done ? SEA : ready ? PAPER : "#674a32";
    if (done) {
      p.line(488,y+48,499,y+59,SEA,5);
      p.line(499,y+59,518,y+38,SEA,5);
      p.text(say("已交付","Shipped"),502,y+94,23,SEA,"center");
    } else {
      p.text(ready ? say("交付","Ship") : say("缺货","Short"),482,y+77,25,color,"center");
      p.rect(538,y+61,32,32,ready ? "#0b5356" : "#c9b997",7);
      p.text("QWE"[i],554,y+77,19,color,"center");
    }
  }
}

function frame(dt, input, g) {
  if (!journal) resume(g);
  time += dt;
  const v = layout(g,input);
  act(g,v.action);
  g.gradient(0,0,g.width,g.height,"#0e3040","#081e2b");
  const p = brush(g,v);
  header(g,v,p);
  harbor(g,v);
  inventory(g,v,p);
  orders(g,v);
  if (!saved && g.capabilities.mode !== "probe") {
    const msg = !canSave ? say("旧存档已保留 · 本局不保存", "Old save kept · Session only")
      : say("本局未保存", "Session only");
    p.rect(v.gx+8,(v.wide ? 96 : 154)+8,canSave ? 154 : 325,38,"#122735e7",10);
    p.text(msg,v.gx+22,(v.wide ? 96 : 154)+27,20,PAPER);
  }
}
