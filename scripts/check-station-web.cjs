"use strict";

const { chromium, webkit } = require("playwright-core");
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const assert = require("node:assert/strict");

const binary = path.resolve(process.argv[2] || "target/release/op-nova");
const project = fs.mkdtempSync(path.join(os.tmpdir(), "nova-station-"));
const origin = "http://nova.test/";

function build(atlas) {
  const put = (file, data) => fs.writeFileSync(path.join(project, file), data);
  for (const dir of ["web", "textures", "models"]) fs.mkdirSync(path.join(project, dir));
  const source = "Station Web regression";
  const game = {
    kind: "script", portrait: true, goal: "Test rendering", controls: "Touch",
    systems: ["Sprites"], code: `function frame(dt, input, g) {
      if (g.isWeb) runTest(input, g);
      else { g.camera(0,8,10,0,0,0); g.box(0,0,0,1,1,1,"#aaa"); }
    }`,
  };
  put("game.md", source);
  put("dimension.txt", "3D");
  put("plan.json", JSON.stringify({ source, dimension: "3D", references: [], plan: {
    title: "Station", pitch: source, game, tasks: [
      { kind: "image", name: "Atlas", role: "atlas", brief: "Two frames" },
    ],
  }}));
  put("web.json", JSON.stringify({
    layout: "responsive", platform: "toy", preview:true, lazyAssets: true, preload: { images: ["atlas"] },
    scripts: ["sim.js", "test.js"],
  }));
  put("web/sim.js", "const fromSim = 36;\n//" + "x".repeat(604 * 1024));
  put("web/test.js", `const countFromModule = fromSim;
    function runTest(input, g) {
      window.gfx = g;
      window.controls = input;
      g.camera(0, 8, 10, 0, 0, 0, 50);
      window.draw?.(g, countFromModule);
    }`);
  put("textures/atlas.png", atlas);
  put("textures/second.png", atlas);
  put("textures/retry.png", atlas);
  for (const file of ["textures/map_01_pine.jpg", "models/prop_crate.glb"]) {
    fs.copyFileSync(path.join(__dirname, "../examples/starfall-trail-3d", file), path.join(project,file));
  }
  const args = ["--project", project, "package", '{"target":"web"}'];
  return JSON.parse(execFileSync(binary, args, {
    encoding: "utf8", env: { ...process.env, OP_NOVA_HOME: path.join(project, ".home") },
  })).folder;
}

async function start(browser, folder, gl1, failModule = false) {
  const page = await browser.newPage({ viewport: { width: 390, height: 844 }, hasTouch: true,
    isMobile: true, deviceScaleFactor: 3 });
  const requests = [], errors = [];
  page.on("pageerror", err => errors.push(err.message));
  await page.route("**/*", route => {
    const url = route.request().url();
    if (!url.startsWith(origin)) {
      errors.push(url);
      return route.abort();
    }
    const file = url.slice(origin.length) || "index.html";
    if (file === "favicon.ico") return route.fulfill({ status: 204 });
    requests.push(file);
    if ((file === "web/test.js" && failModule) ||
        (file === "textures/retry.png" && requests.indexOf(file) === requests.length - 1))
      return route.fulfill({ status: 404 });
    return route.fulfill({ path: path.join(folder, file) });
  });
  await page.addInitScript(forceFallback => {
    if (forceFallback) {
      const get = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function(type, opts) {
        return type === "webgl2" ? null : get.call(this, type, opts);
      };
    }
    let next;
    window.requestAnimationFrame = fn => { next = fn; };
    window.tick = () => {
      const error = document.querySelector("#err-box");
      if (!error.hidden) throw Error(error.textContent);
      next(performance.now());
      if (!error.hidden) throw Error(error.textContent);
    };
  }, gl1);
  await page.goto(origin);
  return { page, requests, errors };
}

async function layout(page) {
  await page.evaluate(() => tick());
  const full = await page.evaluate(() => gfx.viewport);
  assert.deepEqual([full.cssWidth, full.cssHeight, full.halfScreen, full.dpr], [390,844,false,2]);
  await page.evaluate(() => {
    const hud = document.querySelector("#hud-canvas");
    for (const id of [1, 2]) hud.dispatchEvent(new PointerEvent("pointerdown",
      { pointerId: id, clientX: 195, clientY: 422, pointerType: "touch" }));
    dispatchEvent(new PointerEvent("pointercancel", { pointerId: 2 }));
  });
  assert.deepEqual(await page.evaluate(() => [controls.touch.length, controls.fire, controls.mx]), [1,true,360]);
  await page.setViewportSize({ width: 390, height: 360 });
  await page.waitForFunction(() => gfx.viewport.cssHeight === 360, null, { polling: 25, timeout: 3000 });
  const half = await page.evaluate(() => {
    tick();
    const p = gfx.project(.6, 0, -.5), q = gfx.unprojectY(p.x, p.y);
    const stage = document.querySelector("#stage"), glCanvas = document.querySelector("#gl-canvas");
    return [stage.clientWidth, stage.clientHeight, glCanvas.width, glCanvas.height,
      gfx.width, gfx.height, gfx.viewport.halfScreen, controls.fire, controls.touch.length,
      Math.hypot(q.x - .6, q.z + .5) < 1e-6];
  });
  assert.deepEqual(half, [390,360,780,720,780,720,true,false,0,true]);
}

async function platform(page) {
  const values = await page.evaluate(async () => {
    const api = gfx.platform, calls = [], events = {};
    const unavailable = await api.call("getChargeUnlock", {minPrice:600}).then(() => false, () => true);
    let resolve, changes = 0, attempts = 0;
    const now = performance.now();
    let when = now;
    Object.defineProperty(performance,"now",{configurable:true,value:() => when});
    const disconnect = api.subscribe("onChargeUnlockChange", () => changes++);
    window.toy = {
      getContainerState: () => new Promise(ok => { resolve = ok; }),
      onContainerChange(cb) { events.layout = cb; },
      onChargeUnlockChange(cb) {
        if (++attempts === 1) return Promise.reject(Error("not ready"));
        events.charge = cb;
      },
      getCloudStorage(...args) { calls.push(args.length); return { old: "save" }; },
      setCloudStorage(value) { calls.push(value.old); },
      getRankList(value) { calls.push(value.board); },
      submitScore(value) { calls.push(value.score); },
      getChargeUnlock(payload) {
        if (this !== window.toy) throw Error("SDK receiver lost");
        calls.push(payload.minPrice);
        return {status:"ok",data:{unlocked:false}};
      },
    };
    tick();
    await Promise.resolve();
    tick();
    if (attempts !== 1) throw Error("Repeated event registration");
    when += 3010;
    tick(); tick();
    delete performance.now;
    if (attempts !== 2) throw Error("Did not reattach listener");
    events.layout({ isHalfScreen:true, safeArea:{left:11} });
    resolve({ isHalfScreen:false, safeArea:{left:20} });
    events.charge(); disconnect(); events.charge();
    const data = await api.call("getCloudStorage");
    await api.call("setCloudStorage", data);
    await api.call("getRankList", {board:"day"});
    await api.call("submitScore", {score:71});
    const reply = await api.call("getChargeUnlock", {minPrice:600});
    const blocked = await api.call("constructor").then(() => false, () => true);
    const area = gfx.viewport.safeArea.left;
    window.toy = {};
    tick(); events.layout({isHalfScreen:false});
    const half = gfx.viewport.halfScreen;
    window.toy.getRankList = () => new Promise(() => {});
    const schedule = window.setTimeout;
    window.setTimeout = fn => schedule(fn, 0);
    const timeout = await api.call("getRankList").then(() => false, e => /timed out/.test(e.message));
    window.setTimeout = schedule;
    return [unavailable, calls, reply, blocked, changes, area, half, timeout];
  });
  assert.deepEqual(values, [true,[0,"save","day",71,600],{status:"ok",data:{unlocked:false}},true,1,22,true,true]);
}

async function loading(page, requests) {
  const state = await page.evaluate(async () => {
    const a = gfx.assets;
    await a.preload({images:["atlas"]});
    window.draw = g => {
      g.sprite3d("second",1000,0,0,1,1);
      g.groundTex("map_01_pine",1000,0,0,1,1);
    };
    tick();
    if (a.status("images","second") !== "idle" || a.status("images","map_01_pine") !== "idle")
      throw Error("Offscreen texture loaded");
    const idle = a.status("models","prop_crate");
    const first = gfx.modelReady("prop_crate");
    const pending = a.status("models","prop_crate");
    await Promise.all([1,2].map(() => a.preload({models:["prop_crate"]})));
    const retry = {images:["retry"]};
    const failed = await a.preload(retry).then(() => false, () => true);
    for (let i = 0; i < 10; i++) gfx.imageReady("retry");
    const status = a.status("images","retry");
    await a.preload(retry);
    return [idle,first,pending,gfx.modelReady("prop_crate"),failed,status,gfx.imageReady("retry")];
  });
  assert.deepEqual(state, ["idle",false,"loading",true,true,"error",true]);
  assert.deepEqual(requests.filter(x => /^(textures|models)\//.test(x)),
    ["textures/atlas.png","models/prop_crate.glb","textures/retry.png","textures/retry.png"]);
}

async function rendering(page, gl1) {
  const result = await page.evaluate(async () => {
    const canvas = document.querySelector("#gl-canvas");
    const gl = canvas.getContext("webgl2") || canvas.getContext("webgl");
    let calls, instances;
    for (const name of ["drawElements", "drawElementsInstanced","drawArrays"]) {
      if (!gl[name]) continue;
      const draw = gl[name].bind(gl);
      gl[name] = (...args) => {
        calls++;
        instances[gl.getParameter(gl.FRAMEBUFFER_BINDING) ? 1 : 0] += args[4] || 1;
        draw(...args);
      };
    }
    function render(fn) {
      calls = 0;
      instances = [0, 0];
      window.draw = fn;
      tick();
      const pixel = new Uint8Array(4);
      gl.readPixels(canvas.width/2,canvas.height/2,1,1,gl.RGBA,gl.UNSIGNED_BYTE,pixel);
      const error = gl.getError();
      if (error) throw Error("WebGL " + error);
      return {calls, instances, color:[...pixel]};
    }
    const boxes = render((g,count) => {
      for (let i=0; i<count; i++) g.box(i%6-2.5+(i>=18?1000:0),0,Math.floor(i%18/6)-1,.5,1,.5,"#88ddaa");
    });
    const crates = render(g => {
      for (let i=0; i<27; i++) g.model("prop_crate",i%3-1,0,i%4,1,i*.2);
    });
    const shadow = render(g => {
      g.camera(0,6,6,0,0,0,32);
      g.light(2.4,1,0,.5);
      g.box(0,-.1,0,30,.2,14,"#eeeeee");
      g.box(7.5,2,0,1,4,1,"#da5");
    });
    const band = (g, u=0) => g.sprite3d("atlas",0,-.35,0,1,1,{uv:[u,0,.5,1]});
    const actor = render(g => band(g));
    const behind = render(g => { band(g); g.box(0,1.2,1,2.5,3,.5,"#fe2020"); });
    const other = render(g => {
      for (let i=0; i<18; i++) band(g, .5);
      g.box(0,-1,-1,2,.2,.2,"#ffeeee77");
    });
    await gfx.assets.preload({images:["map_01_pine","second"]});
    const mixed = render(g => {
      g.groundTex("map_01_pine",0,-1,0,20,20);
      g.sprite3d("second",1,0,0,1,1);
      band(g);
      g.sprite("atlas",100,100,20,20);
    });
    return { boxes, crates, shadow, actor, behind, other, mixed };
  });
  assert.deepEqual(result.boxes.instances, [18,gl1?0:18]);
  assert.equal(result.boxes.calls, gl1?18:2);
  assert.deepEqual(result.crates.instances, [27,gl1?0:27]);
  assert.equal(result.crates.calls, gl1?27:4);
  assert.deepEqual(result.shadow.instances, [1,gl1?0:2]);
  assert.deepEqual(result.actor.color,[0,255,0,255]);
  assert(result.behind.color[0] > 90 && result.behind.color[1] < 50, JSON.stringify(result));
  assert.deepEqual(result.other.color,[0,0,255,255]);
  assert.equal(result.other.calls, 2);
  assert.deepEqual(result.mixed.color, result.actor.color);
  return result.boxes;
}

async function run(engine, folder) {
  const options = engine === chromium ? {channel:"chrome"} : {};
  const browser = await engine.launch({headless:true, ...options});
  try {
    if (!folder) {
      const page = await browser.newPage();
      const png = await page.evaluate(() => {
        const c = document.createElement("canvas"), ctx = c.getContext("2d");
        c.width = 66; c.height = 31;
        ctx.fillStyle = "#00ff00"; ctx.fillRect(0,0,33,31);
        ctx.fillStyle = "#0000ff"; ctx.fillRect(33,0,33,31);
        return c.toDataURL().split(",")[1];
      });
      folder = build(Buffer.from(png,"base64"));
      await page.close();
    }
    for (const gl1 of [false,true]) {
      const {page, requests, errors} = await start(browser, folder, gl1);
      await layout(page);
      await platform(page);
      await loading(page, requests);
      const boxes = await rendering(page, gl1);
      assert.deepEqual(errors, []);
      assert.equal(requests.filter(f => f === "textures/atlas.png").length, 1);
      console.log(engine.name(), gl1 ? "WebGL1" : "WebGL2", "PASS", boxes);
      await page.close();
    }
    const preview = await browser.newPage();
    const requests = [];
    preview.on("request", r => { if (!r.url().startsWith("data:")) requests.push(r.url()); });
    const file = require("node:url").pathToFileURL(path.join(folder, "../Preview.html")).href;
    await preview.goto(file);
    await preview.waitForFunction(() => !!window.gfx, null, {timeout:3000});
    await preview.evaluate(async () => {
      await gfx.assets.preload({images:["atlas"],models:["prop_crate"]});
      window.draw = g => g.sprite3d("atlas",0,-.35,0,1,1,{uv:[0,0,.5,1]});
    });
    await preview.waitForFunction(() => {
      const gl = document.getElementById("gl-canvas").getContext("webgl2");
      const buf = new Uint8Array(4);
      gl.readPixels(gl.canvas.width/2,gl.canvas.height/2,1,1,gl.RGBA,gl.UNSIGNED_BYTE,buf);
      return buf[1] === 255 && gl.getError() === 0;
    }, null, {timeout:3000});
    assert.equal(await preview.locator("#err-box").textContent(), "");
    assert.deepEqual(requests, [file]);
    await preview.close();
    const {page} = await start(browser,folder,false,true);
    assert.match(await page.locator("#err-box").innerText(), /web\/test\.js/);
    assert.equal(await page.evaluate(() => typeof window.gfx), "undefined");
    return folder;
  } finally {
    await browser.close();
  }
}

(async () => {
  try {
    const folder = await run(chromium);
    await run(webkit, folder);
  } finally {
    fs.rmSync(project, {recursive:true, force:true});
  }
})().catch(err => { console.error(err); process.exitCode = 1; });
