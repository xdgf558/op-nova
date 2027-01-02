"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const {chromium,webkit} = require("playwright-core");
const html = process.argv[2] ? fs.readFileSync(process.argv[2], "utf8") : require("./build.cjs")();
const camp = require("../../examples/station-04/content/camp.json");
async function check(engine,mobile) {
  const browser = await engine.launch(mobile ? {} : {channel:"chrome"});
  try {
    const viewport=mobile?{width:390,height:844}:{width:1280,height:780};
    const p=await browser.newPage({viewport,hasTouch:mobile,isMobile:mobile});
    p.setDefaultTimeout(4000);
    const errors=[];
    p.on("pageerror",e=>errors.push(e.message));
    p.on("console",entry=>{if(entry.type()==="error")errors.push(entry.text())});
    const url="http://station.test/";
    await p.route("**/*",r=>r.request().url()===url?r.fulfill({contentType:"text/html",body:html}):r.abort());
    await p.goto(url);
    assert.deepEqual(errors,[]);
    assert.match(await p.textContent("#notice"),/通过/);
    assert.equal(await p.title(),"Station Cat · 地图工坊");
    assert.equal(await p.textContent(".logo div"),"Station Cat地图工坊");
    assert.ok(await p.evaluate(()=>{
      const img=document.querySelector(".logo img");
      return img.naturalWidth>0 && img.naturalWidth===img.naturalHeight && img.width===img.height &&
        img.closest(".logo").getBoundingClientRect().right<=document.querySelector("nav").getBoundingClientRect().left;
    }));
    assert.equal(await p.evaluate(()=>document.documentElement.scrollWidth),viewport.width);
    if(process.env.SHOTS)await p.screenshot({path:process.env.SHOTS+"-"+engine.name()+".png"});
    const click=s=>p.click(s);
    const dump=async()=>{
      await click("#json");
      const data=JSON.parse(await p.inputValue("#source"));
      await click("#dismiss");
      return data;
    };
    if(mobile)await click("#info-view");
    await p.selectOption("#packs","deep");
    assert.equal((await dump()).id,"deep");
    await p.selectOption("#packs","camp");
    assert.deepEqual(await dump(),camp);
    if(mobile)await click("#map-view");
    await click("#add");
    await p.locator("#field").scrollIntoViewIfNeeded();
    const {x,y,width:w,height:h}=await p.locator("#field").boundingBox();
    const scale=Math.min((w-42)/960,(h-44)/640);
    const at=(a,b)=>[x+w/2+(a-480)*scale,y+h/2+(b-320)*scale];
    if(mobile) {
      await p.tap("[data-tool=loot]");
      await p.touchscreen.tap(...at(420,220));
      await click("#info-view");
      assert.equal(await p.inputValue("#objects"),"points/0");
      await p.setInputFiles("#upload",{name:"bad.json",mimeType:"application/json",buffer:Buffer.from("{")});
      await p.waitForSelector("#notice.error",{state:"visible"});
      assert.ok(await p.isVisible("#inspector"));
      const download = p.waitForEvent("download");
      await click("#save");
      assert.equal((await download).suggestedFilename(),"camp.json");
      assert.ok(await p.isVisible("#notice"));
      assert.match(await p.textContent("#notice"),/已生成 camp\.json/);
      if(process.env.SHOTS)await p.screenshot({path:process.env.SHOTS+"-inspector.png"});
      const unresolved=await dump();
      unresolved.maps[0].points.find(o=>o.kind==="loot").ref="external";
      await p.setInputFiles("#upload",{name:"camp.json",mimeType:"application/json",buffer:Buffer.from(JSON.stringify(unresolved))});
      await p.waitForSelector("#notice.warn",{state:"visible"});
      assert.match(await p.textContent("#notice"),/external/);
      assert.ok(await p.isVisible("#inspector"));
      await click("#map-view");
      assert.ok(await p.isVisible("#field"));
      assert.ok(await p.isVisible("#notice.warn"));
    } else {
      const drag=async(a,b,c,d)=>{
        await p.mouse.move(...at(a,b));await p.mouse.down();
        await p.mouse.move(...at(c,d),{steps:4});await p.mouse.up();
      };
      await click("[data-tool=wall]");await drag(111,100,200,160);
      assert.deepEqual((await dump()).maps[1].blocks[0].rect,[110,100,200,160]);
      await drag(140,120,200,180);
      assert.equal(await p.inputValue("[name=c0]"),"170");
      await click("#undo");assert.equal(await p.inputValue("[name=c0]"),"110");
      await click("#redo");assert.equal(await p.inputValue("[name=c0]"),"170");
      await click("[data-tool=spawn]");await p.mouse.click(...at(200,180));
      assert.ok(await p.isVisible("#notice.error"));
      await click("[data-tool=marker]");await p.mouse.click(...at(420,220));
      await p.fill("[name=id]","signal");await click("#details .primary");
      assert.equal((await dump()).maps[1].points[0].id,"signal");
      await click("#remove");
      assert.equal((await dump()).maps[1].points.length,0);
      const download=p.waitForEvent("download");await click("#save");
      const pack=JSON.parse(fs.readFileSync(await (await download).path(),"utf8"));
      assert.deepEqual({...pack,maps:pack.maps.slice(0,1)},camp);
      pack.data={custom:{tag:"<标签>"}};
      pack.maps[1].name="回读";
      await p.setInputFiles("#upload",{name:"camp.json",mimeType:"application/json",buffer:Buffer.from(JSON.stringify(pack))});
      await p.waitForFunction(()=>document.querySelector("#maps").innerText.includes("回读"));
      assert.deepEqual(await dump(),pack);
      pack.maps[0].points.find(o=>o.kind==="loot").ref="external";
      const load=async()=>{
        await click("#json");await p.fill("#source",JSON.stringify(pack));await click("#apply");
      };
      await load();assert.match(await p.textContent("#notice.warn"),/external/);
      const dep={schema:1,id:"extras",rewards:[{id:"external",name:"信号箱",items:[{id:"aid",qty:1}]}]};
      await click("#json");await p.fill("#source",JSON.stringify(dep));await click("#apply");
      assert.match(await p.textContent("#notice"),/通过/);
      assert.deepEqual(await dump(),pack);
      pack.maps[1].spawn=[200,180];
      await load();assert.ok(await p.isVisible("#modal[open]"));
      await click("#dismiss");assert.deepEqual((await dump()).maps[1].spawn,[480,320]);
    }
    assert.deepEqual(errors,[]);
    console.log(engine.name(),"station-map OK");
  } finally {await browser.close()}
}
check(chromium,false).then(()=>check(webkit,true)).catch(e=>{console.error(e);process.exitCode=1});
