const limits={"mssb-stock-matchup-v1":2*1024*1024,"mssb-park-release":32*1024*1024,
  "mssb-park-ticket":4096,"mssb-park-check":4096,"mssb-park-game":38*1024*1024};

async function read(file,allowed) {
  if (!file || file.size>Math.max(...allowed.map(k=>limits[k]))) throw Error("Choose a smaller league file.");
  const text=new TextDecoder("utf-8",{fatal:true,ignoreBOM:true}).decode(await file.arrayBuffer());
  const value=JSON.parse(text);
  if (!allowed.includes(value?.format) || file.size>limits[value.format]) throw Error("Unexpected file. Check the files from Front Office.");
  return {value,text};
}

export function leagueTools({$,el,dialog,call,browser,download,layout,changed,current,fileName,wall=()=>false}) {
  let team="";
  function experimental() {
    const {wall, hazards}=layout.get();
    return hazards!=="stock" || wall.left!==40 || wall.right!==40 || wall.center!==0 || wall.bend!==0;
  }
  const button=(title,onclick,style="")=>el("button",{type:"button",className:style,textContent:title,onclick});
  const note=textContent=>el("p",{className:"league-note",textContent});
  const status=()=>el("div",{className:"league-state",role:"status"});
  const error=(box,e)=>{box.role="alert";box.textContent=e.message;};
  const fileInput=()=>el("input",{type:"file",className:"league-input",accept:".json,application/json"});
  const end=(close,...items)=>el("div",{className:"end"},button("Close",close),...items);
  function makeForm(form) {
    form.classList.add("league-match");
    form.onsubmit=e=>e.preventDefault();
  }

  function author() {
    const {park,project}=current(),study=experimental();
    // A league park is always played with its original wall.
    if (wall()) {
      dialog("This wall is offline only",(form,close)=>{
        makeForm(form);
        form.append(note("A league park always uses the original wall. Save your wall in Walls if you want to keep it, then choose Reset wall there to share the pictures."),end(close));
      });
      return;
    }
    dialog(study ? "Save an offline study" : "Share a park with Front Office",(form,close)=>{
      makeForm(form);
      const box=status();
      const input=el("input",{type:"text",value:team || (study ? "study" : ""),placeholder:"Club ID from Front Office",maxLength:80,autocomplete:"off"});
      const match=fileInput(),clubs=el("select",{hidden:true,className:"league-input"});
      const rights=el("input",{type:"checkbox"});
      const save=button(study ? "Save study" : "Save release",async()=>{
        save.disabled=true;
        try {
          if (Object.keys(project.designs).length && !rights.checked) throw Error("Confirm that you can share the pictures.");
          const id=input.value.trim();
          if (!id) throw Error("Choose your club from Matchup.json or enter its Front Office ID.");
          const {text,sha256}=await call("release",{project,team:id,rules:layout.get()});
          if (!form.isConnected || !$("dialog").open) return;
          download(text,fileName()+".park-release.json");
          team=id;
          changed(false);
          form.replaceChildren(el("h2",{id:"dialog-title",textContent:study ? "Study saved" : "Release saved"}),
            note(study ? "Reopen this file with Open design. Field changes are offline studies only. The game and texture packs stay unchanged." :
              "Give the original release file to the commissioner. Editing the file changes its ID. Keep your game private."),
            el("code",{className:"league-state",textContent:sha256}),end(close));
        } catch(e) {error(box,e);} finally {save.disabled=false;}
      },"main");
      match.onchange=async()=>{
        clubs.hidden=true;input.value="";box.textContent="";
        if (!match.files.length) return;
        try {
          const {value:{lineup:l}}=await read(match.files[0],["mssb-stock-matchup-v1"]);
          if (!l?.confirmed || l.stadium!==park.name) throw Error("Choose a confirmed matchup at "+park.name+".");
          clubs.replaceChildren(el("option",{textContent:"Choose the stadium owner",value:""}),
            ...[l.away,l.home].map(c=>el("option",{value:c.teamId,textContent:c.displayName})));
          clubs.hidden=false;
        } catch(e) {error(box,e);}
      };
      clubs.onchange=()=>{input.value=clubs.value;};
      form.append(note(park.name+" · "+project.name+" · "+(study ? "Offline only. This file cannot be approved or installed." :
        "Artwork only. The game uses its original walls, hazards and stadium ID.")));
      if (!study) form.append(el("label",{},"Find the club in Matchup.json",match,clubs),
        note("Choose the stadium owner. The host or home team can be different."));
      form.append(el("label",{},study ? "Study ID" : "Club ID",input));
      if (Object.values(project.designs).some(d=>d.layout==="original"))
        form.append(el("p",{textContent:"Some of these pictures are made from the game's own art, which is for your own use."}));
      if (Object.keys(project.designs).length) form.append(el("label",{className:"checkline"},rights,"I can share these pictures."));
      form.append(box,end(close,save));
    });
  }

  function prepare() {
    dialog("Prepare this computer",(form,close)=>{
      makeForm(form);
      const files=fileInput();files.multiple=true;
      const side=el("select",{className:"league-input",disabled:true});
      const folder=el("input",{type:"text",placeholder:"Full path to the texture packs folder",autocomplete:"off"});
      const browse=el("details",{},el("summary",{textContent:"Browse folders"}));
      const box=status(),summary=note("Choose the .park-game.json from your commissioner. You can also select Matchup.json, a release and a ticket together.");
      const controls=el("div",{className:"league-match"});
      const steps=el("fieldset",{},el("legend",{textContent:"1 · Approved game"}),
        files,summary,el("label",{},"Your club",side),
        el("label",{},"Parent folder for Rio texture packs",folder),browse);
      let bundle=null,revision=0;
      const run=button("Build and verify",()=>check(null),"main");
      run.disabled=true;
      function reset() {
        revision++;box.textContent="";controls.replaceChildren();
        run.disabled=!bundle || !side.value || !folder.value.trim();
      }
      folder.oninput=side.onchange=reset;
      browse.ontoggle=()=>{
        if (browse.open && browse.children.length===1) browse.append(browser(false,path=>{
          if (browse.open && !steps.disabled) {folder.value=path;reset();}
        }));
      };
      files.onchange=async()=>{
        bundle=null;side.disabled=true;side.replaceChildren();summary.textContent="";
        reset();
        const token=revision;
        try {
          let docs;
          if (files.files.length===1) {
            const {value:packet}=await read(files.files[0],["mssb-park-game"]);
            if (packet.version!==1 || Object.keys(packet).length!==5 || typeof packet.release!=="string") throw Error("Choose a version 1 park game.");
            docs=[{value:packet.ticket},{value:packet.matchup},{value:JSON.parse(packet.release),text:packet.release}];
          } else {
            if (files.files.length!==3) throw Error("Choose an approved game file or the three files together.");
            docs=await Promise.all([...files.files].map(file=>read(file,["mssb-stock-matchup-v1","mssb-park-ticket","mssb-park-release"])));
          }
          if (token!==revision) return;
          const get=format=>docs.find(d=>d.value?.format===format);
          const ticket=get("mssb-park-ticket")?.value,matchup=get("mssb-stock-matchup-v1")?.value;
          const release=get("mssb-park-release"),l=matchup?.lineup;
          if (!ticket || !release || !l || !l.home || !l.away) throw Error("Choose one file of each kind.");
          side.replaceChildren(el("option",{value:"",textContent:"Choose a side"}),
            ...["away","home"].map(s=>el("option",{value:s,textContent:l[s].displayName+" · "+s})));
          const owner=[l.away,l.home].find(c=>c.teamId===ticket.team);
          summary.textContent=l.stadium+" · "+(owner?.displayName ?? "Unknown club")+" · "+release.value.project.name;
          side.disabled=false;
          bundle={ticket,matchup,text:release.text};
          reset();
        } catch(e) {if (token===revision) error(box,e);}
      };
      async function check(peerFile) {
        const token=revision;
        run.disabled=true;steps.disabled=true;
        controls.replaceChildren();
        box.role="status";box.textContent="Checking the matchup, release and local files…";
        try {
          const peer=peerFile ? (await read(peerFile,["mssb-park-check"])).value : null;
          const report=await call(peer ? "verify" : "prepare",{...bundle,folder:folder.value.trim(),side:side.value,peer});
          if (token!==revision || !form.isConnected) return;
          box.textContent=(report.paired ? "Both checks agree. " : report.created ? "Pack built and verified. " : "Existing pack verified. ")+
            "Enable “"+report.name+"” in Rio on each computer. Confirm the picture in game before play.";
          const pick=fileInput();
          pick.onchange=()=>{if (pick.files[0]) check(pick.files[0]);};
          controls.replaceChildren(el("fieldset",{},el("legend",{textContent:"2 · Compare both computers"}),
            note("Send only your check to the other streamer. Open their check here to read your pack again and compare. This checks files only. It cannot see active Rio settings or NetPlay."),
            button("Save my check",()=>download(JSON.stringify(report.receipt),side.value+".park-check.json")),
            el("label",{},"Other streamer's check",pick),
            el("small",{textContent:"Pack SHA-256"}),el("code",{className:"path",textContent:report.receipt.filesSha256})));
        } catch(e) {
          error(box,e);
          if (peerFile) box.append(" Verify your local files again before comparing another check.");
        } finally {steps.disabled=false;run.disabled=!bundle || !folder.value.trim() || !side.value;}
      }
      form.append(steps,box,controls,end(close,run));
    });
  }

  $("layout").onclick=()=>{
    $("fieldTitle").textContent=current().park.name+" · "+$("layout").textContent;
    $("fieldDialog").showModal();
  };
  $("closeLayout").onclick=()=>$("fieldDialog").close();
  $("saveLayout").onclick=()=>{$("fieldDialog").close();author();};
  $("league").onclick=()=>dialog("League parks",(form,close)=>{
    makeForm(form);
    const action=(label,description,fn)=>el("button",{type:"button",className:"league-action",onclick:fn},
      el("strong",{textContent:label}),el("small",{textContent:description}));
    form.append(action(experimental() ? "Save offline study" : "Share this park",
        "Keep the artwork and field settings together. Reopen a release with Open design.",author),
      action("Prepare a matchup","Build a commissioner-approved pack and compare with the other streamer.",prepare),end(close));
  });
  return {experimental,setTeam(id){team=id;}};
}
