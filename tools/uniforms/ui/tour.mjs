// The guided tour. It points at the real controls and goes on when the person does the step, or shows it with a sample after "Next".
// The program keeps the person's own design apart meanwhile (see `practice` in desk.rs).
import {$,ask,el,trouble} from "./talk.mjs";

const calm=matchMedia("(prefers-reduced-motion: reduce)"),nap=n=>new Promise(k=>setTimeout(k,calm.matches ? Math.min(n,300) : n));

/** The sample: our own drawing, made here. The second one is the same after "a save in the paint program". */
async function sample(second=false) {
  const n=1024,c=el("canvas",{width:n,height:n}),x=c.getContext("2d"),colors=second ? ["#7a1f3d","#ffd9a0","#3b0f2b","#ff8a3d"] : ["#0e7c86","#f4efe3","#0b3a4a","#ff7a45"];
  for (let i=0,y=-n/8;y<n*1.2;i++,y+=n/16) {
    x.fillStyle=colors[[0,0,1,2,2,2,3,1][i%8]];x.beginPath();x.moveTo(0,n*2);
    for (let a=0;a<=n;a+=8) x.lineTo(a,y+n/45*Math.sin(a/n*Math.PI*8));
    x.lineTo(n,n*2);x.fill();
  }
  return new Promise(k=>c.toBlob(k));
}

/** app: {tabs(which), state(), one(), open(id), shut(), turner(), people()} */
export class Tour {
  constructor(app) {this.app=app;this.on=false;}

  offer() {
    return new Promise(done=>{
      const end=yes=>{this.box?.remove();this.box=null;removeEventListener("keydown",key,true);ask("remember",{tour:true}).catch(trouble);done(yes);};
      const key=e=>{if (e.key==="Escape") {e.stopImmediatePropagation();end(false);}};
      addEventListener("keydown",key,true);
      this.box=el("div",{className:"tip offer"},el("h2",{id:"tip-title",textContent:"New here?"}),el("p",{id:"tip-text",textContent:"The tour goes from an image to a uniform in the game. It takes about two minutes, and your own work stays as it is."}),
        el("div",{className:"acts"},el("button",{type:"button",textContent:"Skip",onclick:()=>end(false)}),el("button",{type:"button",className:"main",textContent:"Take the tour",onclick:()=>end(true)})));
      this.frame();document.body.append(this.box);this.box.focus({preventScroll:true});
    });
  }
  frame() {this.box.tabIndex=-1;this.box.setAttribute("role","dialog");this.box.setAttribute("aria-labelledby","tip-title");this.box.setAttribute("aria-describedby","tip-text");}

  steps() {
    const a=this.app,s=()=>a.state(),started=()=>s().art || s().starter,first=()=>document.querySelector("#wall .player:not([hidden])");
    return [
      {at:()=>$("cloth"),title:"Drop your image here",text:"A PNG, a JPEG, or a file from Photoshop, GIMP or Krita. You can also pick a ready design. No image at hand? Press Next, and the tour takes a sample.",
        done:()=>started() && document.body.dataset.screen==="room",show:async()=>{await ask("art",await sample(),"Sample.png");await nap(300);}},
      {at:()=>s().art ? document.querySelector("#art .uses") : $("shirts"),title:"Choose how it is used",
        text:()=>s().art ? "All over, on the front, or as a logo. A picture made from the template fits every part exactly. Try another one." : "Pick another design or change its colors. Everybody changes with it.",
        begin:()=>this.was=JSON.stringify([s().art?.use,s().starter]),done:()=>started() && JSON.stringify([s().art?.use,s().starter])!==this.was,
        show:async()=>{await ask("change",s().art ? {use:s().art.use==="front" ? "fabric" : "front"} : {cloth:[30,90,170]});await nap(1100);}},
      {at:first,title:"Everybody wears it",text:"All 54 characters, front and back. Scroll to see them all, and click somebody to look closer.",
        begin:()=>a.shut(),done:()=>a.one()!==null,show:async()=>{a.open(a.people()[0].id);await nap(900);}},
      {at:()=>document.querySelector("#stage .views"),title:"Turn the model",text:"Drag it, or use these buttons. The original stands beside your uniform, always from the same side.",
        begin:()=>this.yaw=a.turner()?.yaw ?? 0,done:()=>!a.turner() || Math.abs(a.turner().yaw-this.yaw)>40,show:async()=>{a.turner()?.to(180);await nap(1300);}},
      {at:()=>document.querySelector("#about .hand"),title:"Paint one by hand",text:"This gives you the pictures of this character with your uniform on them. Paint in Photoshop, GIMP or Krita and save: only this character changes.",tap:true,
        begin:()=>a.tabs("one")},
      {at:()=>document.querySelector("#art .watch") ?? $("art"),title:"Keep working in your paint program",begin:()=>a.tabs("all"),
        text:"This tab changes everybody. Switch on Watch this file, and every save in Photoshop, GIMP or Krita dresses them again. Press Next to see what a save does.",tap:true,
        show:async()=>{await ask("art",await sample(true),"Sample.png");await nap(1500);}},
      {at:()=>$("save"),title:"Save your design",text:"You get one file with your image, logo, colors and paint. Open it again later, or send it to somebody.",tap:true},
      {at:()=>$("export"),title:"Put it in the game",text:"This adds the uniform to Project Rio and shows you the last clicks there. For league games it saves pictures for Front Office.",tap:true},
    ];
  }

  async start() {
    if (this.on) return;
    this.on=true;this.stopped=false;
    this.box=el("div",{className:"tip"});this.spot=el("div",{className:"spot"});this.frame();document.body.append(this.spot,this.box);
    this.key=e=>{if (e.key==="Escape" && !$("dialog").open) {e.preventDefault();e.stopImmediatePropagation();this.end();}};
    // A control that only gets explained does nothing while the tour points at it: pressing it means "go on".
    this.catch=e=>{if (this.step?.tap && this.target?.contains(e.target)) {e.preventDefault();e.stopImmediatePropagation();this.next?.();}};
    addEventListener("keydown",this.key,true);addEventListener("click",this.catch,true);
    this.follow();
    const back={one:this.app.one()};
    try {
      if (!this.app.state().game) {
        // Before that there is nothing else to explain.
        await this.run({at:()=>$("pick-game"),title:"First, your game",text:"Choose your own copy: an .iso file, or a folder extracted by Dolphin. It is only read. The tour goes on by itself afterwards.",
          done:()=>this.app.state().game,only:true},"");
      }
      if (!this.stopped) {
        this.app.shut();await ask("practice",true);this.practice=true;
        const list=this.steps();
        for (let i=0;i<list.length && !this.stopped;i++) await this.run(list[i],`${i+1} of ${list.length}`,i===list.length-1);
      }
      if (!this.stopped) await this.run({at:()=>null,title:"That's all",text:"Your own work is back, exactly as you left it. To see the tour again, open the menu with three dots and choose Show me how.",last:true,begin:()=>this.give()},"");
    } catch (e) {trouble(e);} finally {
      this.on=false;cancelAnimationFrame(this.loop);removeEventListener("keydown",this.key,true);removeEventListener("click",this.catch,true);
      this.box.remove();this.spot.remove();this.box=null;this.step=null;
      await this.give().catch(trouble);
      if (back.one!==null) this.app.open(back.one); else $("menu").querySelector("summary").focus({preventScroll:true});
    }
  }
  async give() {if (this.practice) {this.practice=false;this.app.shut();await ask("practice",false);}}
  end() {this.stopped=true;this.next?.();}

  run(step,count,last) {
    return new Promise(done=>{
      const goOn=()=>{if (this.step!==step) return;this.step=null;this.next=null;clearInterval(look);this.box.classList.remove("busy");done();};
      const button=el("button",{type:"button",className:"main",textContent:step.last ? "Done" : last ? "Finish" : "Next",onclick:async()=>{
        if (!step.show) return goOn();
        button.disabled=true;this.box.classList.add("busy");
        // Shown to the person: then it does not count as done by them half way.
        clearInterval(look);
        try {await step.show();} catch (e) {trouble(e);}
        goOn();
      }});
      this.step=step;this.next=step.tap && step.show ? ()=>button.click() : goOn;
      if (this.stopped) return goOn();
      step.begin?.();
      const text=el("p",{id:"tip-text",textContent:typeof step.text==="function" ? step.text() : step.text});
      this.box.replaceChildren(el("h2",{id:"tip-title",textContent:step.title}),text,
        el("div",{className:"acts"},count && el("span",{className:"quiet grow",textContent:count}),!step.last && el("button",{type:"button",textContent:"End the tour",onclick:()=>this.end()}),!step.only && button));
      const t=step.at();t?.scrollIntoView?.({block:"nearest",behavior:calm.matches ? "auto" : "smooth"});
      this.box.focus({preventScroll:true});
      const look=setInterval(()=>{
        // Give the eye a moment to see what the click did.
        if (step.done?.()) {clearInterval(look);setTimeout(goOn,step.only ? 0 : 450);}
      },120);
    });
  }

  /** Keep the light on the control: windows get smaller, lists scroll, the page is zoomed. */
  follow() {
    const place=()=>{
      this.loop=requestAnimationFrame(place);
      const covered=$("dialog").open;
      this.box.hidden=covered;
      const t=this.target=covered ? null : this.step?.at() ?? null,r=t?.getBoundingClientRect(),W=innerWidth,H=innerHeight;
      const seen=r && r.width && r.bottom>0 && r.top<H;
      this.spot.hidden=!seen;
      const key=seen ? [r.left,r.top,r.width,r.height,W,H,this.box.offsetHeight].map(Math.round).join() : `none ${W} ${H} ${this.box.offsetHeight}`;
      if (covered || key===this.placed) return;
      this.placed=key;
      const w=this.box.offsetWidth,h=this.box.offsetHeight,gap=18,edge=12,fit=(v,max)=>Math.max(edge,Math.min(max-edge,v));
      let x=(W-w)/2,y=(H-h)/2;
      if (seen) {
        // The visible part only: the wall is longer than the window.
        const pad=7,a={l:Math.max(4,r.left-pad),t:Math.max(4,r.top-pad),r:Math.min(W-4,r.right+pad),b:Math.min(H-4,r.bottom+pad)};
        Object.assign(this.spot.style,{left:a.l+"px",top:a.t+"px",width:a.r-a.l+"px",height:a.b-a.t+"px"});
        const room=[["right",W-a.r-w],["below",H-a.b-h],["left",a.l-w],["above",a.t-h]].find(q=>q[1]>gap+edge)?.[0];
        if (room==="right") {x=a.r+gap;y=a.t;} else if (room==="left") {x=a.l-gap-w;y=a.t;} else if (room==="below") {x=a.l;y=a.b+gap;} else if (room==="above") {x=a.l;y=a.t-gap-h;}
        // No room beside it: the lower right corner covers least.
        else {x=W;y=H;}
      }
      this.box.style.left=fit(x,W-w)+"px";this.box.style.top=fit(y,H-h)+"px";
    };
    place();
  }
}
