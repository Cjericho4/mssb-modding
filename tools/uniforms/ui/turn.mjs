// One character to turn: the original on the left, the uniform on the right, always from the same side.
import * as THREE from "./three.module.js";
import {parcel} from "./talk.mjs";

const WRAP=[THREE.ClampToEdgeWrapping,THREE.RepeatWrapping,THREE.MirroredRepeatWrapping],KEEP=6;
const calm=matchMedia("(prefers-reduced-motion: reduce)"),rad=THREE.MathUtils.degToRad,between=(v,a,b)=>Math.max(a,Math.min(b,v));

export class Turner {
  /** Throws when the browser has no 3D. `ready` hears about every new look on the screen. */
  constructor(canvas,ready=()=>{}) {
    this.canvas=canvas;this.ready=ready;
    this.gl=new THREE.WebGLRenderer({canvas,alpha:true,antialias:true,powerPreference:"high-performance"});
    this.gl.setClearColor(0,0);this.gl.autoClear=false;
    this.scenes=[0,1].map(()=>{
      const scene=new THREE.Scene(),turn=new THREE.Group(),sun=new THREE.DirectionalLight(0xffffff,1.4);
      sun.position.set(1,2,3);scene.add(new THREE.HemisphereLight(0xffffff,0x9a9a9a,2.3),sun,turn);
      return {scene,turn};
    });
    this.camera=new THREE.PerspectiveCamera(24,1,.1,1000);
    this.yaw=0;this.goal=null;this.tilt=0;this.zoom=1;this.spinning=false;this.frame=0;this.models=new Map();
    new ResizeObserver(()=>{this.fit();if (this.frame) cancelAnimationFrame(this.frame);this.frame=0;this.render(performance.now());}).observe(canvas);
    canvas.addEventListener("webglcontextlost",e=>e.preventDefault());
    canvas.addEventListener("webglcontextrestored",()=>this.draw());
    let from=null;
    canvas.addEventListener("pointerdown",e=>{canvas.setPointerCapture(e.pointerId);from=[e.clientX,e.clientY];this.goal=null;this.spin(false);});
    canvas.addEventListener("pointermove",e=>{
      if (!from) return;
      this.yaw+=(e.clientX-from[0])*.6;this.tilt=between(this.tilt+(e.clientY-from[1])*.3,-35,50);from=[e.clientX,e.clientY];this.draw();
    });
    for (const n of ["pointerup","pointercancel"]) canvas.addEventListener(n,()=>from=null);
    canvas.addEventListener("wheel",e=>{e.preventDefault();this.zoom=between(this.zoom*Math.exp(-e.deltaY*.0012),.7,5);this.draw();},{passive:false});
    canvas.addEventListener("keydown",e=>{
      const k={ArrowLeft:[-12,0],ArrowRight:[12,0],ArrowUp:[0,-6],ArrowDown:[0,6]}[e.key];
      if (!k || e.ctrlKey || e.metaKey) return;
      e.preventDefault();e.stopPropagation();this.goal=null;this.yaw+=k[0];this.tilt=between(this.tilt+k[1],-35,50);this.draw();
    });
  }

  /** The shape and the original pictures. Asking early, for example when the pointer rests on somebody, makes opening instant. */
  model(id,far) {
    const name=id+(far ? "f" : "n"),known=this.models.get(name);
    if (known) {this.models.delete(name);this.models.set(name,known);return known;}
    const m=Promise.all([parcel("model",{id,far}),parcel("pictures",{id,far,original:true})]).then(([m,stock])=>{
      const box=new THREE.Box3(),parts=m.head.map(p=>{
        const g=new THREE.BufferGeometry();let at=m.from+p.at;
        for (const [what,n] of [["position",3],["normal",3],["uv",2]]) {
          g.setAttribute(what,new THREE.BufferAttribute(new Float32Array(m.data,at,p.corners*n),n));at+=p.corners*n*4;
        }
        g.computeBoundingBox();box.union(g.boundingBox);return {...p,g};
      });
      const c=box.getCenter(new THREE.Vector3()),sides=[0,1].map(()=>{
        const group=new THREE.Group(),materials=parts.map(p=>{
          const x=new THREE.MeshLambertMaterial({side:THREE.DoubleSide,alphaTest:p.seeThrough ? .5 : 0});
          const o=new THREE.Mesh(p.g,x);o.position.set(-c.x,0,-c.z);group.add(o);return x;
        });
        return {group,materials,painted:new Map()};
      });
      const made={id,far,parts,box,sides,stock:this.pictures(stock)};
      for (const s of sides) this.dress(made,s);
      return made;
    });
    this.models.set(name,m);m.catch(()=>this.models.delete(name));
    for (const [n,old] of this.models) {
      if (this.models.size<=KEEP) break;
      this.models.delete(n);
      old.then(o=>{
        if (o===this.now) return;
        for (const p of o.parts) p.g.dispose();
        for (const s of o.sides) {for (const x of s.materials) x.dispose();this.drop(s.painted);}
        this.drop(o.stock);
      },()=>{});
    }
    return m;
  }
  /** Each picture by its number. One picture can be tiled on one part and not on another, so there is a copy for each way. */
  pictures({head,data,from}) {
    return new Map(head.map(p=>{
      const t=new THREE.DataTexture(new Uint8Array(data,from+p.at,p.width*p.height*4),p.width,p.height,THREE.RGBAFormat);
      t.colorSpace=THREE.SRGBColorSpace;t.magFilter=THREE.LinearFilter;t.minFilter=THREE.LinearMipmapLinearFilter;t.generateMipmaps=true;
      t.anisotropy=Math.min(8,this.gl.capabilities.getMaxAnisotropy());
      return [p.texture,{t,ways:new Map()}];
    }));
  }
  drop(pictures) {for (const p of pictures.values()) for (const t of p.ways.values()) t.dispose();}
  /** Put the pictures on one side. Shapes and materials stay, so nothing is built again and nothing flashes. */
  dress(m,side) {
    m.parts.forEach((p,i)=>{
      const x=side.materials[i],pic=p.texture===null ? null : side.painted.get(p.texture) ?? m.stock.get(p.texture);
      if (!pic) {x.color.setRGB(...p.color.map(v=>v/255),THREE.SRGBColorSpace);return;}
      const way=p.wrap.join();
      if (!pic.ways.has(way)) {
        const t=pic.t.clone();t.wrapS=WRAP[p.wrap[0]];t.wrapT=WRAP[p.wrap[1]];t.needsUpdate=true;pic.ways.set(way,t);
      }
      const t=pic.ways.get(way);
      if (!x.map) x.needsUpdate=true;
      x.map=t;
    });
  }

  /** Show a character as it is painted now. Called again while it works, it does only the newest wish afterwards. */
  show(id,far) {
    this.wish={id,far};
    return this.working ??=(async()=>{
      try {
        while (this.wish) {
          const w=this.wish;this.wish=null;
          const m=await this.model(w.id,w.far);
          if (this.wish && (this.wish.id!==w.id || this.wish.far!==w.far)) continue;
          const paint=this.pictures(await parcel("pictures",{id:w.id,far:w.far,original:false}));
          if (this.wish && (this.wish.id!==w.id || this.wish.far!==w.far)) continue;
          const side=m.sides[1],old=side.painted;side.painted=paint;this.dress(m,side);
          if (this.now!==m) {
            this.now=m;
            m.sides.forEach((s,i)=>{this.scenes[i].turn.clear();this.scenes[i].turn.add(s.group);});
            this.fit();
          }
          this.render(performance.now());this.drop(old);this.ready(w.id);
        }
      } finally {this.working=null;}
    })();
  }

  fit() {
    const {clientWidth:w,clientHeight:h}=this.canvas;
    if (!w || !h || !this.now) return;
    this.gl.setPixelRatio(Math.min(2,devicePixelRatio));this.gl.setSize(w,h,false);
    this.camera.aspect=w/2/h;
    const size=this.now.box.getSize(new THREE.Vector3()),wide=Math.max(size.x,size.z);
    // Room above for the words and below for the buttons.
    this.tall=Math.max(size.y/.7,wide/this.camera.aspect/.9);
    this.middle=this.now.box.min.y+size.y/2-this.tall*.03;
    this.away=this.tall/2/Math.tan(rad(12))+wide/2;
    // The floor line runs under the feet.
    this.canvas.parentElement.style.setProperty("--feet",(50+100*(this.middle-this.now.box.min.y)/this.tall-3).toFixed(1)+"%");
    this.camera.near=this.away/50;this.camera.far=this.away*4;
  }
  draw() {
    if (!this.frame) this.frame=requestAnimationFrame(t=>{this.frame=0;this.render(t);});
  }
  render(now) {
    const w=this.canvas.clientWidth,h=this.canvas.clientHeight;
    if (!this.now || !w) return;
    const dt=between((now-(this.last ?? now))/1000,0,.1);this.last=now;
    if (this.spinning) this.yaw+=dt*45;
    if (this.goal!==null) {
      const d=this.goal-this.yaw;
      if (Math.abs(d)<.5 || calm.matches) {this.yaw=this.goal;this.goal=null;} else this.yaw+=d*Math.min(1,dt*11+.02);
    }
    const r=rad(this.tilt),d=this.away/this.zoom;
    this.camera.position.set(0,this.middle+Math.sin(r)*d,Math.cos(r)*d);this.camera.lookAt(0,this.middle,0);this.camera.updateProjectionMatrix();
    this.gl.setScissorTest(false);this.gl.clear();this.gl.setScissorTest(true);
    this.scenes.forEach((s,i)=>{
      s.turn.rotation.y=rad(this.yaw);
      this.gl.setViewport(i*w/2,0,w/2,h);this.gl.setScissor(i*w/2,0,w/2,h);this.gl.render(s.scene,this.camera);
    });
    if (this.spinning || this.goal!==null) this.draw(); else this.last=undefined;
  }
  /** Turn to an angle the short way round. */
  to(angle) {
    this.spin(false);this.tilt=0;
    this.goal=this.yaw+((angle-this.yaw)%360+540)%360-180;this.draw();
  }
  spin(on) {
    if (this.spinning===on) return;
    this.spinning=on;this.onspin?.(on);this.draw();
  }
}
