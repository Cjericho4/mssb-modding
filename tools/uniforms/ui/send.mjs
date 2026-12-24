// Export: into Project Rio, into a folder, or pictures for League Desk.
import {$,act,ask,el} from "./talk.mjs";
import {pick} from "./pick.mjs";

/** The code that keeps characters apart who share a picture in the game. The person puts it into Rio; we never touch Rio's settings. */
function codeBox(code) {
  const text=el("textarea",{readOnly:true,value:code,spellcheck:false});text.setAttribute("aria-label","Code for Rio");
  const copy=el("button",{type:"button",className:"main",textContent:"Copy the code"});
  copy.addEventListener("click",async()=>{
    try {await navigator.clipboard.writeText(code);} catch {text.focus();text.select();document.execCommand("copy");}
    copy.textContent="Copied";setTimeout(()=>copy.textContent="Copy the code",2500);
  });
  return el("div",{className:"code"},el("h3",{textContent:"This pack needs a small code in Rio"}),
    el("p",{textContent:"Some of your paint is on one character only, although the game gives several of them the same picture. The code keeps them apart. If you have added it before, there is nothing to do."}),
    text,el("div",{className:"acts"},copy),
    el("ol",{className:"steps"},...["In Rio press Mods at the top and choose the tab Mario Superstar Baseball.","Press Add New Code, type a name such as Uniforms, paste the code and press Save.","Tick it in the list. If a game is running, stop it and start it again."].map(t=>el("li",{textContent:t}))),
    el("p",{className:"quiet",textContent:"Online, both players need this pack and this code. Use it only with No Game Mode, never in ranked games, and never together with another player code. Without the code everybody still wears the uniform, and only this paint is missing. It is also in the pack's folder as Code for Rio.txt."}));
}

const line=(text,...kids)=>el("label",{className:"field"},el("span",{textContent:text}),...kids);

export async function send(state,named,saveDesign,kept,keep) {
  let folder=kept.folder || "",rio=kept.rio || "";
  const d=$("dialog"),found=rio || await ask("rio");
  let way="rio",overlay=true;
  const name=el("input",{type:"text",maxLength:60,value:state.name || "My uniform"});
  const head=t=>el("header",{},el("h2",{textContent:t}),el("button",{type:"button",textContent:"Close",onclick:()=>d.close()}));

  function form(problem="") {
    const choice=(id,title,text)=>{
      const b=el("button",{type:"button",className:"way",onclick:()=>{way=id;form();}},el("b",{textContent:title}),el("span",{textContent:text}));
      b.setAttribute("aria-pressed",String(way===id || way==="pack" && id==="rio"));return b;
    };
    const target=way==="rio" ? rio || found : folder;
    const where=el("div",{className:"path"},el("span",{className:"grow",textContent:target || (way==="rio" ? "Project Rio was not found on this computer." : "No folder chosen yet.")}),
      el("button",{type:"button",textContent:target ? "Change" : "Choose folder",onclick:act(async()=>{
        const p=await pick("folder",way==="rio" ? "Where are Rio's texture packs?" : "Save it in which folder?",target);
        if (p) {if (way==="rio") keep({rio:rio=p}); else keep({folder:folder=p});}
        form();
      })}));
    const parts=[el("div",{className:"ways"},
      choice("rio","Project Rio","For friendly games. Each character gets one look, for both teams."),
      choice("league","League Desk","For league games, and for two different uniforms in one game."))];
    if (way==="league") {
      const radio=(on,title,text)=>{
        const i=el("input",{type:"radio",name:"layer",checked:overlay===on,onchange:()=>{overlay=on;form();}});
        return el("label",{className:"check"},i,el("span",{},title,el("small",{textContent:text})));
      };
      parts.push(radio(true,"Only your paint","Use this one. In League Desk it goes under Original overlay. It holds your own paint, so you may share it."),
        radio(false,"Complete pictures","For Private replacement in League Desk. They contain parts of the game: keep them on your own computer."));
    }
    if (way==="league") parts.push(el("p",{className:"quiet",textContent:"League Desk can wear it on all 54 characters. The five Toads, two Koopas and two Paratroopas need the next League Desk, which is not out yet. A pack for Project Rio dresses everybody now."}));
    parts.push(line("Name",name),el("div",{className:"field"},el("span",{textContent:way==="rio" ? "Project Rio folder" : "Folder"}),where));
    if (way==="rio") parts.push(el("button",{type:"button",className:"link",textContent:"Save the pack in another folder instead",onclick:()=>{way="pack";form();}}));
    if (state.mayHoldGameArt && way==="league" && overlay) parts.push(el("p",{className:"wrong",textContent:"On one or more characters your paint could not be told apart from the game's own picture. Keep these pictures to yourself."}));
    if (problem) parts.push(el("p",{className:"wrong",textContent:problem}));
    const go=el("button",{type:"button",className:"main big",textContent:way==="rio" ? "Add to Project Rio" : way==="pack" ? "Save the pack" : "Save the pictures",disabled:!target});
    go.addEventListener("click",async()=>{
      go.disabled=true;go.textContent="Painting everybody…";
      try {
        if (name.value.trim()!==state.name) await named(name.value.trim());
        done(await ask("export",{kind:way,folder:target,name:name.value,overlay}));
      } catch (e) {form(e.message);}
    });
    d.replaceChildren(head("Export"),el("div",{className:"in"},...parts),el("footer",{},go));
    // Choosing a folder used the same window and closed it.
    d.onclose=null;if (!d.open) d.showModal();
  }

  function done(r) {
    const short=name.value.trim(),steps=way==="league" ? [
      "In League Desk open Artwork and choose the club and the character.",
      `Choose ${overlay ? "Original overlay" : "Private replacement"}, press Add PNGs, and pick the files from that character's folder. Keep the file names.`,
      'Leave the folder "Needs the newer League Desk" alone for now: today\'s League Desk refuses those files. Once you have the next one, also add the files from the character\'s folder in there, to the same layer.'] :
      r.replaced ? ["If this pack is already active in Rio, there is nothing to click.","If a game is running, stop it and start it again. Rio reads the pictures when a game starts."] : [
      ...(way==="pack" ? ["Copy the folder into Rio's texture pack folder: in Rio press Textures, then Open Texture Packs Folder."] : []),
      "In Project Rio press Textures. Load Custom Textures must be ticked.",
      `Press Refresh, pick "${short}" on the left and press Add.`,
      "Press Apply. Take other uniform packs out of the active list."];
    d.replaceChildren(head(way==="rio" ? (r.replaced ? "Updated in Project Rio" : "Added to Project Rio") : "Saved"),el("div",{className:"in"},
      el("ol",{className:"steps"},...steps.map(s=>el("li",{textContent:s}))),
      ...(way==="league" ? [] : [el("p",{textContent:"This pack gives each character one look for both teams. For two different uniforms in one game, export for League Desk."}),
        ...(r.code ? [codeBox(r.code)] : r.notes.map(n=>el("p",{textContent:n}))),
        el("div",{className:"share"},el("p",{textContent:"This pack contains pictures made from your game, so please don't post it. To share a uniform, send the design file instead: each player opens it here and makes the pack from their own game."}),
          el("button",{type:"button",textContent:"Save design",onclick:saveDesign}))]),
      ...(way==="league" ? r.notes.map(n=>el("p",{textContent:n})) : [])),
      el("footer",{},el("button",{type:"button",textContent:"Show the folder",onclick:act(()=>ask("show",{path:r.folder}))}),el("button",{type:"button",className:"main",textContent:"Done",onclick:()=>d.close()})));
  }
  form();
}
