// Choose a file or a folder on this computer. The browser's own window does not tell where a file lies, and we need that to watch it.
import {$,act,ask,el,icon,trouble} from "./talk.mjs";


const HINT={game:"Look for a file that ends in .iso.",picture:"You can also drop the file on the page.",folder:"Open the folder, then press Use this folder."};
/** want: "game", "picture" or "folder". Gives the path, or null. */
export function pick(want,title,start="") {
  return new Promise(done=>{
    const d=$("dialog"),list=el("div",{className:"list"}),places=el("div",{className:"places"}),says=el("p"),wrong=el("div",{className:"wrong",hidden:true},icon("warn"),says);wrong.setAttribute("role","alert");
    const where=el("input",{type:"text",spellcheck:false,autocomplete:"off"});where.setAttribute("aria-label","Folder or file");
    const use=el("button",{className:"main",textContent:want==="folder" ? "Use this folder" : "Choose",disabled:want!=="folder"});
    let now=null,chosen=null,over=false;
    const finish=v=>{if (over) return;over=true;d.close();done(v);};
    const join=n=>now.path.endsWith(now.separator) ? now.path+n : now.path+now.separator+n;
    const choose=(b,p)=>{chosen=p;for (const x of list.querySelectorAll("button")) x.setAttribute("aria-pressed",String(x===b));use.disabled=false;};
    async function go(path) {
      try {now=await ask("browse",{path,want});} catch (e) {
        if (!now && path) return go("");
        says.textContent=e.message;wrong.hidden=false;return;
      }
      wrong.hidden=true;where.value=now.path;if (pick.last[want]!==now.path) {pick.last[want]=now.path;pick.keep();}chosen=null;use.disabled=want!=="folder";
      places.replaceChildren(...now.places.map(p=>{const b=el("button",{type:"button",textContent:p.name,onclick:()=>go(p.path)});b.setAttribute("aria-pressed",String(p.path===now.path));return b;}));
      const rows=[];
      if (now.parent) rows.push(el("button",{type:"button",className:"folder",onclick:()=>go(now.parent)},icon("up"),"Up one folder"));
      if (want==="game" && now.extracted) rows.push(el("button",{type:"button",className:"use",onclick:()=>finish(now.path)},icon("disc"),"Use this extracted game folder"));
      for (const n of now.files) {
        const b=el("button",{type:"button",className:"use"},icon(want==="game" ? "disc" : "picture"),n);
        b.addEventListener("click",()=>choose(b,join(n)));b.addEventListener("dblclick",()=>finish(join(n)));
        rows.push(b);
        if (now.picked===join(n)) {choose(b,join(n));queueMicrotask(()=>b.scrollIntoView({block:"center"}));}
      }
      for (const n of now.folders) rows.push(el("button",{type:"button",className:"folder",onclick:()=>go(join(n))},icon("folder"),n));
      if (!now.files.length && want!=="folder" && !now.extracted) rows.push(el("p",{className:"quiet",textContent:want==="game" ? "There is no .iso file in this folder. Open another folder, or choose one of the places beside this list." : "There are no pictures in this folder. Open another one."}));
      list.replaceChildren(...rows);list.scrollTop=0;
    }
    use.addEventListener("click",()=>finish(want==="folder" ? now.path : chosen));
    where.addEventListener("keydown",e=>{if (e.key==="Enter") {e.preventDefault();go(where.value);}});
    const x=el("button",{type:"button",className:"icon",title:"Close",onclick:()=>finish(null)},icon("close"));x.setAttribute("aria-label","Close");
    d.replaceChildren(el("header",{},el("h2",{textContent:title}),x),
      el("div",{className:"in"},where,wrong,el("div",{className:"files"},places,list)),
      el("footer",{},el("span",{className:"hint",textContent:HINT[want]}),el("button",{type:"button",textContent:"Cancel",onclick:()=>finish(null)}),use));
    d.onclose=()=>finish(null);
    if (!d.open) d.showModal();
    go(start || pick.last[want] || "").catch(trouble);
  });
}

pick.last={};pick.keep=()=>{};

/** A question with buttons. Gives the text of the one that was pressed, or null. */
export function question(title,text,...answers) {
  return new Promise(done=>{
    const d=$("dialog");let said=null;
    d.replaceChildren(el("header",{},el("h2",{textContent:title})),el("div",{className:"in"},el("p",{textContent:text})),
      el("footer",{},...answers.map((a,i)=>el("button",{type:"button",textContent:a,className:i===answers.length-1 ? "main" : "",onclick:()=>{said=a;d.close();}}))));
    d.onclose=()=>done(said);
    if (!d.open) d.showModal();
  });
}
export {act};
