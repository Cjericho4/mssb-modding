// --selftest (src/selftest.rs): drive every feature of the page against the stand-in game the way a
// user would (clicks, choices), check what the window shows, time resizing, then report and exit.
const { invoke } = window.__TAURI__.core;
const { getCurrentWindow, LogicalSize } = window.__TAURI__.window;

const $ = (id) => document.getElementById(id);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
/** Resolves once the next frame has been painted. */
const painted = () => new Promise((r) => requestAnimationFrame(() => setTimeout(r, 0)));

const WIDGETS = ["pill", "btn-iso", "btn-dir", "game-path", "status", "source", "regions-box", "rows", "btn-add",
  "btn-export", "btn-blender", "blender", "blender-source", "blender-all", "blender-go", "blender-cancel", "btn-stats", "nav-stats", "stats-fields", "btn-adv", "adv", "chk-ui", "chk-colour", "chk-stats", "keeplum", "chk-keep", "out-path", "btn-out", "btn-go",
  "roster", "clone-name", "btn-log", "log-drawer", "btn-enlarge", "run-box", "progress-bar", "btn-cancel", "preview-chip", "preview-caption", "img-before", "img-after", "log",
  "start", "version", "menu", "help", "help-box", "help-lines", "picker-box", "picker-list", "stats-box", "btn-dock", "btn-tour", "theme", "feedback"];

export async function run(options, app) {
  const lines = [];
  let ok = true;
  const say = (line) => lines.push("selftest: " + line);
  const check = (cond, what) => {
    if (!cond) {
      ok = false;
      say("FAIL " + what);
    }
    return cond;
  };
  const waitFor = async (cond, what, ms = 10000) => {
    for (const end = performance.now() + ms; !cond();) {
      if (performance.now() > end) return check(false, "timed out waiting for " + what);
      await sleep(20);
    }
    return true;
  };
  const mark = async (name) => {
    await painted();
    await sleep(150);
    const failed = await invoke("selftest_mark", { name });
    if (failed) say(`no screenshot ${name}: ${failed}`);
  };
  const shot = mark;
  const sep = options.dir.includes("\\") ? "\\" : "/";
  const inDir = (name) => options.dir + sep + name;
  const rows = () => [...document.querySelectorAll("#rows .clone-row")];
  const caption = () => $("preview-caption").textContent;
  const choose = (select, value) => {
    select.value = String(value);
    select.dispatchEvent(new Event("change"));
  };
  const dialogButton = (text) => [...document.querySelectorAll("#dialog-buttons button")].find((b) => b.textContent === text);
  const dialogOpen = (text) => !$("dialog").hidden && $("dialog-text").textContent.includes(text);
  const logHas = (text) => $("log").textContent.includes(text);
  const fits = () => document.documentElement.scrollWidth <= innerWidth;
  const chips = () => document.querySelector(".rail").getBoundingClientRect().bottom
    <= document.querySelector(".stage").getBoundingClientRect().top;

  try {
    check(WIDGETS.every((id) => $(id)), "every widget is on the page: missing " + WIDGETS.filter((id) => !$(id)).join(", "));
    for (const font of ["700 20px Sansita", "14px Atkinson", "600 14px Atkinson", "12px 'JetBrains Mono'"]) {
      check((await document.fonts.load(font)).length > 0, "bundled font " + font);
    }
    const { dialog } = window.__TAURI__;
    check(typeof dialog?.open === "function" && typeof dialog?.save === "function", "the file dialogs are available");
    say(`window ${innerWidth}x${innerHeight}, device pixel ratio ${devicePixelRatio}, screen ${screen.availWidth}x${screen.availHeight}`);
    check($("btn-go").disabled && $("source").disabled && $("btn-export").disabled && $("btn-blender").disabled && !$("btn-iso").disabled, "inputs wait for a game");
    check($("start").getClientRects().length > 0 && !document.querySelector(".insp").getClientRects().length, "the first screen asks for a game and shows nothing else");
    check(/^\d+\.\d+\.\d+/.test($("version").textContent), "the version is in the window: " + $("version").textContent);
    await shot("empty");
    const plan = $("rio-teams");
    const tournament = $("tournament-plan");
    const tournamentField = selector => tournament.querySelector(selector);
    const directTournament = document.querySelector(".pages [data-open-tournament]");
    const directPlan = document.querySelector(".pages [data-open-plan]");
    const finishedRoster = tournamentField("[data-open-teams]");
    const ready = mode => tournament.open && tournament.dataset.mode === mode && tournamentField(".tourney-source") && !tournamentField("fieldset").disabled;
    check(!$("welcome").open && !tournament.open && !plan.open && document.querySelector(".pages [data-open-studio]").getAttribute("aria-current") === "page",
      "Clone Maker starts in Studio with no planning prompt");
    directPlan.click();
    check($("welcome").open && document.activeElement === $("welcome-plan") && !$("welcome-tournament").disabled,
      "entering Game Plan opens the team setup chooser without a game disc");
    await shot("welcome");
    $("welcome-later").click();
    await waitFor(() => !$("welcome").open && !tournament.open && document.activeElement === directPlan,
      "dismissing team setup returns to Studio and the Game Plan button");
    directPlan.click();
    $("welcome-tournament").click();
    await waitFor(() => ready("tournament") && !$("welcome").open, "Tournament opens from the Game Plan chooser");
    tournamentField(".tourney-close").click();
    await waitFor(() => !tournament.open && document.activeElement === directPlan, "return to Studio");
    directPlan.click();
    const drop = (source, target) => {
      const transfer = new DataTransfer();
      const send = (el, type) => el.dispatchEvent(new DragEvent(type, {
        dataTransfer: transfer, bubbles: true, cancelable: true
      }));
      send(source, "dragstart");
      check(!send(target, "dragover"), "the target accepts this drag");
      send(target, "drop");
      send(source, "dragend");
    };
    $("welcome-plan").click();
    await waitFor(() => ready("plan"), "one click from welcome opens the editable Game plan without a disc");
    check(!$("welcome").open && !plan.open && !tournamentField(".tourney-team-picker") && tournamentField(".tourney-build").hidden,
      "both roster drafts are available before tournament setup");
    const cachedFaces = await invoke("load_roster_portraits", {sourcePath:null});
    const faceSlots = selector => [...tournament.querySelectorAll(selector + " .roster-face")];
    const hasSourceImage = face => {
      const img = face.querySelector("img");
      const encoded = cachedFaces[Number(face.dataset.source)];
      return img?.complete && img.naturalWidth === 50 && img.naturalHeight === 50 &&
        img.src === "data:image/png;base64," + encoded;
    };
    const fieldFaces = () => faceSlots(".tourney-fielder");
    const batterFaces = () => faceSlots(".tourney-row");
    const openSlots = () => tournament.querySelectorAll(".tourney-row .tourney-open-face").length;
    const switchSide = side => tournamentField('.tourney-tabs [data-side="' + side + '"]').click();
    const confirmReplacement = async () => {
      tournamentField(".tourney-confirm").click();
      await waitFor(() => !tournamentField("fieldset").disabled, "the confirmed roster operation to finish");
    };
    const importSheet = async (sheet, name = "Practice.team.json", selector = ".tourney-import input") => {
      const files = tournamentField(selector);
      const transfer = new DataTransfer();
      transfer.items.add(new File([JSON.stringify(sheet)], name, {type:"application/json"}));
      files.files = transfer.files;
      files.dispatchEvent(new Event("change", {bubbles:true}));
      await waitFor(() => !tournamentField("fieldset").disabled, "the sheet import to finish reading");
    };
    check(openSlots() === 9 && fieldFaces().length === 9 && !tournamentField(".tourney-lobby").value,
      "a new Away sheet has nine unassigned spots and a blank Rio name");
    switchSide("Home");
    check(openSlots() === 9, "a fresh Home sheet is also empty");
    switchSide("Away");
    const firstPick = () => tournamentField('.draft-player-choice[data-character="0"]').click();
    firstPick(); firstPick();
    check(openSlots() === 7 && tournamentField('.tourney-row[data-index="2"] .tourney-pick').getAttribute("aria-pressed") === "true",
      "choosing two players from the pool fills consecutive spots, including a repeat character");
    tournamentField(".tourney-new-team").click();
    tournamentField(".tourney-keep").click();
    check(openSlots() === 7, "canceling a new sheet preserves the existing roster");
    tournamentField(".tourney-new-team").click();
    await confirmReplacement();
    check(openSlots() === 9, "starting a new team restores nine empty spots");
    await shot("empty_team_sheet");
    for (let i = 0; i < 9; i++) {
      tournamentField('.tourney-row[data-index="' + i + '"] .tourney-pick').click();
      choose(tournamentField(".tourney-source"), i);
    }
    tournamentField('.tourney-row[data-index="0"] .tourney-pick').click();
    check(fieldFaces().length === 9 && batterFaces().length === 9 &&
      faceSlots(".draft-player-choice").length === 54 && faceSlots(".tourney-inspector").length === 1,
      "the field, batting order, character pool and selected batter each have a portrait slot");
    if (cachedFaces.length) {
      await waitFor(() => [...fieldFaces(), ...batterFaces(), ...faceSlots(".draft-player-choice"), ...faceSlots(".tourney-inspector")].every(hasSourceImage),
        "all locally cached headshots decode in the correct character slots");
    }
    await shot("game_plan_faces");
    await resizeTo(640, 560);
    check(fits() && tournament.scrollWidth <= tournament.clientWidth + 1,
      "Game Plan fits the minimum window width");
    await shot("game_plan_narrow");
    await resizeTo(1320, 780);
    const findDK = () => tournamentField('.draft-player-choice[data-character="2"]');
    const searchPool = tournamentField('.draft-player-pool input[type="search"]');
    searchPool.value = "DK";
    searchPool.dispatchEvent(new Event("input", {bubbles:true}));
    check(findDK() && !tournamentField('.draft-player-choice[data-character="0"]'), "DK search filters the character pool");
    choose(tournamentField(".tourney-source"),20);
    findDK().click();
    drop(findDK(),tournamentField('.tourney-row[data-index="1"]'));
    drop(findDK(),tournamentField('.tourney-fielder[data-pos="2"]'));
    check(tournamentField('.tourney-row[data-index="2"] .tourney-pick').getAttribute("aria-pressed") === "true" &&
      !tournamentField(".tourney-captain").checked && tournamentField(".tourney-lobby").value === "",
      "the planner accepts repeat characters without a captain or a lobby name");
    const slot = (area, i) => tournamentField(`.tourney-${area}[data-index="${i}"]`);
    const slotName = (area, i) => slot(area, i).querySelector(".tourney-name");
    const editName = (area, i) => {
      slotName(area, i).click();
      return slot(area, i).querySelector("input.tourney-name-edit");
    };
    const inputName = (input, value) => {
      input.value = value;
      input.dispatchEvent(new Event("input", {bubbles:true}));
    };
    const pressNameKey = (input, key) => input.dispatchEvent(new KeyboardEvent("keydown", {key, bubbles:true, cancelable:true}));
    const inspectorShows = (label, display) => tournamentField(".tourney-label").value === label &&
      tournamentField(".tourney-batter-caption h3").textContent === display;
    const guidePanel = () => tournamentField("#planner-guide-panel");
    const guideText = selector => guidePanel().querySelector(selector).textContent.trim();
    const guideAction = selector => guidePanel().querySelector(selector).click();
    const openGuide = () => tournamentField(".planner-guide-start").click();
    const checkGuide = mode => {
      const rosterNames = () => [...tournament.querySelectorAll(".tourney-row .tourney-name")].map(name => name.textContent).join("|");
      const before = rosterNames();
      check(guidePanel().hidden, mode + " lets the player choose whether to start its walkthrough");
      openGuide();
      const first = guideText(".planner-guide-title");
      const progress = guideText(".planner-guide-progress");
      guideAction(".planner-guide-next");
      check(!guidePanel().hidden && guideText(".planner-guide-title") !== first && guideText(".planner-guide-progress") !== progress,
        mode + " advances the walkthrough title and progress");
      guideAction(".planner-guide-prev");
      check(guideText(".planner-guide-title") === first && guideText(".planner-guide-progress") === progress,
        mode + " can return to the previous step");
      guideAction(".planner-guide-close");
      check(guidePanel().hidden, mode + " permits early dismissal");
      openGuide();
      const steps = new Set();
      while (!guidePanel().hidden && steps.size < 20) {
        const title = guideText(".planner-guide-title");
        if (!title || steps.has(title)) break;
        steps.add(title);
        guideAction(".planner-guide-next");
      }
      check(guidePanel().hidden && steps.size >= 4 && rosterNames() === before,
        mode + " completes its walkthrough without editing the roster");
      return first;
    };
    const firstPlanStep = checkGuide("Game Plan");
    // A previously exported team can spell out a stock name as an explicit label.
    // An actual nickname, unlike that stock label, should survive a substitution.
    slot("row",3).querySelector(".tourney-pick").click();
    const originalSource = tournamentField(".tourney-source").value;
    choose(tournamentField(".tourney-source"), 17);
    inputName(tournamentField(".tourney-label"), "Birdo");
    choose(tournamentField(".tourney-source"), 15);
    check(slotName("row",3).textContent === "Toadette" && slotName("fielder",3).textContent === "Toadette" &&
      inspectorShows("", "Toadette"), "substituting Toadette for a roster labeled Birdo updates both default names");
    inputName(tournamentField(".tourney-label"), "Slugger");
    choose(tournamentField(".tourney-source"), originalSource);
    check(inspectorShows("Slugger", "Slugger"), "an intentional nickname survives changing character");
    inputName(tournamentField(".tourney-label"), "");
    openGuide();
    const fieldName = editName("fielder", 1);
    check(document.activeElement === fieldName && fieldName.maxLength === 64, "clicking the name of an unselected fielder focuses its name editor");
    inputName(fieldName, "Blu DK");
    fieldName.setRangeText("e", 3, 3, "end");
    fieldName.dispatchEvent(new Event("input", {bubbles:true}));
    check(document.activeElement === fieldName && fieldName.selectionStart === 4 && fieldName.selectionEnd === 4 &&
      slotName("row",1).textContent === "Blue DK" && inspectorShows("Blue DK","Blue DK") &&
      slotName("row",0).textContent === "Donkey Kong",
      "Game Plan mirrors a mid-string field edit in the lineup and inspector without moving the caret or renaming the other DK");
    pressNameKey(fieldName, "Enter");
    check(document.activeElement === slotName("fielder",1), "Enter finishes the edit and returns keyboard focus to the field name");
    check(!guidePanel().hidden && guideText(".planner-guide-title") === firstPlanStep,
      "the walkthrough stays open while the user renames an actual fielder");
    guideAction(".planner-guide-next");
    slot("row",2).querySelector(".tourney-pick").click();
    tournamentField(".tourney-switch-mode").click();
    await waitFor(() => ready("tournament") && tournamentField(".tourney-team-picker"), "Game plan hands both drafts to Tournament mode");
    checkGuide("Tournament");
    say("checked both opt-in walkthroughs, real roster editing, mode switching, and finishing or closing each guide");
    if (cachedFaces.length) {
      await waitFor(() => batterFaces().length === 9 && batterFaces().slice(0,3).every(face =>
        Number(face.dataset.source) === 2 && hasSourceImage(face)), "Tournament mode shows a DK head for each of the three DK batters");
    }
    check(slot("row",2).querySelector(".tourney-pick").getAttribute("aria-pressed") === "true" &&
      ["Donkey Kong","Blue DK","Donkey Kong"].every((name,i) => slotName("row",i).textContent === name),
      "the selected batter and independently named DKs survive the mode switch");
    const lineupName = editName("row",1);
    inputName(lineupName, "");
    check(slotName("fielder",1).textContent === "Donkey Kong" && inspectorShows("","Donkey Kong"),
      "clearing a nickname immediately restores the character name");
    inputName(lineupName, "Away DK");
    check(document.activeElement === lineupName && slotName("fielder",1).textContent === "Away DK" && inspectorShows("Away DK","Away DK"),
      "Tournament mirrors the batting order edit on the field and in the inspector while the editor retains focus");
    lineupName.blur();
    const canceledName = editName("fielder",1);
    inputName(canceledName, "Temporary");
    pressNameKey(canceledName, "Escape");
    check(ready("tournament") && slotName("row",1).textContent === "Away DK" && inspectorShows("Away DK","Away DK"),
      "Escape restores the prior field name and keeps the tournament open");
    drop(slot("row",1), slot("row",2));
    check(slotName("row",2).textContent === "Away DK" && slotName("fielder",2).textContent === "Away DK" &&
      slot("fielder",2).dataset.pos === "1", "the nickname follows the clone to its new batting spot");
    drop(slot("row",2), slot("row",1));
    drop(slot("fielder",1), slot("fielder",0));
    check(slot("fielder",1).dataset.pos === "0" && slotName("fielder",1).textContent === "Away DK" &&
      slotName("row",1).textContent === "Away DK", "a field swap moves the named clone and preserves its batting spot");
    drop(slot("fielder",1), slot("fielder",0));
    slot("row",1).querySelector(".tourney-pick").click();
    const texture = document.createElement("canvas");
    texture.width = texture.height = 128;
    const ctx = texture.getContext("2d");
    ctx.fillStyle = "#00e7e7";
    ctx.fillRect(0, 0, 128, 128);
    const upload = new DataTransfer();
    upload.items.add(new File([await new Promise(resolve => texture.toBlob(resolve))], "t08_128x128.png", {type:"image/png"}));
    const files = tournamentField(".tourney-pngs");
    files.files = upload.files;
    files.dispatchEvent(new Event("change", {bubbles:true}));
    await waitFor(() => !tournamentField("fieldset").disabled &&
      tournamentField(".tourney-texture-thumb img")?.naturalWidth === 128, "the painted PNG thumbnail");
    tournamentField(".tourney-texture-thumb").click();
    check(tournamentField(".tourney-texture-preview").open, "a painted PNG can be inspected at full size");
    tournamentField(".tourney-close-texture").click();
    if (cachedFaces.length && await invoke("prepare_custom_portraits", {sourcePath:null})) {
      const customSelector = '.roster-face[data-appearance="custom"] img.roster-portrait';
      const editedHead = () => tournamentField('.tourney-row[data-index="1"] ' + customSelector);
      const matchingHeads = () => {
        const img = editedHead();
        return img?.complete && img.naturalWidth > 0 && img.src !== "data:image/png;base64," + cachedFaces[2] &&
          hasSourceImage(batterFaces()[0]) &&
          ['.tourney-fielder[data-index="1"]', '.tourney-inspector'].every(selector =>
            tournamentField(selector + ' ' + customSelector)?.src === img.src);
      };
      if (await waitFor(matchingHeads, "Tournament to show the same painted DK on the field, lineup and inspector", 25000)) {
        const img = editedHead();
        const sample = document.createElement("canvas");
        sample.width = img.naturalWidth;
        sample.height = img.naturalHeight;
        const pixels = sample.getContext("2d");
        pixels.drawImage(img, 0, 0);
        const rgba = pixels.getImageData(0, 0, sample.width, sample.height).data;
        let cyan = 0;
        for (let p = 0; p < rgba.length; p += 4) {
          if (rgba[p + 3] > 160 && rgba[p + 1] > rgba[p] + 40 && rgba[p + 2] > rgba[p] + 40) cyan++;
        }
        check(cyan > sample.width * sample.height * 0.015, "the custom head contains the actual cyan DK paint");
        const tournamentPortrait = img.src;
        tournamentField(".tourney-switch-mode").click();
        check($("welcome").open, "entering Game Plan from Tournament shows the team setup chooser");
        $("welcome-plan").click();
        await waitFor(() => ready("plan") && matchingHeads() && editedHead().src === tournamentPortrait,
          "Game plan to use the same painted DK on the field and in the batting order");
        check(hasSourceImage(findDK().querySelector(".roster-face")), "the character pool keeps the original DK");
        tournamentField(".tourney-remove-png").click();
        await waitFor(() => [batterFaces()[1], fieldFaces()[1], ...faceSlots(".tourney-inspector")].every(hasSourceImage),
          "removing the paint restores stock DK everywhere");
        tournamentField(".tourney-switch-mode").click();
        await waitFor(() => ready("tournament"), "return to the Tournament team library after the texture edit");
        say("checked painted DK pixels and stock DK in both planners, then restored the original portrait");
      } else {
        const face = batterFaces()[1];
        say("DK portrait state " + face?.dataset.appearance + ", " + (face?.title || tournamentField('[role="status"]').textContent));
      }
    } else {
      tournamentField(".tourney-texture-clear").click();
      await waitFor(() => !tournamentField(".tourney-texture-thumb") && !tournamentField("fieldset").disabled,
        "clearing painted textures without opening a game image");
    }
    slot("row",2).querySelector(".tourney-pick").click();
    tournamentField('.tourney-tabs [data-side="Home"]').click();
    check(openSlots() === 9 && !(await invoke("list_tournament_teams")).some(entry => entry.kind !== "saved"),
      "the second team starts blank and the library contains only user saves");
    const firstTeam = {format:"mssb-tournament-team-v1", player:"Local Player", rows:Array.from({length:9},
      (_,i) => ({source:i === 0 ? 2 : null,pos:i,captain:false,star:false,...(i === 0 ? {label:"Our cleanup hitter"} : {})}))};
    await importSheet(firstTeam);
    check(openSlots() === 8 && tournamentField(".tourney-lobby").value === "Local Player" &&
      tournamentField(".tourney-label").value === firstTeam.rows[0].label, "importing an unfinished sheet keeps every open spot and the correct active team");
    const labelEdit = tournamentField(".tourney-label");
    inputName(labelEdit, "My batter");
    check(slotName("row",0).textContent === "My batter" && slotName("fielder",0).textContent === "My batter",
      "editing the Home inspector immediately updates both on-field and lineup names");
    await importSheet(firstTeam);
    tournamentField(".tourney-keep").click();
    check(tournamentField(".tourney-label").value === "My batter", "canceling an import retains the edited sheet");
    await importSheet(firstTeam);
    await confirmReplacement();
    check(tournamentField(".tourney-label").value === firstTeam.rows[0].label, "confirmed import restores the saved sheet");
    const library = await invoke("list_tournament_teams");
    check(library.length === 1 && (await invoke("load_tournament_team", {id:library[0].id})).rows[0].label === firstTeam.rows[0].label,
      "imported team is reusable from the receiver's library and importing it twice keeps one copy");
    const {loadDraft} = await import("./game-plan-draft.mjs");
    await sleep(300);
    const snapshot = await loadDraft();
    const {enroll} = await import("./league.mjs");
    function club(name) {
      const roster = enroll({format:"mssb-tournament-team-v1", player:name, rows:Array.from({length:9},
        (_,i) => ({source:2,pos:i,captain:i===0,star:false,label:name+" DK "+i}))},
        {displayName:name,abbreviation:name.toUpperCase(),uniformId:"first",primaryColor:"#003366",secondaryColor:"#e0faff"});
      roster.rows.forEach((r,i) => r.number = String(i).padStart(2,"0"));
      return roster;
    }
    const leagueFile = {format:"mssb-league-game-v1",away:club("Blue"),home:club("Red"),broadcastSha256:"a".repeat(64)};
    const {openSeasons} = await import("./league-store.mjs");
    const {createSeason,saveClub} = await import("./league-book.mjs");
    const seasons = await openSeasons();
    const season = saveClub(saveClub(createSeason("Summer Series"),leagueFile.away),leagueFile.home);
    await seasons.put(season,0);
    seasons.close();
    const manager = () => document.querySelector(".league-manager[open]");
    const leagueButton = name => [...manager().querySelectorAll("button")].find(b=>b.textContent===name);
    tournamentField(".league-open").click();
    await waitFor(()=>manager()?.querySelectorAll(".lm-club").length === 2,"saved clubs reopen");
    leagueButton("Trade").click();
    leagueButton("Confirm trade").click();
    await waitFor(()=>manager().querySelector("td:nth-child(3)").textContent.includes("Red DK"),"player trade");
    leagueButton("Schedule").click();
    leagueButton("Schedule game").click();
    await waitFor(()=>manager().querySelector(".lm-game"),"schedule two clubs");
    await shot("league_schedule");
    leagueButton("Back to editor").click();
    await waitFor(()=>!manager(),"league manager closes");
    const reopened = await openSeasons();
    const savedSeason = await reopened.get(season.id);
    reopened.close();
    check(savedSeason.book.games.length===1 && savedSeason.book.teams[0].rows[0].playerId===leagueFile.home.rows[0].playerId,
      "season persists trades and schedule without changing player IDs");
    const readLeague = file => importSheet(file, "Players.league.json", ".tourney-play-league input");
    await readLeague({...leagueFile,broadcastSha256:""});
    check(tournamentField('[role="status"]').textContent.includes("Players.league.json"), "invalid game file rejected");
    const preview = readLeague(leagueFile);
    await waitFor(() => tournamentField(".league-preview")?.open, "player file lineup preview");
    const lineups = tournamentField(".league-preview");
    check(!lineups.querySelector(".native-option"), "standard player files keep the Fast Reset workflow");
    check(lineups.querySelectorAll("li").length === 18 && lineups.textContent.includes("#07Blue DK 7")
      && lineups.textContent.includes("#07Red DK 7"), "two distinct lineups in the league preview");
    lineups.querySelector("button").click();
    await preview;
    check(!tournamentField(".league-preview") && tournamentField(".tourney-lobby").value === "Local Player"
      && JSON.stringify(await loadDraft()) === JSON.stringify(snapshot), "cancel player build preserves both drafts");
    const nativeFile = {...leagueFile,format:"mssb-native-game-v1",nativeSha256:"b".repeat(64)};
    const nativePreview = readLeague(nativeFile);
    await waitFor(() => tournamentField(".league-preview")?.open, "native draft verification");
    check(tournamentField(".native-option").textContent.includes("Native draft included")
      && !tournamentField(".native-draft"), "player build must follow the organizer's native choice");
    tournamentField(".league-preview button").click();
    await nativePreview;
    say("checked player file rejection, both 18-player previews and draft preservation");
    const bothSheets = {format:"mssb-tournament-matchup-v1", away:snapshot.teams.Away, home:firstTeam};
    await importSheet(bothSheets, "Opponent.matchup.json");
    check(!tournamentField(".tourney-confirm") && tournamentField(".tourney-lobby").value === "Local Player",
      "the team-only import refuses a two-team matchup without prompting to replace either side");
    const importMatchup = (data, filename) => importSheet(data, filename, ".tourney-matchup-import input");
    await importMatchup({...bothSheets, home:{...firstTeam, rows:[]}}, "Broken.matchup.json");
    check(!tournamentField(".tourney-confirm") && tournamentField(".tourney-lobby").value === "Local Player",
      "a bad second sheet cannot replace either team");
    tournamentField(".tourney-new-matchup").click();
    await confirmReplacement();
    check(openSlots() === 9, "new matchup starts Away blank");
    switchSide("Home");
    check(openSlots() === 9, "new matchup also clears Home");
    tournamentField(".tourney-build").click();
    check(document.activeElement === tournamentField(".tourney-source") && openSlots() === 9 &&
      tournamentField('[role="status"]').textContent.includes("0 of 9"), "Build highlights the first unassigned slot before opening a disc picker");
    await importMatchup({...bothSheets,away:leagueFile.away,home:leagueFile.home},"League.matchup.json");
    tournamentField(".tourney-build").click();
    await waitFor(() => tournamentField(".league-preview")?.open, "organizer native draft option");
    const nativeBox = tournamentField(".native-draft");
    check(!nativeBox.checked && !nativeBox.disabled, "native package is opt-in");
    nativeBox.click();
    check(tournamentField(".league-actions button:last-child").textContent.includes("with native package"),
      "organizer can include native models");
    tournamentField(".league-preview button").click();
    await waitFor(() => !tournamentField("fieldset").disabled, "organizer canceled before disc picker");
    tournamentField(".tourney-new-matchup").click();
    await confirmReplacement();
    const incomplete = structuredClone(leagueFile.home);
    delete incomplete.rows[8].number;
    await importMatchup({...bothSheets,away:leagueFile.away,home:incomplete},"Incomplete.matchup.json");
    tournamentField(".tourney-build").click();
    await waitFor(() => tournamentField(".league-preview")?.open, "native draft preflight");
    check(tournamentField(".native-draft").disabled && tournamentField(".native-option").textContent.includes("Home batter 9")
      && !tournamentField(".league-actions button:last-child").disabled, "missing number blocks only the native option");
    tournamentField(".league-preview button").click();
    await waitFor(() => !tournamentField("fieldset").disabled, "return to draft after preflight");
    tournamentField(".tourney-new-matchup").click();
    await confirmReplacement();
    await importMatchup(bothSheets, "Practice.matchup.json");
    check(slotName("row",1).textContent === "Away DK", "matchup import restores Away's named clone");
    switchSide("Home");
    check(openSlots() === 8 && tournamentField(".tourney-label").value === firstTeam.rows[0].label, "matchup import restores Home's unfinished sheet");
    say("verified blank-first drafting, no bundled teams, partial team and two-sided matchup imports, and protected replacement");
    tournamentField('.tourney-tabs [data-side="Away"]').click();
    check(tournamentField(".tourney-lobby").value === "" && tournamentField(".tourney-source").value === "2" &&
      slotName("row",1).textContent === "Away DK",
      "replacing Home leaves the planned Away team intact");
    tournamentField(".tourney-switch-mode").click();
    check($("welcome").open, "entering Game Plan from Tournament shows the team setup chooser");
    $("welcome-plan").click();
    await waitFor(() => ready("plan"), "Tournament returns to the shared Game plan");
    tournamentField('.tourney-tabs [data-side="Home"]').click();
    check(tournamentField(".tourney-lobby").value === "Local Player" && tournamentField(".tourney-label").value === (firstTeam.rows[0].label ?? ""),
      "the chosen tournament team is already visible in Game plan");
    tournamentField(".tourney-close").click();
    await waitFor(() => !tournament.open && !plan.open && !document.body.classList.contains("planning")
      && document.activeElement === directPlan, "the close handler queues the draft save and returns focus to Game plan");
    const savedPlan = await loadDraft();
    check(savedPlan?.teams.Away.rows[1].label === "Away DK" && !savedPlan.teams.Away.rows[0].label,
      "the saved draft retains the nickname on the correct duplicate");
    directTournament.click();
    await waitFor(() => ready("tournament"), "Tournament mode opens independently from the top navigation");
    check(tournamentField(".tourney-lobby").value === "Local Player", "direct Tournament entry retains the active side");
    tournamentField(".tourney-close").click();
    await waitFor(() => !tournament.open && document.activeElement === directTournament, "closing Tournament returns to its own navigation button");
    directPlan.click();
    check($("welcome").open, "returning to Game Plan through Studio presents the team setup choices again");
    $("welcome-plan").click();
    await waitFor(() => ready("plan"), "Game plan reopens from the main navigation without an ISO");
    const { showTeamImage } = await import("./rio-teams.mjs");
    finishedRoster.click();
    await waitFor(() => plan.open, "the optional finished-game roster editor opens from Game plan");
    check(plan.querySelector(".team-actions").hidden, "finished-image export waits for its chosen ISO");
    plan.querySelector(".team-close").click();
    await waitFor(() => !plan.open && ready("plan") && document.activeElement === finishedRoster,
      "closing the finished-game editor returns to the shared draft");
    tournamentField('.tourney-tabs [data-side="Away"]').click();
    const restoredName = editName("row",1);
    inputName(restoredName, "");
    restoredName.blur();
    check(slotName("row",1).textContent === "Donkey Kong" && slotName("fielder",1).textContent === "Donkey Kong",
      "a cleared saved nickname returns to the original character in Game Plan");
    say("checked live name edits in both planners, independent DK clones, batting and field moves, and the saved draft");
    for (let i = 0; i < 3; i++) {
      slot("row",i).querySelector(".tourney-pick").click();
      choose(tournamentField(".tourney-source"), 2);
    }
    const threeDKs = () => [...tournament.querySelectorAll(".tourney-row .tourney-name")]
      .filter(row => row.textContent === "Donkey Kong").length === 3;
    check(threeDKs(), "three independent DK batters can be entered without picking donor slots");
    const editBatterStats = () => tournamentField(".tourney-edit-stats").click();
    const statInput = key => tournamentField('.tourney-stat-fields [name="' + key + '"]');
    const applyBatterStats = () => tournamentField(".tourney-stat-apply").click();
    editBatterStats();
    const batterStatDialog = tournamentField(".tourney-stat-dialog");
    const acknowledge = () => batterStatDialog.querySelector(".stat-acknowledge");
    const enableStats = () => batterStatDialog.querySelector(".stat-enable");
    check(statInput("magical_catch").disabled && statInput("speed").readOnly && !acknowledge().checked && enableStats().disabled &&
      tournamentField(".tourney-stat-apply").disabled && tournamentField(".tourney-stat-reset").disabled,
      "a fresh session can inspect stats but cannot edit or reset them");
    acknowledge().click();
    check(!enableStats().disabled && statInput("speed").readOnly,
      "checking the acknowledgement alone does not enable stat editing");
    tournamentField(".tourney-stat-cancel").click();
    editBatterStats();
    check(!acknowledge().checked && enableStats().disabled && statInput("speed").readOnly,
      "leaving before enabling discards the pending acknowledgement");
    acknowledge().click();
    enableStats().click();
    check(!statInput("speed").readOnly && !tournamentField(".tourney-stat-apply").disabled,
      "explicitly enabling stat editing unlocks the selected player's fields");
    const speed = statInput("speed"), runBar = statInput("running_bar");
    check(speed.value === "" && speed.min === "0" && runBar.min === "1" && runBar.max === "10",
      "tournament stats share Studio’s per-field ranges before loading a disc");
    check(!statInput("magical_catch").disabled && statInput("magical_catch").value === "", "Magical Catch starts inherited");
    statInput("magical_catch").value = "1";
    speed.value = "0";
    runBar.value = "0";
    applyBatterStats();
    check(tournamentField(".tourney-stat-dialog").open && !runBar.validity.valid, "a zero display bar cannot be saved");
    runBar.value = "10";
    applyBatterStats();
    check(tournamentField(".tourney-stats summary").textContent === "3 stat overrides", "the three overrides apply to this DK");
    choose(tournamentField(".tourney-pos"), 7);
    check(tournamentField('.tourney-row[data-index="2"] b').textContent === "CF" &&
      tournamentField('.tourney-row[data-index="7"] b').textContent === "1B",
      "tournament defense swaps both fielders");
    tournamentField('.tourney-tabs [data-side="Home"]').click();
    check(!threeDKs(), "Home has its own portable lineup");
    tournamentField('.tourney-tabs [data-side="Away"]').click();
    check(threeDKs(), "Away keeps all three DKs after switching back");
    slot("row",1).querySelector(".tourney-pick").click();
    editBatterStats();
    check(statInput("speed").value === "" && statInput("magical_catch").value === "", "the second DK still inherits speed and Magical Catch");
    tournamentField(".tourney-stat-cancel").click();
    slot("row",2).querySelector(".tourney-pick").click();
    editBatterStats();
    check(statInput("magical_catch").value === "1" && statInput("speed").value === "0" && statInput("running_bar").value === "10",
      "the edited DK retains zero and the upper bound across team changes");
    statInput("running_bar").value = "";
    applyBatterStats();
    editBatterStats();
    tournamentField(".tourney-stat-reset").click();
    tournamentField(".tourney-stat-cancel").click();
    editBatterStats();
    check(statInput("speed").value === "0" && statInput("running_bar").value === "",
      "clearing one field keeps the other after a canceled reset");
    tournamentField(".tourney-stat-reset").click();
    applyBatterStats();
    check(!tournamentField(".tourney-stats summary"), "resetting all stats restores the original batter");
    const leagueField = name => tournamentField(`.league-settings input[name="${name}"]`);
    const leagueApply = () => tournamentField(".league-apply").click();
    check(leagueField("Team name").value === "", "the public name does not default to the Rio lobby name");
    leagueField("Team name").value = "North";
    leagueField("Abbreviation").value = "NOR";
    leagueApply();
    check(tournamentField(".kit-shared") && tournamentField(".kit-home") && tournamentField(".kit-away"),
      "league players can manage shared, home and away kits");
    const originalId = leagueField("Player ID").value;
    leagueField("Jersey number").value = "07";
    leagueApply();
    choose(tournamentField(".tourney-bat"), 1);
    check(leagueField("Player ID").value === originalId && leagueField("Jersey number").value === "07",
      "league IDs and uniform numbers follow the selected player through batting edits");
    slot("row",2).querySelector(".tourney-pick").click();
    check(leagueField("Player ID").value !== originalId, "separate DK clones have different league IDs");
    const jersey = () => tournamentField(".fitted-jerseys");
    check(jersey() && !jersey().checked && !jersey().disabled, "DK jerseys require an explicit choice");
    jersey().click();
    check(jersey().checked && !tournamentField(".kit-shared") && tournamentField(".tourney-edit-stats"),
      "fitted DKs retain their stat controls and exclude painted kits");
    slot("row",1).querySelector(".tourney-pick").click();
    check(jersey().checked && leagueField("Jersey number").value === "07",
      "the jersey setting follows the team and the number follows the player");
    jersey().click();
    check(!jersey().checked && tournamentField(".kit-shared"), "disabling jerseys restores the texture picker");
    say("checked fitted DK jerseys, league enrollment, player numbers and persistent IDs");
    finishedRoster.click();
    await waitFor(() => plan.open, "the finished-game roster reopens for ISO-specific controls");
    // Exercise the same DOM controls that the native WebView uses for edits and drops.
    const cloneSources = Array(54).fill(null);
    cloneSources[29] = cloneSources[30] = 2;
    showTeamImage({ name: "Team test.iso", sha256: "a".repeat(64), hands: Array(54).fill([0, 1]), cloneSources });
    const control = selector => plan.querySelector(selector);
    const batter = i => control(`.plan-batter[data-index="${i}"]`);
    const fielder = pos => control(`.plan-fielder[data-pos="${pos}"]`);
    const teamTab = side => control(`.plan-tabs [data-side="${side}"]`);
    const inputText = (selector, text) => {
      const input = control(selector);
      input.value = text;
      input.dispatchEvent(new Event("input", {bubbles:true}));
    };
    check(plan.querySelectorAll(".plan-batter").length === 9 &&
      plan.querySelectorAll(".plan-fielder").length === 9, "nine batters and nine starting positions are visible together");
    inputText(".lobby-name", "First player");
    inputText(".roster-label", "Old clone label");
    inputText(".pool-search", "DK");
    const cloneTile = id => control(`.pool-options [data-character="${id}"]`);
    check(cloneTile(29) && cloneTile(30), "both DK copies can be found by source name");
    drop(cloneTile(29), batter(0));
    drop(cloneTile(30), batter(1));
    batter(0).click();
    check(control(".roster-label").value === "" && control(".character-slot").value === "29",
      "changing a character clears the old label and keeps the new slot");
    inputText(".roster-label", "Blue DK");
    drop(batter(0), batter(4));
    check(control(".batting-slot").value === "4" && control(".fielding-slot").value === "0" &&
      control(".character-slot").value === "29" && control(".roster-label").value === "Blue DK",
      "dragging a batter keeps their identity, label and field position");
    drop(fielder(0), fielder(5));
    check(batter(4).querySelector(".bat-name").textContent === "Blue DK" &&
      fielder(5).querySelector(".bat-name").textContent === "Blue DK" && fielder(0).dataset.index === "5",
      "swapping starting fielders keeps batting order and exchanges both defensive assignments");
    teamTab("Home").click();
    check(plan.querySelectorAll(".plan-batter").length === 9 && control(".character-slot").value === "9",
      "Home has a separate nine-player lineup");
    inputText(".lobby-name", "Second player");
    choose(control(".batting-slot"), 8);
    choose(control(".fielding-slot"), 3);
    teamTab("Away").click();
    check(control(".lobby-name").value === "First player" &&
      control(".character-slot").value === "29" && control(".fielding-slot").value === "5",
      "Home edits leave the Away lineup intact");
    plan.querySelector(".team-close").click();
    tournamentField(".tourney-switch-mode").click();
    await waitFor(() => ready("tournament"), "the shared lineup remains available alongside the finished-game editor");
    tournamentField('.tourney-tabs [data-side="Home"]').click();
    check(tournamentField(".tourney-lobby").value === "Local Player", "finished-game slot edits preserve the portable sources");
    tournamentField(".tourney-switch-mode").click();
    check($("welcome").open, "entering Game Plan from Tournament shows the team setup chooser");
    $("welcome-plan").click();
    await waitFor(() => ready("plan"), "Game plan keeps its optional finished-game action");
    finishedRoster.click();
    await waitFor(() => plan.open, "the finished-game roster reopens with its own ISO-specific edits");
    teamTab("Home").click();
    check(control(".lobby-name").value === "Second player" && control(".batting-slot").value === "8" &&
      control(".fielding-slot").value === "3" && control(".character-slot").value === "9",
      "both views retain Home edits when the plan is reopened");
    const nextSources = [...cloneSources];
    nextSources[29] = 0;
    const revised = {name:"Updated.iso", sha256:"b".repeat(64), hands:Array(54).fill([0,1]), cloneSources:nextSources};
    showTeamImage(revised);
    check(control('.changed-slots li[data-side="Away"][data-index="4"]'), "a changed occupied clone is identified");
    control(".keep-iso").click();
    teamTab("Away").click();
    check(control(".roster-label").value === "Blue DK", "cancel keeps the previous clone label");
    showTeamImage(revised);
    control(".carry-teams").click();
    check(control(".character-slot").value === "29" && control(".fielding-slot").value === "5" &&
      control(".batting-slot").value === "4" && !control(".roster-label").value,
      "carrying both drafts preserves assignments and clears the changed player's label");
    const {makeHUD} = await import("./rio-roster.mjs");
    const starters = (player, firstSlot) => ({player, rows:Array.from({length:9}, (_, i) => ({
      id:firstSlot + i, pos:(i+2)%9, captain:i === 0, star:i === 3, label:i === 2 ? "Éclair ⚾" : ""
    }))});
    const hud = makeHUD({Away:starters("Away", 0), Home:starters("Home", 9)}, revised);
    const encoded = await invoke("encode_rio_matchup", {doc:hud});
    const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(encoded));
    const id = Array.from(new Uint8Array(digest).slice(0, 8), b => b.toString(16).padStart(2, "0")).join("");
    const matchupFile = new DataTransfer();
    matchupFile.items.add(new File([JSON.stringify(hud)], "older-matchup.json", {type:"application/json"}));
    const matchupInput = control(".team-actions input");
    matchupInput.files = matchupFile.files;
    matchupInput.dispatchEvent(new Event("change", {bubbles:true}));
    await waitFor(() => control("[role=status]").textContent.endsWith("Matchup " + id),
      "an older matchup imports with the ID of the Tournament build's exact HUD bytes");
    plan.querySelector(".pool-studio").click();
    await waitFor(() => !plan.open && !tournament.open && document.querySelector("[data-open-studio]").getAttribute("aria-current") === "page",
      "Back to Studio leaves the finished-game roster and Game Plan together");

    $("help").click();
    check(!$("help-box").hidden && $("help-lines").textContent.startsWith("Clone Maker " + $("version").textContent) && $("help-lines").textContent.includes("Clones: none"),
      "Version and help shows the lines for a report: " + $("help-lines").textContent);
    await shot("help");
    $("help-close").click();
    check($("help-box").hidden, "help closes");

    // The roster becomes chips above the stage at the minimum supported width.
    await resizeTo(640, 560);
    check(chips() && fits(), "640 px window uses chips without horizontal overflow");
    await resizeTo(900, 700);
    check(fits(), "900 px window has no horizontal overflow");
    await resizeTo(1320, 780);

    // a game that can't be used
    await app.startLoad(inDir("game.rvz"));
    check($("status").textContent.startsWith("File not found") && $("pill").textContent === "Game not usable", "missing game: " + $("status").textContent);
    check($("btn-go").disabled, "no game, no create");
    check($("start").getClientRects().length > 0 && $("btn-iso").textContent === "Choose another file", "the first screen says what was wrong and offers another file");
    await shot("bad_game");

    if (options.game) await walkThrough();
    else say("no --game: the features that need the game were not tested");

    // a long done message (several characters' pick hints, long paths) fits the window at any size (#20)
    await longDialog("dialog_narrow", 640, 560);
    await longDialog("dialog_long", 1320, 780);
    await longDialog("dialog_scroll", 640, 560, 4);

    // a 1366 x 768 screen at 125 %
    await resizeTo(1093, 614);
    check(fits(), "1093 px wide has no horizontal overflow");
    await shot("small_top");

    // resizing: time from each new size to the next painted frame
    const longTasks = [];
    const observer = PerformanceObserver.supportedEntryTypes?.includes("longtask")
      ? new PerformanceObserver((l) => longTasks.push(...l.getEntries())) : null;
    observer?.observe({ entryTypes: ["longtask"] });
    const medians = [await bench("narrow", 640, 560)];
    if (screen.availWidth >= 1600 && screen.availHeight >= 900) medians.push(await bench("wide", 1200, 700));
    observer?.disconnect();
    if (observer) say(`resize: ${longTasks.length} long tasks (> 50 ms) on the page during the drags`);
    check(medians.every((m) => m < 100), "resizing stays under 100 ms per step");
    await resizeTo(1320, 780);
  } catch (e) {
    check(false, "exception: " + (e.stack || e.error || e));
  }
  say(ok ? "OK" : "FAILED");
  await invoke("selftest_report", { ok, lines });

  async function walkThrough() {
    await app.startLoad(options.game);
    await waitFor(() => $("pill").textContent === "Game ready", "the game check");
    check($("status").textContent === "Mario Superstar Baseball (USA) — OK", "status line: " + $("status").textContent);
    await waitFor(() => rows().length === 1, "one clone to start");
    check(rows()[0].querySelectorAll("select")[1].value === "blue", "the first clone is blue");
    for (let i = 0; i < 3; i++) $("btn-add").click();
    await waitFor(() => rows().length === 4, "four clone rows");
    const firstSlot = rows()[0].querySelector("select");
    check(firstSlot.selectedOptions[0].textContent === "★ Blue Toad" &&
      firstSlot.title === "Blue Toad — recommended (an extra Toad colour)",
      "Blue Toad is visibly recommended and keeps its full explanation");
    check(rows()[0].querySelector(".pick-slot b").textContent === "Blue Toad" && document.querySelector(".pick-char b").textContent === "Mario"
      && $("clone-name").textContent === "Blue Mario" && $("clone-subtitle").textContent === "Replaces Blue Toad in the new game",
      "the panel and the stage say who is copied and whose place the clone takes");
    await waitFor(() => document.querySelector("#roster .entry .face img")?.naturalWidth > 0, "the faces from the game");
    // whose place: a window with every face, the good choices first
    rows()[0].querySelector(".pick-slot").click();
    const tile = (id) => $("picker-list").querySelector(`[data-character="${id}"]`);
    check(!$("picker-box").hidden && tile(firstSlot.value).getAttribute("aria-current") === "true" && document.activeElement === tile(firstSlot.value),
      "the place window opens on the present choice");
    check($("picker-list").querySelectorAll(".facetile").length === firstSlot.options.length && tile(rows()[1].querySelector("select").value).disabled,
      "every place is offered, and one that another clone takes is not");
    await shot("place");
    $("picker-find").value = "pianta";
    $("picker-find").dispatchEvent(new Event("input"));
    check([...$("picker-list").querySelectorAll(".facetile")].filter((t) => !t.hidden).every((t) => t.textContent.includes("Pianta")), "the search narrows the faces");
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    check($("picker-box").hidden && firstSlot.selectedOptions[0].textContent === "★ Blue Toad", "Escape keeps the place");
    check($("out-path").value.endsWith(" - Clones.iso"), "default output: " + $("out-path").value);
    await waitFor(() => !$("img-after").hidden && caption().startsWith("All 9 textures of Mario"), "the first preview");
    check(document.querySelectorAll("#regions-box input").length === 2, "Mario's two colour regions");
    // The roster, stage and single visible editor follow keyboard selection together.
    const entries = () => [...document.querySelectorAll("#roster .entry")];
    check(entries().length === 4 && entries().filter((e) => e.tabIndex === 0).length === 1,
      "the roster has one tab stop for clone selection");
    entries()[0].focus();
    entries()[0].dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    check(entries()[1].getAttribute("aria-pressed") === "true" && document.activeElement === entries()[1]
      && !rows()[1].hidden && rows()[0].hidden && $("clone-name").textContent === "Green Mario",
      "Down selects the next clone, its stage and its editor");
    entries()[1].dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true }));
    check(!rows()[0].hidden && rows()[1].hidden, "Up selects the previous clone");
    $("btn-enlarge").click();
    check(document.querySelector(".stage").dataset.mode === "tex" && getComputedStyle($("btn-enlarge")).display === "none",
      "Enlarge switches the stage to Textures, where it hides");
    document.querySelector('.modes [data-mode="model"]').click();
    $("btn-log").click();
    check(!$("log-drawer").hidden && $("btn-log").ariaExpanded === "true", "Log opens its drawer");
    $("btn-log").click();
    await waitFor(() => caption().startsWith("All 9 textures of Mario"), "the selected preview again");
    await stage3d();
    await shot("idle");
    await resizeTo(640, 560);
    app.state.groups[0].rows[0].entry.click();
    const placeName = rows()[0].querySelector(".pick-slot b");
    check(chips() && fits() && placeName.scrollWidth <= placeName.clientWidth, "clones become a row of faces at 640 px, and the place's name fits");
    await shot("slots_narrow");
    await resizeTo(1320, 780);
    await shot("hover");

    // Advanced
    $("btn-adv").click();
    check(!$("adv").hidden && $("btn-adv").ariaExpanded === "true" && $("tab-base").classList.contains("on"), "Options opens its tab");
    check($("chk-stats").nextElementSibling.textContent === "Clones play with Mario's stats", "Options names the character");
    $("chk-ui").click();
    check($("chk-colour").disabled, "the name box color needs the character's name");
    $("chk-ui").click();
    check(!$("chk-colour").disabled, "the colour word comes back");
    $("keeplum").value = "0.8";
    $("keeplum").dispatchEvent(new Event("input"));
    check($("keeplum-value").textContent === "0.80", "keep shading shows its value");
    await shot("advanced");
    $("keeplum").value = "0.5";
    $("keeplum").dispatchEvent(new Event("input"));
    $("btn-adv").click();
    check($("adv").hidden && $("tab-clone").classList.contains("on"), "Options goes back to the clone");

    // colour regions: at least one stays ticked
    const regionBoxes = () => [...document.querySelectorAll("#regions-box input")];
    regionBoxes()[1].click();
    await waitFor(() => caption().endsWith("(changes: red (cap, shirt) + blue)"), "the preview with both regions");
    regionBoxes()[0].click();
    regionBoxes()[1].click();
    check(regionBoxes()[1].checked && !regionBoxes()[0].checked, "the last ticked region can't be unticked");
    await waitFor(() => caption().endsWith("(changes: blue)"), "the preview with one region");
    regionBoxes()[0].click();
    regionBoxes()[1].click();

    // animations from another character: only skeletons that fit are offered
    const animSelect = (i = 0) => app.state.groups[0].rows[i].animSelect; // the selected clone's sits on the character tab
    const animIds = [...animSelect().options].map((o) => Number(o.value));
    check(animSelect().options[0].textContent === "Mario (own)" && animSelect().value === "0", "a row starts with Mario's own animations");
    check(animIds.includes(1) && animIds.includes(13) && !animIds.includes(2) && !animIds.includes(29),
      "Luigi's and the Toads' animations are offered (once), DK's (bones Mario lacks) are not: " + animIds.join());
    choose(animSelect(1), 1);
    await waitFor(() => caption().endsWith("; animations from Luigi"), "the caption names the animations");
    check(rows()[1].querySelector("input").checked && animSelect(1).title.includes("Some bones differ"), "the row previews and explains: " + animSelect(1).title);
    await shot("animations");
    choose(animSelect(1), 0);
    await waitFor(() => caption().endsWith(")") && rows()[1].querySelector("input").checked, "own animations again");
    choose(animSelect(0), 1);

    // another source keeps the rows (a choice equal to the new source becomes its own), then back
    choose($("source"), 1);
    await waitFor(() => caption().includes("of Luigi") && $("preview-chip").textContent === "Luigi", "Luigi's preview");
    check(rows().length === 4 && $("chk-stats").nextElementSibling.textContent === "Clones play with Luigi's stats", "Luigi keeps the rows");
    check(animSelect().value === "1" && animSelect().options[0].textContent === "Luigi (own)" && app.state.groups[0].rows[0].anims === null,
      "Luigi's own animations");
    choose($("source"), 0);
    await waitFor(() => caption().includes("of Mario"), "Mario's preview again");
    choose(animSelect(), 1);

    // colours and preview pick
    app.state.groups[0].rows[1].entry.click();
    rows()[1].querySelector('.sw[data-colour="pink"]').click();
    await waitFor(() => caption().includes("in Pink"), "the preview follows the recoloured row");
    check(rows()[1].querySelector("input").checked, "recolouring a row previews it");
    check(rows()[1].querySelector(".swatch").style.background !== "", "the swatch shows the colour");

    // adding and removing clones
    for (let i = 0; i < 4; i++) $("btn-add").click();
    await waitFor(() => rows().length === 8, "eight rows");
    check($("btn-add").textContent === "Add a Mario clone", "add button label");
    check(new Set(rows().map((r) => r.querySelector("select").value)).size === 8, "new rows take free slots");
    await shot("many_rows");
    for (const r of rows().slice(4)) r.querySelector("button.remove").click();
    const removedAnimation = app.state.groups[0].rows[1].animField;
    rows()[1].querySelector("button.remove").click();
    check(!removedAnimation.isConnected && rows()[0].contains($("stats-box")) && rows()[0].contains($("shading-box")),
      "removing the selected clone hands the shared controls to the new selection");
    check(rows().length === 3 && rows()[0].querySelector("input").checked, "removing the previewed row previews the first");
    $("btn-add").click();
    await waitFor(() => rows().length === 4, "back to four rows");

    // painted textures: export, a broken folder, then a painted picture on the first clone
    const textures = () => rows()[0].querySelector(".textures");
    check(textures().querySelector(".pick").textContent === "Choose the folder…" && textures().querySelector(".clear").hidden,
      "a new row has no textures");
    const exporting = app.exportTextures(app.state.groups[0], options.dir);
    await waitFor(() => dialogOpen("Saved 9 pictures of Mario to"), "the export dialog");
    await shot("textures_exported");
    dialogButton("Close").click();
    const exported = await exporting;
    check(exported?.count === 9 && exported.folder === inDir("Mario textures"), "export result: " + JSON.stringify(exported));
    check(logHas(`exported 9 textures of Mario to ${inDir("Mario textures")}`), "the export log line");
    const exportingBroken = app.exportTextures(app.state.groups[0], inDir("broken"));
    await waitFor(() => dialogOpen(inDir("broken")), "the second export dialog");
    dialogButton("Close").click();
    await exportingBroken;
    await invoke("selftest_edit_png", { path: [inDir("broken"), "Mario textures", "t04_64x64.png"].join(sep), how: "junk" });
    app.setRowTextures(app.state.groups[0].rows[0], [inDir("broken"), "Mario textures"].join(sep));
    $("out-path").value = inDir("Broken.iso");
    $("btn-go").click();
    await waitFor(() => dialogOpen("t04_64x64.png is not a PNG picture"), "the broken-texture error");
    check($("preview-caption").textContent.includes("t04_64x64.png") && !$("preview-caption").classList.contains("offscreen"),
      "the reason why a painted clone can't be shown stands under the stage: " + caption());
    check($("dialog-text").textContent.startsWith("Your textures in \"Mario textures\": "), "error names the folder: " + $("dialog-text").textContent);
    await shot("textures_error");
    dialogButton("Close").click();
    await invoke("selftest_edit_png", { path: [exported.folder, "t01_256x256.png"].join(sep), how: "paint" });
    app.setRowTextures(app.state.groups[0].rows[0], exported.folder);
    check(textures().classList.contains("set") && textures().querySelector(".pick").textContent === "Mario textures"
      && !textures().querySelector(".clear").hidden, "the row shows the folder");
    check(!rows()[0].querySelector(".look-paint").hidden && $("clone-name").textContent === "Painted Mario", "a painted clone shows its steps and is called Painted");
    await shot("textures_row");
    app.state.groups[0].rows[0].lookColour.click();
    check(app.makeJob().clones[0].textures === undefined && !rows()[0].querySelector(".look-colour").hidden, "New color takes the folder off the clone");
    app.state.groups[0].rows[0].lookPaint.click();
    check(app.makeJob().clones[0].textures === exported.folder, "My own textures puts it back");
    textures().querySelector(".clear").click();
    check(!textures().classList.contains("set") && textures().querySelector(".pick").textContent === "Choose the folder…", "clear");
    app.setRowTextures(app.state.groups[0].rows[0], exported.folder);

    // A painted clone and a recoloured clone can carry different stats in one build.
    const editStats = async (row, button) => {
      app.state.groups[0].rows[row].entry.click();
      $(button).click();
      await waitFor(() => !$("clone-stats").hidden && !$("stats-save").disabled, "the stats editor");
      return $("stats-fields").querySelector('[name="speed"]');
    };
    const firstSpeed = await editStats(0, "btn-stats");
    check(firstSpeed.value === "" && firstSpeed.placeholder !== "", "unedited stats show inherited values");
    firstSpeed.value = String(Number(firstSpeed.max) + 1);
    $("stats-save").click();
    check(!$("clone-stats").hidden && !firstSpeed.validity.valid, "invalid speed keeps the editor open");
    $("stats-fields").querySelector('[name="magical_catch"]').value = "0";
    firstSpeed.value = "87";
    $("stats-save").click();
    $("chk-stats").click();
    const secondSpeed = await editStats(1, "nav-stats");
    const secondRow = app.state.groups[0].rows[1];
    const donorStats = await invoke("character_stats", { character: secondRow.slot });
    check(secondSpeed.value === "" && secondSpeed.placeholder === String(donorStats.fields.find((f) => f.key === "speed").value),
      "another clone inherits its donor's stats when source stats are off");
    $("stats-fields").querySelector('[name="magical_catch"]').value = "1";
    secondSpeed.value = "61";
    $("stats-save").click();
    $("chk-stats").click();
    check(app.makeJob().clones[0].stats.magical_catch === 0 && app.makeJob().clones[1].stats.magical_catch === 1 &&
      app.makeJob().clones[0].stats.speed === 87 && app.makeJob().clones[0].textures === exported.folder &&
      app.makeJob().clones[1].stats.speed === 61, "distinct overrides travel with both clones, including painted textures");
    await editStats(1, "btn-stats");
    $("stats-reset").click();
    $("stats-cancel").click();
    check(app.makeJob().clones[1].stats.speed === 61, "Cancel preserves saved edits after Reset");
    await editStats(1, "btn-stats");
    $("stats-reset").click();
    $("stats-save").click();
    check(!app.makeJob().clones[1].stats && app.makeJob().clones[0].stats.speed === 87,
      "reset restores inheritance for only the selected clone");
    app.state.groups[0].rows[0].entry.click();

    // Export 3D Model: the button opens the choice (the shown character, all animations); Cancel
    // closes it. Then an export to a known path (no save dialog) that must parse as glTF.
    $("btn-blender").click();
    await waitFor(() => !$("blender").hidden, "the Blender export window");
    check($("blender-source").value === "0" && $("blender-all").checked && !$("blender-go").disabled,
      "Export 3D Model starts with Mario and all animations");
    await shot("blender");
    await resizeTo(640, 560);
    const blenderBox = document.querySelector("#blender .dialog").getBoundingClientRect();
    check(blenderBox.left >= 0 && blenderBox.right <= document.documentElement.clientWidth,
      "the Blender window fits at 640 px: " + JSON.stringify(blenderBox));
    await shot("blender_narrow");
    await resizeTo(1320, 780);
    $("blender-cancel").click();
    await waitFor(() => $("blender").hidden, "Cancel closes the Blender window");
    const blenderPath = inDir("Mario.gltf");
    const exportingBlender = app.exportBlender(app.state.groups[0], blenderPath);
    await waitFor(() => !$("blender").hidden, "the Blender export window again");
    $("blender-go").click();
    await waitFor(() => dialogOpen("Open in Blender: File > Import > glTF 2.0"), "the Blender done dialog", 60000);
    check($("dialog-text").textContent.startsWith(`Saved Mario to\n${blenderPath}\n\n37 bones, 115 animations.`),
      "Blender done text: " + $("dialog-text").textContent);
    check($("dialog-text").querySelector("a")?.textContent === "How to play another animation (user guide)", "the guide link");
    await shot("blender_done");
    dialogButton("Close").click();
    const blenderResult = await exportingBlender;
    check(blenderResult?.animations === 115 && blenderResult.path === blenderPath, "export result: " + JSON.stringify(blenderResult));
    check(logHas(`exported Mario for Blender (115 animations) to ${blenderPath}`), "the Blender log line");
    let parsed = "";
    try {
      parsed = await invoke("selftest_check_gltf", { path: blenderPath });
    } catch (e) {
      parsed = String(e);
    }
    check(parsed.startsWith("41 nodes, 115 animations, 9 images, "), "the .gltf file parses (body, skeleton, two hands): " + parsed);

    // The shading slider follows the active clone and survives removal of its entire character.
    const shading = $("keeplum"), savedShading = shading.value;
    $("btn-group").click();
    check(!$("picker-box").hidden && tile(0).disabled, "cloning another character asks who; Mario already has clones");
    await shot("who");
    tile(1).click();
    await waitFor(() => app.state.groups.length === 2 && app.state.groups[1].rows.length && !$("btn-go").disabled,
      "a temporary second character");
    const temporary = app.state.groups[1];
    temporary.rows[0].entry.click();
    check(temporary.rows[0].el.contains(shading), "the selected character holds the shading slider");
    $("tab-base").click();
    temporary.ui.drop.click();
    await waitFor(() => caption().includes("of Mario"), "the surviving character previews again");
    check(app.state.groups.length === 1 && $("keeplum") === shading && shading.value === savedShading
      && app.makeJob().keeplum === Number(savedShading), "removing the selected character preserves build shading");
    $("tab-clone").click();

    // clones of a second character: its own block with its own character, colours and first clone
    const before = rows().map((r) => r.querySelector("select").value).join();
    $("btn-group").click();
    tile(1).click();
    const blocks = () => [...document.querySelectorAll("#groups .group")];
    const second = () => [...blocks()[1].querySelectorAll(".rows .clone-row")];
    await waitFor(() => blocks().length === 2 && second().length === 1 && caption().includes("of Luigi"), "Luigi's block");
    const luigiSlot = second()[0].querySelector("select").value;
    check(blocks()[1].querySelector(".source").value === "1" && !["0", "1", ...before.split(",")].includes(luigiSlot),
      "Luigi's clone takes a free slot: " + luigiSlot);
    check(rows().map((r) => r.querySelector("select").value).join() === before, "Mario's clones keep their slots");
    const usedOption = [...rows()[0].querySelector("select").options].find((o) => o.value === luigiSlot);
    check(usedOption?.disabled && usedOption.textContent.startsWith("× ") &&
      usedOption.title.endsWith("(used by another character)"),
      "Luigi's slot is greyed out and marked as used for Mario");
    check(blocks()[1].querySelectorAll(".regions-box input").length > 0, "Luigi's own colours to change");
    check($("chk-stats").nextElementSibling.textContent === "Clones play with the stats of the character they copy (Mario, Luigi)",
      "labels for several characters: " + $("chk-stats").nextElementSibling.textContent);
    await shot("two_characters");

    // a wrong output name, an existing file
    $("out-path").value = inDir("x.gcm");
    $("btn-go").click();
    await waitFor(() => dialogOpen("The output file must end in .iso."), "the error dialog");
    await shot("dialog_error");
    dialogButton("Close").click();
    await waitFor(() => !$("btn-go").disabled, "Create unlocks after validation fails");
    $("out-path").value = inDir("Old Clones.iso");
    $("btn-go").click();
    await waitFor(() => dialogOpen("Old Clones.iso already exists."), "the replace question");
    await shot("dialog_confirm");
    dialogButton("Cancel").click();
    await waitFor(() => !$("btn-go").disabled, "Create unlocks after declining replacement");
    check($("run-box").hidden, "declining replacement leaves the progress panel hidden");

    // create
    $("out-path").value = inDir("My Clones.iso");
    $("btn-go").click();
    check($("btn-go").disabled, "Create locks before its first validation response");
    $("btn-go").click();
    await waitFor(() => !$("run-box").hidden && $("progress-label").textContent.includes("%"), "the progress bar");
    check($("btn-go").disabled && $("btn-iso").disabled && $("pill").textContent === "Creating the game…", "inputs locked while busy");
    check([...$("log").children].filter((l) => l.textContent.includes("---- creating " + inDir("My Clones.iso"))).length === 1,
      "double-clicking Create starts a single build");
    check(logHas("the full log is also saved to " + inDir("My Clones.log")), "the .log note");
    await sleep(800);
    await shot("busy");
    await waitFor(() => !$("dialog").hidden && $("dialog-title").textContent === "Your new game is ready", "the done dialog", 900000);
    check($("dialog-text").textContent.startsWith("Saved as " + inDir("My Clones.iso") + "\n\nTo play, open it in Project Rio"), "done text");
    check($("dialog-text").textContent.includes("In the game, point at Toad on the team screen and press L"), "done hint");
    check(logHas("1 of 9 PNGs") && logHas("track 0: painted t01") && logHas("ARAM body: painted t01"), "the painted texture went in");
    check(logHas("animations: Luigi's (tracks 2-18 and ARAM master[461]") && logHas("animation frame rows of BlueToad"),
      "the first clone plays Luigi's animations");
    check(logHas("source: 1 Luigi") && logHas("stats: copied Luigi's row and chemistry to "), "Luigi's clone went in too");
    await shot("done");
    check(Boolean(dialogButton("Show the file")), "the finished game can be shown in its folder");
    dialogButton("Done").click();
    check($("pill").textContent === "Game created" && !$("btn-go").disabled, "Game created");
    check([...$("log").children].some((l) => l.className === "ok" && l.textContent.startsWith("saved ")), "saved line in green");

    // replace the game just made, then cancel
    $("btn-go").click();
    await waitFor(() => dialogOpen("My Clones.iso already exists."), "the replace question");
    dialogButton("Replace it").click();
    await waitFor(() => !$("run-box").hidden && $("progress-label").textContent.includes("%"), "the second run");
    $("btn-cancel").click();
    check($("progress-label").textContent === "Cancelling…", "Cancelling…");
    await waitFor(() => $("pill").textContent === "Cancelled", "the cancelled job");
    check(logHas("Cancelled. Nothing was saved.") && $("run-box").hidden, "cancel message, bar hidden");

  }

  /** The 3D stage: several characters (the right way up, their own pictures), colour changes timed,
   * and the silhouette after a model that fails. Without WebGL only the silhouette is checked. */
  async function stage3d() {
    const model = await app.stage, box = document.querySelector(".stage");
    const fig = () => getComputedStyle(box.querySelector("svg.fig")).display !== "none";
    if (!model) {
      check(box.dataset.stage === "fallback" && fig(), "without WebGL the stage keeps its silhouette");
      say("3D stage: no WebGL, silhouette only");
      await shot("stage_fallback");
      return;
    }
    const ms = [];
    await waitFor(() => box.dataset.stage === "ready", "Mario on the stage");
    for (const [id, name] of [[2, "Donkey Kong"], [4, "Peach"], [37, "King Boo"], [33, "Blue Magikoopa"], [7, "Baby Mario"],
      [38, "Petey"], [9, "Bowser"], [22, "Red Pianta"], [27, "Hammer Bro"], [6, "Yoshi"], [13, "Red Toad"],
      [11, "Waluigi"], [0, "Mario"]]) {
      const t0 = performance.now();
      choose($("source"), id);
      await waitFor(() => caption().includes("of " + name), name + "'s preview");
      const drawn = await model.drawn;
      check(drawn !== null && box.dataset.stage === "ready", name + " on the stage");
      say(`3D stage: ${name} in ${Math.round(performance.now() - t0)} ms (model and pictures ${Math.round(drawn)} ms)`);
      await shot("stage_" + name.toLowerCase().replaceAll(" ", "_"));
    }
    // dragging turns the model round to its back; a double-click faces it forward again
    const canvas = box.querySelector("canvas.model");
    const drag = (type, x) => canvas.dispatchEvent(new PointerEvent(type, { clientX: x, pointerId: 1, bubbles: true }));
    drag("pointerdown", 100);
    drag("pointermove", 362);
    drag("pointerup", 362);
    await shot("stage_mario_back");
    canvas.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    check(document.querySelector('.turn [data-yaw="0"].gtxt').classList.contains("on"), "Front lights up after a reset");
    document.querySelector('.turn [data-yaw="1.571"]').click();
    check(document.querySelector('.turn [data-yaw="1.571"]').classList.contains("on"), "Side turns the model");
    await shot("stage_mario_side");
    document.querySelector('.turn [data-yaw="0"]').click();
    check(document.body.classList.contains("dock-open"), "a wide window shows the names of the clones");
    $("btn-dock").click();
    check(!document.body.classList.contains("dock-open") && $("btn-dock").ariaExpanded === "false", "the names can be hidden");
    await shot("dock_slim");
    $("btn-dock").click();
    check(document.body.classList.contains("dock-open") && $("checks").hidden, "and shown again; with nothing to fix there is no warning");
    document.querySelector('.modes [data-mode="tex"]').click();
    check(getComputedStyle(canvas).display === "none" && $("img-after").getBoundingClientRect().height > 200, "Textures mode shows big pictures");
    await shot("textures_mode");
    document.querySelector('.modes [data-mode="model"]').click();
    const stageBox = canvas.getBoundingClientRect();
    canvas.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: stageBox.left + 200, clientY: stageBox.top + 200 }));
    const menuItems = () => [...$("ctxmenu").querySelectorAll("button")].map((b) => b.textContent);
    check(!$("ctxmenu").hidden && menuItems().includes("Back") && menuItems().includes("Start over…") && !menuItems().some((t) => /reload/i.test(t)),
      "the stage's right-click menu: " + menuItems().join(", "));
    await shot("context_menu");
    [...$("ctxmenu").querySelectorAll("button")].find((b) => b.textContent === "Back").click();
    check($("ctxmenu").hidden && document.querySelector('.turn [data-yaw="3.1416"]').classList.contains("on"), "Back from the menu");
    document.querySelector('.turn [data-yaw="0"]').click();
    $("btn-tour").click();
    check(!$("tour").hidden && $("tour-title").textContent === "Your clones", "the tour starts");
    await shot("tour_1");
    $("tour-next").click();
    $("tour-next").click();
    check($("tour-title").textContent === "Make it yours", "the tour moves on");
    await shot("tour_3");
    $("tour-skip").click();
    check($("tour").hidden, "the tour can be skipped");
    $("tab-base").click();
    check(getComputedStyle(document.querySelector(".group:not([hidden]) .basebox")).display !== "none", "the character tab");
    check(!$("adv").hidden, "with the options for the new game");
    await shot("character_tab");
    $("tab-clone").click();
    for (const theme of ["honey", "ballpark", "light", "strawberry", "night"]) {
      $("theme").value = theme;
      $("theme").dispatchEvent(new Event("change"));
      check(document.documentElement.dataset.theme === theme, "theme " + theme);
      if (theme !== "night") await shot("theme_" + theme);
    }
    const row = app.state.groups[0].rows[0];
    for (const colour of ["red", "green", "purple", "orange", "blue"]) {
      const t0 = performance.now();
      row.el.querySelector(`.sw[data-colour="${colour}"]`).click();
      await waitFor(() => caption().includes("in " + colour[0].toUpperCase() + colour.slice(1)), "the " + colour + " preview");
      check((await model.drawn) !== null, colour + " on the stage");
      ms.push(performance.now() - t0);
      if (colour === "red") await shot("stage_mario_red");
    }
    ms.sort((a, b) => a - b);
    say(`3D stage: a colour change is drawn in ${ms.map(Math.round).join(", ")} ms (median ${Math.round(ms[2])})`);
    check(ms[2] < 1000, "a colour change reaches the stage within a second");
    const failed = await model.show(99, []);
    check(failed === null && box.dataset.stage === "fallback" && fig(), "a model that fails leaves the silhouette");
    await shot("stage_fallback");
    choose($("source"), 0);
    await waitFor(() => caption().startsWith("All 9 textures of Mario") && box.dataset.stage === "ready", "Mario back on the stage");
  }

  async function longDialog(name, w, h, times = 1) {
    await resizeTo(w, h);
    const dir = "C:\\Users\\someone with a long name\\Documents\\Mario Superstar Baseball mods\\";
    const hint = ["Peach clone (Blue Toad)", "King Boo clones (Purple Toad, Yellow Toad, Green Toad); a team can hold one Toad, or several with Rio's Duplicate Characters code",
      "Donkey Kong clones (Red Noki, Green Noki); a team can hold one Noki, or several with Rio's Duplicate Characters code"]
      .map((c) => `In the game, point at Toad on the team screen and press L (Change Color) until you reach the ${c}.`).join(" ");
    const closed = app.showInfo("Done!", `Saved to ${dir}Mario Superstar Baseball (US) - Multi Clones.iso.\n\n`
      + `Open it in Dolphin or Project Rio: File → Open…\n\n${Array(times).fill(hint).join("\n\n")}\n\n`
      + `The working folder was kept: ${dir}MSSB-Clone-Maker-work-PKWafm\\${"x".repeat(150)}`);
    await painted();
    // the window less its scroll bars
    const view = { width: document.documentElement.clientWidth, height: document.documentElement.clientHeight };
    const inside = (r) => r.left >= 0 && r.top >= 0 && r.right <= view.width && r.bottom <= view.height;
    const box = document.querySelector(".dialog").getBoundingClientRect(), text = $("dialog-text");
    const ok = dialogButton("Close"), okBox = ok.getBoundingClientRect();
    const at = `${innerWidth}x${innerHeight}`;
    check(inside(box), `${at}: the dialog is inside the window: ${JSON.stringify(box)}`);
    check(Math.abs(box.left - (view.width - box.right)) <= 2, `${at}: the dialog is centred: ${box.left}..${box.right}`);
    check(inside(okBox) && document.elementFromPoint((okBox.left + okBox.right) / 2, (okBox.top + okBox.bottom) / 2) === ok,
      `${at}: the Close button is visible: ${JSON.stringify(okBox)}`);
    check(text.scrollWidth <= text.clientWidth, `${at}: the text wraps (${text.scrollWidth} > ${text.clientWidth} px)`);
    const scrolls = text.scrollHeight > text.clientHeight;
    check(!scrolls || getComputedStyle(text).overflowY === "auto", `${at}: the text scrolls`);
    check(scrolls === times > 1, `${at}: ${times > 1 ? "a very long" : "this"} text ${times > 1 ? "scrolls" : "fits"}`);
    await shot(name);
    ok.click();
    await closed;
  }

  async function resizeTo(w, h) {
    const t0 = performance.now();
    const resized = new Promise((r) => {
      const done = () => {
        window.removeEventListener("resize", done);
        r();
      };
      window.addEventListener("resize", done);
      setTimeout(done, 1000);
    });
    await getCurrentWindow().setSize(new LogicalSize(w, h));
    await resized;
    await painted();
    return performance.now() - t0;
  }

  async function bench(name, w, h) {
    const steps = [];
    for (let i = 0; i < 80; i++) steps.push(await resizeTo(w + 4 * i, h + 2 * i));
    steps.sort((a, b) => a - b);
    const at = (q) => steps[Math.min(steps.length - 1, Math.floor(q * steps.length))].toFixed(1);
    say(`resize ${name} (${w}x${h} -> ${w + 316}x${h + 158}): 80 steps, median ${at(0.5)} ms, p95 ${at(0.95)} ms, max ${at(1)} ms per step`);
    return Number(at(0.5));
  }
}
