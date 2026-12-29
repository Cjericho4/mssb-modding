// Wall and hazard designer. It edits the `rules` part of a park release and never writes game data.
// Wall numbers are whole tenths of a game unit. Evidence: docs/GEOMETRY_WRITER.md and slots/README.md.

const WALL_PARK="mario-stadium";
const DIRT=4.25;
const BEND_START=0.306,BEND_PEAK=0.569;
const OFFLINE="Offline research only. This cannot be used in Front Office, installed, played on NetPlay or exported for play.";

/** The stock wall, left to right, from CORNERS in geometry/geometry.py. Home plate is (0, 0). */
export const CORNERS=[[-60.703,52.091],[-59.134,54.609],[-57.422,57.357],[-41.547,82.787],[-13.305,100.038],
  [15.781,100.038],[57.461,57.396],[60.701,54.090]];

export const WALL_CONTROLS=[
  {name:"left",label:"Left wall height",min:40,max:80,help:"From the left pole to left-center"},
  {name:"right",label:"Right wall height",min:40,max:80,help:"From right-center to the right pole"},
  {name:"center",label:"Center moves in",min:0,max:40,help:"Brings the center wall closer to home"},
  {name:"bend",label:"Right-center bend",min:0,max:40,help:"Pushes a corner in toward home"},
];

export const PRESETS=[
  {id:"stock",name:"Stock",about:"The original wall",wall:{left:40,center:0,right:40,bend:0},shots:17,bounces:16,homers:1},
  {id:"tall-left",name:"Green Monster",about:"Tall left field",wall:{left:75,center:0,right:40,bend:0},shots:6,bounces:5,homers:1},
  {id:"angled-right",name:"Angled right",about:"Taller, closer and bent",wall:{left:40,center:0,right:65,bend:30},shots:8,bounces:7,homers:1},
  {id:"short-center",name:"Short center",about:"Center is closer",wall:{left:40,center:40,right:40,bend:0},shots:17,bounces:13,homers:4,
    extra:"One full 3-inning game was also finished."},
];

/** What each park has: [hazard, stock count, count with "more"]. */
export const HAZARDS={
  "yoshi-park":{items:[["Plants",6,10]]},
  "bowser-castle":{items:[["Thwomps",6,10],["Fireball spots",6,10]]},
  "wario-palace":{items:[["Tornado machines",2,5]]},
  "dk-jungle":{items:[["Barrel cannons",2,5]],note:"Klaptraps stay as they are."},
};
const HAZARD_NAMES={stock:"Stock",none:"None",more:"More"};

export const stockRules=()=>({wall:{...PRESETS[0].wall},hazards:"stock"});
export const presetFor=wall=>PRESETS.find(p=>WALL_CONTROLS.every(c=>p.wall[c.name]===wall[c.name])) ?? null;
export const isStock=rules=>rules.hazards==="stock" && presetFor(rules.wall)===PRESETS[0];

function exactKeys(value,names,what) {
  if (value===null || typeof value!=="object" || Array.isArray(value)) throw Error(what+" are missing or damaged.");
  const found=Object.keys(value);
  if (found.length!==names.length || !names.every(n=>Object.hasOwn(value,n))) throw Error(what+" have missing or unknown settings.");
}

/** Returns a clean copy of the rules, or throws when they are damaged or not allowed in this park. */
export function checkRules(parkId,rules) {
  if (typeof parkId!=="string" || !parkId) throw Error("Choose a park first.");
  exactKeys(rules,["wall","hazards"],"The park rules");
  exactKeys(rules.wall,WALL_CONTROLS.map(c=>c.name),"The wall settings");
  for (const {name,label,min,max} of WALL_CONTROLS) {
    const value=rules.wall[name];
    if (!Number.isInteger(value) || value<min || value>max) throw Error(`${label} must be from ${units(min)} to ${units(max)}, in steps of 0.1.`);
  }
  if (typeof rules.hazards!=="string" || !Object.hasOwn(HAZARD_NAMES,rules.hazards)) throw Error("Hazards must be stock, none or more.");
  const {left,center,right,bend}=rules.wall;
  if (431*center+1000*bend>40000) throw Error("The right-center corner exceeds 4 units.");
  const clean={wall:{left,center,right,bend},hazards:rules.hazards};
  if (parkId!==WALL_PARK && presetFor(clean.wall)!==PRESETS[0]) throw Error("Only Mario Stadium's wall can change.");
  if (clean.hazards!=="stock" && !Object.hasOwn(HAZARDS,parkId)) throw Error("This park's hazards cannot change.");
  return clean;
}

const units=tenths=>(tenths/10).toFixed(1);
const mix=(a,b,t)=>a.map((v,k)=>v+(b[k]-v)*t);
const toward=([x,z],distance)=>{const away=Math.hypot(x,z);return [-x/away*distance,-z/away*distance];};
const push=([x,z],distance)=>{const [dx,dz]=toward([x,z],distance);return [x-dx,z-dz];};

/**
 * Shape.at interpolates vectors between keys, but shifts each active key toward home.
 */
export function wallPoints(wall) {
  const left=(wall.left-40)/10,right=(wall.right-40)/10,center=wall.center/10,bend=wall.bend/10;
  const none=[0,0],inLeft=toward(CORNERS[4],center),inRight=toward(CORNERS[5],center);
  const point=(run,t,rise,shift)=>{
    const [x,z]=t ? mix(CORNERS[run],CORNERS[run+1],t) : CORNERS[run];
    return {run,t,x:x+shift[0],z:z+shift[1],height:4+rise,inward:Math.hypot(...shift)};
  };
  const at=(run,t,active,a,b,distance)=>active
    ? toward(mix(CORNERS[run],CORNERS[run+1],t),distance) : mix(a,b,t);
  return [
    point(0,0,0,none),point(1,0,0,none),point(2,0,left,none),point(3,0,left,none),
    point(3,1/3,0,at(3,1/3,left,none,inLeft,center/3)),point(4,0,0,inLeft),point(5,0,0,inRight),
    point(5,BEND_START,0,at(5,BEND_START,right||bend,inRight,none,center*(1-BEND_START))),
    point(5,BEND_PEAK,right,at(5,BEND_PEAK,right||bend,inRight,none,center*(1-BEND_PEAK)+bend)),
    point(6,0,right,none),point(6,1,0,none),
  ];
}

/** Distance from home plate to the wall. 0 degrees is straight center, negative is left field. */
export function wallDistance(points,degrees) {
  const angle=degrees*Math.PI/180,ux=Math.sin(angle),uz=Math.cos(angle);
  for (let i=1;i<points.length;i++) {
    const a=points[i-1],b=points[i],sa=a.x*uz-a.z*ux,sb=b.x*uz-b.z*ux;
    if (sa===sb || sa*sb>0) continue;
    const t=sa/(sa-sb),distance=(a.x+(b.x-a.x)*t)*ux+(a.z+(b.z-a.z)*t)*uz;
    if (distance>0) return distance;
  }
  return null;
}

/** What is known about a wall. Only an exact preset has been tested in the game. */
export function wallProof(wall) {
  const p=presetFor(wall);
  if (!p) return {tested:false,title:"Not tested",text:"No one has tried this exact shape. Bounces, home runs and fielding are unknown, even if it is close to a preset."};
  return {tested:true,title:"Tested offline",
    text:`${p.shots} test shots: ${p.bounces} bounced off the wall, ${p.homers} ${p.homers===1 ? "was a home run" : "were home runs"}.${p.extra ? " "+p.extra : ""} Balls were placed near chosen spots, so this is not a home run rate.`};
}

export function hazardProof(choice) {
  if (choice==="stock") return "The park's original hazards.";
  return "Tested offline: a 3-inning game finished with no emulator errors."+(choice==="more" ? " Every added hazard reacted to a test ball." : "");
}

const STOCK_POINTS=wallPoints(PRESETS[0].wall);
const SPOTS=[["Left",-30,"end"],["Center",0,"middle"],["Right",30,"start"]];
const SCALE=3.2;
const at=([x,z])=>`${((x+78)*SCALE).toFixed(1)},${((120-z)*SCALE).toFixed(1)}`;
const path=points=>points.map(at).join(" ");
const flat=points=>points.map(p=>[p.x,p.z]);

export function mountLayout(host,onChange=()=>{}) {
  const doc=host.ownerDocument;
  const fill=(node,props,kids)=>{
    for (const [name,value] of Object.entries(props)) {
      if (typeof value==="function") node.addEventListener(name,value);
      else if (value!==false) node.setAttribute(name,value===true ? "" : String(value));
    }
    node.append(...kids);
    return node;
  };
  const el=(tag,props={},...kids)=>fill(doc.createElement(tag),props,kids);
  const svg=(tag,props={},...kids)=>fill(doc.createElementNS("http://www.w3.org/2000/svg",tag),props,kids);
  const write=(node,text)=>{if (node.textContent!==text) node.textContent=text;};

  let park="",rules=stockRules(),refresh=()=>{};
  const root=el("div",{class:"lay"});
  host.replaceChildren(root);
  const changed=()=>{refresh();onChange();};

  function warning() {
    const box=el("p",{class:"lay-warning",role:"status"});
    return {box,refresh() {const text=isStock(rules) ? "" : OFFLINE;write(box,text);box.hidden=!text;}};
  }

  function field(points) {
    const wall=flat(points),stock=flat(STOCK_POINTS),moved=points.some(p=>p.inward);
    const top=points.map(p=>push([p.x,p.z],p.height));
    const fair=[[0,0],...wall.slice(2,-1)];
    const parts=[
      svg("polygon",{class:"lay-foul",points:path([...stock,[24,-5],[-24,-5]])}),
      svg("polygon",{class:"lay-grass",points:path(fair)}),
      svg("polygon",{class:"lay-dirt",points:path([...stock,...stock.map(p=>push(p,-DIRT)).reverse()])}),
      svg("polygon",{class:"lay-dirt",points:path([[0,-3],[24,21],[17,36],[0,43],[-17,36],[-24,21]])}),
      svg("polygon",{class:"lay-grass",points:path([[0,3],[16.4,19.4],[0,35.8],[-16.4,19.4]])}),
      svg("polyline",{class:"lay-line",points:path([CORNERS[2],[0,0],CORNERS[6]])}),
      ...[[0,0],[19.4,19.4],[0,38.8],[-19.4,19.4]].map(([x,z])=>
        svg("polygon",{class:"lay-base",points:path([[x,z-1.3],[x+1.3,z],[x,z+1.3],[x-1.3,z]])})),
      svg("polygon",{class:"lay-wall",points:path([...wall,...top.reverse()])}),
      svg("polyline",{class:"lay-face",points:path(wall)}),
    ];
    if (moved) parts.push(svg("polyline",{class:"lay-old",points:path(stock)}));
    for (const [name,angle,anchor] of SPOTS) {
      const before=wallDistance(STOCK_POINTS,angle).toFixed(1),now=wallDistance(points,angle).toFixed(1);
      const r=angle*Math.PI/180,out=wallDistance(STOCK_POINTS,angle)+Math.max(...points.map(p=>p.height))+3;
      const [x,y]=at([Math.sin(r)*out,Math.cos(r)*out]).split(",");
      parts.push(svg("text",{x,y:y-15,"text-anchor":anchor,class:"lay-name"},name),
        svg("text",{x,y,"text-anchor":anchor,class:before===now ? "lay-number" : "lay-number lay-new"},before===now ? now : `${before} → ${now}`));
    }
    return parts;
  }

  function front(points) {
    let far=0;
    const spans=STOCK_POINTS.map((p,i)=>i ? far+=Math.hypot(p.x-STOCK_POINTS[i-1].x,p.z-STOCK_POINTS[i-1].z) : 0);
    const x=i=>(18+spans[i]/far*464).toFixed(1),y=height=>(106-height*9).toFixed(1);
    const label=(place,height,name)=>[
      svg("text",{x:place,y:y(height)-6,"text-anchor":"middle",class:height>4 ? "lay-number lay-new" : "lay-number"},height.toFixed(1)),
      svg("text",{x:place,y:121,"text-anchor":"middle",class:"lay-name"},name)];
    const middle=(a,b)=>((+x(a)+ +x(b))/2).toFixed(1);
    return [
      svg("polygon",{class:"lay-wall",points:[`${x(0)},106`,...points.map((p,i)=>`${x(i)},${y(p.height)}`),`${x(points.length-1)},106`].join(" ")}),
      svg("line",{class:"lay-old",x1:x(0),x2:x(points.length-1),y1:y(4),y2:y(4)}),
      ...[2,9].map(i=>svg("line",{class:"lay-pole",x1:x(i),x2:x(i),y1:12,y2:106})),
      ...label(middle(2,3),points[2].height,"Left"),...label(middle(5,6),points[5].height,"Center"),...label(middle(8,9),points[9].height,"Right"),
    ];
  }

  function wallPanel() {
    const plan=svg("svg",{viewBox:"0 0 500 403",role:"img"}),side=svg("svg",{viewBox:"0 0 500 128",role:"img"});
    const warn=warning(),proof=el("div",{class:"lay-proof",role:"status"}),title=el("b"),text=el("p"),held=el("p",{class:"lay-note"});
    proof.append(title,text);
    const presets=PRESETS.map(p=>({p,button:el("button",{type:"button",class:"lay-preset",click() {
      if (presetFor(rules.wall)===p) return;
      rules.wall={...p.wall};changed();
    }},el("b",{},p.name),el("small",{},p.about))}));
    const sliders=WALL_CONTROLS.map(c=>{
      const value=el("span",{class:"lay-value"});
      const input=el("input",{type:"range",min:c.min,max:c.max,step:1,"aria-label":c.label,input() {
        const next=Number(input.value);
        if (next===rules.wall[c.name]) return;
        rules.wall[c.name]=next;changed();
      }});
      return {c,value,input,box:el("label",{class:"lay-slider"},el("span",{},c.label),value,input,el("small",{},c.help))};
    });
    root.replaceChildren(
      el("div",{class:"lay-presets",role:"group","aria-label":"Wall presets"},...presets.map(p=>p.button)),
      el("div",{class:"lay-main"},
        el("div",{class:"lay-pictures"},
          el("figure",{},plan,el("figcaption",{},"Distance from home plate in game units. A thicker wall is a taller wall. Dashed: original wall.")),
          el("figure",{},side,el("figcaption",{},"Wall height in game units, laid flat and drawn extra tall."))),
        el("div",{class:"lay-side"},...sliders.map(s=>s.box),held,proof,warn.box)),
      el("p",{class:"lay-note"},"These are play-scale sketches, not real ballpark measurements. The foul poles stay in place. Very tall walls may be too easy to climb."));
    return ()=>{
      const points=wallPoints(rules.wall),known=wallProof(rules.wall);
      for (const {p,button} of presets) button.setAttribute("aria-pressed",String(presetFor(rules.wall)===p));
      for (const {c,value,input} of sliders) {
        if (c.name==="bend") input.max=Math.floor((40000-431*rules.wall.center)/1000);
        if (c.name==="center") input.max=Math.min(40,Math.floor((40000-1000*rules.wall.bend)/431));
        const now=rules.wall[c.name],words=units(now)+" units";
        input.value=String(now);input.setAttribute("aria-valuetext",words);write(value,words);
      }
      plan.replaceChildren(...field(points));side.replaceChildren(...front(points));
      plan.setAttribute("aria-label","Field from above. "+SPOTS.map(([name,angle])=>
        `${name}: original ${wallDistance(STOCK_POINTS,angle).toFixed(1)}, now ${wallDistance(points,angle).toFixed(1)} units`).join(". ")+".");
      side.setAttribute("aria-label",`Wall height. Left ${units(rules.wall.left)}, center 4.0, right ${units(rules.wall.right)} units. The original is 4.0.`);
      held.hidden=!rules.wall.center && !rules.wall.bend;
      write(held,"Center and bend share a 4.0 unit limit at the right-center corner. Reduce one to extend the other's range.");
      proof.setAttribute("class",known.tested ? "lay-proof" : "lay-proof lay-untested");
      write(title,known.title);write(text,known.text);
      warn.refresh();
    };
  }

  function hazardPanel({items,note}) {
    const warn=warning(),proof=el("p",{class:"lay-proof",role:"status"});
    const cards=Object.entries(HAZARD_NAMES).map(([id,name])=>{
      const input=el("input",{type:"radio",name:"lay-hazards",value:id,change() {
        if (!input.checked || rules.hazards===id) return;
        rules.hazards=id;changed();
      }});
      const rows=id==="none" ? [el("span",{class:"lay-count"},"This park's hazards are off")] : items.map(([what,stock,more])=>{
        const count=id==="more" ? more : stock;
        return el("span",{class:"lay-count"},el("span",{},`${what}: ${count}`+(id==="more" ? ` (stock ${stock})` : "")),
          el("span",{class:"lay-pips","aria-hidden":"true"},...Array.from({length:count},(_,i)=>el("i",{class:i<stock ? "lay-pip" : "lay-pip lay-added"}))));
      });
      if (id==="more" && note) rows.push(el("small",{},note));
      return {id,input,box:el("label",{class:"lay-card"},el("span",{class:"lay-choice"},input,el("b",{},name)),...rows)};
    });
    root.replaceChildren(
      el("fieldset",{class:"lay-hazards"},el("legend",{},"Hazards"),el("div",{class:"lay-cards"},...cards.map(c=>c.box))),
      proof,warn.box,el("p",{class:"lay-note"},"None and More are for offline research only. This park's walls cannot change."));
    return ()=>{
      for (const {id,input} of cards) input.checked=rules.hazards===id;
      write(proof,hazardProof(rules.hazards));warn.refresh();
    };
  }

  function show() {
    if (park===WALL_PARK) refresh=wallPanel();
    else if (Object.hasOwn(HAZARDS,park)) refresh=hazardPanel(HAZARDS[park]);
    else {
      refresh=()=>{};
      root.replaceChildren(el("p",{class:"lay-note"},park ? "Only the artwork can change in this park. Its walls and hazards stay stock." : "Choose a park first."));
    }
    refresh();
  }
  show();

  return {
    /** Shows a park. Without rules it goes back to stock. Bad rules throw and leave everything as it was. */
    set(parkId,next=stockRules()) {
      const clean=checkRules(parkId,next);
      park=parkId;rules=clean;show();
    },
    get:()=>({wall:{...rules.wall},hazards:rules.hazards}),
  };
}
