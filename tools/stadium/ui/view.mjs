// Draws the park from geometry read off the user's own disc. Nothing here is saved.
import * as THREE from "./three.module.js";

const bytes=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
const floats=s=>new Float32Array(bytes(s).buffer);

// The game's axes are X right, Y down, Z outfield. Turning them over X gives X right, Y up, -Z outfield.
const turn=a=>{for (let i=0;i<a.length;i+=3) {a[i+1]*=-1;a[i+2]*=-1;} return a;};

const vertex=`
attribute vec4 paint; attribute vec2 uv1; attribute vec2 uv2;
varying vec4 vPaint; varying vec2 vA,vB,vC; varying float vFar;
void main() { vPaint=paint; vA=uv; vB=uv1; vC=uv2; vec4 p=modelViewMatrix*vec4(position,1.0); vFar=-p.z; gl_Position=projectionMatrix*p; }`;

// The console's colour stages, following Custom_SetState in C3's DisplayObject.c.
const fragment=`
uniform sampler2D tex[3]; uniform int mode[3]; uniform int combine[3]; uniform vec2 repeat[3]; uniform bool lit; uniform float pulse;
uniform vec3 fogColour; uniform vec2 fogRange; uniform int fogKind;
varying vec4 vPaint; varying vec2 vA,vB,vC; varying float vFar;
vec4 prev,held; int flag;
void stage(int m,int how,vec4 t,vec4 next,bool first) {
  if (m==10) prev=vec4(vPaint.rgb,t.a*vPaint.a);
  else if (m==12) prev=t*prev;
  else if (m==4) prev=t;
  else if (m==1) prev=first ? t*vPaint : t*prev;
  else if (m==6) {held=vec4(next.rgb*vPaint.rgb,next.a*vPaint.a*t.a);flag=1;}
  else if (m==7) {
    float k=held.a;
    if (flag!=1) {held=t*vPaint;k=how==0 ? t.a : held.a;}
    if (how==0) prev.rgb=mix(prev.rgb,held.rgb,k);
    else prev.rgb+=(how==1 ? 1.0 : -1.0)*held.rgb*(flag==1 ? held.rgb : vec3(k));
    flag=2;
  }
  if (how==2 && (m==1 || m==4 || m==12)) prev.rgb*=prev.a;
  prev=clamp(prev,0.0,1.0);
}
void main() {
  prev=vPaint;held=vec4(0.0);flag=0;
  vec4 a=texture2D(tex[0],mix(clamp(vA,0.002,0.998),vA,repeat[0])),b=texture2D(tex[1],mix(clamp(vB,0.002,0.998),vB,repeat[1])),
    c=texture2D(tex[2],mix(clamp(vC,0.002,0.998),vC,repeat[2]));
  if (mode[0]>0) stage(mode[0],combine[0],a,b,true);
  if (mode[1]>0) stage(mode[1],combine[1],b,c,false);
  if (mode[2]>0) stage(mode[2],combine[2],c,c,false);
  if (lit && flag!=0) prev*=vPaint;
  if (fogKind>0) {
    float f=clamp((vFar-fogRange.x)/(fogRange.y-fogRange.x),0.0,1.0);
    if (fogKind==2) f=exp2(-8.0*(1.0-f)*(1.0-f));
    prev.rgb=mix(prev.rgb,fogColour,f);
  }
  prev.rgb=mix(prev.rgb,vec3(1.0,0.85,0.2),pulse);
  if (prev.a<0.004) discard;
  gl_FragColor=prev;
}`;

const factors=[THREE.ZeroFactor,THREE.OneFactor,THREE.DstColorFactor,THREE.OneMinusDstColorFactor,
  THREE.SrcAlphaFactor,THREE.OneMinusSrcAlphaFactor,THREE.DstAlphaFactor,THREE.OneMinusDstAlphaFactor];

export class ParkView {
  constructor(canvas,lost) {
    this.canvas=canvas;
    this.renderer=new THREE.WebGLRenderer({canvas,antialias:true});
    this.renderer.outputColorSpace=THREE.LinearSRGBColorSpace;
    this.renderer.setClearColor(0x000000);
    this.camera=new THREE.PerspectiveCamera(45,1,1,512);
    this.scene=new THREE.Scene();
    this.target=new THREE.Vector3(0,0,-40);
    this.angle=0;this.tilt=0.5;this.distance=80;
    this.controls();
    canvas.addEventListener("webglcontextlost",lost);
    new ResizeObserver(()=>this.draw()).observe(canvas);
  }
  clear() {
    this.scene.traverse(o=>{o.geometry?.dispose();o.material?.dispose();});
    this.scene.clear();
    for (const t of this.textures?.values() ?? []) t.dispose();
    for (const [,t] of this.own?.values() ?? []) t.dispose();
    this.textures=new Map();this.own=new Map();this.sets=[];this.meshes=[];
  }
  async texture(base64,smaller=false) {
    const image=await createImageBitmap(new Blob([bytes(base64)],{type:"image/png"}),
      {premultiplyAlpha:"none",colorSpaceConversion:"none"});
    const t=new THREE.Texture(image);
    t.flipY=false;t.premultiplyAlpha=false;t.colorSpace=THREE.NoColorSpace;
    t.wrapS=t.wrapT=THREE.RepeatWrapping;
    t.minFilter=smaller ? THREE.LinearMipmapLinearFilter : THREE.LinearFilter;t.generateMipmaps=smaller;
    t.anisotropy=smaller ? 4 : 1;t.needsUpdate=true;
    return t;
  }
  async load(park) {
    cancelAnimationFrame(this.pulse);
    const loaded=new Map(await Promise.all(Object.entries(park.textures).map(
      async([k,v])=>[k,await this.texture(v,k.includes("_m_"))])));
    this.clear();
    this.park=park;this.textures=loaded;this.own=new Map();
    this.sets=park.versions.map(()=>null);
    this.walls=[[],[]];this.places=[new Set(),new Set()];this.marks=null;
    this.version(0);
  }
  /** Show the park by day (0) or at night (1). Built the first time it is needed. */
  version(n) {
    if (!this.sets[n]) {this.sets[n]=this.build(this.park.versions[n]);this.place(n);}
    this.sets.forEach((set,i)=>{if (set) set.group.visible=i===n;});
    this.meshes=this.sets[n].meshes;this.shown=n;
    this.dress();this.draw();
  }
  build(batches) {
    const group=new THREE.Group(),meshes=[],{fog}=this.park;
    this.scene.add(group);
    batches.forEach((b,order)=>{
      const g=new THREE.BufferGeometry();
      const position=turn(floats(b.position));
      g.setAttribute("position",new THREE.BufferAttribute(position,3));
      g.setAttribute("paint",new THREE.BufferAttribute(bytes(b.colour),4,true));
      ["uv","uv1","uv2"].forEach((name,i)=>g.setAttribute(name,
        new THREE.BufferAttribute(b.uv[i] ? floats(b.uv[i]) : new Float32Array(position.length/3*2),2)));
      const three=f=>[0,1,2].map(i=>f(b.layers[i]));
      const m=new THREE.ShaderMaterial({vertexShader:vertex,fragmentShader:fragment,uniforms:{
        tex:{value:three(l=>this.textures.get(l?.texture) ?? null)},mode:{value:three(l=>l?.mode ?? 0)},
        combine:{value:three(l=>l?.combine ?? 0)},repeat:{value:three(l=>new THREE.Vector2(...(l?.clamp ?? [0,0]).map(v=>v ? 0 : 1)))},lit:{value:b.lit},pulse:{value:0},
        fogKind:{value:!fog || !b.hazy ? 0 : fog.late ? 2 : 1},fogRange:{value:new THREE.Vector2(...fog?.range ?? [0,1])},
        fogColour:{value:new THREE.Vector3(...(fog?.colour ?? [0,0,0]).map(v=>v/255))}},
        transparent:true,blending:THREE.CustomBlending,blendSrc:factors[b.blend>>8 & 7],blendDst:factors[b.blend>>5 & 7],
        blendSrcAlpha:THREE.ZeroFactor,blendDstAlpha:THREE.OneFactor,
        side:b.both ? THREE.DoubleSide : THREE.FrontSide,depthWrite:!b.sky,depthFunc:b.over ? THREE.AlwaysDepth : THREE.LessEqualDepth});
      const mesh=new THREE.Mesh(g,m);
      mesh.renderOrder=order;mesh.frustumCulled=false;
      mesh.userData={layers:b.layers.map(l=>l.texture),sky:b.sky};
      meshes.push(mesh);group.add(mesh);
    });
    return {group,meshes};
  }
  /** Put the drawn corners of a changed wall where the real files have them, by day and at night. Without lists the original comes back. */
  wall(day=[],night=[]) {
    this.walls=[day,night];
    this.sets.forEach((_,n)=>this.place(n));
    this.draw();
  }
  place(n) {
    const meshes=this.sets[n]?.meshes,drawn=this.walls[n];
    if (!meshes) return;
    const next=new Set(drawn.map(d=>d.batch));
    for (const [i,position] of [...[...this.places[n]].filter(i=>!next.has(i)).map(i=>[i,meshes[i].userData.original]),
      ...drawn.map(d=>[d.batch,turn(floats(d.position))])]) {
      const a=meshes[i].geometry.attributes.position;
      meshes[i].userData.original ??= a.array.slice();
      a.array.set(position);a.needsUpdate=true;
    }
    this.places[n]=next;
  }
  /** Pieces of the version in view that a changed wall has moved. */
  get moved() {return this.places[this.shown];}
  /** The original wall as a thin outline, and a dot on every point of the changed one. */
  mark(original=[],points=[],picked=-1) {
    if (this.marks) {this.scene.remove(this.marks);this.marks.traverse(o=>{o.geometry?.dispose();o.material?.dispose();});this.marks=null;}
    if (original.length || points.length) {
      const g=this.marks=new THREE.Group(),line=new THREE.BufferGeometry(),ends=[];
      for (let i=1;i<original.length;i++) {
        const [a,b]=[original[i-1],original[i]];
        ends.push(a.x,a.top,-a.z,b.x,b.top,-b.z);
        if (a.run===b.run) ends.push(a.x,0.05,-a.z,b.x,0.05,-b.z);
      }
      line.setAttribute("position",new THREE.Float32BufferAttribute(ends,3));
      const over={depthTest:false,depthWrite:false,transparent:true};
      g.add(new THREE.LineSegments(line,new THREE.LineBasicMaterial({color:0xffd166,...over})));
      points.forEach((p,i)=>{
        const dot=new THREE.Mesh(new THREE.SphereGeometry(i===picked ? 0.75 : 0.45,12,8),
          new THREE.MeshBasicMaterial({color:i===picked ? 0x4aa8ea : 0xffffff,...over}));
        dot.position.set(p.x,p.top,-p.z);g.add(dot);
      });
      g.traverse(o=>{o.renderOrder=1e6;o.frustumCulled=false;});
      this.scene.add(g);
    }
    this.draw();
  }
  /** Stand in the field and look at a place on the wall. */
  look({x,z,top}) {
    const far=Math.hypot(x,z),k=(far-Math.min(34,far*0.45))/far;
    this.stand({eye:[x*k,-9,z*k],target:[x,-top/2,z],zoom:null});
  }
  on(surface) {
    const keys=[surface.key,...surface.twins.map(t=>t.key)];
    return this.meshes.filter(m=>m.userData.layers.some(l=>keys.includes(l)));
  }
  /** Put every chosen picture on the version in view. */
  dress() {
    const swap=new Map(),gone=new Set();
    for (const [s,t] of this.own.values()) {
      for (const k of [s.key,...s.twins.map(x=>x.key)]) swap.set(k,t);
      if (!t.userData.laid) for (const x of s.blank) gone.add(x.key);
    }
    for (const m of this.meshes) {
      m.material.uniforms.tex.value=[0,1,2].map(i=>{const k=m.userData.layers[i];return swap.get(k) ?? this.textures.get(k) ?? null;});
      m.visible=!m.userData.layers.some(k=>gone.has(k));
    }
  }
  /** `laid`: the picture has the original's layout, so the original's second picture stays with it. */
  async show(surface,png,laid=false) {
    const park=this.park,own=png ? await this.texture(png,surface.key.includes("_m_")) : null;
    // The park changed while the picture was being prepared.
    if (park!==this.park) {own?.dispose();return;}
    this.own.get(surface.id)?.[1].dispose();
    if (own) own.userData.laid=laid;
    if (own) this.own.set(surface.id,[surface,own]); else this.own.delete(surface.id);
    this.dress();this.draw();
  }
  /** Stand exactly where a game camera stands. The game's axes are turned over as in `turn`. */
  stand({eye,target,zoom}) {
    this.camera.position.set(eye[0],-eye[1],-eye[2]);
    this.target.set(target[0],-target[1],-target[2]);
    this.zoom=zoom;
    // Dragging afterwards continues from here.
    const d=this.camera.position.clone().sub(this.target);
    this.distance=d.length();this.angle=Math.atan2(d.x,d.z);this.tilt=Math.asin(d.y/this.distance);
    this.draw();
  }
  /** Look at a surface: from its own spot when it is spread over the park, close up when it is a board. */
  focus(surface) {
    const spot=this.park.views.find(v=>v.id===surface.look)?.preview;
    if (spot) this.stand(spot); else this.approach(surface);
    this.flash(surface);
  }
  approach(surface) {
    this.zoom=null;
    const box=new THREE.Box3();
    // One copy only, and never a reflection under the ground.
    const reach=2*Math.max(...surface.size),last=new THREE.Vector3(),v=new THREE.Vector3();
    let found=false;
    for (const m of this.on(surface).toReversed()) {
      const p=m.geometry.attributes.position;
      for (let i=p.count-1;i>=0;i--) {
        v.fromBufferAttribute(p,i);
        if (v.y<-0.5) continue;
        if (!found) {last.copy(v);found=true;}
        if (v.distanceTo(last)<reach) box.expandByPoint(v);
      }
    }
    const size=box.getSize(new THREE.Vector3());
    box.getCenter(this.target);
    // Look out from home at the field side, and back from the field at what is behind home.
    this.angle=this.target.z>20 ? Math.PI : 0;
    this.tilt=surface.draw==="glow" || surface.draw==="stencil" || size.y<0.5 ? 0.75 : 0.06;
    this.distance=Math.max(size.x,size.z,size.y*1.6)*1.5+3;
    this.draw();
  }
  flash(surface) {
    cancelAnimationFrame(this.pulse);
    // Switching mid-flash must not leave the last surface lit.
    for (const m of this.meshes) m.material.uniforms.pulse.value=0;
    const start=performance.now(),meshes=this.on(surface);
    const step=now=>{
      const t=(now-start)/900;
      for (const m of meshes) m.material.uniforms.pulse.value=t<1 ? 0.55*Math.sin(Math.PI*t) : 0;
      this.draw();
      if (t<1) this.pulse=requestAnimationFrame(step);
    };
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) this.pulse=requestAnimationFrame(step);
  }
  /** At most one picture per screen refresh. */
  draw() { this.waiting ??= requestAnimationFrame(()=>{this.waiting=null;this.paint();}); }
  paint() {
    const {clientWidth:w,clientHeight:h}=this.canvas;
    if (!w || !h) return;
    const ratio=Math.min(devicePixelRatio,2);
    if (this.canvas.width!==Math.floor(w*ratio) || this.canvas.height!==Math.floor(h*ratio)) {
      this.renderer.setPixelRatio(ratio);this.renderer.setSize(w,h,false);
    }
    this.camera.aspect=w/h;
    // The game shows 0.1875 up and down and 0.25 sideways at distance 1. Keep all of that in view.
    const half=this.zoom ? Math.max(0.1875,0.25*h/w)/this.zoom : Math.tan(Math.PI/8);
    this.camera.fov=2*Math.atan(half)*180/Math.PI;
    this.camera.updateProjectionMatrix();
    const flat=Math.cos(this.tilt)*this.distance;
    this.camera.position.set(this.target.x+Math.sin(this.angle)*flat,this.target.y+Math.sin(this.tilt)*this.distance,
      this.target.z+Math.cos(this.angle)*flat);
    this.camera.lookAt(this.target);
    this.renderer.render(this.scene,this.camera);
  }
  move(turnBy,tiltBy,zoom=1) {
    this.angle-=turnBy;
    this.tilt=Math.min(1.5,Math.max(-0.1,this.tilt+tiltBy));
    this.distance=Math.min(300,Math.max(2,this.distance*zoom));
    this.draw();
  }
  pan(x,y) {
    const k=this.distance/600;
    this.target.x-=x*k*Math.cos(this.angle);this.target.z+=x*k*Math.sin(this.angle);
    this.target.y+=y*k;
    this.draw();
  }
  controls() {
    const c=this.canvas;
    c.addEventListener("pointerdown",e=>c.setPointerCapture(e.pointerId));
    c.addEventListener("pointermove",e=>{
      if (!e.buttons) return;
      if (e.buttons===2 || e.shiftKey) this.pan(e.movementX,e.movementY);
      else this.move(e.movementX/200,e.movementY/250);
    });
    c.addEventListener("contextmenu",e=>e.preventDefault());
    c.addEventListener("wheel",e=>{e.preventDefault();this.move(0,0,Math.exp(e.deltaY/800));},{passive:false});
    c.addEventListener("keydown",e=>{
      const steps={ArrowLeft:[-0.1,0],ArrowRight:[0.1,0],ArrowUp:[0,0.08],ArrowDown:[0,-0.08],"+":[0,0,0.85],"=":[0,0,0.85],"-":[0,0,1.18]};
      if (steps[e.key]) {e.preventDefault();this.move(...steps[e.key]);}
    });
  }
}
