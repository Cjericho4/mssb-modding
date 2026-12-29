// Put it in the game: into Project Rio, into a folder, or pictures for Front Office.
import {$,act,ask,el,icon} from "./talk.mjs";
import {pick} from "./pick.mjs";

const steps=list=>el("ol",{className:"steps"},...list.map(s=>el("li",{},el("span",{textContent:s}))));

/** The code that keeps characters apart who share a picture in the game. The person puts it into Rio; the program never touches Rio's settings. */
function codeBox(code) {
  const text=el("textarea",{readOnly:true,value:code,spellcheck:false});text.setAttribute("aria-label","Code for Rio");
  const copy=el("button",{type:"button",textContent:"Copy the code"});
  copy.addEventListener("click",async()=>{
    try {await navigator.clipboard.writeText(code);} catch {text.focus();text.select();document.execCommand("copy");}
    copy.textContent="Copied";setTimeout(()=>copy.textContent="Copy the code",2500);
  });
  return el("div",{className:"code"},el("h3",{textContent:"This pack needs a small code in Rio"}),
    el("p",{textContent:"You painted something for one character only, but the game gives several of them the same picture. The code keeps them apart. Did you add it before? Then you are done."}),
    text,el("div",{className:"acts"},copy),
    steps(["In Rio press Mods at the top and choose the tab Mario Superstar Baseball.","Press Add New Code, type a name such as Uniforms, paste the code and press Save.","Tick it in the list. If a game is running, stop it and start it again."]),
    el("p",{textContent:"Use it only with No Game Mode, never in ranked games. Online, both players need this pack and this code."}),
    el("details",{},el("summary",{textContent:"More about the code"}),
      el("p",{textContent:"Don't use it together with another player code. Without it everybody still wears the uniform, and only this paint is missing. You also find it in the pack's folder as Code for Rio.txt."})));
}

const line=(text,...kids)=>el("label",{className:"field"},el("span",{textContent:text}),...kids);
const wrong=text=>{const e=el("div",{className:"wrong"},icon("warn"),el("p",{textContent:text}));e.setAttribute("role","alert");return e;};

export async function send(state,many,named,saveDesign,kept,keep) {
  let folder=kept.folder || "",rio=kept.rio || "";
  const d=$("dialog"),found=rio || await ask("rio");
  let way="rio",overlay=true;
  const name=el("input",{type:"text",maxLength:60,value:state.name || "My uniform"});
  const head=(t,...more)=>{
    const x=el("button",{type:"button",className:"icon",title:"Close",onclick:()=>d.close()},icon("close"));x.setAttribute("aria-label","Close");
    return el("header",{},...more,el("h2",{textContent:t}),x);
  };

  function form(problem="") {
    const at=d.open && d.querySelector(".way") ? document.activeElement?.dataset?.key : null;
    const choice=(id,title,strong,text)=>{
      const b=el("button",{type:"button",className:"way",onclick:()=>{way=id;form();}},el("b",{textContent:title}),el("strong",{textContent:strong}),el("span",{textContent:text}));
      b.dataset.key=id;b.setAttribute("aria-pressed",String(way===id || way==="pack" && id==="rio"));return b;
    };
    const target=way==="rio" ? rio || found : folder;
    const change=el("button",{type:"button",className:target ? "" : "main",textContent:target ? "Change" : "Choose folder",onclick:act(async()=>{
      const p=await pick("folder",way==="rio" ? "Where is Rio's user folder?" : "Save it in which folder?",target);
      if (p) {if (way==="rio") keep({rio:rio=p}); else keep({folder:folder=p});}
      form();
    })});
    const where=el("div",{className:"path"},icon(target ? "check" : "warn",target ? "" : "no"),
      el("span",{className:"grow"},target || (way==="rio" ? "Project Rio was not found on this computer." : "No folder chosen yet."),
        way==="rio" && !target && el("small",{textContent:"Choose the folder that has TexturePacks in it."})),change);
    const parts=[el("div",{className:"ways"},
      choice("rio","Project Rio","For friendly games","Everybody gets one look, for both teams."),
      choice("league","Front Office","For league games","Also for two different uniforms in one game."))];
    if (way==="league") {
      const radio=(on,title,text)=>{
        const i=el("input",{type:"radio",name:"layer",checked:overlay===on,onchange:()=>{overlay=on;form();}});i.dataset.key="layer"+on;
        return el("label",{className:"check"},i,el("span",{},title,el("small",{textContent:text})));
      };
      parts.push(el("div",{className:"field"},el("span",{textContent:"What goes into the pictures"}),
        radio(true,"Only your paint (use this one)","Goes under Original overlay in Front Office. You may share these pictures."),
        radio(false,"Complete pictures","Goes under Private replacement. They contain parts of the game, so keep them on your own computer.")));
    }
    parts.push(line("Name",name),el("div",{className:"field"},el("span",{textContent:way==="rio" ? "Project Rio folder" : "Folder"}),where));
    if (way==="rio") parts.push(el("button",{type:"button",className:"link",textContent:"Save the pack in another folder instead",onclick:()=>{way="pack";form();}}));
    if (way==="league") parts.push(el("p",{className:"quiet",textContent:"The five Toads, two Koopas and two Paratroopas need the next Front Office, which is not out yet. Everybody else works today."}));
    if (state.mayHoldGameArt && way==="league" && overlay) parts.push(wrong("On one or more characters your paint could not be told apart from the game's own picture. Keep these pictures to yourself."));
    if (problem) parts.push(wrong(problem));
    const go=el("button",{type:"button",className:target ? "main big" : "big",textContent:way==="rio" ? "Add to Project Rio" : way==="pack" ? "Save the pack" : "Save the pictures",disabled:!target});
    go.addEventListener("click",async()=>{
      // It takes some seconds: say what happens in the place of the questions, so that nobody presses twice.
      const says=el("div",{className:"doing"},el("p",{textContent:`Painting all ${many} characters. This usually takes less than half a minute.`}),el("div",{className:"track"}));says.setAttribute("role","status");
      const high=d.offsetHeight;d.replaceChildren(head(way==="rio" ? "Adding it to Project Rio" : "Saving it"),el("div",{className:"in"},says));d.style.minHeight=Math.min(high,260)+"px";
      try {
        if (name.value.trim()!==state.name) await named(name.value.trim());
        done(await ask("export",{kind:way,folder:target,name:name.value,overlay}));
      } catch (e) {form(e.message);} finally {d.style.minHeight="";}
    });
    d.replaceChildren(head("Put it in the game"),el("div",{className:"in"},...parts),el("footer",{},go));
    // Choosing a folder used the same window and closed it.
    d.onclose=null;if (!d.open) d.showModal();
    (at ? d.querySelector(`[data-key="${at}"]`) : d.querySelector(".way[aria-pressed=true]"))?.focus();
  }

  function done(r) {
    const short=name.value.trim(),list=way==="league" ? [
      "In Front Office open Artwork and choose the club and the character.",
      `Choose ${overlay ? "Original overlay" : "Private replacement"}, press Add PNGs, and pick the files from that character's folder. Keep the file names.`,
      "Leave the folder \"Needs the newer Front Office\" alone for now. Once you have the next Front Office, add those files too, to the same layer."] :
      [
      ...(way==="pack" ? ["Copy the folder into Rio's texture pack folder. To find it, press Textures in Rio, then Open Texture Packs Folder."] : []),
      "In Project Rio press Textures. Load Custom Textures must be ticked.",
      `Press Refresh, pick "${short}" on the left and press Add.`,
      "Press Apply. Take other uniform packs out of the active list."];
    d.replaceChildren(head(way==="rio" ? (r.replaced ? "Updated in Project Rio" : "Added to Project Rio") : "Saved",icon("check","done")),el("div",{className:"in"},
      ...(r.replaced && way!=="league" ? [el("p",{textContent:"Is this pack already active in Rio? Then there is nothing to click. If a game is running, stop it and start it again."})] :
        [el("h3",{textContent:way==="league" ? "The last clicks in Front Office" : "The last clicks in Rio"}),steps(list)]),
      ...(way==="league" ? r.notes.map(n=>el("p",{className:"quiet",textContent:n})) : [
        ...(r.code ? [codeBox(r.code)] : r.notes.map(n=>el("p",{className:"quiet",textContent:n}))),
        el("div",{className:"share"},el("p",{textContent:"Want to share the uniform? Send the design file. Please don't post the pack: it has pictures from your game in it."}),
          el("button",{type:"button",textContent:"Save design",onclick:saveDesign}))])),
      el("footer",{},el("button",{type:"button",textContent:"Show the folder",onclick:act(()=>ask("show",{path:r.folder}))}),el("button",{type:"button",className:"main",textContent:"Done",onclick:()=>d.close()})));
    // Somebody may have closed the window while it worked: the last clicks are still needed.
    if (!d.open) d.showModal();
    d.querySelector("footer .main").focus();
  }
  form();
}
