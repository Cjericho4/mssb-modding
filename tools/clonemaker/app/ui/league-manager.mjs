import {enroll, newId} from "./league.mjs";
import {positions} from "./rio-roster.mjs";
import {openSeasons} from "./league-store.mjs";
import {club, createSeason, recordGame, saveClub, schedule, standings, totals, trade, validateBook} from "./league-book.mjs";

function tag(type, text="", cls="") {
  const node = document.createElement(type);
  if (text !== "") node.textContent = text;
  node.className = cls;
  return node;
}
function group(cls, ...nodes) {
  const node = tag("div","",cls);
  node.append(...nodes);
  return node;
}
function field(name, control) {
  const label = tag("label",name);
  label.append(control);
  return label;
}
function input(value="", max=64) {
  const node = tag("input");
  node.type = "text";
  node.maxLength = max;
  node.value = value;
  return node;
}
function picker(items, value) {
  const node = tag("select");
  for (const [id,label] of items) node.add(new Option(label,id));
  if (value !== undefined) node.value = value;
  return node;
}
function crest(info) {
  const node = tag("span",info.abbreviation,"lm-crest");
  node.style.backgroundColor = info.primaryColor;
  node.style.borderColor = info.secondaryColor;
  const rgb = info.primaryColor.slice(1).match(/../g).map(x=>parseInt(x,16));
  node.style.color = rgb[0]*.299 + rgb[1]*.587 + rgb[2]*.114 > 150 ? "#0e1827" : "#fff";
  return node;
}
function table(headings, rows) {
  const node = tag("table");
  const head = node.createTHead().insertRow();
  for (const h of headings) head.append(tag("th",h));
  const body = node.createTBody();
  for (const items of rows) {
    const tr = body.insertRow();
    for (const item of items) tr.insertCell().append(item);
  }
  return group("lm-table",node);
}

export async function openManager({names,teams,side,validateTeam,invoke,loadTeam,loadMatchup}) {
  const store = await openSeasons();
  const dialog = tag("dialog","","league-manager");
  dialog.setAttribute("aria-label","League manager");
  const note = tag("p","","lm-note");
  note.setAttribute("role","status");
  const form = tag("form","","lm-form");
  const header = group("lm-header"), rail = group("lm-rail"), page = group("lm-page");
  const panel = group("lm-panel",form,note,page);
  dialog.append(header,group("lm-main",rail,panel));
  let list, book, revision, chosen, view="Clubs", busy=false;
  const idOf = t => t.league.teamId;
  const option = t => [idOf(t), t.league.displayName];
  const nameOf = r => r.label || names.get(r.source) || "Open spot";
  const player = r => (r.number ? "#"+r.number+" · " : "") + nameOf(r);
  const draft = which => teams[which].league?.displayName || which;
  function message(text="", error=false) {
    note.textContent = text;
    note.classList.toggle("lm-error",error);
  }
  async function act(fn) {
    if (busy) return;
    busy = true;
    message();
    dialog.setAttribute("aria-busy","true");
    try {
      const pending = fn();
      if (pending) await pending;
    }
    catch (e) { message(e?.message || String(e),true); }
    finally { busy = false; dialog.removeAttribute("aria-busy"); }
  }
  function button(text, fn, cls="") {
    const b = tag("button",text,cls);
    b.type = "button";
    b.onclick = () => act(fn);
    return b;
  }
  function prompt(title, fields, action, fn) {
    const submit = tag("button",action,"lm-primary");
    submit.type = "submit";
    form.replaceChildren(tag("h3",title),...fields,group("lm-actions",submit,button("Cancel",()=>{form.replaceChildren();message();})));
    form.onsubmit = e => { e.preventDefault(); act(fn); };
    panel.scrollTop = 0;
    requestAnimationFrame(()=>form.querySelector("input,select,button")?.focus());
  }
  function files(text, count, fn) {
    const file = tag("input");
    file.type = "file";
    file.hidden = true;
    file.multiple = count > 1;
    file.accept = ".json,application/json";
    const b = button(text,()=>file.click());
    file.onchange = () => act(async () => {
      const selected = [...file.files];
      file.value = "";
      if (selected.length !== count) throw Error("Choose " + count + " JSON files together.");
      const docs = [];
      for (const f of selected) {
        if (f.size > (count === 1 ? 128 : 16)*1024*1024) throw Error("File too large.");
        docs.push(JSON.parse(await f.text()));
      }
      await fn(docs);
    });
    return group("lm-file",b,file);
  }
  async function commit(next, text, select=chosen, creating=false) {
    if (new Blob([JSON.stringify(next)]).size > 128*1024*1024)
      throw Error("This edit would exceed the 128 MiB season backup limit.");
    revision = await store.put(next,creating ? 0 : revision);
    book = next;
    chosen = select;
    list = await store.list();
    draw();
    message(text);
  }
  async function open(id) {
    ({book,revision} = await store.get(id));
    validateBook(book);
    chosen = undefined;
    view = "Clubs";
    draw();
  }
  function newSeason() {
    const name = input();
    const copy = tag("input");
    copy.type = "checkbox";
    const fields = [field("League and season",name)];
    if (book?.teams.length) fields.push(field("Carry over clubs, uniforms and player IDs from "+book.name,copy));
    prompt("New season",fields,"Create season",async () => {
      view = "Clubs";
      const season = createSeason(name.value);
      if (copy.checked) season.teams = book.teams;
      await commit(season,"Season saved on this device.",null,true);
    });
  }
  async function prepare(team) {
    return validateTeam(await invoke("prepare_team_sheet",{team:validateTeam(team)}));
  }
  async function restore([doc]) {
    validateBook(doc);
    const next = {...doc,id:newId(),teams:[]};
    for (const t of doc.teams) next.teams.push(await prepare(t));
    const name = input(doc.name);
    prompt("Restore a separate season",[field("Season name",name),
      tag("p",doc.teams.length+" clubs · "+doc.games.length+" games. Existing seasons stay unchanged.")],
    "Restore copy",async () => {
      view = "Clubs";
      await commit({...next,name:name.value.trim()},"Restored a separate copy.",null,true);
    });
  }
  async function add(team) {
    const prepared = await prepare(team);
    if (!prepared.league) {
      const name = input(prepared.player), code = input("",5);
      const main = input("#244691"), trim = input("#ffd465");
      main.type = trim.type = "color";
      prompt("Register a new club",[field("Club name",name),field("Abbreviation",code),
        group("lm-actions",field("Primary",main), field("Secondary",trim)),
        tag("p","Create new IDs for this club and its players. To keep existing IDs, import a version 2 team file instead.")],
      "Register club",()=>add(enroll(prepared,{displayName:name.value.trim(),abbreviation:code.value.trim().toUpperCase(),
        uniformId:"standard",primaryColor:main.value,secondaryColor:trim.value})));
      return;
    }
    const next = saveClub(book,prepared), id = idOf(prepared);
    const old = club(book,id), title = prepared.league.displayName;
    if (!old) return commit(next,"Added "+title+".",id);
    prompt("Update "+old.league.displayName+"?",[
      tag("p","Replace its saved roster and uniforms with this sheet. Completed results stay unchanged.")],
      "Update club",()=>commit(next,"Updated "+title+".",id));
  }
  function editPlayer(team,row) {
    const label = input(row.label), number = input(row.number,3);
    number.inputMode = "numeric";
    prompt("Edit "+nameOf(row),[field("Display name",label),field("Jersey number",number),
      tag("small","Player ID · "+row.playerId)],"Save player",async () => {
      const edited = {...row};
      if (label.value.trim()) edited.label = label.value.trim(); else delete edited.label;
      if (number.value) edited.number = number.value; else delete edited.number;
      const next = validateTeam({...team,rows:team.rows.map(r=>r===row ? edited : r)});
      await commit(saveClub(book,next),"Player saved. Game Plan drafts are separate.");
    });
  }
  function offer(team,index) {
    const other = picker(book.teams.filter(t=>t!==team).map(option)), spot = picker([]);
    const update = () => {
      spot.replaceChildren();
      club(book,other.value).rows.forEach((r,i)=>spot.add(new Option(positions[r.pos]+" · "+player(r),i)));
    };
    other.onchange = update;
    update();
    prompt("Trade "+player(team.rows[index]),[field("Destination",other),field("Exchange with",spot),
      tag("p","IDs, numbers, player art and stats follow the player. Field positions and club uniforms stay put. An open spot makes a one-way transfer.")],
    "Confirm trade",async () => {
      const next = trade(book,idOf(team),index,other.value,Number(spot.value));
      next.teams.forEach(t=>validateTeam(t));
      await commit(next,"Roster change saved for both clubs.");
    });
  }
  function clubs() {
    const actions = group("lm-actions");
    for (const which of ["Away","Home"]) {
      const b = button("Save "+which+" draft",()=>add(teams[which]));
      b.disabled = !teams[which].league && !teams[which].rows.some(r=>r.source!==null);
      b.title = b.disabled ? "Choose a player in the lineup editor first." : draft(which);
      actions.append(b);
    }
    actions.append(files("Import club…",1,([t])=>add(t)));
    page.append(actions);
    if (!book.teams.length) {
      page.append(tag("h2","Start with a club"),tag("p","Save a Game Plan draft or import a team file. Register older sheets once to create permanent IDs. Use Edit lineup & uniforms for future changes."));
      return;
    }
    const cards = group("lm-clubs");
    const team = club(book,chosen) || book.teams[0];
    chosen = idOf(team);
    for (const t of book.teams) {
      const b = button("",()=>{chosen=idOf(t);draw();},"lm-club");
      b.setAttribute("aria-pressed",String(t===team));
      b.append(crest(t.league),group("lm-cardtext",tag("strong",t.league.displayName),
        tag("small",t.rows.filter(r=>r.source!==null).length+"/9 players · "+t.league.uniformId)));
      cards.append(b);
    }
    page.append(cards);
    const edit = button("Edit lineup & uniforms",()=>{
      const target = picker([["Away","Away"],["Home","Home"]],side);
      prompt("Open "+team.league.displayName,[field("Draft to replace",target),
        tag("p","This replaces one working draft. Return to Leagues and save that draft to update your club.")],
      "Open in editor",()=>{dialog.close();loadTeam(target.value,structuredClone(team));});
    });
    page.append(group("lm-row",tag("h2",team.league.displayName),edit));
    page.append(table(["Order","No.","Player","Character","Field",""], team.rows.map((r,i)=>{
      const actions = group("lm-actions");
      if (r.source !== null) {
        actions.append(button("Edit",()=>editPlayer(team,r)));
        if (book.teams.length>1) actions.append(button("Trade",()=>offer(team,i)));
      }
      return [i+1,tag("b",r.number || "—","lm-number"),nameOf(r)+(r.captain?" · C":""),
        names.get(r.source)||"—",positions[r.pos],actions];
    })));
  }
  function fixtures() {
    page.append(tag("h2","Schedule"));
    if (book.teams.length<2) {
      page.append(tag("p","Save two clubs before scheduling a game."));
      return;
    }
    const away = picker(book.teams.map(option)), home = picker(book.teams.map(option),idOf(book.teams[1]));
    const round = input("Game "+(book.games.length+1));
    page.append(group("lm-schedule",field("Round",round),field("Away",away),field("Home",home),
      button("Schedule game",()=>commit(schedule(book,away.value,home.value,round.value),"Game added."),"lm-primary")));
    for (const g of [...book.games].reverse()) {
      const a = club(book,g.away), h = club(book,g.home);
      const actions = group("lm-actions");
      if (!g.result) {
        actions.append(button("Open matchup",()=>prompt("Replace both drafts?",[
          tag("p","Open the latest club rosters in the editor. Use Tournament mode to build and export.")],
          "Open both teams",()=>{dialog.close();loadMatchup(structuredClone(a),structuredClone(h));})),
        files("Import result…",3,docs=>{
          const next = recordGame(book,g.id,docs);
          const result = next.games.find(item=>item.id===g.id).result;
          prompt("Confirm "+a.league.abbreviation+" "+result.away+" – "+result.home+" "+h.league.abbreviation,
            [tag("p","Rio game "+result.gameId+" · 18 roster slots matched. Check the matchup and round before recording this result.")],
            "Record result",()=>commit(next,"Added 18 player lines to season totals."));
        }),button("Cancel game",()=>prompt("Remove "+g.round+"?",[tag("p","Only this unplayed game will be removed.")],
          "Remove game",()=>commit({...book,games:book.games.filter(x=>x!==g)},"Game removed."))));
      }
      page.append(group("lm-game",tag("small",g.round),group("lm-pair",crest(a.league),
        tag("strong",g.result ? g.result.away+" – "+g.result.home : "at"),crest(h.league)),
        g.result ? tag("b","Final · "+g.result.gameId) : actions));
    }
    page.append(tag("p","For a draft, select league.json. For Fast Reset, select matchup.mssb.json. Add final.rio.json and Rio’s decoded game report. Record games before changing the rosters."));
  }
  function records() {
    page.append(tag("h2","Standings"));
    const rows = standings(book);
    if (!rows.length) return page.append(tag("p","Save your first club to start the table."));
    page.append(table(["Club","Played","W","L","T","Runs","Allowed","Diff"],rows.map(r=>[
      group("lm-pair",crest(r.team),tag("strong",r.team.displayName)),
      r.wins+r.losses+r.ties,r.wins,r.losses,r.ties,r.scored,r.allowed,r.scored-r.allowed
    ])));
    page.append(tag("p","Ordered by wins, then fewest losses. Only completed games count."));
  }
  function history(id,name) {
    const rows = [];
    for (const g of book.games) {
      const line = g.result?.lines.findIndex(r=>r.id===id) ?? -1;
      if (line===-1) continue;
      const p = g.result.lines[line];
      const team = club(book,line<9 ? g.away : g.home);
      rows.push([g.round,team.league.abbreviation,p.number || "—",p.name,p.ab,p.hits,p.hr,p.rbi,p.walks,p.outs,p.strikeouts]);
    }
    form.replaceChildren(tag("h3",name),tag("small","Player ID · "+id),
      table(["Round","Club","No.","Recorded name","AB","H","HR","RBI","BB","Outs","K"],rows),
      button("Close history",()=>form.replaceChildren()));
    panel.scrollTop = 0;
  }
  function stats() {
    const rows = totals(book);
    page.append(tag("h2","Season stats"),tag("p","Individual totals follow the player ID through trades. Select a player to see the name, number and stats from each game."));
    if (!rows.length) return page.append(tag("p","Import the first finished game from Schedule."));
    page.append(table(["Club","No.","Player","G","AB","H","HR","RBI","BB","Outs pitched","K pitched"],
      rows.map(r=>{
        const team = book.teams.find(t=>t.rows.some(p=>p.playerId===r.id));
        const now = team?.rows.find(p=>p.playerId===r.id);
        const label = button(now ? nameOf(now) : r.name,()=>history(r.id,now ? nameOf(now) : r.name),"lm-player");
        label.title = r.id;
        return [team?.league.abbreviation || "Former",tag("b",(now ? now.number : r.number)||"—","lm-number"),
          label,r.games,r.ab,r.hits,r.hr,r.rbi,r.walks,r.outs,r.strikeouts];
      })));
  }
  function draw() {
    form.replaceChildren();
    page.replaceChildren();
    panel.scrollTop = 0;
    header.replaceChildren(tag("strong","Leagues (preview)"),tag("span","Saved on this device"),button("Back to editor",()=>dialog.close()));
    rail.replaceChildren(button("+ New season",newSeason,"lm-new"),files("Restore backup…",1,restore));
    if (!book) {
      page.append(tag("h2","Keep your league together"),tag("p","Save rosters and uniforms, set a schedule and track each player across games."),
        button("Create your first season",newSeason,"lm-primary"));
      return;
    }
    const seasons = picker(list.map(s=>[s.id,s.name]),book.id);
    seasons.onchange = ()=>act(()=>open(seasons.value));
    rail.append(field("Active season",seasons),tag("small",book.teams.length+" clubs · "+book.games.filter(g=>g.result).length+" games played"));
    for (const tab of ["Clubs","Schedule","Standings","Season stats"]) {
      const b = button(tab,()=>{view=tab;draw();},"lm-nav");
      b.setAttribute("aria-pressed",String(view===tab));
      rail.append(b);
    }
    rail.append(button("Rename season",()=>{
      const name = input(book.name);
      prompt("Rename season",[field("Name",name)],"Save name",()=>commit({...book,name:name.value.trim()},"Season renamed."));
    }),button("Back up season…",async ()=>{
      const saved = await invoke("save_season_backup",{json:JSON.stringify(book)});
      if (saved) message("Saved "+saved);
    }));
    if (view==="Clubs") clubs(); else if (view==="Schedule") fixtures(); else if (view==="Standings") records(); else stats();
  }
  dialog.oncancel = e=>{if (busy) e.preventDefault();};
  dialog.onclose = ()=>{store.close();dialog.remove();};
  try {
    list = await store.list();
    if (list.length) await open(list[0].id); else draw();
    document.body.append(dialog);
    dialog.showModal();
  } catch (e) { store.close(); dialog.remove(); throw e; }
}
