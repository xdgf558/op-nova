"use strict";

// Map coordinates stay in pixels. Only this view converts them to 3D units.
function stationView(g, map) {
  const [l,t,r,b] = map.bounds;
  const u = 40, X = x => (x-(l+r)/2)/u, Z = y => (y-(t+b)/2)/u;
  const width = r-l, height = b-t;
  const portrait = g.height > g.width * 1.1;
  const across = (portrait ? height : width)/u, along = (portrait ? width : height)/u;
  const depth = Math.max(across*g.height/g.width/.94, along*.85/.76) * 1.74 + along*.27;
  const tilt = .54, dy = Math.sqrt(1-tilt*tilt);
  g.camera(portrait ? -tilt*depth : 0, dy*depth, portrait ? 0 : tilt*depth, 0,0,0,32);
  return {
    portrait,
    project: (p,h=0) => g.project(X(p.x),h/u,Z(p.y)),
    point(x,y) {
      const v = g.unprojectY(x,y);
      return {x:v.x*u+(l+r)/2,y:v.z*u+(t+b)/2};
    },
    box: (x,y,h,w,d,z,c,yaw=0,pitch=0,roll=0) =>
      g.box(X(x),h/u,Z(y),w/u,z/u,d/u,c,yaw,pitch,roll),
    drum: (x,y,h,r,z,c) => g.cylinder(X(x),h/u,Z(y),r/u,z/u,c),
    sphere: (x,y,h,r,c) => g.sphere(X(x),h/u,Z(y),r/u,c),
  };
}

function stationScene(g, view, state, time) {
  const {world, player, soldiers, enemy, data, moving, aim} = state;
  const {box,drum,sphere,project} = view;
  const {id,bounds:[l,t,r,b]} = world.map, deep = id === "bunker4";
  const steel = "#374b54", iron = "#1c2b32", sand = "#b09870", orange = "#ffa437";
  const mint = "#5affce", white = "#f9f4d3", hot = "#ff5346";
  const cx=(l+r)/2, cy=(t+b)/2, width=r-l, height=b-t;
  g.light(-.53,.84,.38,.64,deep ? "#07131e" : "#101d22",0);
  // Inset floor, colored cable trenches, edge lights and landing markings.
  box(cx,cy,-20,width+14,height+14,36,iron);
  const tiles = deep ? ["#3b515c","#405766","#435c65"] : ["#948064","#9c8666","#978064"];
  const nx=Math.min(16,Math.ceil(width/115)), ny=Math.min(12,Math.ceil(height/100));
  for (let i=0;i<nx;i++) for (let j=0;j<ny;j++) {
    box(l+(i+.5)*width/nx,t+(j+.5)*height/ny,-3,width/nx-1,height/ny-1,6,tiles[(i*i+j*2+i*j)%3]);
  }
  for (const y of [t+45,b-46]) {
    box(cx,y,.3,width,22,1,deep?"#223740":"#807058");
    for (let i=0;i<15;i++) box(l+(i+.5)*width/15,y,1,26,3,1,deep?"#72cabb":"#cebb8e");
  }
  for (const x of [l,r]) {
    box(x,cy,5,9,height+8,10,steel);
    for(let j=0;j<=6;j++) {
      const y=t+height*j/6;
      box(x,y,13,17,17,28,iron);
      box(x,y,29,12,12,5,deep ? mint : orange);
    }
  }
  for (const y of [t,b]) {
    box(cx,y,6,width,9,12,steel);
    for(let i=0;i<8;i++) box(l+(i+.5)*width/8,y,14,48,8,4,i%2 ? iron : orange);
  }
  for (const wall of world.map.blocks) {
    const [x0,y0,x1,y1]=wall.rect, x=(x0+x1)/2, y=(y0+y1)/2, w=x1-x0,d=y1-y0;
    box(x+4,y+4,1,w+8,d+8,2,deep?"#25333a":"#675d49");
    if (wall.kind==="rock") {
      box(x,y,17,w*.78,d*.87,35,"#60594b",.15,.17,.15);
      box(x-13,y+8,14,w*.55,d*.6,30,"#93816a",.5,.1,-.32);
    } else if (wall.kind!=="building") {
      const tall=d>w;
      box(x,y,16,w,d,31,iron);
      box(x,y,33,w+1,d+1,6,deep?"#657e87":"#c3aa76");
      const n=Math.ceil(Math.max(w,d)/46);
      for (let i=0; i<n; i++) {
        const q=(i+.5)/n-.5;
        box(x+(tall?0:q*w),y+(tall?q*d:0),37,tall?w:14,tall?14:d,3,i%2?orange:steel);
      }
    } else if (wall.id==="infirmary") {
      // Folding canvas shelter on a low corrugated platform.
      box(x,y,22,w-6,d-7,44,"#536656");
      for (const sign of [-1,1]) {
        box(x,y+sign*d/4,56,w+2,d*.56,7,"#829069",0,sign*.36);
        for (const delta of [-.40,.40]) box(x+delta*w,y+sign*d/4,60,6,d*.56,4,iron,0,sign*.36);
      }
      box(x,y,69,w+4,7,6,sand);
      box(x,y1-1,25,42,9,49,iron);
      box(x,y-1,74,44,13,5,white);
      box(x,y-1,74,13,44,5,white);
      for (const i of [-1,1]) box(x+i*27,y1,44,8,8,10,mint);
    } else if (deep && wall.id!=="pump") {
      box(x,y,9,w,d,17,iron);
      for(const i of [-1,1]) {
        const tx=x+i*w*.23, size=Math.min(w*.198,d*.36);
        drum(tx,y,47,size,65,steel);
        drum(tx,y,63,size+1,10,"#82c9c7");
        drum(tx,y,81,size+2,9,iron);
        drum(tx,y,88,size*.8,5,"#5994a6");
        drum(tx,y,91,size*.5,5,"#46e4e2");
        drum(tx,y,94,size*.34,3,iron);
      }
    } else {
      const color = deep ? "#416482" : wall.id==="radio" ? "#476165" : "#a95f33";
      box(x,y,24,w,d,48,color);
      for (let k=0;k<7;k++) box(x+(k-3)*w/8,y,50,5,d,5,steel);
      for (const i of [-1,1]) {
        box(x+i*(w/2-4),y,27,8,d+2,54,iron);
        box(x,y+i*(d/2-2),51,w,6,6,steel);
      }
      if (wall.id==="radio") {
        drum(x,y,59,30,14,iron);
        drum(x,y,108,5,100,steel);
        for(let j=0;j<3;j++) box(x,y,100+j*23,65-j*13,5,4,white,.4);
        sphere(x,y,165,7,Math.sin(time*5)>0?hot:"#9e3030");
        box(x-51,y1-1,36,38,6,8,mint);
      } else {
        box(x,y,55,w*.56,d*.55,7,iron);
        for(let i=-2;i<=2;i++) box(x+i*w*.095,y,60,5,d*.38,3,sand);
      }
    }
  }
  const pulse = (Math.sin(time*4)+1)/2;
  for (const p of world.map.points) {
    const {x,y,kind} = p;
    if (kind==="portal") {
      drum(x,y,2,45,6,iron);
      drum(x,y,6,38,4,orange);
      drum(x,y,9,33,4,steel);
      for(const s of [-1,1]) {
        box(x+s*42,y-23,37,12,15,74,iron);
        box(x+s*42,y-16,47,6,5,45,orange);
      }
      box(x,y-23,77,102,16,13,steel);
      box(x,y-23,85,54,8,5,orange);
      const pt=project(p,13);
      g.ring(pt.x,pt.y,pt.scale*(1.14+pulse*.23),"#ffbf6790",2);
    } else if(kind==="loot") {
      const open = !!data.taken[id+"."+p.id];
      box(x,y,15,48,34,30,iron);
      box(x,y,31,51,36,7,open?steel:"#e09940",0,open ? .35 : 0);
      for(const j of [-1,1]) box(x+j*16,y,18,5,38,35,steel);
      box(x,y,36,17,6,3,open?iron:mint);
    }
  }
  function trooper(p,coat,heading,walk,hostile=false) {
    const {x,y}=p, dy=walk ? Math.sin(time*17) : 0;
    const sx=Math.sin(heading),sy=Math.cos(heading);
    function part(side,f,h,w,d,z,c) {
      box(x+sy*side+sx*f,y-sx*side+sy*f,h,w,d,z,c,heading);
    }
    drum(x,y,2,19,2,"#333839");
    for (const s of [-1,1]) {
      part(7*s,s*dy*7,11+Math.max(0,dy*s)*3,11,15,16,iron);
      part(14*s,3,32,9,15,16,coat);
    }
    part(0,0,30,23,19,27,coat);
    part(0,-11,33,18,8,19,"#39434a");
    part(0,2,44,17,15,12,iron);
    part(0,10,47,18,4,6,hostile?hot:mint);
    part(0,0,55,23,24,12,hostile?"#a54039":coat);
    part(0,0,61,5,19,2,white);
    if (!hostile && coat!==white) {
      part(-12,18,33,7,34,8,iron);
      part(-12,34,33,8,6,9,data.weapon==="pulse"?mint:orange);
    }
  }
  for(const npc of soldiers) trooper(npc.spawn,white,.9,false);
  if (enemy && enemy.hp>0) {
    const p=enemy.actor.snapshot();
    trooper(p,"#a7433f",Math.atan2(player.x-p.x,player.y-p.y),p.state==="chase",true);
  }
  trooper(player,orange,aim,moving);
  const me=project(player,3);
  g.ring(me.x,me.y,Math.max(13,me.scale*.67),"#ffe2a1",2.4);
  if (state.flash>0 && state.shot) {
    const a=project(player,34), q=project(state.shot,32);
    g.line(a.x,a.y,q.x,q.y,"#ffdc8e",3);
    g.glow(q.x,q.y,30,"#ff9e51a8");
  }
}
