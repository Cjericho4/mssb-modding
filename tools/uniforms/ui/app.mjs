import {$,Closed,act,ask,el,hush,icon,paint,parcel,save,say,stop,trouble} from "./talk.mjs";
import {Wall} from "./wall.mjs";
import {pick,question} from "./pick.mjs";
import {send} from "./send.mjs";
import {Tour} from "./tour.mjs";

let state={rev:0,stamps:[],own:{},watched:[]},people=[],starters=[],one=null,far=false,turner=null,played=null;
let Turner_;
const wall=new Wall(id=>open(id),id=>{if (id===one) about();}),screen=s=>document.body.dataset.screen=s;
const hex=c=>"#"+c.map(v=>v.toString(16).padStart(2,"0")).join(""),rgb=h=>[1,3,5].map(i=>parseInt(h.slice(i,i+2),16));
const change=act(d=>ask("change",d)),watchOf=slot=>state.watched.find(w=>JSON.stringify(w.slot)===JSON.stringify(slot));
const started=()=>!!(state.art || state.logo || state.starter || state.cloth || Object.values(state.own).some(o=>o.touched));

/** What the page wants to find again next time. Kept by the program, because the browser forgets it with the address. */
let kept={};
const keep=d=>{Object.assign(kept,d);ask("remember",d).catch(trouble);};

/* ---- the program's news ---- */
async function follow() {
  for (;;) {
    try {await news(await ask("wait",{rev:state.rev}));} catch (e) {
      trouble(e);
      if (e instanceof Closed) return;
      await new Promise(k=>setTimeout(k,1000));
    }
  }
}
const ready=(id,on,why)=>{const b=$(id);b.setAttribute("aria-disabled",String(!on));b.title=on ? "" : why;};
async function news(s) {
  const old=state;state=s;
  if (s.game && s.game!==played) {
    played=s.game;
    ({characters:people,starters}=await ask("characters"));
    wall.people(people);shirts().catch(trouble);
  }
  screen(!s.game ? "game" : started() ? "room" : "drop");
  $("tools").hidden=!s.game;$("named").hidden=!s.game || !started();
  $("undo").disabled=!s.canUndo;$("redo").disabled=!s.canRedo;
  for (const id of ["save","export","go-on"]) ready(id,started(),"First drop an image or pick a ready design.");
  for (const id of ["new","template-psd","template-png"]) ready(id,!!s.game,"First choose your game.");
  {const open=s.unsaved && started();$("save").classList.toggle("dirty",open);if (started()) $("save").title=open ? "Not saved yet (Ctrl+S)" : "Saved (Ctrl+S)";$("saved").textContent=!started() ? "" : open ? "Not saved yet" : "Saved";}
  if (document.activeElement!==$("name")) $("name").value=s.name;
  document.title=(s.name ? s.name+" - " : "")+"Uniform Maker";
  wall.enabled=!!s.game && started();
  if (wall.enabled) hush();
  if (wall.enabled) wall.update(s);
  if (!started() && one!==null) shut();
  side(old);
  if (old.flat!==s.flat && started()) {clearTimeout(advise.later);advise.later=setTimeout(advise,300);}
  if (one!==null) {about();if (old.stamps[one]!==s.stamps[one]) show();}
  // Only paint by hand can raise the question.
  if (Object.values(s.own).some(o=>o.touched)) {
    if (JSON.stringify(old.stamps)!==JSON.stringify(s.stamps) || !old.game) {clearTimeout(shared.later);shared.later=setTimeout(shared,150);}
  } else if (asked || dropAsk) {asked="";dropAsk=false;strip(null);}
  for (const w of s.watched) {
    const b=old.watched.find(o=>o.path===w.path);
    if (b && w.updates>b.updates) say(`${w.slot.character===undefined ? "Everybody" : nameOf(w.slot.character)} wears what you just saved.`);
  }
}

/** What to know about the whole design, such as letters that would come out mirrored. */
const advise=act(async()=>{const list=await ask("advice");$("advice-text").textContent=list.join(" ");$("advice").hidden=$("mirror-box").hidden=!list.length;});

/* ---- pictures that several characters share in the game ---- */
const nameOf=id=>people.find(p=>p.id===id)?.name ?? "";
let asked="";
/** One question at a time, in both views. Until it is answered the paint is only on the character it was made for. */
const shared=act(async()=>{
  const {open,dropped}=await ask("shared"),q=open.find(o=>o.id===one) ?? open[0],seen=JSON.stringify(q ?? null);
  if (dropAsk ? dropped && !q : seen===asked) return;
  asked=seen;
  dropAsk=false;
  strip(q && (()=>{
    const who=nameOf(q.id),others=q.others.map(nameOf),answer=everyone=>act(async()=>{strip(null);await ask("share",{id:q.id,everyone});say(everyone ? `${others.length+1} characters have your paint now. Later saves reach all of them.` : `Only ${who} has your paint. You get the small code when you put it in the game.`);});
    const parts=[...new Set(q.parts.flatMap(p=>p.split(", ")))],what=parts.length>2 ? `pictures you painted (${parts.slice(0,2).join(", ")} and more)` : `the picture you painted (${parts.join(" and ")})`;
    return [el("div",{},el("b",{textContent:"Who gets your paint?"}),el("p",{textContent:`In the game ${who} shares ${what} with ${list(others)}.`})),
      el("div",{className:"acts"},option(`Only ${who}`,"Needs a small code in Rio. You get it later.",answer(false)),option("Everyone who shares it",others.length===1 ? "Both get it. No code needed." : `All ${others.length+1} get it. No code needed.`,answer(true)))];
  }));
});
const option=(name,text,onclick)=>el("button",{type:"button",className:"choice",onclick},name,el("small",{textContent:text}));
/** After finished textures were dropped: they went to everybody who has them, as in the game. */
let dropAsk=false;
function onlyOne(ids) {
  const first=ids.includes(one) ? one : ids[0],pick=()=>{const p=el("select",{},...ids.map(i=>el("option",{value:i,textContent:nameOf(i),selected:i===first})));p.setAttribute("aria-label","Character");return p;};
  dropAsk=true;asked="";
  strip(()=>[el("div",{},el("b",{textContent:"Who gets it?"}),el("p",{textContent:`${list(ids.map(nameOf))} share this in the game, so all of them have it now. For only one of them Rio needs a small code. You get it later.`})),
    el("div",{className:"acts"},el("button",{type:"button",textContent:"Keep it on everyone",onclick:()=>{dropAsk=false;strip(null);}}),el("span",{textContent:"or"}),
      el("button",{type:"button",textContent:"Only on",onclick:act(async()=>{const id=+$q(".ask select").value;dropAsk=false;strip(null);await ask("only",{id});say(`Only ${nameOf(id)} has it now.`);})}),pick())]);
}
const $q=s=>[...document.querySelectorAll(s)].find(e=>e.offsetParent) ?? document.querySelector(s);
function strip(make) {
  for (const box of document.querySelectorAll(".asks")) {
    if (!make) {box.replaceChildren();continue;}
    const e=el("div",{className:"ask"},...make());e.setAttribute("role","status");
    box.replaceChildren(e);
  }
}

/* ---- left side ---- */
const drawing=use=>{
  const e=el("span");
  const shirt=(cls,more="")=>`<svg viewBox="0 0 40 40" aria-hidden="true"><path class="${cls}" d="M13 5 4 11l4 9 4-2v17h16V18l4 2 4-9-9-6q-7 6-14 0z"/>${more}</svg>`;
  e.innerHTML={template:'<svg viewBox="0 0 40 40" aria-hidden="true"><rect class="p" x="4" y="5" width="15" height="14"/><rect class="p" x="21" y="5" width="15" height="14"/><rect class="s" x="4" y="21" width="15" height="7"/><rect class="s" x="21" y="21" width="15" height="7"/><rect class="s" x="4" y="30" width="8" height="7"/></svg>',
    fabric:shirt("p"),front:shirt("s",'<rect class="p" x="13" y="11" width="14" height="23"/>'),logo:shirt("s",'<circle class="p" cx="20" cy="18" r="5"/>')}[use];
  return e.firstChild;
};
const NAMES={template:"Full template",fabric:"All over",front:"On the front",logo:"As a logo"};
const MEANS={template:"Every part sits where the template has it.",fabric:"Covers the whole uniform, like cloth.",front:"Sits big on the chest.",logo:"Sits small on the chest."};

function side(old) {
  if (!state.game) return;
  holder("art");holder("logo");
  $("keep").checked=state.keepOnePart;$("mirror").checked=state.mirroredLogo;
  // What is needed now is open. Ready designs matter most without an image; under one they show only through its gaps.
  if (side.art!==!!state.art) {side.art=!!state.art;$("fold-ready").open=!side.art;}
  if (state.logo && !old.logo && side.seen) $("fold-logo").open=true;
  side.seen=true;
  const whole=state.art?.use==="template";
  $("shirts").hidden=$("colors").hidden=whole;$("under").hidden=!state.art;
  $("under").textContent=whole ? "Your template already covers every part." : state.art?.use==="fabric" ? "This lies under your image. You see it only where your image is see-through." : "This lies under your image.";
  $("now-ready").textContent=whole ? "Not used" : starters.find(s=>s.id===state.starter?.id)?.name ?? (state.cloth ? "One color" : "None");
  $("now-logo").textContent=state.logo?.name ?? "None";$("now-keep").textContent=state.keepOnePart ? "Kept apart" : "Off";
  for (const b of document.querySelectorAll(".shirt")) b.setAttribute("aria-pressed",String((b.dataset.id || null)===(state.starter?.id ?? null)));
  if (JSON.stringify([old.starter?.id,!!old.cloth,!!old.art])!==JSON.stringify([state.starter?.id,!!state.cloth,!!state.art]) || !$("colors").children.length) colors();
  else for (const i of $("colors").querySelectorAll("input")) if (document.activeElement!==i) i.value=hex(i.read());
}

/** The image or the logo: what it is, how it is used, and whether its file is watched. Only what is different is touched. */
function holder(slot) {
  const now=state[slot],box=$(slot),w=watchOf(slot),seen=JSON.stringify([now?.name,w?.file,w?.problem,!!w]);
  if (box.seen!==seen) {
    box.seen=seen;
    if (!now) {
      box.view=null;
      box.replaceChildren(el("button",{type:"button",className:"empty",onclick:()=>choose(slot)},icon("picture"),slot==="art" ? "Drop your image here, or click" : "Drop a logo here, or click"));return;
    }
    // The picture stays on the screen while the rest is made again.
    box.view??=Object.assign(el("canvas"),{mark:0});
    const kids=[el("div",{className:"held"},box.view,el("b",{textContent:now.name || "Image",title:now.name}),
      el("span",{},el("button",{type:"button",className:"link",textContent:"Change",onclick:()=>choose(slot)}),el("button",{type:"button",className:"link",textContent:"Remove",onclick:()=>change({remove:slot})})))];
    if (slot==="art") {
      const uses=el("div",{className:"uses"},...Object.entries(NAMES).map(([u,n])=>{
        const b=el("button",{type:"button"},drawing(u),n);b.dataset.use=u;
        b.addEventListener("click",()=>{press(uses,b);change({use:u});});return b;
      }));
      uses.setAttribute("role","group");uses.setAttribute("aria-label","Use it as");kids.push(el("span",{className:"lab",textContent:"Use it as"}),uses,el("p",{className:"quiet means"}));
    }
    kids.push(watching(slot,now,w));box.replaceChildren(...kids);
  }
  if (!now) return;
  for (const b of box.querySelectorAll("[data-use]")) b.setAttribute("aria-pressed",String(b.dataset.use===now.use));
  if (slot==="art") box.querySelector(".means").textContent=MEANS[now.use];
  const view=box.view,fits=()=>{const t=box.querySelector("[data-use=template]");if (t) t.hidden=view.width!==view.height && now.use!=="template";};
  if (view.mark!==now.mark) {
    view.mark=now.mark;
    parcel("preview",{slot,size:192}).then(({head,data,from})=>{if (view.mark===now.mark) {paint(view,head.width,head.height,data,from);fits();}}).catch(trouble);
  } else fits();
}
/** A pressed button shows it at once, the program's answer follows. */
const press=(group,b)=>{for (const x of group.querySelectorAll("[aria-pressed]")) x.setAttribute("aria-pressed",String(x===b));};
/** One switch with one name. The line below says what it does, what it is doing, or what went wrong. */
function watching(slot,now,w) {
  const watch=act(async path=>{
    const p=path ?? await pick("picture",`Where is ${now.name}?`);
    if (p) {await ask("watch",{slot,path:p});say("From now on every save shows up here.");}
  });
  const text=w?.problem ? `The last save of ${w.file} could not be read: ${w.problem} You still see the one before.` : w ? "On. Every save shows up here. In GIMP: Ctrl+E." : "Then every save in Photoshop, GIMP or Krita shows up here.";
  const b=el("button",{type:"button",className:"switch",onclick:w ? act(()=>ask("stop-watching",slot)) : ()=>watch(null)},el("span",{},el("b",{textContent:"Watch this file"}),el("small",{textContent:text})),el("i"));
  b.setAttribute("role","switch");b.setAttribute("aria-checked",String(!!w));
  // The file may lie in one of the usual folders: then one click is enough.
  if (!w) ask("find",slot).then(path=>{
    if (!path || !b.isConnected) return;
    b.onclick=()=>watch(path);b.title=path;
  }).catch(()=>{});
  return el("div",{className:w?.problem ? "watch problem" : "watch"},b);
}

const choose=act(async slot=>{
  const p=await pick("picture",slot==="art" ? "Choose your image" : "Choose a logo");
  // From here we know where it lies, so it is watched right away.
  if (p) await ask("watch",{slot,path:p});
});

/* ---- ready designs ---- */
function jersey(canvas,flat) {
  // The template's front and sleeves, cut to a small shirt.
  const c=canvas.getContext("2d",{willReadFrequently:true}),n=canvas.width=canvas.height=184,k=n/100,s=flat.width/2048;
  c.scale(k,k);c.imageSmoothingQuality="high";
  const cut=(points,f)=>{c.save();c.beginPath();points.forEach((p,i)=>i ? c.lineTo(...p) : c.moveTo(...p));c.closePath();c.clip();f();c.restore();};
  for (const m of [1,-1]) {
    c.save();if (m<0) {c.translate(100,0);c.scale(-1,1);}
    cut([[32,13],[3,34],[14,54],[33,42]],()=>{c.translate(18,34);c.rotate(-.62);c.drawImage(flat,256*s,960*s,512*s,512*s,-26,-14,46,34);});
    c.restore();
  }
  cut([[30,12],[42,17],[50,18.5],[58,17],[70,12],[72,40],[72,92],[28,92],[28,40]],()=>c.drawImage(flat,100*s,0,824*s,960*s,27,11,46,82));
  c.strokeStyle="rgb(128 134 131 / .7)";c.lineWidth=.8;c.stroke(new Path2D("M30 12 3 34l11 20 14-10v48h44V44l14 10 11-20-27-22q-20 13-40 0z"));
}
async function shirts() {
  const first=$("first-shirts"),small=$("shirts"),work=[];
  first.replaceChildren();
  small.replaceChildren(el("button",{type:"button",className:"shirt",onclick:()=>change({starter:null})},el("span",{className:"plain",textContent:"None"})));
  for (const s of starters) {
    const pair=[first,small].map(box=>{
      const c=el("canvas"),b=el("button",{type:"button",className:"shirt wait",onclick:()=>{press(small,small.querySelector(`[data-id="${s.id}"]`));change({starter:{id:s.id,colors:s.colors.map(x=>x[1])}});}},c,box===first ? s.name : "");
      if (box===small) {b.title=s.name;b.setAttribute("aria-label",s.name);}
      b.dataset.id=s.id;b.setAttribute("aria-pressed","false");box.append(b);return c;
    });
    work.push([s,pair]);
  }
  // One after the other, so that the characters are not kept waiting.
  for (const [s,pair] of work) {
    const {head,data,from}=await parcel("preview",{starter:{id:s.id,colors:[]},size:512}),flat=el("canvas");
    paint(flat,head.width,head.height,data,from);for (const c of pair) {jersey(c,flat);c.parentElement.classList.remove("wait");}
  }
}
function colors() {
  const box=$("colors"),s=starters.find(s=>s.id===state.starter?.id);
  const field=(name,read,write)=>{
    const i=el("input",{type:"color",value:hex(read())});let waiting=null,busy=false;
    i.read=read;
    // Only the newest color counts. While it moves, the program paints what is on the screen; the rest follows afterwards.
    const push=async()=>{
      if (busy) return;
      busy=true;
      while (waiting) {const w=waiting;waiting=null;await change(w);}
      busy=false;
    };
    i.addEventListener("input",()=>{pace(true);waiting={...write(rgb(i.value)),passing:true};push();});
    i.addEventListener("change",()=>{pace(false);waiting=write(rgb(i.value));push();});
    return el("label",{className:name.includes("your image") ? "auto" : ""},i,name);
  };
  if (s) {
    const read=n=>state.starter?.colors[n] ?? s.colors[n][1];
    box.replaceChildren(...s.colors.map(([name],n)=>field(name,()=>read(n),c=>({starter:{id:s.id,colors:s.colors.map((_,j)=>j===n ? c : read(j))}}))));
  } else {
    box.replaceChildren(field(state.cloth || !state.art ? "Color of the cloth" : "Cloth: color from your image",()=>state.cloth ?? [255,255,255],c=>({cloth:c})),
      ...(state.cloth ? [el("button",{type:"button",className:"link",textContent:"Use the color from the image",hidden:!state.art,onclick:()=>change({cloth:null})})] : []));
  }
}

/* ---- one character ---- */
let moving=false;
/** The large model comes first while it is open. */
const pace=on=>{moving=on ?? moving;wall.pace=one!==null ? (moving || turner?.working ? "none" : "one by one") : moving ? "seen" : "all";};
function make() {
  if (turner || !Turner_) return;
  try {
    turner=new Turner_($("turn"),id=>{if (id===one) {$("stage").classList.remove("wait");}pace();});
    turner.onspin=on=>{$("spin").setAttribute("aria-pressed",String(on));if (on) facing(null);};
    for (const n of ["pointerdown","keydown"]) $("turn").addEventListener(n,e=>{if (e.key!=="Tab") facing(null);});
  } catch {$("no3d").hidden=false;$("turn").hidden=true;}
}
const facing=side=>{for (const b of document.querySelectorAll("[data-turn]")) b.setAttribute("aria-pressed",String(b.dataset.turn===side));};
/** The small pictures stand in until the model is there: opening somebody answers at once. */
function stand(id) {
  const card=wall.cards.find(c=>c.info.id===id),back=turner && Math.abs(((turner.yaw%360)+540)%360-180)>90 ? 1 : 0;
  const put=(canvas,from)=>{
    canvas.width=0;
    if (!from?.width) return;
    const w=from.width,h=from.height,d=from.getContext("2d",{willReadFrequently:true}).getImageData(0,0,w,h).data;let l=w,r=0,t=h,b=0;
    for (let y=0,i=3;y<h;y++) for (let x=0;x<w;x++,i+=4) if (d[i]) {if (x<l) l=x;if (x>r) r=x;if (y<t) t=y;if (y>b) b=y;}
    if (r<l) return;
    canvas.width=r-l+1;canvas.height=b-t+1;canvas.getContext("2d").drawImage(from,l,t,r-l+1,b-t+1,0,0,r-l+1,b-t+1);
  };
  put($("stand-new"),card?.shown>=0 && !wall.old ? card.pics[back] : card?.kept?.new?.pics[back]);
  put($("stand-old"),wall.old ? card?.pics[back] : card?.kept?.old?.pics[back]);
}
function open(id) {
  if (one===null) {facing("0");if (turner) {turner.yaw=turner.tilt=0;turner.zoom=1;turner.goal=null;}}
  const same=turner?.now?.id===id && turner.now.far===far,same0=one!==null;
  one=id;make();stand(id);$("one").hidden=false;$("stage").classList.toggle("wait",!same && !!turner);
  sessionStorage.setItem("one",id);
  about();tabs(same0 ? tab : "one");show();$("back").focus({preventScroll:true});
}
function shut() {
  if (one===null) return;
  const id=one;one=null;$("one").hidden=true;tabs();turner?.spin(false);sessionStorage.removeItem("one");pace();
  const box=wall.cards.find(c=>c.info.id===id)?.box;box?.focus({preventScroll:true});box?.scrollIntoView({block:"nearest"});
}
const show=act(async()=>{
  if (!turner || one===null) return;
  const id=one,job=turner.show(id,far);pace();await job;pace();
  // The neighbours are the likely next ones.
  if (one===id && !moving) for (const n of [1,-1]) turner.model(beside(n),far).catch(()=>{});
});
const beside=n=>{const i=people.findIndex(p=>p.id===one);return people[(i+n+people.length)%people.length].id;},step=n=>open(beside(n));
/** Who gets the change: everybody, or only the one on the stage. */
let tab="one";
function tabs(t=tab) {
  tab=t;const open=one!==null,mine=open && tab==="one";
  $("tabs").hidden=!open;$("everybody").hidden=mine;$("about").hidden=!mine;
  for (const [id,on] of [["tab-all",!mine],["tab-one",mine]]) {$(id).setAttribute("aria-selected",String(on));$(id).tabIndex=on ? 0 : -1;}
  if (open) for (const [k,v] of [["role","tabpanel"],["aria-labelledby","tab-all"]]) $("everybody").setAttribute(k,v);
  else for (const k of ["role","aria-labelledby"]) $("everybody").removeAttribute(k);
}
function about() {
  const p=people.find(p=>p.id===one),own=state.own[one],slot={character:one},w=watchOf(slot),box=$("about");
  $("who").textContent=p.name;$("tab-one").textContent=`Only ${p.name}`;
  const now=wall.cards.find(c=>c.info.id===one)?.notes ?? [],notes=[...new Set([...now,...p.notes])],seen=JSON.stringify([one,own,w,notes]);
  if (box.dataset.seen===seen) return;
  box.dataset.seen=seen;
  const parts=[];
  const touch=act(async()=>{
    const r=await ask("touch-up",{id:one});await ask("show",{path:r.folder});
    say(`Paint in ${r.files.length===1 ? r.files[0] : "these files"} and save. ${p.name} changes here.`);
  });
  const hand=el("div",{className:"hand takes"},el("h2",{className:"first",textContent:"Paint by hand"}));
  if (w) {
    hand.append(el("div",{className:w.problem ? "live problem" : "live"},el("b",{textContent:"Watching the folder"}),el("span",{textContent:w.problem || `Paint on the layer PAINT HERE and save (in GIMP: Ctrl+E). ${p.name} changes here.`})),
      el("div",{className:"acts"},el("button",{type:"button",textContent:"Show the folder",onclick:act(()=>ask("show",{path:w.path}))}),
        el("button",{type:"button",textContent:"Stop watching",onclick:act(()=>ask("stop-watching",slot))})));
  } else {
    if (own?.touched) hand.append(el("p",{textContent:`${p.name} wears your own paint.`}));
    else hand.append(el("ol",{className:"steps"},...["Get the pictures. Your uniform is already on them.","Paint on them in Photoshop, GIMP or Krita, and save.",`${p.name} changes right here.`].map(t=>el("li",{},el("span",{textContent:t})))));
    hand.append(el("div",{className:"acts"},el("button",{type:"button",textContent:own?.touched ? "Go on painting" : "Get the pictures to paint",onclick:touch})));
  }
  const dropper=el("button",{type:"button",className:"empty"},icon("picture"),"Drop painted files here, or click");
  dropper.addEventListener("click",()=>files(f=>take(f,slot)));
  target(hand,slot);hand.append(dropper);
  if (own?.touched) hand.append(el("button",{type:"button",className:"link",textContent:"Back to automatic",onclick:act(async()=>{
    if (await question(`Remove your paint from ${p.name}?`,`${p.name} wears the same uniform as everybody again. Your files stay in their folder, and Undo brings the paint back.`,"Keep it","Remove it")==="Remove it") await ask("character",{id:one,forget:true});
  })}));
  parts.push(hand);
  if (p.looks.length) parts.push(el("div",{},el("h2",{textContent:"How much changes"}),el("span",{className:"pair"},...p.looks.map((l,i)=>{
    const b=el("button",{type:"button",textContent:l.label});
    b.addEventListener("click",act(()=>{press(b.parentElement,b);return ask("character",{id:one,look:i ? l.id : null});}));
    b.setAttribute("aria-pressed",String((own?.look ?? p.looks[0].id)===l.id));return b;
  }))));
  if (notes.length || p.ownPart) parts.push(el("div",{},el("h2",{textContent:"Good to know"}),el("ul",{},...notes.map(n=>el("li",{textContent:n})),
    ...(p.ownPart && !notes.some(n=>n.includes(p.ownPart)) ? [el("li",{textContent:`Keeps the original ${p.ownPart}, so you can tell the colors apart. To change that, open Look-alikes under Everybody.`})] : []))));
  box.replaceChildren(...parts);
}

/* ---- files dropped or chosen ---- */
/** What the program answers to itself. To GIMP's own .xcf it says how to save a file that it can read. */
const PICTURE=/\.(png|jpe?g|psd|webp|kra|ora|xcf)$/i;
/** Browsers read more kinds of pictures than the program does. Anything it does not know is turned into a PNG first. */
async function bytes(file) {
  if (PICTURE.test(file.name)) return [await file.arrayBuffer(),file.name];
  try {
    const p=await createImageBitmap(file),c=el("canvas",{width:p.width,height:p.height});c.getContext("2d").drawImage(p,0,0);
    const b=await new Promise(k=>c.toBlob(k));return [await b.arrayBuffer(),file.name.replace(/\.[^.]*$/,"")+".png"];
  } catch {throw Error(`${file.name} is not a picture. Use a PSD, PNG, JPEG, KRA or ORA file.`);}
}
/** Everything that was dropped, folders with all their files. Must be called while the drop is handled. */
function dropped(data) {
  const entries=[...data.items ?? []].map(i=>i.webkitGetAsEntry?.()).filter(Boolean),plain=[...data.files];
  if (!entries.some(e=>e.isDirectory)) return Promise.resolve(plain);
  const walk=async e=>{
    if (e.isFile) return [await new Promise((k,no)=>e.file(k,no))];
    const reader=e.createReader(),all=[];
    // A folder gives its files in parts.
    for (;;) {const part=await new Promise((k,no)=>reader.readEntries(k,no));if (!part.length) break;all.push(...part);}
    return (await Promise.all(all.map(walk))).flat();
  };
  return Promise.all(entries.map(walk)).then(l=>l.flat());
}
const NAMED=/^tex1_\d+x\d+_.*\.png$/i,list=(names,most=4)=>names.length>most+1 ? names.slice(0,most).join(", ")+` and ${names.length-most} more` :
  names.length>1 ? names.slice(0,-1).join(", ")+" and "+names.at(-1) : names[0];

/** Finished textures under Rio's names: each goes to its character. */
async function named(files) {
  const added=new Set(),unknown=[],problems=[];let part=[],size=0,times=0,both=[];
  const push=async()=>{
    if (!part.length) return;
    const head=new TextEncoder().encode(JSON.stringify(part.map(f=>({name:f.name,size:f.size})))),n=new Uint8Array(4);new DataView(n.buffer).setUint32(0,head.length,true);
    const r=await ask("named",new Blob([n,head,...part]));
    times++;both=r.shared;for (const a of r.added) added.add(a);unknown.push(...r.unknown);problems.push(...r.problems);part=[];size=0;
  };
  // The smaller copies of a texture (_mip1 and so on) are made again from the large one.
  for (const f of files.filter(f=>!/_mip\d+\.png$/i.test(f.name))) {part.push(f);size+=f.size;if (size>120e6) await push();}
  await push();
  if (times===1 && both.length>1) onlyOne(both);
  const good=added.size ? `Added to ${list([...added])}.` : "";
  if (!unknown.length && !problems.length) return say(good || "There was nothing to add.");
  const text=[good];
  if (unknown.length) text.push(`${unknown.length===1 ? `${unknown[0]} belongs` : `${unknown.length} pictures belong`} to no character. Pictures of parks and menus cannot be used here.`);
  for (const p of problems.slice(0,3)) text.push(`${p.name}: ${p.problem}`);
  await question(added.size ? "Some pictures were added" : "These pictures could not be matched",text.filter(Boolean).join("\n\n"),"OK");
}

const take=act(async(files,slot)=>{
  files=[...files];
  if (!files.length) return;
  const design=files.find(f=>/\.uniform$/i.test(f.name));
  if (design) return openDesign(design);
  if (!state.game) throw Error("Choose your game first, then drop your image.");
  const textures=files.filter(f=>NAMED.test(f.name));
  if (textures.length) return named(textures);
  const pictures=files.filter(f=>/^image\//.test(f.type) || PICTURE.test(f.name)).sort((a,b)=>/\.xcf$/i.test(a.name)-/\.xcf$/i.test(b.name));
  if (!pictures.length) throw Error(files.length===1 ? `${files[0].name} is not a picture. Use a PSD, PNG, JPEG, KRA or ORA file.` : "There are no pictures in there.");
  if (typeof slot==="object") {
    // Beside a file that GIMP exported, its own .xcf is not needed.
    for (const f of pictures.filter((f,i)=>!i || !/\.xcf$/i.test(f.name))) {const [data,name]=await bytes(f);await ask("painted",data,slot.character+"/"+name);}
    return;
  }
  const slow=setTimeout(()=>say(`Reading ${pictures[0].name}`),350);
  try {const [data,name]=await bytes(pictures[0]);await ask(slot,data,name);} finally {clearTimeout(slow);}
  if (pictures.length>1) say(`Using ${pictures[0].name}. A uniform is made from one image at a time.`);
});
const targets=new WeakMap(),target=(e,slot)=>targets.set(e,slot);
const under=e=>{for (let n=e.target;n;n=n.parentElement) if (targets.has(n)) return n;return null;};
let depth=0;
const near=e=>{
  const t=under(e);
  for (const n of document.querySelectorAll(".near")) if (n!==t) n.classList.remove("near");
  t?.classList.add("near");$("over").hidden=!!t || depth<=0 || !state.game;document.body.classList.toggle("dragging",depth>0);
};
const holds=e=>[...e.dataTransfer?.types ?? []].includes("Files");
addEventListener("dragenter",e=>{if (holds(e)) {depth++;near(e);}});
addEventListener("dragleave",e=>{if (holds(e)) {depth--;if (depth<=0) {depth=0;$("over").hidden=true;document.body.classList.remove("dragging");for (const n of document.querySelectorAll(".near")) n.classList.remove("near");}}});
addEventListener("dragover",e=>{if (holds(e)) {e.preventDefault();near(e);}});
addEventListener("drop",e=>{
  if (!holds(e)) return;
  e.preventDefault();depth=0;$("over").hidden=true;document.body.classList.remove("dragging");
  const t=under(e);for (const n of document.querySelectorAll(".near")) n.classList.remove("near");
  const slot=t ? targets.get(t) : "art";
  dropped(e.dataTransfer).then(f=>take(f,slot),trouble);
});
function files(then,accept="image/*,.psd,.kra,.ora,.xcf") {
  const f=$("file");f.accept=accept;f.multiple=accept!==".uniform";f.value="";f.onchange=act(()=>f.files.length ? then([...f.files]) : null);f.click();
}
async function openDesign(file) {
  if (!state.game) throw Error("Choose your game first, then open the design.");
  if (state.unsaved && started() && await question("Open another design?","The one you have open is not saved. Undo brings it back until you close Uniform Maker.","Keep this one","Open it")!=="Open it") return;
  await ask("open",await file.arrayBuffer());
}

/* ---- buttons ---- */
const useGame=act(async path=>{
  $("pick-game").disabled=true;$("game-note").textContent="Reading your game. The first time takes a moment.";
  try {await ask("open-game",{path});} finally {$("pick-game").disabled=false;$("game-note").textContent="";}
});
const chooseGame=async()=>{const p=await pick("game","Choose your game");if (p) await useGame(p);};
const template=act(async(psd,design)=>{
  const file=await ask("template",{psd,design});
  save(file,(design ? state.name || "My uniform" : "Uniform template")+(psd ? ".psd" : ".png"));
  say(design ? "It is in your downloads. Paint on it in Photoshop, GIMP or Krita, then drop it here." : "The template is in your downloads. Paint inside the marked areas, then drop it here.");
});
/** A button that cannot work yet says what comes first. */
const press_=(id,f)=>$(id).addEventListener("click",act(async()=>{$("menu").open=false;if ($(id).getAttribute("aria-disabled")==="true") return say($(id).title,false,true);await f();}));
const menu=press_;
$("pick-game").addEventListener("click",chooseGame);
for (const id of ["cloth","choose-image"]) $(id).addEventListener("click",()=>choose("art"));target($("cloth"),"art");
// The whole section takes a drop, not only the small box in it.
for (const s of ["art","logo"]) {const box=$(s).closest("section,details");box.classList.add("takes");target(box,s);}
$("template-first").addEventListener("click",()=>template(true,false));
menu("template-psd",()=>template(true,false));menu("template-png",()=>template(false,false));menu("go-on",()=>template(true,true));
menu("change-game",chooseGame);
menu("new",async()=>{
  if (state.unsaved && started() && await question("Start a new design?","The one you have open is not saved. Undo brings it back until you close Uniform Maker.","Keep this one","Start new")!=="Start new") return;
  await ask("new");
});
menu("clear",async()=>{await ask("clear");say("The prepared files are gone. They are made again when you open the game.");});
menu("quit",async()=>{
  // From this moment on no other answer counts, also none that is already on its way.
  const bye=ask("quit");stop();wall.enabled=false;wall.tell();await bye;
  document.body.replaceChildren(el("main",{className:"intro bye"},el("h1",{textContent:"Uniform Maker is closed"}),el("p",{textContent:"Your design is kept. You can close this page."})));
});
$("undo").addEventListener("click",act(()=>ask("undo")));$("redo").addEventListener("click",act(()=>ask("redo")));
$("open").addEventListener("click",()=>files(([f])=>openDesign(f),".uniform"));
const saveDesign=act(async()=>{
  if (state.mayHoldGameArt && await question("This design may hold parts of the game","On one or more characters your paint could not be told apart from the game's own picture. Keep this design file to yourself. To share it, go back to automatic on that character, or paint again on a layer of its own.","Cancel","Save anyway")!=="Save anyway") return;
  save(await ask("save"),(state.name || "My uniform")+".uniform");say(state.mayHoldGameArt ? "Saved in your downloads. Keep this file to yourself." : "Saved in your downloads. Send this file to anybody who should have the uniform.");});
press_("save",saveDesign);press_("export",()=>send(state,people.length,name=>ask("change",{name}),saveDesign,kept,keep));
$("name").addEventListener("change",()=>change({name:$("name").value.trim()}));
$("name").addEventListener("keydown",e=>{if (e.key==="Enter") e.target.blur();});
$("mirror").addEventListener("change",()=>change({mirroredLogo:$("mirror").checked}));
$("keep").addEventListener("change",()=>change({keepOnePart:$("keep").checked}));
$("find").addEventListener("input",()=>wall.find($("find").value));wall.all=()=>{$("find").value="";wall.find("");$("find").focus();};
const both=(a,b,first)=>{$(a).setAttribute("aria-pressed",String(first));$(b).setAttribute("aria-pressed",String(!first));};
for (const [id,old] of [["show-new",false],["show-old",true]]) $(id).addEventListener("click",()=>{both("show-new","show-old",!old);wall.original(old);});
for (const [id,f] of [["near",false],["far",true]]) $(id).addEventListener("click",()=>{far=f;both("near","far",!f);keep({far});$("stage").classList.add("wait");show();});
for (const [id,t] of [["tab-all","all"],["tab-one","one"]]) $(id).addEventListener("click",()=>tabs(t));
$("tabs").addEventListener("keydown",e=>{
  if (e.key!=="ArrowLeft" && e.key!=="ArrowRight") return;
  e.preventDefault();e.stopPropagation();tabs(tab==="one" ? "all" : "one");$(tab==="one" ? "tab-one" : "tab-all").focus();
});
$("back").addEventListener("click",shut);$("before").addEventListener("click",()=>step(-1));$("after").addEventListener("click",()=>step(1));
for (const b of document.querySelectorAll("[data-turn]")) b.addEventListener("click",()=>{turner?.to(+b.dataset.turn);facing(b.dataset.turn);});
$("spin").addEventListener("click",()=>turner?.spin(!turner.spinning));
addEventListener("keydown",e=>{
  if ($("dialog").open) return;
  const typing=e.target.matches("input[type=text],input[type=search],#name"),cmd=e.ctrlKey || e.metaKey,k=e.key.toLowerCase();
  if (cmd && k==="s") {e.preventDefault();return $("save").click();}
  if (typing) return;
  if (cmd && k==="z") {e.preventDefault();return $(e.shiftKey ? "redo" : "undo").click();}
  if (cmd && k==="y") {e.preventDefault();return $("redo").click();}
  if (cmd || e.altKey) return;
  if (e.key==="Escape") {if ($("menu").open) $("menu").open=false; else shut();}
  if (one!==null && (e.key==="ArrowLeft" || e.key==="ArrowRight") && !e.target.matches("input")) {e.preventDefault();step(e.key==="ArrowLeft" ? -1 : 1);}
});
addEventListener("click",e=>{if (!$("menu").contains(e.target)) $("menu").open=false;});
wall.near=id=>{if (one===null) {make();turner?.model(id,far).catch(()=>{});}};

const tour=new Tour({tabs,state:()=>state,one:()=>one,open,shut,turner:()=>turner,people:()=>people});
menu("tour",()=>tour.start());
let program={};
menu("help",()=>{
  const d=$("dialog"),facts=`Uniform Maker ${program.version}\n${program.computer}\n${navigator.userAgent}`;
  const copy=el("button",{textContent:"Copy these lines"});
  copy.addEventListener("click",act(async()=>{await navigator.clipboard.writeText(facts);copy.textContent="Copied";setTimeout(()=>copy.textContent="Copy these lines",2500);}));
  const done=el("button",{className:"main",textContent:"Done"});done.addEventListener("click",()=>d.close());
  d.replaceChildren(el("header",{},el("h2",{textContent:"Version and help"})),el("div",{className:"in"},
    el("p",{textContent:"Something went wrong? Report it with what you did, what you saw, and these lines. A screenshot helps. Please never send your game or files from it."}),
    el("p",{className:"facts",id:"facts",textContent:facts}),
    el("p",{},el("a",{href:"https://github.com/Cjericho4/mssb-modding/issues/new/choose",target:"_blank",rel:"noreferrer",textContent:"Report a problem"})," or ",
      el("a",{href:"https://mssb.coltonjbradshaw.com/uniform-maker/",target:"_blank",rel:"noreferrer",textContent:"look for a newer version"}),". Both open the internet. Uniform Maker itself never does.")),
    el("footer",{},copy,done));
  d.showModal();
});

/* ---- start ---- */
(async()=>{
  try {
    let first=await ask("state");
    program=first.about;$("version").textContent=program.version;
    kept=first.remembered;far=!!kept.far;both("near","far",!far);pick.last=kept.places ??= {};pick.keep=()=>keep({places:kept.places});
    // The page was closed or loaded again during the tour: the own design comes back.
    if (first.practice) {await ask("practice",false);first=await ask("state");}
    if (!first.game && first.last) {screen("game");$("game-note").textContent="Opening your game";$("pick-game").disabled=true;
      try {await ask("open-game",{path:first.last});} catch (e) {if (e instanceof Closed) throw e;say(e.message,true);}
      $("game-note").textContent="";$("pick-game").disabled=false;
    }
    if (first.news) say(first.news,true);
    ({Turner:Turner_}=await import("./turn.mjs"));
    await news(await ask("state"));
    // For the tests.
    window.uniformMaker={wall,tour,get state() {return state;},get turner() {return turner;}};
    follow();
    const was=sessionStorage.getItem("one");
    if (was!==null && started()) open(+was);
    if (!kept.tour && await tour.offer()) await tour.start();
  } catch (e) {screen("game");trouble(e);}
})();
