import test from "node:test";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {CORNERS,HAZARDS,PRESETS,WALL_CONTROLS,checkRules,hazardProof,isStock,mountLayout,presetFor,stockRules,
  wallDistance,wallPoints,wallProof} from "../ui/layout.mjs";

const MARIO="mario-stadium";
const wall=(change={})=>({...stockRules().wall,...change});
const rules=(change={},hazards="stock")=>({wall:wall(change),hazards});
const preset=id=>PRESETS.find(p=>p.id===id);

class Node {
  constructor(tag,doc) {this.tag=tag;this.ownerDocument=doc;this.attributes={};this.kids=[];this.events={};}
  setAttribute(name,value) {this.attributes[name]=value;}
  addEventListener(name,run) {this.events[name]=run;}
  append(...kids) {this.kids.push(...kids);}
  replaceChildren(...kids) {this.kids=kids;}
  get textContent() {return this.kids.map(k=>typeof k==="string" ? k : k.textContent).join("");}
  set textContent(text) {this.kids=[text];}
  all(match) {return this.kids.filter(k=>k instanceof Node).flatMap(k=>[...(match(k) ? [k] : []),...k.all(match)]);}
}
function mount() {
  const doc={createElement:tag=>new Node(tag,doc),createElementNS:(_,tag)=>new Node(tag,doc)};
  const host=new Node("div",doc);
  let calls=0;
  const layout=mountLayout(host,()=>calls++);
  const tagged=tag=>host.all(n=>n.tag===tag);
  return {host,layout,tagged,calls:()=>calls,warned:()=>host.all(n=>n.attributes.class==="lay-warning")[0].hidden===false};
}

test("the drawn stock wall uses the corners in geometry.py",()=>{
  const source=readFileSync(new URL("../geometry/geometry.py",import.meta.url),"utf8");
  const list=source.match(/^CORNERS = \[([\s\S]*?)\]$/m)[1];
  assert.deepEqual([...list.matchAll(/\((-?[\d.]+), (-?[\d.]+)\)/g)].map(m=>[+m[1],+m[2]]),CORNERS);
});
test("presets are valid, and only stock is stock",()=>{
  for (const p of PRESETS) {
    assert.deepEqual(checkRules(MARIO,{wall:p.wall,hazards:"stock"}).wall,p.wall);
    assert.equal(presetFor({...p.wall}),p);
    assert.equal(isStock({wall:p.wall,hazards:"stock"}),p.id==="stock");
  }
  assert.equal(isStock(rules({},"none")),false);
});
test("preset shapes match the tested profiles",()=>{
  const changes=id=>wallPoints(preset(id).wall).filter(p=>p.height!==4 || p.inward>1e-9)
    .map(p=>[p.run,p.t,+(p.height-4).toFixed(6),+p.inward.toFixed(6)]);
  assert.deepEqual(changes("stock"),[]);
  assert.deepEqual(changes("tall-left"),[[2,0,3.5,0],[3,0,3.5,0]]);
  assert.deepEqual(changes("angled-right"),[[5,0.569,2.5,3],[6,0,2.5,0]]);
  assert.deepEqual(changes("short-center").filter(([,t])=>!t),[[4,0,0,4],[5,0,0,4]]);
});
test("distances match the writer's report",()=>{
  const distance=(id,angle)=>wallDistance(wallPoints(preset(id).wall),angle).toFixed(1);
  assert.deepEqual([distance("stock",0),distance("short-center",0)],["100.0","96.1"]);
  assert.deepEqual([distance("stock",30),distance("angled-right",30)],["84.3","81.8"]);
  assert.equal(distance("tall-left",-30),distance("stock",-30));
  assert.equal(wallDistance(wallPoints(wall()),180),null);
});
test("every extreme mix keeps the poles still and the wall within 4 units",()=>{
  for (let n=0;n<16;n++) {
    const mix=Object.fromEntries(WALL_CONTROLS.map((c,i)=>[c.name,n>>i&1 ? c.max : c.min]));
    if (mix.center && mix.bend) {
      assert.throws(()=>checkRules(MARIO,{wall:mix,hazards:"stock"}),/right-center/);
      mix.bend=22;
    }
    checkRules(MARIO,{wall:mix,hazards:"stock"});
    const points=wallPoints(mix);
    for (const p of points) assert.ok(p.inward<=4+1e-9 && p.height>=4 && p.height<=8);
    assert.deepEqual([points[2].x,points[2].z,points[9].x,points[9].z],[...CORNERS[2],...CORNERS[6]]);
  }
});
test("measured shots show only on an exact preset",()=>{
  assert.deepEqual(PRESETS.map(p=>[p.shots,p.bounces,p.homers]),[[17,16,1],[6,5,1],[8,7,1],[17,13,4]]);
  for (const p of PRESETS) assert.equal(p.bounces+p.homers,p.shots);
  assert.match(wallProof(preset("short-center").wall).text,/17 test shots: 13 bounced.*4 were home runs/);
  assert.deepEqual([wallProof(wall({left:74})).tested,wallProof(wall({left:74})).title],[false,"Not tested"]);
  assert.doesNotMatch(wallProof(wall({left:74})).text,/\d/);
});
test("hazards are limited to parks with tested changes",()=>{
  assert.deepEqual(Object.keys(HAZARDS).sort(),["bowser-castle","dk-jungle","wario-palace","yoshi-park"]);
  for (const park of Object.keys(HAZARDS)) for (const choice of ["stock","none","more"]) assert.equal(checkRules(park,rules({},choice)).hazards,choice);
  for (const park of [MARIO,"peach-garden","toy-field","constructor"]) {
    assert.deepEqual(checkRules(park,rules()),rules());
    assert.throws(()=>checkRules(park,rules({},"more")),/hazards cannot change/);
  }
  assert.throws(()=>checkRules("yoshi-park",rules({left:41})),/Only Mario Stadium/);
  assert.match(hazardProof("more"),/3-inning/);
});
test("damaged rules are refused",()=>{
  const bad=[null,[],"stock",{},{wall:wall()},{...rules(),extra:1},rules({left:39}),rules({right:81}),rules({center:-1}),rules({bend:41}),
    rules({left:40.5}),rules({left:"40"}),rules({left:NaN}),rules({height:1}),rules({},"lots"),rules({},"toString"),rules({},["stock"]),
    {wall:{left:40,center:0,right:40},hazards:"stock"},{wall:null,hazards:"stock"}];
  for (const value of bad) assert.throws(()=>checkRules(MARIO,value),Error,JSON.stringify(value));
  for (const park of ["",null,undefined,3]) assert.throws(()=>checkRules(park,rules()),/Choose a park/);
});
test("set is quiet, resets to stock and keeps the old state when refused",()=>{
  const {layout,calls}=mount();
  assert.deepEqual(layout.get(),stockRules());
  const mine=rules({left:75,bend:12});
  layout.set(MARIO,mine);
  mine.wall.left=40;
  assert.deepEqual(layout.get(),rules({left:75,bend:12}));
  layout.get().wall.left=40;
  assert.equal(layout.get().wall.left,75,"copies cannot change the design");
  assert.throws(()=>layout.set("yoshi-park",rules({left:75})));
  assert.throws(()=>layout.set(MARIO,null));
  assert.equal(layout.get().wall.left,75);
  layout.set(MARIO);
  assert.deepEqual(layout.get(),stockRules());
  assert.equal(calls(),0);
  assert.equal(JSON.stringify(layout.get()),'{"wall":{"left":40,"center":0,"right":40,"bend":0},"hazards":"stock"}');
});
test("presets and sliders report user changes and warn",()=>{
  const {layout,tagged,calls,warned}=mount();
  layout.set(MARIO);
  assert.equal(warned(),false);
  const buttons=tagged("button"),sliders=tagged("input");
  assert.ok(buttons.every(b=>b.attributes.type==="button"));
  buttons[0].events.click();
  assert.equal(calls(),0,"stock was already chosen");
  buttons[1].events.click();
  assert.deepEqual([calls(),layout.get().wall.left,sliders[0].value,warned()],[1,75,"75",true]);
  sliders[0].value="74";sliders[0].events.input();
  assert.deepEqual([calls(),layout.get().wall.left,sliders[0].attributes["aria-valuetext"]],[2,74,"7.4 units"]);
  assert.ok(buttons.every(b=>b.attributes["aria-pressed"]==="false"));
  buttons[0].events.click();
  assert.deepEqual([calls(),isStock(layout.get()),warned()],[3,true,false]);
});
test("hazard choices report user changes, and other parks are artwork only",()=>{
  const {host,layout,tagged,calls,warned}=mount();
  layout.set("yoshi-park");
  assert.equal(warned(),false);
  assert.match(host.textContent,/None and More are for offline research only/);
  layout.set("yoshi-park",rules({},"none"));
  const [stock,none,more]=tagged("input");
  assert.deepEqual([stock.checked,none.checked,more.checked,calls()],[false,true,false,0]);
  assert.match(host.textContent,/Plants: 10 \(stock 6\)/);
  more.checked=true;more.events.change();
  assert.deepEqual([calls(),layout.get().hazards,warned()],[1,"more",true]);
  layout.set("peach-garden");
  assert.deepEqual([tagged("input").length,isStock(layout.get())],[0,true]);
  assert.match(host.textContent,/Only the artwork can change/);
});
