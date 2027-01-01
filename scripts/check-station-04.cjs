"use strict";

// End-to-end tests use genuine pointer input on the rendered labels. A fresh
// browser context and a private origin keep public services and saves isolated.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const {pathToFileURL} = require("node:url");
const {execFileSync} = require("node:child_process");
const {chromium, webkit} = require("playwright-core");
const bin = path.resolve(process.argv[2] || "target/release/op-nova");
const parent = fs.mkdtempSync(path.join(os.tmpdir(),"op-nova-station04-"));
let project;
const origin = "http://station.test/";
const shots = process.env.STATION_SHOTS;
let slot = "opnova.station04.signal";
const adjusted = process.argv.includes("--tuning");
if(adjusted) assert(process.argv.includes("--workbench"));

function build() {
  return JSON.parse(execFileSync(bin,["--project",project,"package",'{"target":"web"}'],{
    encoding:"utf8",env:{...process.env,OP_NOVA_HOME:path.join(project,".home")},
    stdio:["ignore","pipe","pipe"],
  }));
}
function sample() {
  const root = path.resolve(__dirname,"../examples/station-04");
  project = JSON.parse(execFileSync(bin,["--project",parent,"demo","station"],{
    encoding:"utf8",env:{...process.env,OP_NOVA_HOME:path.join(parent,".home")},
  })).project;
  for(const name of ["plan.json","web/demo.js","web/scene.js","web.json","game.md","dimension.txt",
                     "content/camp.json","content/bunker.json"]) {
    assert.deepEqual(fs.readFileSync(path.join(project,name)),fs.readFileSync(path.join(root,name)));
  }
  if (process.argv.includes("--workbench")) {
    const copy=path.join(parent,"Migrated station");
    const cli=(cmd,args)=>JSON.parse(execFileSync(bin,["--project",project,cmd,JSON.stringify(args)],{
      encoding:"utf8",env:{...process.env,OP_NOVA_HOME:path.join(parent,".home")},
    }));
    const meta=cli("project",{op:"upgrade",destination:copy});
    assert.equal(meta.format,"workbench");
    project=copy;
    cli("game",{op:"save",brief:"下一章，不改变游戏",dimension:"2D"});
    assert.equal(cli("game",{}).draftChanged,true);
    if(adjusted) {
      const file="content/bunker.json";
      const mapPath=path.join(project,file);
      const before=fs.readFileSync(mapPath);
      const item=cli("project",{op:"propose",kind:"balance",label:"测试潜伏者",edits:[
        {file,pointer:"/enemies/0/hp",before:70,after:100},
        {file,pointer:"/rewards/1/items/0/qty",before:4,after:6},
      ]});
      const comparison=cli("project",{op:"review",id:item.id});
      assert.deepEqual(fs.readFileSync(mapPath),before);
      assert.equal(comparison.fields.length,2);
      const result=cli("project",{op:"accept",id:item.id,expectedRevision:comparison.expectedRevision});
      assert.equal(result.changed,1);
      assert.equal(cli("project",{op:"history"}).snapshots[0].id,result.safetySnapshot);
      assert.equal(cli("project",{op:"proposals"}).items.length,0);
    }
    slot="opnova.05."+meta.manifest.projectId+".release.v1.station."+slot;
  }
  const manifest=path.join(project,"web.json");
  const pack=JSON.parse(fs.readFileSync(manifest));
  const preview=(...args)=>JSON.parse(execFileSync(bin,["--project",project,"preview",...args],{
    encoding:"utf8",env:{...process.env,OP_NOVA_HOME:path.join(parent,".home")},
  })).path;
  const play=preview(), editor=preview("map");
  assert.equal(play,path.join(project,".forge","Preview.html"));
  assert.equal(editor,path.join(project,".forge","StationMap.html"));
  assert(!fs.existsSync(path.join(project,"Builds")));
  fs.writeFileSync(manifest,JSON.stringify({...pack,content:["camp.json"]}));
  assert.throws(build, error => error.stderr.includes("bunker4"));
  fs.writeFileSync(manifest,JSON.stringify(pack));
  const game=build();
  assert.deepEqual(fs.readFileSync(play),fs.readFileSync(game.preview));
  assert.deepEqual(fs.readFileSync(editor),fs.readFileSync(game.mapEditor));
  assert(fs.existsSync(game.mapEditor));
  assert(!fs.existsSync(path.join(game.folder,"StationMap.html")));
  const html=fs.readFileSync(path.join(game.folder,"index.html"),"utf8");
  assert(html.indexOf("station.js")>0 && html.indexOf("station.js")<html.indexOf("scene.js"));
  assert(!fs.readFileSync(game.preview,"utf8").includes("src=\"./"));
  fs.writeFileSync(manifest,JSON.stringify({...pack,platform:"toy",scripts:["host.js",...pack.scripts]}));
  fs.writeFileSync(path.join(project,"web","host.js"),`
    window.toy={isSupport:async name=>name==="getChargeUnlock",
      getChargeUnlock:async ({minPrice})=>({status:"ok",data:{unlocked:minPrice<=600}})};
    const boot=window.__OP_NOVA_BOOT__;
    window.__OP_NOVA_BOOT__=(config,init)=>boot(config,g=>{window.api=g.station;return init(g);});`);
  const toy=build();
  fs.writeFileSync(manifest,JSON.stringify({...pack,scripts:["bad.js",...pack.scripts]}));
  fs.writeFileSync(path.join(project,"web","bad.js"),
    'window.__OP_NOVA_BOOT__=()=>window.started=true; throw new Error("bad");');
  return {game,toy,broken:build(),play:preview()};
}
async function check(engine,{game,toy,broken,play}) {
  const mobile=engine===webkit;
  const browser=await engine.launch(mobile ? {} : {channel:"chrome",args:["--enable-unsafe-swiftshader"]});
  try {
    const context=await browser.newContext({hasTouch:mobile, viewport:mobile?{width:390,height:844}:{width:1120,height:720}});
    const errors=[], external=[];
    const page=await context.newPage();
    const data=()=>page.evaluate(key=>JSON.parse(localStorage.getItem(key))?.data,slot);
    const clean=async()=>{
      assert.deepEqual(errors,[]);
      assert.deepEqual(external,[]);
      assert.equal(await page.locator("#err-box").textContent(),"");
    };
    let folder=game.folder;
    page.on("pageerror",e=>errors.push(e.message));
    await page.context().route("**/*",route=>{
      const url=route.request().url();
      if(url.startsWith("file:") || url.startsWith("data:")) return route.continue();
      if(!url.startsWith(origin)) { external.push(url); return route.abort(); }
      const name=url.slice(origin.length) || "index.html";
      return route.fulfill({path:path.join(folder,name)});
    });
    await page.context().addInitScript(()=>{
      const proto=CanvasRenderingContext2D.prototype, clear=proto.clearRect, draw=proto.fillText;
      window.labels={};
      proto.clearRect=function(...args){
        if(this.canvas.id==="hud-canvas") window.labels={};
        return clear.apply(this,args);
      };
      proto.fillText=function(str,x,y,...args) {
        if(this.canvas.id==="hud-canvas") {
          const m=this.getTransform(), rect=this.canvas.getBoundingClientRect();
          window.labels[str]=[rect.left+x*m.a*rect.width/this.canvas.width,rect.top+y*m.d*rect.height/this.canvas.height];
        }
        return draw.call(this,str,x,y,...args);
      };
    });
    const wait=async label=>{
      try { await page.waitForFunction(l=>window.labels[l],label,{timeout:12000}); }
      catch(err) {
        throw new Error("Expected "+label+": "+JSON.stringify(await page.evaluate(()=>[
          Object.keys(window.labels),document.getElementById("err-box")?.textContent])),{cause:err});
      }
    };
    const touch=async label=>{
      await wait(label);
      const [x,y]=await page.evaluate(l=>window.labels[l],label);
      assert(x>=0 && x<page.viewportSize().width && y>=0 && y<page.viewportSize().height);
      if(mobile) await page.touchscreen.tap(x,y);
      else await page.mouse.click(x,y);
    };
    const capture=async name=>{
      if(shots) await page.screenshot({path:path.join(shots,engine.name()+"-"+name+".png")});
    };
    await page.goto(pathToFileURL(game.mapEditor).href);
    assert.match(await page.textContent("#notice"),/通过/);
    assert.deepEqual(errors,[]);
    await page.goto(origin);
    await wait("进入四号地堡");
    await capture("camp");
    let stale;
    if (process.argv.includes("--workbench")) {
      stale=await page.context().newPage();
      await stale.goto(origin);
      await stale.waitForFunction(()=>window.labels["叶青 · 医疗"],null,{timeout:15000});
      await page.bringToFront();
    }
    await touch("叶青 · 医疗");
    await page.waitForFunction(()=>Object.keys(window.labels).some(l=>l.includes("电梯恢复供电")),null,{timeout:6000});
    await touch("急救箱"); await wait("已开启");
    assert.equal((await data()).items.bandage,2);
    if (stale) {
      const checkpoint=await data();
      await stale.bringToFront();
      const [x,y]=await stale.evaluate(()=>window.labels["叶青 · 医疗"]);
      if (mobile) await stale.touchscreen.tap(x,y);
      else await stale.mouse.click(x,y);
      await stale.waitForFunction(()=>Object.keys(window.labels).some(
        l=>l.includes("仅本次") || l.includes("已保存") || l.includes("无法写入")),null,{timeout:10000});
      await stale.close();
      await page.bringToFront();
      assert.deepEqual(await data(),checkpoint,"a stale Station page must preserve the new checkpoint");
      console.log(engine.name(),"PASS stale tab cannot overwrite the newer inventory");
    }
    await touch("四号地堡"); await wait("开启武器箱");
    await capture("bunker");
    await touch("武器箱"); await wait("带回脉冲步枪");
    const chest=await data();
    assert.equal(chest.weapon,"pulse"); assert.equal(chest.items.pulseCell,12);
    if(adjusted) {
      // With 100 HP the first guard may still be alive when the rifle is
      // picked up. Wait for both fights instead of relying on a frame count.
      assert([0,6].includes(chest.items.scrap||0));
      await page.waitForFunction(key=>JSON.parse(localStorage.getItem(key))?.data?.items?.scrap===12,
        slot,{timeout:30000});
    } else assert.equal(chest.items.scrap,4);
    await touch("返回哨站"); await wait("回收成功"); await clean();
    const result=await data();
    assert.equal(result.site,"camp"); assert.equal(result.complete,true);
    assert.equal(result.items.scrap,adjusted?12:8);
    if(adjusted) {
      assert(result.cleared["bunker4.sentinel"]&&result.cleared["bunker4.reinforcement"]);
      assert(result.items.pulseCell<=9 && result.items.pulseCell>=6);
      assert((20-result.items.rifle)*24+(12-result.items.pulseCell)*42>=200);
    } else assert.equal(result.items.pulseCell,10);
    if(adjusted) console.log(engine.name(),"PASS accepted map edits changed combat and loot",result.items.scrap,result.items.pulseCell);
    await page.reload(); await wait("回收成功");
    await touch("已开启"); await wait("这只箱子已开过");
    assert.deepEqual(await data(),result);
    await page.setViewportSize({width:390,height:350});
    await page.waitForFunction(()=>innerWidth===390 && innerHeight===350);
    await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
    await capture("half"); await clean();
    const future=JSON.stringify({version:256,data:{}});
    await page.evaluate(([k,v])=>localStorage.setItem(k,v),[slot,future]);
    await page.reload(); await wait("进入四号地堡");
    await touch("急救箱"); await wait("已开启");
    assert.equal(await page.evaluate(k=>localStorage.getItem(k),slot),future);
    await page.goto(pathToFileURL(game.preview).href);
    await wait("进入四号地堡"); await touch("四号地堡"); await wait("开启武器箱");
    await clean();
    await page.route(origin+"station.js",route=>route.abort());
    await page.goto(origin);
    await page.waitForSelector("#err-box:not([hidden])",{timeout:5000});
    assert.match(await page.locator("#err-box").textContent(),/station.js/);
    await page.unroute(origin+"station.js");
    folder=toy.folder;
    await page.goto(origin+"index.html");
    await wait("进入四号地堡");
    const statuses=await page.evaluate(async()=>{
      const check=async n=>(await api.power.check(n)).status;
      const s=[await check(600),await check(3000)];
      window.toy.getChargeUnlock=()=>new Promise(resolve=>window.finish=resolve);
      const pending=check(600);
      while(!window.finish) await new Promise(r=>requestAnimationFrame(r));
      window.toy={};window.finish({status:"ok",data:{unlocked:true}});
      return [...s,await pending,await check(600)];
    });
    assert.deepEqual(statuses,["unlocked","locked","invalidated","unsupported"]);
    await clean();
    folder=broken.folder;
    for (const url of [origin,pathToFileURL(play).href]) {
      await page.goto(url);
      await page.waitForSelector("#err-box:not([hidden])",{timeout:5000});
      assert.match(await page.locator("#err-box").textContent(),/web\/bad\.js/);
      assert.equal(await page.evaluate(()=>!!window.started),false);
    }
    console.log(engine.name(),"PASS conversation, loot, pursuit, extraction, checkpoint, future save, offline preview, mock SDK replacement");
  } finally { await browser.close(); }
}
(async()=>{
  try {
    const builds=sample();
    for(const engine of [chromium,webkit]) await check(engine,builds);
  } finally { fs.rmSync(parent,{recursive:true,force:true}); }
})().catch(e=>{console.error(e);process.exitCode=1;});
