// The wall: every character, front and back. It asks only for characters that changed, the visible ones first.
import {$,Closed,el,paint,parcel,trouble} from "./talk.mjs";

const AT_ONCE=4;

export class Wall {
  constructor(pick,drawn) {
    this.drawn=drawn;
    this.box=$("wall");this.cards=[];this.pick=pick;this.stamps=[];this.old=false;this.running=0;this.enabled=false;
    this.see=new IntersectionObserver(list=>{
      for (const e of list) e.target.card.visible=e.isIntersecting;
      this.fill();
    },{root:this.box,rootMargin:"160px"});
  }

  people(list) {
    this.see.disconnect();
    this.cards=list.map(info=>{
      const pics=[el("canvas"),el("canvas")],wrong=el("span",{className:"bad",hidden:true}),mark=el("i",{className:"mark",hidden:true,title:"Touched up by hand"});
      const box=el("button",{className:"player wait",type:"button"},el("span",{className:"pics"},...pics),el("b",{textContent:info.name}),wrong,mark);
      const card={info,box,pics,wrong,mark,visible:false,shown:-1,busy:false,failed:-1};
      box.card=card;box.setAttribute("aria-label",info.name+", front and back");
      box.addEventListener("click",()=>this.pick(info.id));
      return card;
    });
    this.nobody=el("p",{className:"none",textContent:"Nobody has that name.",hidden:true});
    this.box.replaceChildren(...this.cards.map(c=>c.box),this.nobody);
    for (const c of this.cards) this.see.observe(c.box);
  }

  /** What the program says about each character's last change. */
  update(state) {
    this.stamps=state.stamps;
    for (const c of this.cards) {
      c.mark.hidden=!state.own[c.info.id]?.touched;
      c.box.classList.toggle("late",c.shown>=0 && !this.good(c));
    }
    this.tell();this.fill();
  }
  /** Original or uniform. */
  original(on) {
    if (this.old===on) return;
    this.old=on;
    for (const c of this.cards) {c.shown=-1;c.failed=-1;c.box.classList.add("wait");}
    this.tell();this.fill();
  }
  want(c) {return this.old ? 0 : this.stamps[c.info.id];}
  good(c) {return c.shown===this.want(c);}
  find(text) {
    const t=text.trim().toLowerCase();let any=false;
    for (const c of this.cards) any=!(c.box.hidden=!(c.info.name+" "+c.info.family).toLowerCase().includes(t)) || any;
    this.nobody.hidden=any;this.tell();this.fill();
  }
  tell() {
    const ready=this.cards.filter(c=>this.good(c)).length;
    $("ready").textContent=ready<this.cards.length ? `${ready} of ${this.cards.length} ready` : "";
  }

  fill() {
    if (!this.enabled) return;
    while (this.running<AT_ONCE) {
      const open=this.cards.filter(c=>!c.busy && !this.good(c) && c.failed!==this.want(c) && !c.box.hidden);
      const next=open.find(c=>c.visible) ?? open[0];
      if (!next) return;
      this.draw(next);
    }
  }
  async draw(c) {
    c.busy=true;this.running++;
    const old=this.old,want=this.want(c);
    try {
      const size=Math.min(400,Math.round(c.pics[0].clientHeight*devicePixelRatio) || 136);
      const {head,data,from}=await parcel("card",{id:c.info.id,size,original:old});
      if (old===this.old) {
        const one=head.width*head.height*4;
        // Everybody stands on the floor, small ones too.
        const px=new Uint8Array(data,from,one);let feet=one-1;
        while (feet>0 && !px[feet]) feet-=4;
        const lift=head.height-1-Math.floor(feet/4/head.width);
        for (const p of c.pics) p.style.transform=`translateY(${(100*Math.min(lift,head.height*.4)/head.height).toFixed(1)}%)`;
        paint(c.pics[0],head.width,head.height,data,from);paint(c.pics[1],head.width,head.height,data,from+one);
        // Newer than what we know is fine: the news about it is on its way.
        if (!old) c.notes=head.notes;
        c.shown=old ? 0 : head.stamp;c.wrong.hidden=true;
        c.box.classList.remove("wait");c.box.classList.toggle("late",!this.good(c));this.drawn(c.info.id);
      }
    } catch (e) {
      if (e instanceof Closed) {this.enabled=false;trouble(e);}
      c.failed=want;c.wrong.textContent=e.message;c.wrong.hidden=false;c.box.classList.remove("wait","late");
    } finally {
      c.busy=false;this.running--;this.tell();this.fill();
    }
  }
}
