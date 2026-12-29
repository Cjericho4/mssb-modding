import test from "node:test";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {fromStudy,placeOf,spread,valueOf} from "../ui/walls.mjs";
import {PRESETS,stockRules,wallPoints} from "../ui/layout.mjs";

const parks=JSON.parse(readFileSync(new URL("../geometry/parks.json",import.meta.url)));
const points=[
  {number:0,top:4,low:4,high:12,near:0,out:0,angle:-45,x:-50,z:50,away:Math.hypot(50,50)},
  {number:1,top:4,low:4,high:9,near:6,out:0,angle:-20,x:-30,z:80,away:Math.hypot(30,80)},
  {number:2,top:5,low:5,high:12,near:8,out:-3,angle:0,x:0,z:100,away:100}];

test("one point or a whole part of the field changes, each inside its own limits",()=>{
  assert.deepEqual([...spread(points,new Map(),points[1],null,{top:7})],[[1,[7,0]]]);
  assert.deepEqual([...spread(points,new Map(),points[1],[-90,90],{top:50,inward:50})],[[0,[12,0]],[1,[9,6]],[2,[12,8]]]);
  assert.deepEqual([...spread(points,new Map(),points[2],null,{inward:-9})],[[2,[5,-3]]]);
  // The picked point changes even when the chosen part of the field does not hold it.
  assert.deepEqual([...spread(points,new Map(),points[2],[-90,-15],{top:6}).keys()],[0,1,2]);
});

test("a value left alone stays, and the original value is no change",()=>{
  const some=new Map([[1,[7,2]],[2,[6,0]]]);
  assert.deepEqual(spread(points,some,points[1],null,{top:8}).get(1),[8,2]);
  assert.deepEqual([...spread(points,some,points[2],null,{top:5})],[[1,[7,2]]]);
  assert.deepEqual([...some],[[1,[7,2]],[2,[6,0]]],"the old wall is not touched, so undo works");
  assert.deepEqual(valueOf(points[0],some),[4,0]);
});

test("moving toward home shortens the way to the wall",()=>{
  const at=placeOf(points[1],6);
  assert.ok(Math.abs(Math.hypot(at.x,at.z)-(points[1].away-6))<1e-9);
  assert.ok(Math.abs(at.x/at.z-points[1].x/points[1].z)<1e-9);
});

test("the old studies become the same wall, never cut off by a limit",()=>{
  const mario=parks.parks.find(p=>p.slug==="mario-stadium");
  const own=mario.points.map((p,number)=>({number,at:p.at,top:4,low:p.top[0],high:p.top[1],out:p.in[0],near:p.in[1]}));
  const place=([run,t])=>run+t,free=own.map(p=>({...p,low:-99,high:99,out:-99,near:99}));
  const on=(points,at,k)=>{
    const j=Math.max(1,points.findIndex(p=>p[0]>=at-1e-9)),[a,b]=[points[j-1],points[j]];
    return a[k]+(b[k]-a[k])*(at-a[0])/(b[0]-a[0]);
  };
  assert.deepEqual([...fromStudy(own,wallPoints(stockRules().wall))],[],"the original wall is no change");
  let studies=0;
  for (let left=40;left<=80;left+=8) for (let right=40;right<=80;right+=8) for (let center=0;center<=40;center+=8) for (let bend=0;bend<=40;bend+=8) {
    if (431*center+1000*bend>40000) continue;
    const study=wallPoints({left,right,center,bend}),changes=fromStudy(own,study);studies++;
    assert.deepEqual([...changes],[...fromStudy(free,study)]);
    const wall=own.map(p=>[place(p.at),...valueOf(p,changes)]);
    for (const q of study.filter(q=>q.run>=1 && q.run+q.t<=6)) {
      assert.ok(Math.abs(on(wall,q.run+q.t,1)-q.height)<0.03 && Math.abs(on(wall,q.run+q.t,2)-q.inward)<0.03,JSON.stringify({left,right,center,bend,q}));
    }
  }
  assert.ok(studies>900 && PRESETS.length>3);
});
