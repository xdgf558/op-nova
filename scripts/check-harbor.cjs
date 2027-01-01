"use strict";
// Play real F5 and exported pages with the public CLI and real mouse/touch events.
const assert = require("node:assert/strict");
const fs = require("node:fs"), os = require("node:os"), path = require("node:path");
const {execFileSync} = require("node:child_process");
const {chromium, webkit} = require("playwright-core");
const bin = path.resolve(process.argv[2]);
const root = fs.mkdtempSync(path.join(os.tmpdir(), "nova-harbor-"));
const origin = "http://harbor.test/";

function make() {
  const project = path.join(root, "Harbor");
  const cli = (command, args) => JSON.parse(execFileSync(bin, ["--project",project,command,
    ...(args ? [JSON.stringify(args)] : [])], {
    env:{...process.env, OP_NOVA_HOME:path.join(root,"home")}, encoding:"utf8",
  }));
  const id = cli("project",{op:"create",template:"harbor"}).manifest.projectId;
  const check = cli("project",{op:"preflight"});
  assert.deepEqual(check.issues, []);
  const f5 = cli("preview").path;
  const pack = cli("package",{target:"web",projectId:id,expectedRevision:check.revision});
  assert.deepEqual(fs.readFileSync(f5),fs.readFileSync(pack.preview));
  assert(cli("project",{op:"verifyBuild",id:pack.build.id}).verified);
  return {id, f5, web:pack.folder};
}

// Observe rendered HUD labels. No hook into the game or its private state.
function observe() {
  window.labels = {};
  const proto = CanvasRenderingContext2D.prototype, draw = proto.fillText;
  proto.fillText = function(label,x,y,...args) {
    if (this.canvas.id === "hud-canvas") {
      if (["潮汐港","Harbor Shift"].includes(label)) window.labels = {};
      const t = this.getTransform(), r = this.canvas.getBoundingClientRect();
      const u = r.width / this.canvas.width, v = r.height / this.canvas.height;
      const width = this.measureText(label).width * t.a * u;
      const cx = r.x + (x*t.a + t.e)*u, cy = r.y + (y*t.d+t.f)*v;
      const left = cx - width * (this.textAlign === "center" ? .5 : this.textAlign === "right" ? 1 : 0);
      window.labels[label] = {x:left+width/2, y:cy, left, right:left+width};
    }
    return draw.call(this,label,x,y,...args);
  };
  window.addEventListener("nova:finish", e => window.ending = e.detail);
  window.effects = 0;
  const play = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function() { window.effects++; this.muted = true; return play.call(this); };
}
async function exercise(engine, {id, f5, web}) {
  const touch = engine === webkit, name = touch ? "webkit" : "chrome";
  const browser = await engine.launch(touch ? {} : {channel:"chrome",args:["--enable-unsafe-swiftshader"]});
  try {
    const context = await browser.newContext({hasTouch:touch, locale:touch ? "zh-CN" : "en-US",
      viewport:{width:1280,height:720}});
    const page = await context.newPage();
    const errors = [];
    page.setDefaultTimeout(8000);
    page.on("pageerror", e => errors.push(e.message));
    await context.route("**/*", route => {
      const url = route.request().url();
      if (url.startsWith("data:")) return route.continue();
      if (!url.startsWith(origin)) { errors.push(url); return route.abort(); }
      const key = new URL(url).pathname.slice(1);
      if (!/^(audio\/)?[\w.-]+$/.test(key)) return route.abort();
      const file = key === "preview.html" ? f5 : path.join(web, key);
      if (!fs.statSync(file,{throwIfNoEntry:false})?.isFile()) return route.abort();
      return route.fulfill({path:file});
    });
    await context.addInitScript(observe);
    const see = async label => {
      try { await page.waitForFunction(key => !!window.labels[key],label); }
      catch (e) { throw Error(name+" expected "+label+" "+JSON.stringify(await page.evaluate(() =>
        [document.querySelector("#err-box")?.textContent, Object.keys(window.labels)])),{cause:e}); }
    };
    const tap = async (label,offset = 0) => {
      await see(label);
      const {x,y} = await page.evaluate(k => labels[k],label);
      const device = touch ? page.touchscreen : page.mouse;
      if (touch) await device.tap(x+offset,y);
      else await device.click(x+offset,y);
    };
    const locale = async zh => {
      const target = zh ? "潮汐港" : "Harbor Shift";
      if (!await page.evaluate(k => !!labels[k],target)) await tap(zh ? "中文" : "EN");
      await see(target);
    };
    const resize = async (width,height) => {
      await page.setViewportSize({width,height});
      await page.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))));
      const labels = await page.evaluate(() => window.labels);
      for (const [key,l] of Object.entries(labels)) {
        assert(l.left >= 0 && l.right <= width && l.y > 0 && l.y < height, JSON.stringify({width,height,key,l}));
      }
    };
    const snap = async key => {
      if (!process.env.OP_NOVA_QA) return;
      const dest = path.join(process.env.OP_NOVA_QA,"harbor-"+name+"-"+key+".png");
      await page.screenshot({path:dest});
    };
    await page.goto(origin+"preview.html");
    await see("1 / 2");
    await locale(true);
    await tap("交付");
    await see("12 / 90");
    await page.goto(origin+"index.html");
    await see("0 / 90");
    for (const [width,height] of [[1280,720],[390,844],[844,390],[390,300]]) {
      await resize(width,height);
      for (const zh of [true,false]) {
        await locale(zh);
        await snap((zh?"zh":"en")+"-"+width+"x"+height);
        await tap(zh?"茶叶  +2":"Tea  +2");
        await see(zh?"剩余行动  11":"Moves  11");
        await tap(zh?"撤销  U":"Undo  U");
        await see(zh?"剩余行动  12":"Moves  12");
      }
    }
    await resize(390,844);
    await tap("Pine Isle");
    await see("Need Fish ×1");
    await tap("Ship");
    await see("12 / 90");
    await page.reload();
    await see("12 / 90");
    await see("Shipped");
    for (const [count,key] of [[2,"Citrus"],[3,"Fish"],[2,"Tea"]]) {
      for (let i=0;i<count;i++) {
        const before = await page.evaluate(() => Object.keys(labels).find(k=>k.startsWith("Moves")));
        await tap(key+"  +2");
        await see("Moves  "+(Number(before.slice(5))-1));
      }
    }
    await tap("Pine Isle");
    await see("32 / 90");
    // Arrow centres are 80 design units on either side of the page label.
    await tap("1 / 2",80 * 390 / 684);
    await see("2 / 2");
    await snap("loaded");
    await resize(844,390);
    await see("2 / 2");
    for (const [port,coins] of [["Gull Rock",59],["Mist Key",87],["Red Reef",113]]) {
      await tap(port);
      await see(coins+" / 90");
    }
    const replay = page.locator("#nova-result button");
    await replay.waitFor();
    assert.equal(await replay.textContent(),"Play again");
    assert.equal(await page.locator("#nova-result").getAttribute("lang"),"en");
    assert.deepEqual(await page.evaluate(() => window.ending),{won:true,message:"113 / 90  ·  Best 113"});
    await snap("win");
    await replay.click();
    await see("0 / 90");
    await see("Best  113");
    await locale(true);
    for (let n=11;n>=0;n--) {
      await page.keyboard.press("1");
      await see("剩余行动  "+n);
    }
    await replay.waitFor();
    assert.equal(await replay.textContent(),"再玩一局");
    assert.equal(await page.locator("#nova-result").getAttribute("lang"),"zh");
    assert.deepEqual(await page.evaluate(() => window.ending),{won:false,message:"0 / 90  ·  最高 113"});
    await snap("loss");
    const key = "opnova.05."+id+".release.v1.script";
    // A different window starts playing while this tab is on its result.
    const early = await context.newPage();
    early.on("pageerror",e => errors.push(e.message));
    await early.goto(origin+"index.html");
    await early.waitForFunction(() => !!labels["剩余行动  12"]);
    await early.keyboard.press("1");
    await early.waitForFunction(() => !!labels["剩余行动  11"]);
    const current = await early.evaluate(k => localStorage.getItem(k),key);
    await page.bringToFront();
    await replay.click();
    await see("剩余行动  12");
    await tap("交付");
    await see("本局未保存");
    assert.equal(await page.evaluate(k => localStorage.getItem(k),key),current);
    await early.close();
    await page.reload();
    await see("剩余行动  11");
    await see("0 / 90");
    // Now a second window changes the save just before the last move.
    for (let n=10;n>=1;n--) {
      await page.keyboard.press("1");
      await see("剩余行动  "+n);
    }
    const other = await context.newPage();
    other.on("pageerror",e => errors.push(e.message));
    await other.goto(origin+"index.html");
    await other.waitForFunction(() => !!labels["剩余行动  1"]);
    await other.keyboard.press("m");
    await other.waitForFunction(k => JSON.parse(JSON.parse(localStorage.getItem(k)).harbor).muted,key);
    const newer = await other.evaluate(k => localStorage.getItem(k),key);
    await page.bringToFront();
    await page.keyboard.press("2");
    await replay.waitFor();
    assert.equal(await replay.textContent(),"重玩（不保存）");
    await snap("conflict");
    await replay.click();
    await see("剩余行动  12");
    await see("本局未保存");
    const effects = await page.evaluate(() => window.effects);
    await tap("交付");
    await see("12 / 90");
    assert(await page.evaluate(() => window.effects) > effects);
    await locale(false);
    for (let n=10;n>=0;n--) {
      await page.keyboard.press("2");
      await see("Moves  "+n);
    }
    await replay.waitFor();
    assert.equal(await replay.textContent(),"Play again (unsaved)");
    await replay.click();
    await see("Moves  12");
    await see("Session only");
    assert.equal(await page.evaluate(k => localStorage.getItem(k),key),newer);
    await other.close();
    await page.reload();
    await see("剩余行动  1");
    await page.evaluate(k=>localStorage.setItem(k,'{"harbor":"broken"}'),key);
    await page.reload();
    await see("1 / 2");
    await locale(false);
    await see("Old save kept · Session only");
    await tap("Ship");
    await see("12 / 90");
    assert.equal(await page.evaluate(k=>localStorage.getItem(k),key),'{"harbor":"broken"}');
    await page.goto(origin+"preview.html");
    await see("12 / 90");
    await see("潮汐港");
    assert.deepEqual(errors,[]);
    console.log(name+": Harbor Shift preview/release, touch or mouse, locales, replay and damaged slot passed.");
  } finally { await browser.close(); }
}
(async()=>{
  try {
    const app = make();
    for (const engine of [chromium,webkit]) await exercise(engine,app);
  } finally { fs.rmSync(root,{recursive:true}); }
})().catch(e => { console.error(e); process.exitCode=1; });
