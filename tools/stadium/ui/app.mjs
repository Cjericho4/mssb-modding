import {ParkView} from "./view.mjs";
import {mountLayout} from "./layout.mjs";
import {leagueTools} from "./match.mjs";
import {wallPoints,HAZARDS} from "./layout.mjs";
import {wallTools} from "./walls.mjs";

/** Stands in when the browser has no 3D graphics. Designing and exporting still work. */
const flat={load() {},show() {},focus() {},stand() {},version() {},wall() {},mark() {},look() {}};
function withoutView() {view=flat;$("view").hidden=$("views").hidden=true;$("no3d").hidden=false;document.querySelector("main").classList.add("flat");}

const $=id=>document.getElementById(id);
const key=location.hash.slice(1);
const el=(tag,props={},...kids)=>{
  const {data,aria,...rest}=props;
  const n=Object.assign(document.createElement(tag),rest);
  for (const [k,v] of Object.entries(aria ?? {})) n.setAttribute("aria-"+k,v);
  n.append(...kids.filter(k=>k!==null && k!==undefined && k!==false));
  return n;
};

async function call(name,input,raw=false) {
  let r;
  try {
    r=await fetch("/api/"+name,{method:"POST",headers:{"x-editor-key":key},body:raw ? input : JSON.stringify(input ?? {})});
  } catch { throw Error("The editor has been closed. Start it again. Your last saved design is safe."); }
  if (r.status===403) throw Error("Open the editor using the full address it printed.");
  const value=await r.json();
  if (!r.ok) throw Error(value.error);
  return value;
}

let timer;
/** A problem, or good news: that is not red and leaves the buttons under the park free. */
function say(text,good=false) {
  clearTimeout(timer);
  $("message").classList.toggle("good",good);
  $("message").textContent=text;$("message").hidden=!text;
  if (text) timer=setTimeout(()=>say(""),9000);
}
const safely=f=>async(...a)=>{try {return await f(...a);} catch (e) {say(e.message);}};
function busy(text) {$("busy").textContent=text ?? "";$("busy").hidden=!text;}

const blank=park=>({format:"mssb-park-design",version:1,name:"My club",park,designs:{}});
let parks=[],park=null,surface=null,project=null,dirty=false,original=false,view=null,walling=false;
const layout=mountLayout($("fieldHost"),()=>changed());
const walls=wallTools({$,el,call,say,safely,dialog,browser,download,view:()=>view ?? flat,rail:()=>rail(),noted:()=>changed(dirty)});
const league=leagueTools({$,el,dialog,call,browser,download,layout,changed,wall:()=>walls.changed(),
  current:()=>({project,park,parks,dirty}),fileName:()=>fileName()});

function changed(yes=true) {
  dirty=yes;
  const experimental=!!project && league.experimental(),wall=walls.changed();
  $("saved").textContent=[wall && "Offline wall",experimental && "Offline layout",(dirty || walls.unsaved()) && "Unsaved"].filter(Boolean).join(" · ");
  // Each mode has its own files, so only its own buttons show.
  for (const id of ["league","samples","save","visit","export","originals"]) $(id).hidden=walling;
  for (const id of ["saveWall","buildWall","compareCopies"]) $(id).hidden=!walling;
  $("picturesMode").setAttribute("aria-pressed",String(!walling));$("wallsMode").setAttribute("aria-pressed",String(walling));
  // The name belongs to what is being changed: the pictures or the wall.
  document.querySelector(".name span").textContent=walling ? "Wall name" : "Design name";
  if (document.activeElement!==$("name") && project) $("name").value=walling ? walls.name : project.name;
  $("name").disabled=walling && !wall;
  $("wallsMode").disabled=!project;$("saveWall").disabled=$("buildWall").disabled=!wall;
  $("samples").disabled=!parks.length;$("originals").disabled=!project;
  // The old layout window holds hazard studies, and wall studies only when an old file brings one in. Walls has everything else.
  $("layout").hidden=walling || !(experimental || Object.hasOwn(HAZARDS,park?.park ?? ""));
  $("layout").disabled=$("league").disabled=!project || !!park?.minigame;
  $("export").disabled=$("save").disabled=!project || experimental;
  $("visit").disabled=!Object.keys(project?.designs ?? {}).length;
  $("layout").textContent=experimental ? "Offline layout" : "Hazard study";
  $("toWalls").hidden=!(experimental && park?.park==="mario-stadium");
  $("saveLayout").textContent=experimental ? "Save study" : "Save release";
  $("saveLayout").disabled=!experimental && !Object.keys(project?.designs ?? {}).length;
  $("export").title=$("save").title=experimental ? "Save a release to keep layout edits. Restore original rules for art-only export." : "";
  $("export").disabled ||= !Object.keys(project?.designs ?? {}).length;
}
addEventListener("beforeunload",e=>{if (dirty || walls.unsaved()) e.preventDefault();});

function dialog(title,build) {
  const d=$("dialog"),form=el("form",{method:"dialog"},el("h2",{id:"dialog-title",textContent:title}));
  build(form,()=>d.close());
  d.replaceChildren(form);
  if (!d.open) d.showModal();
}
const confirm=(title,text,yes)=>new Promise(done=>dialog(title,(form,close)=>{
  const cancel=el("button",{type:"button",textContent:"Cancel",onclick:()=>close()});
  form.append(el("p",{textContent:text}),el("div",{className:"end"},cancel,
    el("button",{type:"button",className:"main",textContent:yes,onclick:()=>{done(true);close();}})));
  $("dialog").addEventListener("close",()=>done(false),{once:true});
}));

/** Folder list. `games` also shows ISO files and extracted discs, or programs for "rio". */
function browser(games,pick) {
  const path=el("small",{className:"path"}),list=el("div",{className:"files"});
  const go=safely(async where=>{
    const d=await call("browse",{path:where});
    const child=name=>d.path.endsWith(d.separator) ? d.path+name : d.path+d.separator+name;
    path.textContent=d.path;
    list.replaceChildren(...[
      d.parent && el("button",{type:"button",textContent:"↑ Up one folder",onclick:()=>go(d.parent)}),
      games===true && d.extracted && el("button",{type:"button",className:"game",textContent:"Use this extracted game",onclick:()=>pick(d.path)}),
      ...(games ? (games==="rio" ? d.programs : d.games).map(n=>el("button",{type:"button",className:"game",textContent:n,onclick:()=>pick(child(n))})) : []),
      ...d.folders.map(n=>el("button",{type:"button",textContent:n+d.separator,onclick:()=>go(child(n))})),
    ].filter(Boolean));
    if (!games) pick(d.path);
  });
  go("");
  return el("div",{},path,list);
}

function chooseGame() {
  dialog("Choose your game",(form,close)=>{
    const problem=el("p",{role:"alert"});
    const use=async path=>{
      problem.textContent="Checking your game…";
      try {parks=await call("open",{path});} catch (e) {problem.textContent=e.message;return;}
      close();rail();await openPark(parks[0].id);
    };
    form.append(el("p",{textContent:"Pick your clean USA Mario Superstar Baseball ISO, or a folder extracted by Dolphin. The editor only reads it."}),
      browser(true,use),problem);
  });
}

/** Pictures or walls. Both belong to the same park and show together in the 3D view. */
function mode(now) {
  walling=now;document.querySelector("main").classList.toggle("walls",now);
  changed(dirty);
  if (now) {night(false);walls.mode(true);$("compare").textContent="Show original";}
  else {walls.mode(false);panel();rail();}
}

function rail() {
  const held=document.activeElement?.closest?.("#parks .surface");
  draw();
  if (held) $("parks").querySelector('[aria-current="true"]')?.focus();
}
function draw() {
  $("parks").replaceChildren(...parks.flatMap(p=>{
    const open=park?.park===p.id;
    const head=el("button",{className:"park",textContent:p.name,aria:{expanded:String(open)},onclick:safely(()=>openPark(p.id))});
    if (!open) return [head];
    if (walling) return [head,...walls.rows()];
    const groups=[...new Set(park.surfaces.map(s=>s.group))];
    return [head,...groups.flatMap(g=>[groups.length>1 && el("h3",{textContent:g}),
      ...park.surfaces.filter(s=>s.group===g).map(s=>el("button",{className:"surface",aria:{current:String(s===surface)},onclick:()=>select(s)},
        s.name,el("small",{textContent:project.designs[s.id] && !untouched.has(s.id) ? "Your picture" : "Original"})))].filter(Boolean))];
  }));
}

/** Other places that use the same picture. Rio's night option is the minigame version of Mario Stadium. */
const elsewhere=s=>s.files.filter(f=>f!==park.name && !s.idle.includes(f))
  .map(f=>f==="Mario Stadium minigame" ? "Mario Stadium at night and in minigames" : f);

let opening=0;
async function openPark(id,next=null,release=null,wall=null) {
  if (park?.park===id && !next) return;
  if (!next && (dirty || walls.unsaved()) && !await confirm("Leave this park?","A design covers one park. Save this one first if you want to keep it.","Leave without saving")) return;
  const mine=++opening;
  busy("Loading the park…");
  try {
    const loaded=await call("park",{park:id});
    if (mine!==opening) return;
    try {view ??= new ParkView($("view"),withoutView);} catch {withoutView();}
    await view.load(loaded);
    if (mine!==opening) return;
    await walls.load(id,wall?.points,wall?.name);
    if (mine!==opening) return;
    previews.clear();untouched.clear();showOriginal(false);
    park=loaded;project=next ?? {...blank(id),name:project?.name ?? "My club"};
    layout.set(id,release?.rules);
    league.setTeam(release?.team ?? "");
    $("name").value=project.name;
    changed(false);
    $("views").hidden=view===flat;
    $("spot").replaceChildren(el("option",{value:"",textContent:"Camera…"}),
      ...park.views.map(v=>el("option",{value:v.id,textContent:v.name})));
    $("night").hidden=park.versions.length<2;night(false);
    await Promise.all(park.surfaces.filter(s=>project.designs[s.id]).map(render));
    if (mine!==opening) return;
    select(park.surfaces.find(s=>project.designs[s.id]) ?? park.surfaces[0]);
    if (walling || wall) mode(true);
  } finally {if (mine===opening) busy();}
}

function night(on) {
  if (on===($("night").getAttribute("aria-pressed")==="true")) return;
  $("night").setAttribute("aria-pressed",String(on));view.version(on ? 1 : 0);
}

function select(s) {
  surface=s ?? null;
  if (walling) return;
  rail();panel();
  if (!s) return;
  if (s.variant) night(true);
  view.focus(s);
}

const previews=new Map(),latest=new Map(),untouched=new Set();
/** Unchanged originals show the park's own pictures. */
const shown=s=>untouched.has(s.id) ? null : previews.get(s.id) ?? null;
const show=(s,png)=>view.show(s,png,!!project.designs[s.id]?.layout);
async function render(s) {
  const mine=(latest.get(s.id) ?? 0)+1,from=project,design=project.designs[s.id];
  latest.set(s.id,mine);
  if (!design) {previews.delete(s.id);untouched.delete(s.id);await view.show(s,null);await trim(s);return;}
  const {png,untouched:same}=await call("render",{park:from.park,surface:s.id,design});
  // A newer change, another park or another design has taken over.
  if (latest.get(s.id)!==mine || project!==from) return;
  previews.set(s.id,png);
  if (same) untouched.add(s.id); else untouched.delete(s.id);
  const img=$("result");
  if (img && s===surface && s.fill!=="sky") img.src="data:image/png;base64,"+png;
  if (!original) await show(s,shown(s));
  await trim(s);
}
/** The strip where grass meets dirt follows the user's own grass and dirt. */
async function trim(s) {
  if (!park.edge?.from.includes(s.id)) return;
  const mine=latest.set("edge",(latest.get("edge") ?? 0)+1).get("edge");
  const from=project,png=(await call("edge",{project})).png;
  if (project!==from || latest.get("edge")!==mine) return;
  if (png) previews.set("edge",png); else previews.delete("edge");
  if (!original) await view.show(park.edge,png);
}
const update=safely(async()=>{changed();await render(surface);});

/** A file saved from here keeps its surface's ID in its name, so it goes back exactly where it was. */
const savedAs=(s,name="")=>name.startsWith(s.id+".original") ? "original" : name.startsWith(s.id+".finished") ? "finished" : null;

const take=safely(async file=>{
  if (!file || !surface) return;
  await put(surface,file);
  rail();panel();
});
async function put(s,file) {
  const from=project;
  const {image,width,height}=await call("picture",file,true);
  if (project!==from) return;
  const old=from.designs[s.id];
  const tile=s.fill==="tile";
  // An edited original may have a new name. It still has the original's shape.
  const layout=savedAs(s,file.name) ?? (file.name && width*s.pixels[1]===height*s.pixels[0] ? old?.layout : null);
  project.designs[s.id]={key:s.key,image,size:s.fill!=="place" ? 100 : old?.size ?? 90,x:old?.x ?? 0,y:old?.y ?? 0,
    ...(tile ? {repeat:old?.repeat ?? 1} : {}),...(old?.recolour ? {recolour:true} : {}),
    ...(s.draw==="solid" ? {background:old?.background ?? "#17325c"} : {}),
    ...(s.draw==="stencil" ? {ink:old?.ink ?? "shape"} : {})};
  if (layout) lay(project.designs[s.id],layout);
  say("");setOriginal(false);changed();
  await render(s);
}
function lay(d,layout) {Object.assign(d,{size:100,x:0,y:0,layout},d.repeat ? {repeat:1} : {});}

/** A small picture of one colour, for painting a wall or the grass without drawing anything. */
async function plain(colour) {
  const c=new OffscreenCanvas(16,16),g=c.getContext("2d");
  g.fillStyle=colour;g.fillRect(0,0,16,16);
  await take(await c.convertToBlob({type:"image/png"}));
}

/** Keep a picture on this computer. The browser never replaces a file in the downloads folder. */
const keep=safely(async design=>{
  const s=surface,{png,name}=await call("art",{park:park.park,surface:s.id,design});
  const a=el("a",{href:"data:image/png;base64,"+png,download:name});
  a.click();
  say(design ? "Saved "+name+" to your downloads." : "Saved "+name+" to your downloads. It is the game's art, for your own use. Edit it, then drop it here again.",true);
});

function slider(label,name,min,max,unit) {
  const d=project.designs[surface.id],out=el("span",{className:"value",textContent:d[name]+unit});
  return el("label",{className:"field"},el("span",{textContent:label}),out,
    el("input",{type:"range",min,max,step:1,value:d[name],oninput:e=>{d[name]=+e.target.value;out.textContent=d[name]+unit;update();}}));
}

/** Middle of a play cue's spot, across (0) or down (1) the picture. */
const percent=(cue,k)=>Math.round(50*(cue.area[k]+cue.area[k+2]));

function panel() {
  const s=surface;
  if (!s) {
    $("panel").replaceChildren(el("h2",{textContent:park.name}),el("p",{textContent:"No sign here has passed every check yet, so there is nothing to change safely."}));
    return;
  }
  const d=project.designs[s.id];
  const drop=el("div",{className:"drop"+(s.draw==="glow" || s.draw==="stencil" ? " turf" : "")+(s.facing==="mirrored" ? " mirrored" : "")});
  if (d) drop.append(el("img",{id:"result",alt:"Your picture as it will look in the park",src:"data:image/png;base64,"+(s.fill==="sky" ? d.image : previews.get(s.id) ?? d.image)}));
  else drop.append(el("p",{textContent:"Drop a PNG here"}));
  const tile=s.fill==="tile",sky=s.fill==="sky";
  drop.append(el("div",{className:"row"},
    el("button",{className:d ? "" : "main",textContent:d ? "Change picture" : "Choose picture",onclick:()=>$("picture").click()}),
    d && el("button",{textContent:"Remove",onclick:safely(async()=>{delete project.designs[s.id];await update();rail();panel();})})));
  if (tile || sky) drop.append(el("label",{className:"plain"},"or one colour",
    el("input",{type:"color",value:d?.background ?? "#2d5a8c",onchange:e=>plain(e.target.value)})));
  drop.append(el("div",{className:"row"},el("button",{textContent:"Save original",onclick:()=>keep()}),
    d && !untouched.has(s.id) && el("button",{textContent:"Save yours",title:"The finished picture as it goes into the pack",onclick:()=>keep(d)})));
  drop.addEventListener("dragover",e=>{e.preventDefault();drop.classList.add("over");});
  drop.addEventListener("dragleave",()=>drop.classList.remove("over"));
  drop.addEventListener("drop",e=>{e.preventDefault();drop.classList.remove("over");take(e.dataTransfer.files[0]);});

  const controls=el("div",{className:"controls"});
  if (d) controls.append(el("label",{className:"checkline"},el("input",{type:"checkbox",checked:!!d.layout,
    onchange:e=>{if (e.target.checked) lay(d,"original"); else delete d.layout;update();panel();}}),"Same layout as the original"));
  if (d?.layout) controls.append(el("small",{textContent:untouched.has(s.id) ? "This is the unchanged original. It is left out of the pack, so nothing changes here." :
    "It lies exactly where the original lies. For your own art, turn this off to place it freely."}));
  if (d && !d.layout && !sky) {
    controls.append(tile ? slider("Copies, top to bottom","repeat",1,8,"") : slider("Size","size",10,400,"%"),
      slider("Left and right","x",-100,100,"%"),slider("Up and down","y",-100,100,"%"));
    if (s.draw==="solid") controls.append(el("label",{className:"field"},el("span",{textContent:"Board colour"}),
      el("input",{type:"color",value:d.background,oninput:e=>{d.background=e.target.value;update();}})));
    if (s.draw==="stencil") {
      const pick=el("select",{onchange:e=>{d.ink=e.target.value;update();}},
        ...[["shape","Everything visible"],["dark","Dark parts"],["light","Light parts"]].map(([v,t])=>el("option",{value:v,textContent:t,selected:d.ink===v})));
      controls.append(el("label",{className:"field"},el("span",{textContent:"Use for the shape"}),pick));
    }
    if (s.cues.length) controls.append(el("label",{className:"checkline"},el("input",{type:"checkbox",checked:!d.recolour,
      onchange:e=>{if (e.target.checked) delete d.recolour; else d.recolour=true;update();}}),"Keep the foul lines on the wall white"));
    controls.append(el("div",{className:"row"},el("button",{textContent:tile ? "Start again" : "Center and fit",
      onclick:()=>{Object.assign(d,{size:100,x:0,y:0},tile ? {repeat:1} : {});update();panel();}})));
  }
  const others=s.variant ? [] : elsewhere(s);
  const ratio=(s.size[0]/s.size[1]);
  $("panel").replaceChildren(el("div",{},el("h2",{textContent:s.name}),el("small",{textContent:s.place})),drop,controls,
    el("div",{className:"facts"},
      s.note && el("p",{textContent:s.note}),
      s.cues.length>0 && el("p",{className:"warn"},el("b",{textContent:"Also colours the foul lines on the outfield wall. "}),
        s.cues.map(c=>`${c.what}: ${percent(c,0)}% across, ${percent(c,1)}% down. `).join("")+
        "The editor keeps these two spots white. On a dark board they show as tiny dots, which a light star or letter hides."),
      el("p",{},el("b",{textContent:"Seen: "}),s.copies),
      tile && el("p",{className:"warn"},el("b",{textContent:"Repeats. "}),
        "Use a picture whose edges meet, like brick or leaves. "+(s.facing==="straight" ? "" : "Some copies are mirrored, so avoid words.")),
      s.original.length>0 && el("p",{className:d?.layout==="original" ? "warn" : ""},el("b",{textContent:"Editing the original: "}),
        s.original.join(" ")+" Unchanged, it comes back exactly."),
      others.length>0 && el("p",{className:"warn"},el("b",{textContent:"Shared. "}),
        "The game uses the same picture in "+others.join(", ")+", so it changes there too."),
      s.idle.length>0 && el("p",{},el("b",{textContent:"Stored, never shown: "}),s.idle.join(", ")+". Nothing changes there."),
      sky ? el("p",{},el("b",{textContent:"Best shape: "}),"about 4 times as wide as tall. A colour that changes from top to bottom works best") :
      el("p",{},el("b",{textContent:tile ? "One repeat: " : "Best shape: "}),ratio>1.15 ? `about ${ratio.toFixed(1)} times as wide as tall` : ratio<0.87 ? `about ${(1/ratio).toFixed(1)} times as tall as wide` : "square"),
      others.length ? null : el("p",{},el("b",{textContent:"Also changes: "}),"nothing else found"),
      s.themes.length ? el("p",{},el("b",{textContent:"Competes with Rio's: "}),s.themes.join(", ")) : null),
    ...park.held.length ? [el("details",{},el("summary",{textContent:"Not editable in this park"}),
      ...park.held.map(h=>el("p",{},el("b",{textContent:h.name+". "}),h.reason)))] : []);
}

function showOriginal(on) {original=on;$("compare").setAttribute("aria-pressed",String(on));}
function setOriginal(on) {
  showOriginal(on);
  walls.original(on);
  for (const s of [...park.surfaces,...park.edge ? [park.edge] : []]) safely(()=>show(s,on ? null : shown(s)))();
}

function download(text,name) {
  const a=el("a",{href:URL.createObjectURL(new Blob([text],{type:"application/json"})),download:name});
  a.click();setTimeout(()=>URL.revokeObjectURL(a.href),1000);
}
const fileName=()=>project.name.replace(/[^a-z0-9 _-]/gi,"").trim() || "park design";

$("name").addEventListener("input",e=>{
  if (walling) walls.rename(e.target.value);
  else if (project) {project.name=e.target.value;changed();}
});
$("picture").addEventListener("change",e=>{take(e.target.files[0]);e.target.value="";});
$("save").addEventListener("click",safely(async()=>{
  const {text}=await call("save",{project});
  download(text,fileName()+".park.json");changed(false);$("saved").textContent="Saved to your downloads";
}));
$("open").addEventListener("click",()=>$("project").click());
$("project").addEventListener("change",safely(async e=>{
  const file=e.target.files[0];e.target.value="";
  if (!file) return;
  if (file.size>128*1024*1024) throw Error("Choose a smaller file.");
  await openDesign(await file.text());
}));
async function openDesign(text) {
  let release=null,format=null;
  try {format=JSON.parse(text)?.format;} catch {}
  if (format==="mssb-park-walls") {
    const wall=await call("wall-open",text,true);
    // Pictures of the same park stay. A wall for another park opens that park.
    const same=park?.park===wall.park;
    if ((walls.unsaved() || dirty && !same) && !await confirm("Open this wall?","Your unsaved changes will be lost.","Open the wall")) return;
    if (same) {await walls.load(wall.park,wall.points,wall.name);mode(true);}
    else await openPark(wall.park,{...blank(wall.park),name:project?.name ?? "My club"},null,wall);
    return;
  }
  if (format==="mssb-park-release") release=(await call("inspect",text,true)).release;
  const next=release?.project ?? await call("project",text,true);
  if ((dirty || walls.unsaved()) && !await confirm("Replace this design?","Your unsaved changes will be lost.","Open the other design")) return;
  walling=false;walls.mode(false);document.querySelector("main").classList.remove("walls");
  await openPark(next.park,next,release);
}
const samples=[
  ["Moonlight Park","Mario Stadium in night blue, by day and by night.","/samples/moonlight.json"],
  ["Ivy Lane Grounds","Peach Garden in brick and ivy.","/samples/ivy.json"],
];
$("samples").addEventListener("click",()=>dialog("Sample parks",(form,close)=>{
  form.append(el("p",{textContent:"Finished designs to look at, export or change. All of the art is original."}),
    el("div",{className:"files"},...samples.map(([name,about,url])=>el("button",{type:"button",className:"game",textContent:name+". "+about,
      onclick:safely(async()=>{
        close();
        const r=await fetch(url).catch(()=>null);
        if (!r?.ok) throw Error("The sample could not be opened. Restart the editor and try again.");
        await openDesign(await r.text());
      })}))),
    el("div",{className:"end"},el("button",{type:"button",textContent:"Cancel",onclick:close})));
}));
$("closer").addEventListener("click",()=>walling ? walls.look() : view.focus(surface));
$("picturesMode").addEventListener("click",()=>{if (walling) mode(false);});
$("wallsMode").addEventListener("click",()=>{if (!walling) mode(true);});
$("saveWall").addEventListener("click",()=>walls.save());
$("buildWall").addEventListener("click",()=>walls.copy(park.name,Object.keys(project.designs).length>0));
$("compareCopies").addEventListener("click",()=>walls.compare());
/** An old study and the new walls never exist side by side: its shape moves over, and the study goes back to the original. */
$("toWalls").addEventListener("click",()=>{
  const {wall}=layout.get();
  $("fieldDialog").close();layout.set(park.park);changed();
  mode(true);walls.take(wallPoints(wall));
});
$("spot").addEventListener("change",e=>{
  const v=park.views.find(x=>x.id===e.target.value);
  if (v) view.stand(v.preview);
  e.target.value="";
});
$("night").addEventListener("click",()=>night($("night").getAttribute("aria-pressed")!=="true"));
$("visit").addEventListener("click",()=>visit());
$("compare").addEventListener("click",()=>setOriginal(!original));

/** Play a short offline demo in the user's own Project Rio and bring back pictures. */
const visit=safely(async()=>{
  let asked=(await call("photos")).running;
  dialog("See it in the game",(form,close)=>{
    form.classList.add("visit");
    const rio=el("input",{type:"text",placeholder:"Choose Project Rio below",spellcheck:false});
    const chosen=new Set(["home","outfield","homerun","infield","bat"]);
    const spots=el("div",{className:"spots"},...park.views.map(v=>el("label",{className:"checkline"},
      el("input",{type:"checkbox",checked:chosen.has(v.id),onchange:e=>{if (e.target.checked) chosen.add(v.id); else chosen.delete(v.id);}}),v.name)));
    const original=el("input",{type:"checkbox",checked:true}),dark=el("input",{type:"checkbox",checked:$("night").getAttribute("aria-pressed")==="true"});
    const status=el("div",{role:"status"}),result=el("div",{className:"photos"});
    const go=el("button",{type:"button",className:"main",textContent:"Take pictures"});
    const stop=el("button",{type:"button",textContent:"Stop",hidden:true,onclick:()=>call("stop")});
    const shots=()=>park.views.filter(v=>chosen.has(v.id)).map(({id,name,camera})=>({id,name,camera}));
    const watch=async list=>{
      go.disabled=true;stop.hidden=false;
      let p;
      while ((p=await call("photos")).running) {status.textContent=p.note;await new Promise(k=>setTimeout(k,400));}
      go.disabled=false;stop.hidden=true;
      status.textContent=p.error ?? "These are real pictures from your game. Click one to open it full size.";
      const figure=(kind,i,title)=>{
        const data="data:image/png;base64,"+p.pictures[kind][i],img=el("img",{src:data,alt:`${list[i].name}, ${title}`});
        const name=`${fileName()} ${list[i].name} ${title}.png`;
        return el("figure",{},el("a",{href:data,download:name,onclick:e=>{e.preventDefault();img.classList.toggle("large");}},img),
          el("figcaption",{},title+" ",el("a",{href:data,download:name,textContent:"Save"})));
      };
      result.replaceChildren(...(p.pictures.edited ?? []).map((_,i)=>el("section",{},el("h3",{textContent:list[i].name}),
        el("div",{className:"pair"},p.pictures.original && figure("original",i,"Original"),figure("edited",i,"Your design")))));
    };
    go.onclick=async()=>{
      try {
        const list=shots();
        if (!list.length) throw Error("Choose at least one camera.");
        await call("photograph",{project,rio:rio.value.trim(),shots:list,original:original.checked,night:dark.checked});
        result.replaceChildren();await watch(list);
      } catch (e) {status.textContent=e.message;go.disabled=false;stop.hidden=true;}
    };
    form.append(el("p",{textContent:"This opens your own Project Rio with your own game, plays a computer demo in this park and takes pictures. It uses an empty temporary Rio folder, never your profile, and stays offline. It takes about half a minute per visit. Leave its window alone until it closes."}),
      el("label",{},"Project Rio program",rio),el("details",{},el("summary",{textContent:"Find it"}),browser("rio",p=>{rio.value=p;})),
      el("b",{textContent:"Cameras"}),spots,el("label",{className:"checkline"},original,"Also photograph the original park"),
      ...(park.versions.length>1 ? [el("label",{className:"checkline"},dark,"At night (Rio's night option)")] : []),
      status,result,el("div",{className:"end"},stop,el("button",{type:"button",textContent:"Close",onclick:close}),go));
    call("photos").then(p=>{if (p.rio) rio.value=p.rio;if (asked) watch(shots());});
  });
});

/** Every picture of the park in a new folder, and edited ones back from it. */
$("originals").addEventListener("click",()=>dialog("Original pictures",(form,close)=>{
  let folder="";
  const mine=()=>park.surfaces.filter(s=>project.designs[s.id] && !untouched.has(s.id)).length;
  const name=el("input",{type:"text",value:park.name+" originals",maxLength:60}),status=el("div",{role:"status"});
  const what=el("select",{onchange:()=>{name.value=what.value==="mine" ? fileName().slice(0,40)+" pictures" : park.name+" originals";}},
    el("option",{value:"original",textContent:`The game's ${park.surfaces.length} original pictures`}),
    mine()>0 && el("option",{value:"mine",textContent:"Your finished pictures"}));
  const go=el("button",{type:"button",className:"main",textContent:"Save pictures",onclick:async()=>{
    go.disabled=true;
    try {
      const r=await call("save-pictures",{project,mine:what.value==="mine",folder,name:name.value.trim()});
      status.replaceChildren(el("p",{textContent:`Saved ${r.pictures.length} pictures:`}),el("p",{className:"path",textContent:r.folder}));
    } catch (e) {status.textContent=e.message;}
    go.disabled=false;
  }});
  form.append(el("p",{textContent:"Saves PNG files in the original size, to edit in Photoshop or any other drawing program. The originals are the game's art and for your own use. A pack made from them holds the game's art too."}),
    el("label",{},"Pictures",what),el("label",{},"New folder name",name),
    el("div",{},el("b",{textContent:"Put it in"}),browser(false,p=>{folder=p;status.replaceChildren();})),status,
    el("p",{textContent:"Edited some? Choose the files here. Each one goes back to its own surface by its name. Unchanged ones are skipped."}),
    el("div",{className:"end"},el("button",{type:"button",textContent:"Bring edited files back",onclick:()=>{close();$("edited").click();}}),
      el("button",{type:"button",textContent:"Close",onclick:close}),go));
}));
$("edited").addEventListener("change",safely(async e=>{
  const files=[...e.target.files];e.target.value="";
  const from=project,done=[],same=[],other=[],bad=[];
  let last=null;
  busy("Opening your pictures…");
  try {
    for (const f of files) {
      const s=park.surfaces.find(x=>savedAs(x,f.name));
      if (!s) {other.push(f.name);continue;}
      const old=project.designs[s.id];
      try {await put(s,f);} catch (e) {bad.push(f.name+": "+e.message);continue;}
      if (project!==from) return;
      if (!untouched.has(s.id)) {done.push(s.name);last=s;continue;}
      // An unchanged file says nothing about this surface, so what was there stays.
      if (old) project.designs[s.id]=old; else delete project.designs[s.id];
      await render(s);same.push(s.name);
    }
  } finally {busy();}
  if (last) select(last); else {rail();panel();}
  say([done.length ? `Opened ${done.length} edited ${done.length===1 ? "picture" : "pictures"}: ${done.join(", ")}.` : "No edited pictures found.",
    same.length && `Skipped ${same.length} unchanged.`,
    ...bad,other.length && `Not from ${park.name}: ${other.slice(0,3).join(", ")}${other.length>3 ? " and "+(other.length-3)+" more" : ""}.`].filter(Boolean).join(" "),!bad.length && !other.length && done.length>0);
}));

$("export").addEventListener("click",()=>dialog("Export texture pack",(form,close)=>{
  let folder="";
  const name=el("input",{type:"text",value:fileName().slice(0,50)+" "+park.name,maxLength:60});
  const status=el("div",{role:"status"});
  const affected=park.surfaces.filter(s=>project.designs[s.id] && !untouched.has(s.id));
  const ours=affected.filter(s=>project.designs[s.id].layout==="original");
  const check=el("button",{type:"button",textContent:"Check for other packs here",onclick:async()=>{
    try {
      const found=await call("conflicts",{project,folder});
      status.replaceChildren(found.length
        ? el("div",{},el("p",{textContent:"These files replace the same pictures. In Rio, the pack higher in the list wins."}),
          el("ul",{},...found.slice(0,12).map(c=>el("li",{className:"path",textContent:c.surface+": "+c.file})),
            found.length>12 ? el("li",{textContent:`and ${found.length-12} more`}) : null))
        : el("p",{textContent:"No other pack in this folder replaces these pictures."}));
    } catch (e) {status.textContent=e.message;}
  }});
  const go=el("button",{type:"button",className:"main",textContent:"Export",onclick:async()=>{
    go.disabled=true;
    try {
      const r=await call("export",{project,folder,name:name.value.trim()});
      form.replaceChildren(el("h2",{id:"dialog-title",textContent:"Pack ready"}),
        el("p",{className:"path",textContent:r.folder}),
        el("p",{textContent:`It replaces ${r.pictures.length} ${r.pictures.length===1 ? "picture" : "pictures"}.`}),
        el("p",{textContent:"Turn it on in Rio's Texture Pack Manager, above any stadium theme. Turn it off to get the original park back."}),
        el("div",{className:"end"},el("button",{className:"main",textContent:"Done"})));
    } catch (e) {status.textContent=e.message;go.disabled=false;}
  }});
  
  form.append(el("p",{textContent:`This changes how ${park.name} looks. Play stays the same.`+(walls.changed() ? " The changed wall is not in the pack. Build a private copy for that." : "")}),
    el("ul",{},...affected.map(s=>el("li",{},el("b",{textContent:s.name}),s.blank.length && !project.designs[s.id].layout ? " (also clears the leftover original art under it)" : "",
      elsewhere(s).length ? ". The same picture is also used in "+elsewhere(s).join(", ")+", so it changes there too." : ". Not used anywhere else we found."))),
    ...ours.length ? [el("p",{textContent:(ours.length===affected.length ? "These pictures are" : ours.map(s=>s.name).join(", ")+(ours.length===1 ? " is" : " are"))+
      " made from the game's own art, so keep this pack for your own use."})] : [],
    el("label",{},"New folder name",name),el("div",{},el("b",{textContent:"Put it in"}),browser(false,p=>{folder=p;status.replaceChildren();})),
    status,el("div",{className:"end"},check,el("button",{type:"button",textContent:"Cancel",onclick:close}),go));
}));

changed(false);
safely(async()=>{
  const found=await call("state");
  if (!found) return chooseGame();
  parks=found;rail();
  const files=await call("start");
  if (!files.length) return openPark(parks[0].id);
  for (const text of files) await openDesign(text);
  if (!park) await openPark(parks[0].id);
})();
// An editor that an agent opened closes by itself once no page is left.
setInterval(()=>call("here").catch(()=>{}),60000);
// For the browser test.
window.parkEditor={get view() {return view;},get park() {return park;},get wall() {return walls.state;}};
