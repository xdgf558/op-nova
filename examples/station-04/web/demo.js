"use strict";

// The game owns its inventory and checkpoints. No platform or payment is needed.
const stationDemo = (() => {
  const amber="#ffc363", paper="#f2f1db", mint="#84ebcb", ink="#0d1b20", muted="#abc2c0";
  const distance=(a,b)=>Math.hypot(a.x-b.x,a.y-b.y);
  const s={time:0,message:"",notice:0,flash:0,aim:0,saved:false,delay:0};
  let api, saves;
  function tell(message,duration=2.4) { s.message=message; s.notice=duration; }
  function fresh() {
    return {site:"camp",weapon:"carbine",hp:100,items:{rifle:20},taken:{},cleared:{},complete:false};
  }
  function init(g) {
    api=g.station;
    const valid=d=>d && ["camp","bunker4"].includes(d.site) && ["carbine","pulse"].includes(d.weapon)
      && Number.isFinite(d.hp) && d.hp>0 && d.hp<=100 && typeof d.complete==="boolean"
      && [d.items,d.taken,d.cleared].every(v=>v && typeof v==="object" && !Array.isArray(v))
      && Object.values(d.items).every(n=>Number.isSafeInteger(n) && n>=0)
      && [d.taken,d.cleared].every(table=>Object.values(table).every(v=>typeof v==="boolean"));
    const storage={getItem:k=>window.localStorage.getItem(k),setItem:(k,v)=>window.localStorage.setItem(k,v)};
    saves=api.saves({version:1,storage,key:"opnova.station04.signal",validate:valid,
      migrations:{0:d=>({...fresh(),...d,site:"camp"})}});
    try {
      const slot=saves.load();
      s.data=slot?.data || fresh();
      s.saved=!!slot;
    } catch {
      s.data=fresh();
      s.readOnly=true;
      tell("存档不可用，本次仅试玩，保留原存档");
    }
    enter(s.data.site);
  }
  function checkpoint() {
    if (s.readOnly) return;
    try { saves.save(s.data); s.saved=true; }
    catch { s.readOnly=true; tell("无法写入，保留原存档"); }
  }
  function enter(id) {
    s.world=api.world(id);
    const map=s.world.map;
    s.data.site=id;
    s.player={x:map.spawn[0],y:map.spawn[1]};
    s.path=[]; s.target=null; s.moving=false; s.flash=0; s.delay=0;
    s.soldiers=map.points.filter(p=>p.kind==="npc").map(spawn=>{
      const spec=api.catalog.get("npcs",spawn.ref);
      return {spawn,spec,actor:api.actor(spec,spawn)};
    });
    nextEnemy();
  }
  function tag(p) { return s.data.site+"."+p.id; }
  function nextEnemy() {
    const spawn=s.world.map.points.find(p=>p.kind==="enemy" && !s.data.cleared[tag(p)] &&
      (!p.data?.after || s.data.taken[s.data.site+"."+p.data.after]));
    if (!spawn) { s.enemy=null; return; }
    if (s.enemy?.spawn===spawn) return;
    const spec=api.catalog.get("enemies",spawn.ref);
    s.enemy={spawn,spec,hp:spec.hp,actor:api.actor(spec,spawn)};
  }
  function claim(ref) {
    const reward=api.catalog.get("rewards",ref);
    for(const item of reward.items) s.data.items[item.id]=(s.data.items[item.id] || 0)+item.qty;
    if (reward.weapon) s.data.weapon=reward.weapon;
  }
  function use(point) {
    const d=s.data;
    if(point.kind==="portal") {
      const to=s.world.portal(point.id);
      d.complete=to.id==="camp" && !!d.taken["bunker4.crate"];
      enter(to.id);
      tell(d.complete ? "撤离完成 · 脉冲步枪已入库" : to.name);
    } else if(point.kind==="npc") {
      const npc=s.soldiers.find(c=>c.spawn===point);
      const result=npc.actor.tick(.016,{world:s.world,target:s.player,interact:true,reach:64});
      npc.actor.tick(.016,{world:s.world});
      if(result.action) {
        d.hp=100;
        tell(npc.spec.name+" · "+result.action.text,4);
      }
    } else if(point.kind==="loot") {
      if(d.taken[tag(point)]) return tell("这只箱子已开过");
      d.taken[tag(point)]=true;
      claim(point.ref);
      tell(point.ref==="cargo" ? "获得脉冲步枪 · 12 发限量弹药" : "急救储备 · 绷带 +2");
      nextEnemy();
    }
    checkpoint();
  }
  function go(p,interactive) {
    s.notice=0;
    if(s.world.blocked(p.x,p.y)) return tell("点击空地或目标标记");
    const path=s.world.route(s.player,p);
    if(!path.length && distance(s.player,p)>.1) return tell("道路被阻断");
    s.path=path;
    s.target=interactive?p:null;
  }
  function walk(dt) {
    let budget=dt*185;
    s.moving=s.path.length>0;
    while(s.path.length && budget>0) {
      const p=s.path[0],a=s.player,dist=distance(p,a);
      s.aim=Math.atan2(p.x-a.x,p.y-a.y);
      if(dist<=budget) { s.player=p; s.path.shift(); budget-=dist; }
      else { s.player=s.world.move(a,(p.x-a.x)*budget/dist,(p.y-a.y)*budget/dist); break; }
    }
    if(s.target && distance(s.target,s.player)<46 && s.world.clear(s.target,s.player)) {
      const target=s.target;
      s.target=null; s.path=[]; use(target);
    }
  }
  function battle(dt) {
    s.flash=Math.max(0,s.flash-dt);
    s.delay=Math.max(0,s.delay-dt);
    const foe=s.enemy,d=s.data;
    if(!foe) return;
    const pos=foe.actor.tick(dt,{world:s.world,target:s.player});
    if(pos.action?.type==="attack") {
      d.hp=Math.max(0,d.hp-pos.action.damage);
      if(d.hp<=0) {
        d.hp=100; d.items.rifle=20; d.weapon="carbine";
        enter("camp"); tell("紧急后送 · 已返回哨站"); checkpoint(); return;
      }
    }
    let gun=api.catalog.get("weapons",d.weapon);
    if(!d.items[gun.ammo]) {
      d.weapon="carbine"; gun=api.catalog.get("weapons",d.weapon);
    }
    if(!s.delay && d.items[gun.ammo]>0 && distance(pos,s.player)<=gun.range && s.world.clear(s.player,pos)) {
      s.aim=Math.atan2(pos.x-s.player.x,pos.y-s.player.y);
      d.items[gun.ammo]--; s.delay=gun.cooldown; s.flash=.12; s.shot=pos;
      foe.hp-=gun.damage;
      if(foe.hp<=0) {
        d.cleared[tag(foe.spawn)]=true;
        if(foe.spec.reward) claim(foe.spec.reward);
        nextEnemy(); checkpoint();
      }
    }
  }
  function markers(view,ui) {
    return s.world.map.points.filter(p=>["loot","portal","npc"].includes(p.kind)).map(p=>{
      const pin=view.project(p,0), npc=p.kind==="npc", door=p.kind==="portal";
      const title=npc ? api.catalog.get("npcs",p.ref).name+" · 医疗" : door ?
        (p.target==="camp"?"返回哨站":"四号地堡") : s.data.taken[tag(p)]?"已开启":p.ref==="cargo"?"武器箱":"急救箱";
      const color=npc?mint:door?amber:paper;
      const below=p.id==="locker" || p.id==="return";
      const y=pin.y+(below?1:-1)*(ui*28+pin.scale*(below ? 0.7 : 1.28));
      const offset=npc && view.portrait ? -43*ui : 0;
      return {p,pin,x:pin.x+offset,y,title,color,w:(title.length*15+25)*ui,h:32*ui};
    });
  }
  function draw(g,view,marks,ui) {
    const W=g.width,H=g.height,d=s.data, camp=d.site==="camp", got=d.taken["bunker4.crate"];
    const narrow=W/H<1.1, u=ui;
    const text=(str,x,y,size,color=paper,align="left",weight=700)=>g.text(str,x,y,size*u,color,align,weight);
    const box=(x,y,w,h,c,r=5)=>g.rect(x,y,w,h,c,r*u);
    const gun=api.catalog.get("weapons",d.weapon);
    const at=view.project(s.player);
    let a=at;
    for(const p of s.path) {
      const b=view.project(p);
      g.line(a.x,a.y,b.x,b.y,"#ffecadac",2*u);
      g.circle(b.x,b.y,4*u,amber);
      a=b;
    }
    for(const m of marks) {
      const {p,pin,x,y,w,h,color,title}=m;
      const below=y>pin.y;
      g.line(x,y,pin.x,pin.y+(below?1:-1)*pin.scale*.51,color,1.5*u);
      const active=p===s.target;
      box(x-w/2,y-h/2,w,h,active?color:"#0a181df7");
      g.strokeRect(x-w/2,y-h/2,w,h,color,5*u,1.3*u);
      text(title,x,y,15,active?ink:color,"center");
    }
    if(s.enemy) {
      const p=view.project(s.enemy.actor.snapshot(),80);
      box(p.x-25*u,p.y,50*u,6*u,"#291e1f");
      box(p.x-25*u,p.y,50*u*s.enemy.hp/s.enemy.spec.hp,6*u,"#ff7157");
    }
    const pad=20*u, top=g.viewport.safeArea.top+pad;
    const low=H-g.viewport.safeArea.bottom-pad;
    const gap=narrow?22:0;
    const status=s.readOnly?"仅本次":s.saved?"已保存":"新任务";
    const accent=camp?amber:mint;
    // Top instrument strip and mission readout remain out of the playfield.
    g.gradient(0,0,W,top+98*u,"#07141bf5","#07141b00",90);
    for(let i=0;i<3;i++) {
      const x=pad+i*9*u, y=top;
      g.poly([x,y+27*u,x+6*u,y,x+12*u,y,x+6*u,y+27*u],accent);
    }
    text(camp?"17 号哨站":"四号地堡",pad+44*u,top+14*u,24);
    text("OP NOVA   /   0.4     ·     "+status,pad,top+49*u,12,muted);
    text("HP  "+d.hp,W-pad,top+11*u,17,mint,"right");
    box(W-pad-116*u,top+30*u,116*u,5*u,"#263e42");
    box(W-pad-116*u,top+30*u,116*u*d.hp/100,5*u,mint);
    const mission=d.complete?"回收成功":got?"带回脉冲步枪":camp?"进入四号地堡":"开启武器箱";
    const part=d.complete?3:got?2:camp?0:1;
    const panelY=low-(67+gap)*u;
    g.gradient(0,panelY-30*u,W,H-panelY+30*u,"#08151c00","#08151cfb",90);
    for(let i=0;i<3;i++) box(pad+i*30*u,panelY,24*u,4*u,i<=part?accent:"#3c5257");
    text(mission,pad,panelY+28*u,22,accent);
    text(gun.name+"  "+(d.items[gun.ammo]||0),W-pad,panelY+24*u,16,paper,"right");
    if (!narrow) text("零件 "+(d.items.scrap||0)+"    绷带 "+(d.items.bandage||0),W-pad,low-4*u,14,muted,"right");
    const tip=s.notice>0?s.message:d.complete?"点击这里再玩一次":"点标记自动前往 · 点击空地移动 · 遇敌自动开火";
    text(tip,pad,low-4*u,Math.min(14,(W-2*pad)/u/tip.length),d.complete?mint:muted);
    if (narrow) text("零件 "+(d.items.scrap||0)+"   绷带 "+(d.items.bandage||0),W-pad,panelY+45*u,12,muted,"right");
  }
  return function frame(dt,input,g) {
    if(!api) init(g);
    s.time+=dt; s.notice-=dt;
    const ui=Math.min(2,Math.max(1,685/g.viewport.cssWidth,540/g.viewport.cssHeight));
    let view=stationView(g,s.world.map);
    if(input.click) {
      const x=input.mx, y=input.my;
      if(s.data.complete && s.notice<=0 && y>g.height-55*ui && x<245*ui) {
        s.data=fresh(); enter("camp"); checkpoint(); s.notice=0;
      } else {
        const labels=markers(view,ui);
        const mark=labels.find(m=>Math.abs(x-m.x)<=m.w/2+6*ui && Math.abs(y-m.y)<=m.h/2+7*ui)
          || labels.find(m=>Math.hypot(x-m.pin.x,y-m.pin.y)<Math.max(19*ui,m.pin.scale));
        go(mark?.p || view.point(x,y),!!mark);
      }
    }
    const previous=s.world;
    walk(dt); battle(dt);
    if(previous!==s.world) view=stationView(g,s.world.map);
    stationScene(g,view,s,s.time);
    draw(g,view,markers(view,ui),ui);
  };
})();
