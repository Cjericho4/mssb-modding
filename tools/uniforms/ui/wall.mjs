// The wall: every character, front and back. It asks only for characters that changed, the visible ones first, and keeps the old
// picture on the screen until the new one is there.
import {$,Closed,el,icon,paint,parcel,trouble} from "./talk.mjs";

/** Few at once on a small computer, so that it stays quick for everything else. */
const CORES=navigator.hardwareConcurrency || 4,AT_ONCE=CORES<=4 ? 2 : CORES<=8 ? 3 : 4;

export class Wall {
  constructor(pick,drawn) {
    this.drawn=drawn;this.box=$("wall");this.cards=[];this.pick=pick;this.stamps=[];this.old=false;this.running=0;this.enabled=false;this.turn=0;
    /** "all", or "seen" while a color is dragged, or "one by one" while a large model is open, or "none". */
    this.speed="all";
    this.see=new IntersectionObserver(list=>{
      for (const e of list) e.target.card.visible=e.isIntersecting;
      this.fill();
    },{root:this.box,rootMargin:"120px"});
    // A larger scale, for example on another screen, needs sharper pictures.
    let scale=devicePixelRatio;
    addEventListener("resize",()=>{if (devicePixelRatio>scale*1.1) {scale=devicePixelRatio;for (const c of this.cards) c.shown=-1;this.fill();}});
    this.box.addEventListener("keydown",e=>this.key(e));
  }

  people(list) {
    this.see.disconnect();
    this.cards=list.map(info=>{
      const pics=[el("canvas"),el("canvas")],wrong=el("span",{className:"bad",hidden:true}),mark=el("span",{className:"mark",hidden:true},icon("brush"),"By hand");
      const box=el("button",{className:"player wait",type:"button"},el("span",{className:"pics"},...pics),el("span",{className:"who"},el("b",{textContent:info.name}),mark),wrong);
      const card={info,box,pics,wrong,mark,visible:false,shown:-1,busy:false,failed:-1,when:0};
      box.card=card;box.setAttribute("aria-label",info.name+", front and back");
      box.addEventListener("click",()=>this.pick(info.id));
      box.addEventListener("pointerenter",()=>{this.rest=setTimeout(()=>this.near?.(info.id),70);});
      box.addEventListener("pointerleave",()=>clearTimeout(this.rest));
      return card;
    });
    this.nobody=el("div",{className:"none",hidden:true},el("p",{textContent:"Nobody has that name."}),el("button",{type:"button",textContent:"Show everybody",onclick:()=>this.all?.()}));
    this.box.replaceChildren(...this.cards.map(c=>c.box),this.nobody);
    for (const c of this.cards) this.see.observe(c.box);
  }

  /** What the program says about each character's last change. */
  update(state) {
    this.stamps=state.stamps;
    for (const c of this.cards) {
      const by=!state.own[c.info.id]?.touched;
      if (c.mark.hidden!==by) {c.mark.hidden=by;c.box.setAttribute("aria-label",`${c.info.name}, front and back${by ? "" : ", painted by hand"}`);}
    }
    this.tell();this.fill();
  }
  /** Original or uniform. */
  original(on) {
    if (this.old===on) return;
    this.old=on;
    // Both looks are kept, so the way back is immediate.
    for (const c of this.cards) {
      c.kept={...c.kept,[on ? "new" : "old"]:{shown:c.shown,pics:c.pics.map(copy)}};
      const back=c.kept[on ? "old" : "new"];
      if (back) back.pics.forEach((p,i)=>{c.pics[i].width=p.width;c.pics[i].height=p.height;if (p.width) c.pics[i].getContext("2d",{willReadFrequently:true}).drawImage(p,0,0);});
      c.shown=back?.shown ?? -1;c.failed=-1;
    }
    this.tell();this.fill();
  }
  want(c) {return this.old ? 0 : this.stamps[c.info.id];}
  good(c) {return c.shown===this.want(c);}
  find(text) {
    const t=text.trim().toLowerCase();let any=false;
    for (const c of this.cards) any=!(c.box.hidden=!(c.info.name+" "+c.info.family).toLowerCase().includes(t)) || any;
    this.nobody.hidden=any;this.tell();this.fill();
  }
  /** Progress, only when it takes long enough to be noticed. */
  tell() {
    // After Quit there is nothing left to tell.
    if (!this.box.isConnected) return;
    const all=this.cards.length,ready=this.cards.filter(c=>this.good(c)).length,busy=ready<all && this.enabled;
    if (busy) this.since??=performance.now(); else {this.since=null;clearTimeout(this.later);}
    const slow=busy && performance.now()-this.since>450;
    $("ready").textContent=slow ? `Dressing everybody: ${ready} of ${all} ready` : busy ? $("ready").textContent : "Click somebody to look closer.";
    const line=$("line"),fresh=slow && !line.classList.contains("on");
    // It starts where the work is. Without this it would shrink from the full width of the last time.
    if (fresh) line.style.transition="none";
    line.style.transform=`scaleX(${slow ? ready/all : 1})`;
    if (fresh) {line.offsetWidth;line.style.transition="";}
    line.classList.toggle("on",slow);
    if (busy && !slow) {clearTimeout(this.later);this.later=setTimeout(()=>this.tell(),460);}
  }

  set pace(speed) {this.speed=speed;this.fill();}
  fill() {
    if (!this.enabled) return;
    const most={all:AT_ONCE,seen:AT_ONCE,"one by one":1,none:0}[this.speed];
    while (this.running<most) {
      const open=this.cards.filter(c=>!c.busy && !this.good(c) && c.failed!==this.want(c) && !c.box.hidden),seen=open.filter(c=>c.visible);
      // While a color moves everybody is out of date again and again. Whoever has waited longest is next, so nobody is left behind.
      const list=seen.length ? seen : this.speed==="seen" ? [] : open;
      const next=list.reduce((a,b)=>!a || b.when<a.when ? b : a,null);
      if (!next) return;
      this.draw(next);
    }
  }
  async draw(c) {
    c.busy=true;this.running++;c.when=++this.turn;
    const old=this.old,want=this.want(c);
    try {
      const size=Math.min(400,Math.round(c.pics[0].clientHeight*devicePixelRatio) || 136);
      const {head,data,from}=await parcel("card",{id:c.info.id,size,original:old});
      if (old===this.old) {
        const one=head.width*head.height*4;
        // Everybody stands on the floor, small ones too.
        const px=new Uint8Array(data,from,one);let feet=one-1;
        while (feet>0 && !px[feet]) feet-=4;
        const lift=head.height-1-Math.floor(feet/4/head.width),move=`translateY(${(100*Math.min(lift,head.height*.4)/head.height).toFixed(1)}%)`;
        if (c.pics[0].style.transform!==move) for (const p of c.pics) p.style.transform=move;
        paint(c.pics[0],head.width,head.height,data,from);paint(c.pics[1],head.width,head.height,data,from+one);
        if (!old) c.notes=head.notes;
        // Newer than what we know is fine: the news about it is on its way.
        c.shown=old ? 0 : head.stamp;c.wrong.hidden=true;
        c.box.classList.remove("wait");this.drawn(c.info.id);
      }
    } catch (e) {
      if (e instanceof Closed) {this.enabled=false;trouble(e);}
      c.failed=want;c.wrong.textContent=e.message;c.wrong.hidden=false;c.box.classList.remove("wait");
    } finally {
      c.busy=false;this.running--;this.tell();this.fill();
    }
  }

  /** Arrow keys walk over the wall. */
  key(e) {
    const step={ArrowLeft:-1,ArrowRight:1,ArrowUp:"up",ArrowDown:"down",Home:"first",End:"last"}[e.key];
    if (!step || e.ctrlKey || e.metaKey || e.altKey) return;
    const list=this.cards.filter(c=>!c.box.hidden).map(c=>c.box),i=list.indexOf(document.activeElement);
    if (i<0) return;
    e.preventDefault();e.stopPropagation();
    const row=list.findIndex(b=>b.offsetTop>list[0].offsetTop),wide=row<0 ? list.length : row;
    const to=step==="up" ? i-wide : step==="down" ? i+wide : step==="first" ? 0 : step==="last" ? list.length-1 : i+step;
    if (list[to]) {list[to].focus({preventScroll:true});list[to].scrollIntoView({block:"nearest"});}
  }
}
const copy=c=>{const n=el("canvas",{width:c.width,height:c.height});if (c.width) n.getContext("2d",{willReadFrequently:true}).drawImage(c,0,0);return n;};
