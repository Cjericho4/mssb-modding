// Choose a file or a folder on this computer. The browser's own window does not tell where a file lies, and we need that to watch it.
import {$,act,ask,el,trouble} from "./talk.mjs";


/** want: "game", "picture" or "folder". Gives the path, or null. */
export function pick(want,title,start="") {
  return new Promise(done=>{
    const d=$("dialog"),list=el("div",{className:"list"}),places=el("div",{className:"places"}),wrong=el("p",{className:"wrong",hidden:true});
    const where=el("input",{type:"text",spellcheck:false,autocomplete:"off"});where.setAttribute("aria-label","Folder or file");
    const use=el("button",{className:"main",textContent:want==="folder" ? "Use this folder" : "Choose",disabled:want!=="folder"});
    let now=null,chosen=null,over=false;
    const finish=v=>{if (over) return;over=true;d.close();done(v);};
    const join=n=>now.path.endsWith(now.separator) ? now.path+n : now.path+now.separator+n;
    const choose=(b,p)=>{chosen=p;for (const x of list.querySelectorAll("button")) x.setAttribute("aria-pressed",String(x===b));use.disabled=false;};
    async function go(path) {
      try {now=await ask("browse",{path,want});} catch (e) {
        if (!now && path) return go("");
        wrong.textContent=e.message;wrong.hidden=false;return;
      }
      wrong.hidden=true;where.value=now.path;if (pick.last[want]!==now.path) {pick.last[want]=now.path;pick.keep();}chosen=null;use.disabled=want!=="folder";
      places.replaceChildren(...now.places.map(p=>el("button",{type:"button",textContent:p.name,onclick:()=>go(p.path)})));
      const rows=[];
      if (now.parent) rows.push(el("button",{type:"button",className:"folder",textContent:"Up one folder",onclick:()=>go(now.parent)}));
      if (want==="game" && now.extracted) rows.push(el("button",{type:"button",className:"use",textContent:"Use this extracted game folder",onclick:()=>finish(now.path)}));
      for (const n of now.files) {
        const b=el("button",{type:"button",className:"use",textContent:n});
        b.addEventListener("click",()=>choose(b,join(n)));b.addEventListener("dblclick",()=>finish(join(n)));
        rows.push(b);
        if (now.picked===join(n)) {choose(b,join(n));queueMicrotask(()=>b.scrollIntoView({block:"center"}));}
      }
      for (const n of now.folders) rows.push(el("button",{type:"button",className:"folder",textContent:n,onclick:()=>go(join(n))}));
      if (!now.files.length && want!=="folder" && !now.extracted) rows.push(el("p",{className:"quiet",textContent:want==="game" ? "There is no .iso file in this folder." : "There are no pictures in this folder."}));
      list.replaceChildren(...rows);list.scrollTop=0;
    }
    use.addEventListener("click",()=>finish(want==="folder" ? now.path : chosen));
    where.addEventListener("keydown",e=>{if (e.key==="Enter") {e.preventDefault();go(where.value);}});
    d.replaceChildren(el("header",{},el("h2",{textContent:title}),el("button",{type:"button",textContent:"Cancel",onclick:()=>finish(null)})),
      el("div",{className:"in"},where,wrong,el("div",{className:"files"},places,list)),el("footer",{},use));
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
