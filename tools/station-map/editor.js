"use strict";
(() => {
  const $ = id => document.getElementById(id);
  const canvas = $("field"), ctx = canvas.getContext("2d");
  const togglePanel = showInfo => {
    document.body.classList.toggle("inspecting",showInfo);
    $("map-view").setAttribute("aria-pressed",String(!showInfo));
    $("info-view").setAttribute("aria-pressed",String(showInfo));
  };
  $("map-view").onclick=()=>togglePanel(false);
  $("info-view").onclick=()=>togglePanel(true);
  const palette = {
    select:["选择","↖","#cce3d9"], spawn:["出生","◎","#94ed9b"],
    wall:["围墙","▥","#c9b99b"], building:["建筑","▤","#87bfb5"], rock:["岩石","⬟","#a9b6c3"],
    marker:["路标","◆","#cbb7fd"], portal:["传送","➜","#7bd6ff","maps"],
    npc:["人物","✚","#7cf2ca","npcs"], loot:["物资","▣","#ffd179","rewards"], enemy:["敌人","!","#ff866c","enemies"]
  };
  const isBlock = t => ["wall","building","rock"].includes(t);
  const link = t => t === "portal" ? "target" : "ref";
  const history = [], future = [];
  let state, tool = "select", drag, view;
  const packs = () => [state.pack,...state.others];
  const table = name => packs().flatMap(p=>p[name]||[]);
  const map = () => state.pack.maps[state.index];
  const snapshot = () => JSON.stringify(state);
  const dump = () => JSON.stringify(state.pack,null,2) + "\n";
  const selection = () => {
    const [type, index] = state.selected.split("/");
    return index == null ? null : map()[type][index];
  };
  function validate(pack,others=[]) {
    let warning = "";
    try {
      OPStation.catalog([pack,...others]);
    } catch (err) {
      // The catalog checks every field and every ID before resolving cross-pack links.
      const missing = /: unknown (maps|weapons|npcs|enemies|rewards) reference ([\w-]+)$/.exec(err.message);
      if (!missing) throw err;
      warning = "跨包引用 · " + missing[1] + "/" + missing[2] + " 等待解析。可单独保存，请在导出游戏时一同加载依赖包。";
    }
    if (!pack.maps?.length) throw Error("内容包中至少需要一张地图");
    for (const m of pack.maps) {
      if (m.bounds[2]-m.bounds[0] < .0001 || m.bounds[3]-m.bounds[1] < .0001)
        throw Error("画布的宽和高需至少为 0.0001");
    }
    return warning;
  }
  function explain(e) {
    return e.message.replace(/content\[0\]/,"内容包").replace("inside block","位置与障碍重叠")
      .replace("duplicate id","编号重复").replace("outside map bounds","位置超出地图")
      .replace("invalid id","编号须用英文字母开头，可含数字、连字符和下划线，最多 48 个字符")
      .replace("empty or inverted rectangle","左上坐标必须小于右下坐标")
      .replace("unknown field","不支持的字段，请将自定义属性写入 data");
  }
  function warning(msg, bad=false) {
    $("notice").className = bad ? "error" : msg ? "warn" : "";
    $("notice").textContent = msg || "地图校验通过 · 可以导出";
  }
  function remember(prev) {
    if (prev && prev !== snapshot()) {
      history.push(prev);
      if (history.length > 50) history.shift();
      future.length = 0;
    }
    refresh();
  }
  function edit(fn) {
    const prev = snapshot();
    try {
      fn();
      validate(state.pack,state.others);
    } catch(e) {
      state = JSON.parse(prev);
      refresh();
      $("issue").hidden = false;
      $("issue").textContent = explain(e);
      warning(explain(e),true);
      return false;
    }
    remember(prev);
    return true;
  }
  function restore(from,to) {
    if (!from.length || drag) return;
    to.push(snapshot());
    state = JSON.parse(from.pop());
    use("select");
    refresh();
  }
  $("undo").onclick = () => restore(history,future);
  $("redo").onclick = () => restore(future,history);
  function newId(prefix, items) {
    const ids = new Set(items.map(o=>o.id));
    let i=1;
    while (ids.has(prefix+i)) i++;
    return prefix+i;
  }
  $("add").onclick = () => edit(()=>{
    const maps=state.pack.maps, id=newId("zone",table("maps"));
    maps.push({id,name:"新区域 "+(maps.length+1),bounds:[0,0,960,640],spawn:[480,320],points:[],blocks:[]});
    state.index=maps.length-1;
    state.selected="map";
    use("select");
  });
  $("maps").onchange = () => { state.index=$("maps").selectedIndex;state.selected="map";use("select");refresh(); };
  $("objects").onchange = () => {state.selected=$("objects").value;use("select");refresh()};
  $("remove").onclick = () => edit(()=>{
    const [key,index] = state.selected.split("/");
    if (index != null) map()[key].splice(index,1);
    state.selected="map";
  });
  function properties() {
    const m=map(), obj=selection(), params=$("params");
    params.replaceChildren();
    const field=(node,label,name,value,type="text")=>{
      const row=document.createElement("label"), el=document.createElement("input");
      row.textContent=label;el.name=name;el.type=type;el.required=true;
      if(type==="number") el.step="any";
      el.value=value;row.append(el);node.append(row);
      return el;
    };
    const coords=a=>{
      const row=document.createElement("div");row.className="pair";
      params.append(row);
      const labels=a.length===4?["左 X","上 Y","右 X","下 Y"]:["横坐标 X","纵坐标 Y"];
      return a.map((n,i)=>field(row,labels[i],"c"+i,n,"number"));
    };
    $("remove").disabled=!obj;
    let commit;
    if(state.selected==="map"){
      const pid=field(params,"内容包编号","pack",state.pack.id);
      const id=field(params,"地图编号","id",m.id);
      const title=field(params,"地图名称","title",m.name);
      const bounds=coords(m.bounds);
      commit=()=>{
        state.pack.id=pid.value.trim();
        for(const zone of state.pack.maps) for(const p of zone.points)
          if(p.kind==="portal"&&p.target===m.id)p.target=id.value.trim();
        Object.assign(m,{id:id.value.trim(),name:title.value.trim(),bounds:bounds.map(e=>e.valueAsNumber)});
      };
    }else if(state.selected==="spawn"){
      const pos=coords(m.spawn);
      commit=()=>{m.spawn=pos.map(e=>e.valueAsNumber)};
    }else{
      const id=field(params,"对象编号","id",obj.id);
      const list=palette[obj.kind||"wall"][3], key=link(obj.kind);
      let ref;
      if(list){
        ref=field(params,obj.kind==="portal"?"目标地图编号":"关联编号 · "+list,key,obj[key]);
        const opts=document.createElement("datalist");opts.id="refs";
        for(const item of table(list)) opts.append(new Option(item.name,item.id));
        params.append(opts);ref.setAttribute("list","refs");
      }
      const pos=coords(obj.rect||[obj.x,obj.y]);
      commit=()=>{
        obj.id=id.value.trim();
        if(ref)obj[key]=ref.value.trim();
        const xy=pos.map(e=>e.valueAsNumber);
        if(obj.rect)obj.rect=xy;
        else [obj.x,obj.y]=xy;
      };
    }
    $("details").onsubmit=e=>{e.preventDefault();edit(commit)};
  }
  function refresh() {
    const m=map(), objs=$("objects");
    $("packs").replaceChildren(...packs().map(p=>{
      const option=new Option(p.maps?.length?p.id:p.id+" · 依赖",p.id);
      option.disabled=!p.maps?.length;
      return option;
    }));
    $("maps").replaceChildren(...state.pack.maps.map((o,i)=>new Option(o.name,i)));
    $("maps").selectedIndex=state.index;
    objs.replaceChildren(new Option("地图与边界","map"),new Option("出生点","spawn"));
    for(const key of ["blocks","points"])m[key].forEach((o,i)=>{
      objs.add(new Option(palette[o.kind||"wall"][0]+" · "+o.id,key+"/"+i));
    });
    objs.value=state.selected;
    $("meta").textContent="内容包  /  "+state.pack.id+"\n"+m.blocks.length+" 个障碍   ·   "+m.points.length+" 个点位\n修改会保留在本页，请及时导出。";
    $("issue").hidden=true;
    $("undo").disabled=!history.length;
    $("redo").disabled=!future.length;
    warning(validate(state.pack,state.others));
    properties();
    paint();
  }
  function use(t){
    tool=t;
    for(const btn of $("palette").children)btn.setAttribute("aria-pressed",btn.dataset.tool===t);
    $("hint").textContent=t==="select"?"拖动对象调整位置，点空白处编辑地图。也可从当前对象列表中选择。":
      isBlock(t)?"拖出矩形，松开后放置"+palette[t][0]+"。":"点地图放置"+palette[t][0]+"，再编辑属性。";
  }
  for(const [id,[name,symbol,color]] of Object.entries(palette)){
    const btn=document.createElement("button"),ico=document.createElement("i");
    btn.dataset.tool=id;ico.style.color=color;ico.textContent=symbol;ico.setAttribute("aria-hidden",true);
    btn.append(ico,name);btn.onclick=()=>use(id);$("palette").append(btn);
  }
  // Fit the world, including negative coordinates. Grid resolution stays stable
  // on resize so the same snap interval is used on phones and desktops.
  const clamp=(x,min,max)=>Math.max(min,Math.min(max,x));
  const round=x=>Number(x.toPrecision(11));
  function paint(){
    const m=map(), W=canvas.clientWidth, H=canvas.clientHeight;
    if(!W||!H)return;
    const ratio=Math.min(devicePixelRatio,2);
    if(canvas.width!==Math.round(W*ratio))canvas.width=Math.round(W*ratio);
    if(canvas.height!==Math.round(H*ratio))canvas.height=Math.round(H*ratio);
    ctx.setTransform(ratio,0,0,ratio,0,0);
    ctx.clearRect(0,0,W,H);
    const [l,t,r,b]=m.bounds,w=r-l,h=b-t;
    const scale=Math.min((W-42)/w,(H-44)/h);
    const x0=(W-scale*w)/2,y0=(H-scale*h)/2;
    const step=10**Math.floor(Math.log10(Math.max(w,h)/16));
    const screen=(x,y)=>[x0+(x-l)*scale,y0+(y-t)*scale];
    view={scale,x0,y0,step,screen};
    $("units").textContent="网格 "+step+"  ·  "+round(w)+" × "+round(h);
    const line=(x,y,X,Y,c,n=1)=>{
      ctx.strokeStyle=c;ctx.lineWidth=n;ctx.beginPath();ctx.moveTo(x,y);ctx.lineTo(X,Y);ctx.stroke();
    };
    const text=(str,x,y,c="#c0c0df",size=11)=>{
      ctx.textAlign="center";ctx.textBaseline="middle";ctx.fillStyle=c;
      ctx.font="bold "+size+"px monospace";ctx.fillText(str,x,y);
    };
    const box=(x,y,w,h,color,outline)=>{
      ctx.fillStyle=color;ctx.fillRect(x,y,w,h);
      if(outline){ctx.lineWidth=1.3;ctx.strokeStyle=outline;ctx.strokeRect(x,y,w,h)}
    };
    const [X,Y]=screen(r,b);
    box(x0,y0,w*scale,h*scale,"#191c37","#8279ab");
    for(let i=1;i*step<w;i++){
      const x=x0+i*step*scale;
      line(x,y0,x,Y,i%5?"#282c4c":"#383b62");
    }
    for(let i=1;i*step<h;i++){
      const y=y0+i*step*scale;
      line(x0,y,X,y,i%5?"#282c4c":"#383b62");
    }
    for(const x of [x0,X])for(const y of [y0,Y]){
      line(x,y,x+(x===x0?9:-9),y,"#dec2ff",2);line(x,y,x,y+(y===y0?9:-9),"#dec2ff",2);
    }
    text(l+" · "+t,x0+26,y0-12);
    text(r+" · "+b,X-30,Y+12);
    text("N ↑",X-12,y0-12,"#cec6ec");
    const label=(id,x,y)=>{
      if(!$("labels").checked)return;
      const s=id.length>16?id.slice(0,15)+"…":id;
      const width=s.length*6.6+8;
      x=clamp(x,width/2,W-width/2);y=clamp(y,9,H-10);
      box(x-width/2,y-8,width,16,"#0d0f21dd");
      text(s,x,y,"#e1e0f6");
    };
    function block(o,active){
      const [a,b,c,d]=o.rect,[x,y]=screen(a,b),u=(c-a)*scale,v=(d-b)*scale;
      const kind=o.kind||"wall",color=palette[kind][2];
      box(x+3,y+5,u,v,"#0b0a1ebb");
      box(x,y,u,v,color+"48",active?"#e2c5ff":color);
      ctx.save();ctx.beginPath();ctx.rect(x,y,u,v);ctx.clip();
      for(let j=-v;j<u;j+=11)line(x+j,y+v,x+j+v,y,color+"42");
      if(kind==="building"){
        line(x,y+v/2,x+u,y+v/2,color+"c7",2);
        line(x+u*.2,y,x+u*.2,y+v,color+"98",3);
      }
      ctx.restore();
      if(active)for(const xx of [x,x+u])for(const yy of [y,y+v])box(xx-3,yy-3,6,6,"#e2c5ff");
      if(o.id && (active||u>45))label(o.id,x+u/2,y+v/2);
    }
    const point=(id,type,x,y,active)=>{
      const [,symbol,c]=palette[type];
      const [px,py]=screen(x,y);
      const disc=(r,col)=>{ctx.beginPath();ctx.arc(px,py,r,0,Math.PI*2);ctx.fillStyle=col;ctx.fill()};
      if(active)disc(16,"#ffc36b");
      disc(14,"#0d1b19");disc(11,c);disc(9,"#0e1919");text(symbol,px,py,c,14);
      label(id,px,py+(py+36<H?23:-23));
    };
    m.blocks.forEach((o,i)=>block(o,state.selected==="blocks/"+i));
    if(drag?.rect)block(drag,true);
    m.points.forEach((o,i)=>point(o.id,o.kind,o.x,o.y,state.selected==="points/"+i));
    point("出生点","spawn",...m.spawn,state.selected==="spawn");
  }
  function xy(e,snap){
    const {left,top}=canvas.getBoundingClientRect();
    const [l,t,r,b]=map().bounds,{step,x0,y0,scale}=view;
    const axis=(px,a,z)=>{
      const v=px/scale;
      return clamp(round(a+(snap&&$("snap").checked?Math.round(v/step)*step:v)),a,z);
    };
    return [axis(e.clientX-left-x0,l,r),axis(e.clientY-top-y0,t,b)];
  }
  function hit([x,y]) {
    const m=map(), near=(u,v)=>Math.hypot(x-u,y-v)*view.scale<=15;
    if(near(...m.spawn))return "spawn";
    const p=m.points.findLastIndex(o=>near(o.x,o.y));
    if(p>=0)return "points/"+p;
    const b=m.blocks.findLastIndex(({rect:[l,t,r,b]})=>l<=x&&x<=r&&t<=y&&y<=b);
    return b<0?"map":"blocks/"+b;
  }
  canvas.onpointerdown=e=>{
    if(drag||e.button!==0)return;
    const p=xy(e,false),s=xy(e,true);
    if(tool==="select")state.selected=hit(p);
    if(tool==="select"&&state.selected==="map"){refresh();return}
    canvas.setPointerCapture(e.pointerId);
    drag={id:e.pointerId,s,tool,original:snapshot()};
    if(tool==="select"){
      const o=selection();
      drag.start=o?.rect||(!o?map().spawn:[o.x,o.y]);
    }
  };
  function move(e) {
    const [x,y]=xy(e,true);
    $("cursor").textContent="X "+x+"   Y "+y;
    if(!drag||drag.id!==e.pointerId)return;
    const [a,b]=drag.s;
    if(isBlock(drag.tool)){
      drag.rect=[Math.min(a,x),Math.min(b,y),Math.max(a,x),Math.max(b,y)];
    }else if(drag.tool==="select"){
      const [l,t,r=l,d=t]=drag.start;
      const [L,T,R,B]=map().bounds;
      const dx=clamp(x-a,L-l,R-r),dy=clamp(y-b,T-t,B-d),o=selection();
      if(o?.rect)o.rect=[round(l+dx),round(t+dy),round(r+dx),round(d+dy)];
      else if(!o)map().spawn=[round(l+dx),round(t+dy)];
      else Object.assign(o,{x:round(l+dx),y:round(t+dy)});
    }
    paint();
  }
  canvas.onpointermove=move;
  canvas.onpointerup=e=>{
    if(!drag||drag.id!==e.pointerId)return;
    move(e);
    const {original,tool:kind,rect}=drag;
    const moved=state;
    state=JSON.parse(original);drag=null;
    const [x,y]=xy(e,true);
    edit(()=>{
      if(kind==="select"){state=moved;return}
      if(kind==="spawn"){map().spawn=[x,y];state.selected="spawn";return}
      const m=map(), id=newId(kind,[...m.blocks,...m.points]);
      if(rect){
        if(rect[0]===rect[2]||rect[1]===rect[3])throw Error("拖出有宽度和高度的矩形");
        m.blocks.push({id,kind,rect});
        state.selected="blocks/"+(m.blocks.length-1);
      }else{
        const o={id,kind,x,y}, name=palette[kind][3];
        if(name)o[link(kind)]=table(name).find(item=>item!==m)?.id||"external";
        m.points.push(o);
        state.selected="points/"+(m.points.length-1);
      }
    });
    use("select");
  };
  canvas.onlostpointercapture=canvas.onpointercancel=e=>{
    if(drag&&drag.id===e.pointerId){state=JSON.parse(drag.original);drag=null;refresh()}
  };
  $("labels").onchange=paint;
  $("json").onclick=()=>{
    $("source").value=dump();$("problem").textContent="载入时按内容包编号替换，可撤销。";
    $("modal").showModal();
  };
  $("dismiss").onclick=()=>$("modal").close();
  function load(pack){
    const others=packs().filter(p=>p.id!==pack?.id);
    const before=snapshot();
    if(!pack?.maps?.length && !packs().some(p=>p.id===pack?.id && p.maps?.length)){
      const dependencies=[...others.slice(1),pack];
      validate(state.pack,dependencies);
      state.others=dependencies;
    }else{
      validate(pack,others);
      state={pack,others,index:0,selected:"map"};
    }
    use("select");
    remember(before);
  }
  $("packs").onchange=()=>load(packs().find(p=>p.id===$("packs").value));
  $("apply").onclick=()=>{
    try{load(JSON.parse($("source").value));$("modal").close()}
    catch(e){$("problem").textContent=explain(e)}
  };
  $("open").onclick=()=>$("upload").click();
  $("upload").onchange=async e=>{
    const f=e.target.files[0];e.target.value="";
    if(!f)return;
    try{
      if(f.size>4194304)throw Error("文件超过 4 MiB");
      load(JSON.parse(await f.text()));
    }catch(err){warning(explain(err),true)}
  };
  $("save").onclick=()=>{
    const msg=validate(state.pack,state.others);
    const a=document.createElement("a");
    a.href=URL.createObjectURL(new Blob([dump()],{type:"application/json"}));
    a.download=state.pack.id+".json";a.click();
    setTimeout(()=>URL.revokeObjectURL(a.href),30000);
    warning(msg);
    if(!msg)$("notice").textContent="已生成 "+a.download+" · 仅导出当前内容包";
  };
  document.addEventListener("keydown",e=>{
    if(drag||$("modal").open||e.target.matches("input,textarea,select"))return;
    if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="z"){
      e.preventDefault();(e.shiftKey?$("redo"):$("undo")).click();
    }else if(e.key==="Delete")$("remove").click();
  });
  const [pack,...others]=JSON.parse($("sample").textContent);
  validate(pack,others);state={pack,others,index:0,selected:"map"};use("select");refresh();
  new ResizeObserver(paint).observe(canvas);
})();
