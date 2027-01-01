"use strict";

// Run actual generated pages on one private origin, including the standalone
// HTML. The network route rejects any attempt to leave the isolated fixture.
const { chromium, webkit } = require("playwright-core");
const { execFileSync } = require("node:child_process");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const bin = path.resolve(process.argv[2]);
const root = fs.mkdtempSync(path.join(os.tmpdir(), "nova-runtime-"));
const origin = "http://runtime.test/";
function cli(project, command, args) {
  return JSON.parse(execFileSync(bin, ["--project", project, command, ...(args ? [JSON.stringify(args)] : [])], {
    encoding:"utf8", env:{...process.env,OP_NOVA_HOME:path.join(root,"settings")},
  }));
}
function projects() {
  const a=path.join(root,"game"), b=path.join(root,"copy");
  const id=cli(a,"project",{op:"create",template:"station"}).manifest.projectId;
  const bank=path.join(a,"audio");
  fs.mkdirSync(bank,{recursive:true});
  // A quarter second of PCM silence. Both engines decode the exported bytes
  // offline. Media element interactions below use a deterministic recorder.
  const wave=Buffer.alloc(12044);
  wave.write("RIFF"); wave.writeUInt32LE(wave.length-8,4);
  wave.write("WAVEfmt ",8); wave.writeUInt32LE(16,16);
  wave.writeUInt16LE(1,20); wave.writeUInt16LE(1,22);
  wave.writeUInt32LE(24000,24); wave.writeUInt32LE(48000,28);
  wave.writeUInt16LE(2,32); wave.writeUInt16LE(16,34);
  wave.write("data",36); wave.writeUInt32LE(wave.length-44,40);
  for (const key of ["calm","__proto__","effect #2"]) fs.writeFileSync(path.join(bank,key+".wav"),wave);
  fs.writeFileSync(path.join(a,"scripts/main.js"), [
    'function frame(dt,input,g){',
    '  g.camera(0,8,10,0,0,0); g.box(0,0,0,1,1,1,"#ccc");',
    '  if (!g.isWeb) return;',
    '  g.rect(0,0,100,100,"#f67f12");',
    '  window.gfx=g; window.ticks=(window.ticks||0)+1;',
    '  if (window.endNow) {g.finish(true,"<b>回收完成</b>");g.finish(false,"wrong");}',
    '}',
  ].join("\n"));
  cli(a,"project",{op:"duplicate",destination:b});
  const build=p=>cli(p,"package",{target:"web"});
  const original=build(a), copy=build(b), play=cli(a,"preview").path;
  assert.deepEqual(fs.readFileSync(play),fs.readFileSync(original.preview));
  const meta=path.join(a,"nova.json");
  fs.writeFileSync(meta,JSON.stringify({...JSON.parse(fs.readFileSync(meta)),saveVersion:2}));
  const v2=build(a);
  return {key:"opnova.05."+id+".release.v1.script",
          files:{release:original.folder,copy:copy.folder,preview:play,v2:v2.folder}};
}
function recordAudio() {
  window.voices=[];
  window.Audio=class {
    constructor(src){this.src=src;this.paused=true;this.plays=0;voices.push(this);}
    async play(){this.paused=false;this.plays++;}
    pause(){this.paused=true;}
    removeAttribute(attr){if(attr==="src") this.src="";}
    load(){this.released=true;}
  };
}
async function checkAudio(page,inline) {
  assert.deepEqual(await page.evaluate(async()=>{
    const bytes=await (await fetch(window.OP_SCRIPT_ASSETS.audio.calm)).arrayBuffer();
    const sound=await new OfflineAudioContext(1,6000,24000).decodeAudioData(bytes);
    return [sound.numberOfChannels,sound.length,sound.sampleRate];
  }),[1,6000,24000]);
  assert.deepEqual(await page.evaluate(()=>{
    gfx.bgm("calm",0.6);
    return [gfx.capabilities.audio,voices[0].loop,voices[0].paused,gfx.sfx("calm")];
  }),[true,true,true,false]);
  await page.keyboard.press("ArrowUp");
  const result=await page.evaluate(()=>{
    const a=voices[0];
    const ok=[!a.paused, a.volume===0.6];
    gfx.bgm("calm"); ok.push(a.plays===1,!gfx.bgm("../calm"));
    gfx.setVolumes(0,0.6); ok.push(a.paused);
    gfx.bgm("__proto__");
    const b=voices[1];
    ok.push(a.released && b.paused && !b.plays);
    gfx.setVolumes(0.7); ok.push(!b.paused && b.volume===0.7);
    gfx.sfx("effect #2",0.5,2);
    const effect=voices[2];
    ok.push(effect.volume===0.3 && effect.playbackRate===2 && !effect.paused);
    const file=effect.src;
    gfx.setVolumes(undefined,0.4);
    ok.push(effect.volume===0.2,!gfx.sfx("../calm"));
    effect.onended();
    ok.push(effect.released && effect.paused);
    for(let i=0;i<16;i++) gfx.sfx("calm");
    ok.push(voices.filter(v=>!v.loop && !v.paused).length===12);
    window.dispatchEvent(new Event("blur"));
    ok.push(voices.every(v=>v.paused),!gfx.sfx("calm"));
    Object.defineProperty(document,"hidden",{configurable:true,value:true});
    document.dispatchEvent(new Event("visibilitychange"));
    window.dispatchEvent(new Event("focus"));
    ok.push(b.paused);
    delete document.hidden;
    document.dispatchEvent(new Event("visibilitychange"));
    ok.push(!b.paused);
    window.dispatchEvent(new PageTransitionEvent("pagehide",{persisted:true}));
    ok.push(b.paused);
    window.dispatchEvent(new PageTransitionEvent("pageshow",{persisted:true}));
    ok.push(!b.paused);
    gfx.bgm(); ok.push(b.paused && b.released);
    gfx.bgm("calm"); gfx.sfx("calm");
    return {ok,file};
  });
  assert(result.ok.every(Boolean),JSON.stringify(result.ok));
  if (inline) assert.match(result.file,/^data:audio\/wav;base64,/);
  else assert.equal(result.file,"./audio/effect%20%232.wav");
}
async function run(engine, {files,key}) {
  const mobile=engine===webkit;
  const browser=await engine.launch(mobile?{}:{channel:"chrome", args:["--enable-unsafe-swiftshader"]});
  try {
    const page=await browser.newPage({locale:mobile?"zh-CN":"en-US",hasTouch:mobile,
      viewport: mobile?{width:390,height:844}:{width:1100,height:704}});
    const errors=[];
    page.on("pageerror", e=>errors.push(e.message));
    await page.route("**/*", route=>{
      const url=route.request().url();
      if(url.startsWith("data:"))return route.continue();
      if(!url.startsWith(origin)) {errors.push(url);return route.abort();}
      const [kind,...parts]=new URL(url).pathname.split("/").slice(1);
      if (!Object.hasOwn(files,kind) || !parts.length ||
          parts.some(part=>!/^[A-Za-z0-9_-][A-Za-z0-9_.-]*$/.test(part))) return route.abort();
      const file=kind==="preview"?files[kind]:path.join(files[kind],...parts);
      if(!fs.statSync(file,{throwIfNoEntry:false})?.isFile())return route.abort();
      return route.fulfill({path:file});
    });
    await page.addInitScript(recordAudio);
    await page.addInitScript(()=>{
      window.addEventListener("nova:finish",e=>{ window.resultEvent=e.detail; });
      if(location.search==="?blocked") {
        Object.defineProperty(window,"localStorage",{get(){throw Error("Storage unavailable");}});
      }
    });
    async function open(name,query="") {
      await page.goto(origin+name+"/index.html"+query);
      await page.waitForFunction(()=>window.gfx || !document.querySelector("#err-box").hidden);
      assert.equal(await page.locator("#err-box").textContent(),"");
      return page.evaluate(()=>window.gfx.capabilities);
    }
    const load=()=>page.evaluate(()=>gfx.load("__proto__"));
    const save=n=>page.evaluate(n=>gfx.save("__proto__",{n}),n);
    const caps=await open("release");
    assert.equal(caps.mode,"release");
    assert.equal(caps.host,"web");
    assert.equal(caps.apiVersion,1);
    assert.equal(caps.saveVersion,1);
    assert(caps.persistentSaves && caps.station && caps.finish);
    await checkAudio(page,false);
    assert(await page.evaluate(()=>Object.isFrozen(gfx.capabilities)));
    assert.equal(await load(),null);
    assert(await save(7));
    assert.deepEqual(await page.evaluate(()=>[gfx.save("bad",undefined),gfx.save(" ","1"),
      gfx.save("n","x".repeat(262145)),gfx.save("循环",window)]),[false,false,false,false]);
    for(const [name,n] of [["preview",5],["copy",6],["v2",8]]) {
      const other=await open(name);
      assert.equal(other.mode,name==="preview"?"preview":"release");
      assert.equal(other.saveVersion,name==="v2"?2:1);
      assert.equal(await load(),null);
      assert(await save(n));
      await open(name);
      assert.equal(await load(),JSON.stringify({n}));
    }
    await open("release");
    assert.equal(await load(),'{"n":7}');
    assert.equal(await page.evaluate(()=>localStorage.getItem("opnova_v1___proto__")),null);
    // A different session published new bytes after this tab opened.
    await page.evaluate(key=>localStorage.setItem(key,'{"progress":"new"}'),key);
    assert.equal(await save(12),false);
    assert.equal(await page.evaluate(key=>localStorage.getItem(key),key),'{"progress":"new"}');
    await page.evaluate(key=>localStorage.setItem(key,'{broken'),key);
    assert.equal((await open("release")).persistentSaves,false);
    assert.equal(await save(13),false);
    assert.equal(await load(),'{"n":13}');
    assert.equal(await page.evaluate(key=>localStorage.getItem(key),key),'{broken');
    assert.equal((await open("release","?blocked")).persistentSaves,false);
    assert.equal(await save(14),false);
    assert.equal(await load(),'{"n":14}');
    await open("preview");
    await checkAudio(page,true);
    await page.evaluate(()=>{window.endNow=true;});
    const button=page.locator("#nova-result button");
    await button.waitFor({timeout:6000});
    assert(await page.evaluate(()=>voices.every(v=>v.released && v.paused) && !gfx.bgm("calm")));
    assert.match(await button.textContent(),mobile?/再玩一局/:/Play again/);
    assert.equal(await page.locator("#nova-result p").textContent(),"<b>回收完成</b>");
    assert.equal(await page.locator("#nova-result b").count(),0);
    const ticks=await page.evaluate(()=>window.ticks);
    const pixel=()=>page.evaluate(()=> {
      const hud=document.querySelector("#hud-canvas");
      return [hud.width,hud.height,...hud.getContext("2d").getImageData(6,6,1,1).data];
    });
    const snapshot=await pixel();
    assert.equal(snapshot.at(-1),255);
    assert.deepEqual(await page.evaluate(()=>window.resultEvent),{won:true,message:"<b>回收完成</b>"});
    for(const [width,height] of [[390,844],[844,390],[1100,704],[390,300]]) {
      await page.setViewportSize({width,height});
      await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
      const rect=await button.boundingBox();
      assert.deepEqual(await pixel(),snapshot,"the last frame must survive rotation");
      assert(rect && rect.x>=0 && rect.y>=0 && rect.y+rect.height<=height && rect.x+rect.width<=width);
      if(process.env.OP_NOVA_QA)await page.screenshot({path:path.join(process.env.OP_NOVA_QA,
        "runtime-"+(mobile?"zh":"en")+"-"+width+"x"+height+".png")});
    }
    assert.equal(await page.evaluate(()=>window.ticks),ticks);
    await Promise.all([page.waitForEvent("load"),button.click()]);
    await page.waitForFunction(()=>window.gfx);
    assert.equal(await load(),'{"n":5}');
    assert.deepEqual(errors,[]);
    console.log(engine.name(),"PASS saves, offline audio decode, gesture, volume, pause, release, restart");
  }finally{await browser.close();}
}
(async()=>{
  try{
    const data=projects();
    for(const engine of [chromium,webkit]) await run(engine,data);
  }finally{fs.rmSync(root,{recursive:true,force:true});}
})().catch(error=>{console.error(error);process.exitCode=1;});
