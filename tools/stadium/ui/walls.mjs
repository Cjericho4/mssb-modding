// The wall of the open park: its points, its drawings, and the private copy. The program does all of the measuring and checking.
const FEET=3.28084;
const AREAS=[["This point",null],["Left field",[-90,-15]],["Center field",[-15,15]],["Right field",[15,90]],["The whole wall",[-90,90]]];
const GROUND={1:"w-ground",6:"w-dirt",7:"w-pit",8:"w-pit",9:"w-rough",10:"w-water"};
const ORIGINAL="Original wall";

const near=(a,b)=>Math.abs(a-b)<0.005;
const tidy=v=>Math.round(v*100)/100;
const feet=units=>Math.round(units*FEET)+" ft";
const clamp=(v,low,high)=>Math.min(high,Math.max(low,v));

/** Height and move of a point, from the changes or as in the original. */
export const valueOf=(p,changes)=>changes.get(p.number) ?? [p.top,0];
/** Where a point stands after a move toward home. */
export const placeOf=(p,inward)=>({x:p.x-p.x/p.away*inward,z:p.z-p.z/p.away*inward});

/** New changes after giving one point, or a whole part of the field, a height or a move. Others stay within their own limits. */
export function spread(points,changes,picked,area,{top,inward}) {
  const next=new Map(changes);
  for (const p of points) {
    if (p!==picked && !(area && p.angle>=area[0] && p.angle<=area[1])) continue;
    const [oldTop,oldIn]=valueOf(p,changes);
    const value=[top===undefined ? oldTop : tidy(clamp(top,p.low,p.high)),inward===undefined ? oldIn : tidy(clamp(inward,p.out,p.near))];
    if (near(value[0],p.top) && near(value[1],0)) next.delete(p.number); else next.set(p.number,value);
  }
  return next;
}

/** The old field layout's wall, given as its own points, read off at the points of the new wall. */
export function fromStudy(points,study) {
  const next=new Map();
  for (const p of points) {
    const [run,t]=p.at,same=study.filter(q=>q.run===run).concat(study.filter(q=>q.run===run+1 && q.t===0).map(q=>({...q,run,t:1})));
    const after=same.findIndex(q=>q.t>=t-0.002);
    if (after<0) continue;
    const b=same[after],a=same[Math.max(0,after-1)],k=b.t===a.t ? 1 : clamp((t-a.t)/(b.t-a.t),0,1);
    const mix=(x,y)=>x+(y-x)*k;
    const value=[tidy(clamp(mix(a.height,b.height),p.low,p.high)),tidy(clamp(mix(a.inward,b.inward),p.out,p.near))];
    if (!near(value[0],p.top) || !near(value[1],0)) next.set(p.number,value);
  }
  return next;
}

export function wallTools({$,el,call,say,safely,dialog,browser,download,view,rail,noted}) {
  let info=null,changes=new Map(),name=ORIGINAL,picked=0,area=AREAS[0],shape=null,past=[],future=[],on=false,saved="",asking=false,again=false;
  const svg=(tag,props={},...kids)=>{
    const n=document.createElementNS("http://www.w3.org/2000/svg",tag);
    for (const [k,v] of Object.entries(props)) if (typeof v==="function") n.addEventListener(k,v); else n.setAttribute(k,v);
    n.append(...kids);
    return n;
  };
  const list=()=>[...changes].map(([i,[top,inward]])=>[i,top,inward]).sort((a,b)=>a[0]-b[0]);
  const isChanged=()=>changes.size>0;
  const point=()=>info?.points[picked];
  const mark=()=>JSON.stringify([info?.park,list()]);

  /** Take new values. `step` false keeps a drag as one step to undo. */
  function set(next,title,step=true) {
    if (step) {past.push([changes,name]);if (past.length>200) past.shift();}
    future=[];changes=next;
    if (title) name=title;
    else if (!changes.size) name=ORIGINAL;
    else if (name===ORIGINAL || info.examples.some(e=>e.name===name)) name="My wall";
    noted();draw();ask();
  }
  function back(from,to) {
    const last=from.pop();
    if (!last) return;
    to.push([changes,name]);[changes,name]=last;
    noted();draw();ask();
  }
  const undo=()=>back(past,future),redo=()=>back(future,past);

  /** Ask for the real shape and the full check. While one answer is on its way, only the newest wall waits. */
  async function ask() {
    if (asking) {again=true;return;}
    asking=true;
    try {
      do {
        again=false;
        const from=info,mine=mark();
        const answer=await call("shape",{park:from.park,points:list()});
        if (from!==info) {again=on || again;continue;}
        if (mine===mark()) {shape={...answer,mine};paint();}
        else if (!again) again=true;
      } while (again);
    } catch(e) {say(e.message);} finally {asking=false;}
  }
  const fresh=()=>shape && shape.mine===mark();

  async function load(park,points=null,title=null) {
    const next=await call("walls",{park});
    info=next;changes=new Map((points ?? []).map(([i,top,inward])=>[i,[top,inward]]));
    name=title ?? ORIGINAL;
    // Begin at the first changed point, or in center field.
    picked=info.points.findIndex(p=>changes.has(p.number));
    if (picked<0) picked=info.points.reduce((best,p,i)=>Math.abs(p.angle)<Math.abs(info.points[best].angle) ? i : best,0);
    past=[];future=[];shape=null;saved=mark();build();
    // Nothing of the last park's wall may stay in the picture.
    view().wall([]);marks();
    draw();
    if (isChanged() || on) await ask();
  }

  // ---- The two drawings ------------------------------------------------------------------------------------
  let above=null,ahead=null;
  const TOP={x:-74,z:112,w:148,h:84};
  const SIDE={w:470,h:230,left:24,floor:212};
  const across=angle=>SIDE.left+(SIDE.w-SIDE.left-8)*(angle+54)/108;
  const tallest=()=>Math.max(8,...info.points.map(p=>p.high),...info.original.map(c=>c.top))+2;
  const up=height=>SIDE.floor-height*(SIDE.floor-14)/tallest();
  const angleOf=(x,z)=>Math.atan2(x,z)*180/Math.PI;
  const flat=(x,z)=>[(x-TOP.x).toFixed(2),(TOP.z-z).toFixed(2)];

  function build() {
    const ground=[];
    let last=null;
    for (const [kind,s] of info.field) {
      const look=GROUND[kind] ?? "w-stone";
      const d=`M${flat(s[0],s[1])}L${flat(s[2],s[3])}L${flat(s[4],s[5])}Z`;
      if (last?.look===look) last.d+=d; else ground.push(last={look,d});
    }
    const ring=units=>svg("path",{class:"w-ring",d:"M"+Array.from({length:23},(_,i)=>{
      const a=(i*4.5-49.5)*Math.PI/180;return flat(units*Math.sin(a),units*Math.cos(a));}).join("L")});
    const line=svg("g"),dots=svg("g");
    above={svg:svg("svg",{viewBox:`0 0 ${TOP.w} ${TOP.h}`,preserveAspectRatio:"xMidYMid meet",role:"group","aria-label":"The wall from above"},
      ...ground.map(g=>svg("path",{class:g.look,d:g.d})),
      ...[60,80,100].flatMap(u=>[ring(u),svg("text",{class:"w-text","font-size":2.6,"text-anchor":"middle",x:-TOP.x,y:TOP.z-u+3.6},feet(u))]),line,dots),line,dots};
    const wall=svg("g"),handles=svg("g"),grid=[];
    for (let h=0;h<tallest()-0.5;h+=4) grid.push(svg("line",{x1:SIDE.left,x2:SIDE.w,y1:up(h),y2:up(h),stroke:"#2e3949"}),
      svg("text",{class:"w-text","font-size":11,x:4,y:up(h)+4},String(h)));
    for (const [a,text] of [[-45,"Left pole"],[45,"Right pole"]]) grid.push(svg("line",{class:"w-pole",x1:across(a),x2:across(a),y1:10,y2:SIDE.floor}),
      svg("text",{class:"w-text","font-size":11,"text-anchor":a<0 ? "start" : "end",x:across(a)+(a<0 ? 5 : -5),y:18},text));
    ahead={svg:svg("svg",{viewBox:`0 0 ${SIDE.w} ${SIDE.h}`,preserveAspectRatio:"xMidYMid meet",role:"group","aria-label":"The wall seen from home plate"},...grid,wall,handles),line:wall,dots:handles};
    const figure=(part,text)=>el("figure",{},el("figcaption",{textContent:text}),part.svg);
    $("plans").replaceChildren(
      figure(above,info.points.length ? "From above. Drag a point toward home or away from it." : "From above."),
      figure(ahead,info.points.length ? "From home plate. Drag a point up or down." : "From home plate."));
  }

  function handle(part,p,x,y,size,drag,keys,text) {
    const fixed=part===ahead ? p.high-p.low<0.01 : p.near===p.out;
    const [top,inward]=valueOf(p,changes);
    const [low,high,now]=part===ahead ? [p.low,p.high,top] : [p.out,p.near,inward];
    const g=svg("g",{class:"w-dot"+(fixed ? " w-fixed" : ""),tabindex:p.number===picked ? 0 : -1,role:"slider","aria-label":p.label+", "+text,
      "aria-valuemin":low,"aria-valuemax":high,"aria-valuenow":now,"aria-valuetext":`${now} units`,...(fixed ? {"aria-disabled":"true"} : {}),
      ...(p.number===picked ? {"aria-current":"true"} : {}),"data-point":p.number},
      svg("circle",{class:"w-hit",cx:x,cy:y,r:size*2.4}),svg("circle",{class:"w-mark",cx:x,cy:y,r:p.number===picked ? size*1.5 : size}));
    g.addEventListener("pointerdown",e=>{
      e.preventDefault();pick(p.number);
      const start=changes,title=name;
      let moved=false;
      const box=part.svg.getScreenCTM().inverse();
      const move=e=>{
        if (fixed) return;
        const at=new DOMPoint(e.clientX,e.clientY).matrixTransform(box),next=spread(info.points,start,p,area[1],drag(at));
        if (!moved) {moved=true;past.push([start,title]);}
        set(next,null,false);
      };
      const end=()=>{removeEventListener("pointermove",move);removeEventListener("pointerup",end);removeEventListener("pointercancel",end);};
      addEventListener("pointermove",move);addEventListener("pointerup",end);addEventListener("pointercancel",end);
    });
    g.addEventListener("keydown",e=>{
      const step={ArrowUp:0.1,ArrowDown:-0.1,PageUp:1,PageDown:-1}[e.key],side={ArrowLeft:-1,ArrowRight:1}[e.key];
      if (step===undefined && !side) return;
      e.preventDefault();
      if (side) pick(clamp(picked+side,0,info.points.length-1),part);
      else if (!fixed) {set(spread(info.points,changes,p,area[1],keys(step)));focusDot(part);}
    });
    return g;
  }
  const focusDot=part=>part.dots.querySelector(`[data-point="${picked}"]`)?.focus();

  function draw() {
    if (!info || !above) return;
    const rows=fresh() ? shape.corners : null,old=info.original;
    const still=run=>info.fixed.includes(run) || !info.points.length;
    // From above.
    const path=(all,pickRow)=>{
      const out=[];
      for (let i=1;i<all.length;i++) if (all[i].run===all[i-1].run && pickRow(all[i].run)) out.push(`M${flat(all[i-1].x,all[i-1].z)}L${flat(all[i].x,all[i].z)}`);
      return out.join("");
    };
    if (rows ?? !isChanged()) {
      const now=rows ?? old;
      above.line.replaceChildren(svg("path",{class:"w-new w-still",d:path(now,still)}),svg("path",{class:"w-new",d:path(now,r=>!still(r))}),
        svg("path",{class:"w-old",d:path(old,()=>true)}));
      const sections=[];
      for (let run=0;run<Math.max(...now.map(c=>c.run))+1;run++) {
        const part=now.filter(c=>c.run===run),at=c=>[across(angleOf(c.x,c.z)).toFixed(1),up(c.top).toFixed(1)];
        if (part.length>1) sections.push(svg("path",{class:"w-face"+(still(run) ? " w-still" : ""),
          d:`M${at(part[0])[0]},${SIDE.floor}L${part.map(at).join("L")}L${at(part.at(-1))[0]},${SIDE.floor}Z`}));
      }
      ahead.line.replaceChildren(...sections,svg("path",{class:"w-old",d:"M"+old.map(c=>`${across(angleOf(c.x,c.z)).toFixed(1)},${up(c.top).toFixed(1)}`).join("L")}));
    }
    // A focused dot is rebuilt, so give the focus back.
    const held=[above,ahead].find(p=>p.dots.contains(document.activeElement));
    above.dots.replaceChildren(...info.points.map(p=>{
      const {x,z}=placeOf(p,valueOf(p,changes)[1]),[cx,cy]=flat(x,z);
      return handle(above,p,cx,cy,1.15,at=>({inward:Math.round((p.away-((at.x+TOP.x)*p.x+(TOP.z-at.y)*p.z)/p.away)*10)/10}),
        step=>({inward:valueOf(p,changes)[1]-step}),"move toward home");
    }));
    ahead.dots.replaceChildren(...info.points.map(p=>{
      const [top,inward]=valueOf(p,changes),{x,z}=placeOf(p,inward);
      return handle(ahead,p,across(angleOf(x,z)).toFixed(1),up(top).toFixed(1),4,
        at=>({top:Math.round((SIDE.floor-at.y)/(SIDE.floor-14)*tallest()*10)/10}),step=>({top:valueOf(p,changes)[0]+step}),"height of the top");
    }));
    if (held) focusDot(held);
    if (on) {panel();rail();}
    marks();
  }
  function marks() {
    if (!info) return;
    if (!on) {view().mark();return;}
    view().mark(isChanged() ? info.original : [],info.points.map(p=>{const [top,inward]=valueOf(p,changes);return {...placeOf(p,inward),top};}),picked);
  }
  /** The checked shape has arrived. */
  function paint() {
    view().wall(shape.drawn,shape.night);draw();noted();
  }

  // ---- The controls ------------------------------------------------------------------------------------------
  function pick(i,part) {
    if (!info.points[i]) return;
    picked=i;draw();
    if (part) focusDot(part);
  }
  function look() {
    const p=point();
    if (p) {const [top,inward]=valueOf(p,changes);view().look({...placeOf(p,inward),top});}
    else view().look(info.original.reduce((best,c)=>Math.abs(c.x)<Math.abs(best.x) ? c : best));
  }
  function verdict() {
    const box=(kind,title,...lines)=>el("div",{className:"verdict "+kind,id:"verdict"},el("b",{textContent:title}),
      ...lines.filter(Boolean).map(t=>el("span",{textContent:t})));
    if (!info.editable) return box("bad","This wall cannot change",info.why);
    if (!isChanged()) return box("","Original wall",info.why);
    if (!fresh()) return box("","Checking…");
    if (shape.problems.length) return box("bad","Not allowed",...shape.problems.slice(0,3));
    if (shape.error) return box("bad","Not safe",shape.error);
    return box("good",`Passed all ${shape.checks} checks`,"The drawn and the solid wall agree, and home runs still count"+(info.night ? ", by day and at night." : "."));
  }
  /** One height or distance: a box to type in, a slider, and the limits with their reason. */
  function control(title,key,k) {
    // While someone types, an arriving check must not put the old value back.
    let typing=false;
    const type=el("input",{type:"number",step:"any",id:"wall-"+key,aria:{label:title},oninput:()=>{typing=true;},
      onchange:()=>{typing=false;give(type,true);},onblur:()=>{if (typing) {typing=false;update();}}});
    const slide=el("input",{type:"range",step:0.1,id:"slide-"+key,aria:{label:title+", slider"},oninput:()=>{
      if (!sliding) {sliding=true;past.push([changes,name]);}
      give(slide,false);
    },onchange:()=>{sliding=false;draw();}});
    const words=el("span",{className:"value"}),reason=el("small",{});
    const give=(input,step)=>{
      const v=parseFloat(String(input.value).replace(",","."));
      if (Number.isFinite(v)) set(spread(info.points,changes,point(),area[1],{[key]:v}),null,step);
      update();
    };
    return {box:el("div",{className:"wall-value"},el("span",{textContent:title}),el("span",{},type," units"),slide,words,reason),
      update(low,high,fixed,text,why) {
        const now=valueOf(point(),changes)[k];
        for (const x of [type,slide]) {x.min=low;x.max=high;x.disabled=fixed;if (x===slide ? !sliding : !typing) x.value=now;}
        words.textContent=text(now);reason.textContent=why;
      }};
  }
  let parts=null,sliding=false;
  /** The panel stays in place while its values change, so typing, sliding and clicking are never interrupted. */
  function controls() {
    const start=el("select",{id:"wall-start",onchange:()=>{
      const found=info.examples.find(x=>x.name===start.value);
      set(new Map((found?.points ?? []).map(([i,top,inward])=>[i,[top,inward]])),found?.name ?? ORIGINAL);
      const first=info.points.findIndex(q=>changes.has(q.number));
      if (first>=0) {pick(first);look();}
    }});
    const about=el("small",{}),spot=el("select",{id:"wall-point",aria:{label:"Point on the wall"},onchange:()=>{pick(+spot.value);look();}});
    const step=(text,title,by)=>el("button",{textContent:text,aria:{label:title},onclick:()=>{pick(clamp(picked+by,0,info.points.length-1));look();}});
    const button=(id,text,run)=>el("button",{id,textContent:text,onclick:run});
    const part=parts={start,about,spot,before:step("‹","Previous point",-1),after:step("›","Next point",1),
      top:control("Height of the top","top",0),inward:control("Move toward home","inward",1),
      undo:button("undo","Undo",undo),redo:button("redo","Redo",redo),
      point:button("reset-point","Reset point",()=>{const next=new Map(changes);next.delete(picked);set(next);}),
      wall:button("reset-wall","Reset wall",()=>set(new Map(),ORIGINAL)),verdict:el("div",{role:"status",className:"wall-status"})};
    const wide=el("select",{id:"wall-area",onchange:()=>{area=AREAS[wide.selectedIndex];}},...AREAS.map(a=>el("option",{textContent:a[0],selected:a===area})));
    const kids=[el("div",{},el("h2",{textContent:"Outfield wall"}),el("small",{textContent:"For private offline games. Your own game stays as it is."}))];
    if (info.points.length) kids.push(el("label",{className:"wall-start"},"Start from",start,about),
      el("div",{className:"wall-pick"},part.before,spot,part.after),part.top.box,part.inward.box,
      el("label",{className:"field"},el("span",{textContent:"Change"}),wide),
      el("div",{className:"row"},part.undo,part.redo,part.point,part.wall));
    kids.push(...info.notes.map(n=>el("small",{textContent:n})));
    if (info.points.length) kids.push(el("small",{textContent:"One unit is one metre, or 3.28 feet, because the bases are 90 feet apart. The wall runs straight from point to point."}));
    kids.push(part.verdict);
    return kids;
  }
  function update() {
    const p=point();
    parts.verdict.replaceChildren(verdict());
    if (!p) return;
    const names=[ORIGINAL,...info.examples.map(x=>x.name)];
    if (!names.includes(name)) names.push(name);
    parts.start.replaceChildren(...names.map(n=>el("option",{value:n,textContent:n,selected:n===name})));
    parts.about.textContent=info.examples.find(x=>x.name===name)?.about ?? "";
    parts.spot.replaceChildren(...info.points.map(q=>el("option",{value:q.number,textContent:q.label+(changes.has(q.number) ? " •" : ""),selected:q===p})));
    parts.before.disabled=picked===0;parts.after.disabled=picked===info.points.length-1;
    const level=p.high-p.low<0.01;
    parts.top.update(p.low,p.high,level,v=>feet(v)+" high",level ? p.why.top : `From ${p.low} to ${p.high}. ${p.why.top}`);
    parts.inward.update(p.out,p.near,p.near===p.out,v=>feet(p.away-v)+" from home",
      `${info.sideways[picked].replace(" (type a negative number)"," with a negative number")} ${p.why.in}`);
    parts.undo.disabled=!past.length;parts.redo.disabled=!future.length;
    parts.point.disabled=!changes.has(picked);parts.wall.disabled=!isChanged();
  }
  function panel() {
    if (parts?.info!==info) {const kids=controls();parts.info=info;parts.kids=kids;}
    if ($("panel").firstChild!==parts.kids[0]) $("panel").replaceChildren(...parts.kids);
    update();
  }
  /** The points in the side list, like the pictures of a park. */
  const rows=()=>info.points.map(p=>{
    const [top,inward]=valueOf(p,changes);
    return el("button",{className:"surface",aria:{current:String(p.number===picked)},onclick:()=>{pick(p.number);look();}},p.label,
      el("small",{textContent:`${tidy(top)} high, ${feet(p.away-inward)}`+(changes.has(p.number) ? " · changed" : "")}));
  });

  function mode(now) {
    on=now;$("plans").hidden=!on;
    if (on) {draw();if (isChanged() && !fresh()) ask();look();} else marks();
  }
  addEventListener("keydown",e=>{
    if (!on || !(e.ctrlKey || e.metaKey) || e.key.toLowerCase()!=="z" || document.querySelector("dialog[open]")) return;
    e.preventDefault();if (e.shiftKey) redo(); else undo();
  });

  // ---- Files and copies ----------------------------------------------------------------------------------------
  const plain=text=>text.replace(/[^a-z0-9 _-]/gi,"").trim() || "wall";
  const save=safely(async()=>{
    const title=name===ORIGINAL ? "My wall" : name;
    const {text}=await call("wall-save",{park:info.park,name:title,points:list()});
    download(text,plain(title)+".park-walls.json");saved=mark();noted();
  });

  /** Follow work that runs beside the window. */
  async function follow(box,finished) {
    const bar=el("progress",{max:1,value:0,aria:{label:"Progress"}}),note=el("span",{});
    box.replaceChildren(el("div",{className:"copy-work",role:"status"},bar,note));
    for (;;) {
      const j=await call("job");
      bar.value=j.part;note.textContent=j.note;
      if (!j.running) {
        if (j.error) {box.replaceChildren(el("p",{role:"alert",className:"verdict bad",textContent:j.error}));finished(null);}
        else finished(j.done);
        return;
      }
      await new Promise(k=>setTimeout(k,250));
    }
  }

  const copy=safely(async(parkName,pictures)=>{
    if (!isChanged()) throw Error("This is the original wall. Change a point first.");
    if (!fresh()) await ask();
    if (shape.problems.length || shape.error) throw Error(shape.problems[0] ?? shape.error);
    dialog("Build private copy",(form,close)=>{
      let folder="",room=false;
      const title=el("input",{type:"text",value:plain(`${parkName} - ${name}`).slice(0,60),maxLength:60}),space=el("p",{role:"status"}),status=el("div");
      const ready=()=>{go.disabled=!room || !info.iso;};
      const go=el("button",{type:"button",className:"main",textContent:"Build",disabled:true,onclick:async()=>{
        go.disabled=true;fields.disabled=true;cancel.textContent="Stop";
        try {
          await call("copy",{wall:{park:info.park,name:name===ORIGINAL ? "My wall" : name,points:list()},folder,name:title.value.trim()});
          await follow(status,done=>{
            fields.disabled=false;cancel.textContent="Close";ready();
            if (!done) return;
            form.replaceChildren(el("h2",{id:"dialog-title",textContent:"Your copy is ready"}),el("p",{className:"path",textContent:done.game}),
              el("ol",{className:"next"},el("li",{textContent:"Open this file in Project Rio, offline. Keep it out of the folders Rio lists."}),
                el("li",{textContent:`Start an exhibition game in ${parkName}.`}),
                ...(pictures ? [el("li",{textContent:"For your pictures, use Export pack too, and turn that pack on in Rio."})] : [])),
              el("p",{className:"warn",textContent:"Offline only. Keep this copy out of NetPlay, ranked play and league games, and never share it: it is your game."}),
              el("div",{className:"end"},el("button",{className:"main",textContent:"Done"})));
          });
        } catch(e) {status.replaceChildren(el("p",{role:"alert",className:"verdict bad",textContent:e.message}));fields.disabled=false;cancel.textContent="Close";ready();}
      }});
      const cancel=el("button",{type:"button",textContent:"Close",onclick:()=>{if (cancel.textContent==="Stop") call("job-stop"); else close();}});
      const fields=el("fieldset",{className:"plainset"},el("label",{},"New folder name",title),el("div",{},el("b",{textContent:"Put it in"}),browser(false,async at=>{
        folder=at;room=false;ready();
        try {
          const {free,needed}=await call("space",{path:at});
          if (folder!==at) return;
          room=free>=needed;
          space.textContent=`${(free/1e9).toFixed(1)} GB free here. A copy needs ${(needed/1e9).toFixed(1)} GB.`+(room ? "" : " Choose another drive.");
        } catch(e) {space.textContent=e.message;}
        ready();
      })),space);
      form.append(el("p",{textContent:`This makes a second copy of your game with the new wall in ${parkName}, and checks every byte of it. Your own game is only read. It often takes less than a minute, and longer on a slow drive.`}),
        ...(info.iso ? [] : [el("p",{className:"warn",textContent:"You opened an extracted folder. A private copy needs your game as one .iso file."})]),
        fields,status,el("div",{className:"end"},cancel,go));
      // Leaving the dialog with Escape must not hide work that is still going on.
      $("dialog").oncancel=e=>{if (cancel.textContent==="Stop") e.preventDefault();};
    });
  });

  const compare=()=>dialog("Compare copies",(form,close)=>{
    let folder="",check=null;
    const status=el("div");
    const ready=()=>{go.disabled=!folder || check===null;};
    const file=el("input",{type:"file",accept:".json,application/json",className:"league-input",onchange:async e=>{
      const f=e.target.files[0];
      check=f && f.size<=4096 ? await f.text() : null;
      status.textContent=f && check===null ? "Choose the small Park.check.json file." : "";
      ready();
    }});
    const go=el("button",{type:"button",className:"main",textContent:"Read my copy and compare",disabled:true,onclick:async()=>{
      go.disabled=true;
      try {
        await call("compare",{folder,check});
        await follow(status,done=>{
          ready();
          if (done) status.replaceChildren(el("p",{className:"verdict good",role:"status",textContent:"Both copies are the same game, byte for byte. This does not check texture packs or settings, and it does not make the copy fit for online play."}));
        });
      } catch(e) {status.replaceChildren(el("p",{role:"alert",className:"verdict bad",textContent:e.message}));ready();}
    }});
    form.append(el("p",{textContent:"Two people who built the same wall can check that they have the same game. Send only the small file Park.check.json from the copy's folder, never the game."}),
      el("div",{},el("b",{textContent:"My copy's folder"}),browser(false,at=>{folder=at;ready();})),
      el("label",{},"Park.check.json from the other computer",file),status,
      el("div",{className:"end"},el("button",{type:"button",textContent:"Close",onclick:close}),go));
  });

  return {load,mode,look,rows,panel,save,copy,compare,changed:isChanged,
    get name() {return name;},
    rename(title) {name=title.trim() || "My wall";if (on) update();},unsaved:()=>!!info && saved!==mark() && isChanged(),
    original:hide=>{if (hide || !fresh()) view().wall(); else view().wall(shape.drawn,shape.night);},
    /** Bring in the wall of an old field layout study. */
    take(study) {set(fromStudy(info.points,study),"From an older study");},
    get state() {return {info,changes:list(),name,picked,shape:fresh() ? shape : null};}};
}
