// The Clone Maker page: the window of the retired Tk app (see tools/modding/clone_gui.py for its logic), talking to the core
// through the commands and events of tools/clonemaker/API.md.
import {bindStatAccess, canEditStats, onStatAccessChange, readStatOverrides, statControl} from "./stat-consent.mjs";
import {face, loadFaces, pickCharacter} from "./character-picker.mjs";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getCurrentWindow } = window.__TAURI__.window;
const dialog = window.__TAURI__.dialog;

const APP_TITLE = "MSSB Clone Maker";
const PRESETS = ["red", "orange", "yellow", "green", "cyan", "blue", "purple", "pink"];
const NEW_ROW_COLOURS = ["blue", "green", "purple", "yellow", "orange", "cyan", "pink", "red"];
// status colours: the theme's tokens (theme.css)
const GREEN = "var(--ok)", RED = "var(--danger)", GREY = "var(--muted)", GOLD = "var(--warn)";
const MAX_REGIONS = 6;

const $ = (id) => document.getElementById(id);
const el = (tag, props = {}, children = []) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...children);
  return e;
};

const state = {
  game: null,          // path of a game that passed its checks
  sources: [],         // [{ id, name }]
  groups: [],          // one block per cloned character, see newGroup()
  rowSeq: 0,
  previewRow: null,
  selectedGroup: null,
  inputsEnabled: false,
  previewSeq: 0,
  previewTimer: null,
  previewed: new Set(), // sources whose textures have been loaded once
  busy: false,
  cancelling: false,
};

// ---------------------------------------------------------------- helpers
/** Runs row changes one after another (each may wait for the core). */
let rowQueue = Promise.resolve();
const serial = (fn) => (rowQueue = rowQueue.then(fn, fn));

const isCustom = (c) => c.startsWith("#");
const colourLabel = (c) => (isCustom(c) ? "Custom " + c.toUpperCase() : c[0].toUpperCase() + c.slice(1));
/** What people call a clone: "Blue Mario", or "Painted Mario" with their own textures. */
const cloneName = (row) => (row.textures ? "Painted " : isCustom(row.colour) ? "Custom " : colourLabel(row.colour) + " ") + sourceName(row.group.source);
const slotName = (row) => row.slotSelect.selectedOptions[0]?.textContent.replace(/^[★×] /, "") || "nobody";
const sourceName = (id) => (state.sources.find((s) => s.id === id) || { name: "" }).name;
const allRows = () => state.groups.flatMap((g) => g.rows);
/** The 3D model on the stage (stage.js); null without WebGL, and then the silhouette stays. */
const stage = import("./stage.js").then((m) => m.create(document.querySelector(".stage"))).catch((e) => {
  console.warn("3D stage:", e);
  document.querySelector(".stage").dataset.stage = "fallback";
  return null;
});
let stageCtl = null; // the stage's controller once loaded (null without WebGL)
const withSuffix = (path, suffix) => path.replace(/\.[^./\\]*$/, "") + suffix;
const fileName = (path) => path.split(/[\\/]/).pop();

/** #rrggbb painted next to a row: a preset is its hue at s 0.85, v 0.9 (clone_gui.colour_swatch). */
function colourSwatch(colour) {
  if (isCustom(colour)) return colour.toLowerCase();
  const hue = { red: 0, orange: 0.08, yellow: 0.16, green: 0.33, cyan: 0.5, blue: 0.62, purple: 0.76, pink: 0.9 }[colour];
  const f = (n) => {
    const k = (n + hue * 6) % 6;
    return Math.trunc((0.9 - 0.9 * 0.85 * Math.max(0, Math.min(k, 4 - k, 1))) * 255);
  };
  return "#" + [f(5), f(3), f(1)].map((v) => v.toString(16).padStart(2, "0")).join("");
}

function setStatus(text, colour, pill, pillColour) {
  const s = $("status");
  s.textContent = text;
  s.className = "status" + (colour === GREEN ? " ok" : colour === RED ? " bad" : colour === GOLD ? " wait" : "");
  setPill(pill, pillColour);
}

function setPill(text, colour) {
  $("pill").lastElementChild.textContent = text;
  $("pill").firstElementChild.style.background = colour;
}

function log(line) {
  const box = $("log");
  const cls = line.startsWith("ERROR") ? "err"
    : line.startsWith("saved ") || line.startsWith("selftest") ? "ok"
    : line.startsWith("----") ? "head" : "";
  box.append(el("div", { className: cls, textContent: line }));
  box.scrollTop = box.scrollHeight;
}

const GAME_BUTTONS = ["btn-iso", "btn-dir", "menu-iso", "menu-dir"];

/** Inputs that wait for a game and are locked while one is being made. */
function setEnabled(on) {
  state.inputsEnabled = on;
  updateStatsButtons(allRows().find((r) => r.id === state.previewRow));
  const inputs = ["btn-group", "chk-ui", "chk-colour", "keeplum", "chk-keep", "out-path", "btn-out", "btn-go"]
    .map($)
    .concat([...document.querySelectorAll("#groups input, #groups select, #groups button, #roster button")]);
  for (const w of inputs) w.disabled = !on;
  for (const r of allRows()) for (const b of r.swatches.children) b.disabled = !on || Boolean(r.textures);
  for (const id of GAME_BUTTONS) $(id).disabled = state.busy;
  $("menu-restart").disabled = state.busy;
  if (on && !$("chk-ui").checked) $("chk-colour").disabled = true;  // the colour word only matters with source menus
}

function updateSourceLabels() {
  const many = state.groups.length > 1, n = sourceName(state.groups[0]?.source ?? 0);
  for (const g of state.groups) {
    const base = sourceName(g.source);
    g.ui.pickChar.replaceChildren(face(g.source, base), el("b", { textContent: base }), el("span", { className: "change", textContent: "Change" }));
    g.ui.pickChar.setAttribute("aria-label", `Character: ${base}. Change it`);
    g.ui.noRows.lastElementChild.textContent = `Add a ${base} clone`;
    g.ui.drop.hidden = !many;
    g.ui.drop.textContent = `Remove ${sourceName(g.source)} and its clones`;
    g.ui.root.querySelector(".base-name").textContent = sourceName(g.source);
  }
  renderRoster();
  // With several characters, say "each clone ... it copies" and name them, so nobody reads it as one character.
  const names = state.groups.map((g) => sourceName(g.source)).join(", ");
  $("chk-ui-text").textContent = many
    ? `Menus, scoreboard and announcer show each clone as the character it copies (${names}). Recommended.`
    : `Menus, scoreboard and announcer show clones as ${n}. Recommended.`;
  $("chk-stats-text").textContent = many ? `Clones play with the stats of the character they copy (${names})` : `Clones play with ${n}'s stats`;
}

// ---------------------------------------------------------------- dialogs
/** Shows or hides a dialog. While one is open the page behind it can't be clicked or tabbed to;
 *  when the last one closes, focus goes back where it was. */
let modalReturn = null;
function setModal(box, open) {
  if (open && !modalReturn) modalReturn = document.activeElement;
  box.hidden = !open;
  const anyOpen = [...document.querySelectorAll(".modal")].some((m) => !m.hidden);
  for (const part of document.querySelectorAll("body > header, body > main, body > nav, body > aside, body > footer")) part.inert = anyOpen;
  if (!anyOpen && modalReturn) {
    modalReturn.focus?.({ preventScroll: true });
    modalReturn = null;
  }
}

document.addEventListener("keydown", (e) => {
  const box = [...document.querySelectorAll(".modal")].find((m) => !m.hidden);
  if (!box) return;
  if (e.key === "Escape" && box.id === "tour") {
    startTour(TOUR.length);
    e.preventDefault();
  }
  if (e.key !== "Tab") return;
  const controls = [...box.querySelectorAll("button, select, input, a[href], [tabindex='0']")]
    .filter((c) => !c.disabled && c.getClientRects().length);
  const first = controls[0], last = controls[controls.length - 1];
  if (e.shiftKey && document.activeElement === first) {
    last?.focus();
    e.preventDefault();
  } else if (!e.shiftKey && document.activeElement === last) {
    first?.focus();
    e.preventDefault();
  }
});

/** buttons: [[text, value, primary]]; resolves with the value of the button pressed (Escape: `escape`, else the first). */
function showDialog(title, message, chip, tone, buttons, escape = buttons.length > 1 ? buttons[0][1] : true) {
  return new Promise((resolve) => {
    const box = $("dialog"), row = $("dialog-buttons");
    $("dialog-title").textContent = title;
    $("dialog-text").textContent = message;
    $("dialog-chip").textContent = chip;
    $("dialog-chip").className = "chip " + tone;
    row.replaceChildren();
    let primary;
    const close = (v) => {
      setModal(box, false);
      document.removeEventListener("keydown", keys, true);
      resolve(v);
    };
    const keys = (e) => {
      if (e.key === "Escape") close(escape);
      else if (e.key === "Enter" && !row.contains(document.activeElement)) primary.click();
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    for (const [text, value, isPrimary] of buttons) {
      const b = el("button", { textContent: text, className: isPrimary ? "primary" : "", value: String(value) });
      b.addEventListener("click", () => close(value));
      if (isPrimary) primary = b;
      row.append(b);
    }
    document.addEventListener("keydown", keys, true);
    setModal(box, true);
    primary.focus();
  });
}
const showInfo = (title, message) => showDialog(title, message, "✓", "green", [["Close", true, true]]);
const showError = (title, message) => showDialog(title, message, "!", "red", [["Close", true, true]]);
/** A question about losing something: the filled button (and Enter, Escape) is the one that keeps it. */
const askToLose = (title, message, lose, keep) => showDialog(title, message, "Question", "neutral", [[lose, true, false], [keep, false, true]], false);

// ---------------------------------------------------------------- game
async function chooseIso() {
  const p = await dialog.open({
    title: "Choose your Mario Superstar Baseball game",
    filters: [{ name: "GameCube disc image", extensions: ["iso", "gcm"] }, { name: "All files", extensions: ["*"] }],
  });
  if (p) await startLoad(p);
}

async function chooseFolder() {
  const p = await dialog.open({ title: "Choose the extracted game folder (it contains sys and files)", directory: true });
  if (p) await startLoad(p);
}

async function startLoad(path) {
  $("game-path").value = path;
  setStatus("Checking the game…", GOLD, "Checking the game…", GOLD);
  setEnabled(false);
  for (const id of GAME_BUTTONS) $(id).disabled = true;
  const res = await invoke("open_game", { path });
  for (const id of GAME_BUTTONS) $(id).disabled = false;
  state.game = res.ok ? path : null;
  setStatus(res.message, res.ok ? GREEN : RED, res.ok ? "Game ready" : "Game not usable", res.ok ? GREEN : RED);
  $("pill").title = path;
  $("btn-iso").textContent = res.ok ? "Choose your game" : "Choose another file";
  document.body.classList.toggle("no-game", !res.ok); // the first screen stays until a game can be used
  if (!res.ok) {
    setEnabled(false);
    $("btn-iso").focus();
    return;
  }
  loadFaces(path);
  window.dispatchEvent(new CustomEvent("studio-game-opened", {detail:{path}}));
  setOutput(await invoke("default_output", { gamePath: path }));
  while (state.groups.length > 1) dropGroup(state.groups[state.groups.length - 1]);
  state.groups[0].info = state.groups[0].infoSource = null;
  await loadSource(state.groups[0], true);
  if (!state.selftest && !remembered("toured")) startTour();
}

// ---------------------------------------------------------------- characters, regions, rows
/** A block for one cloned character: its own source, colour regions and clone rows. The first
 *  block's parts carry the page's old ids (#source, #rows, ...). */
function newGroup(source) {
  const root = $("group-tpl").content.firstElementChild.cloneNode(true);
  const q = (c) => root.querySelector("." + c);
  const roster = el("div", { className: "roster-group" });
  const heading = el("button", { className: "base" });
  const entries = el("div", { className: "entries" });
  const add = el("button", { className: "add addc", textContent: "Add a clone" });
  roster.append(heading, entries, add);
  const g = {
    source, rows: [], ticks: null, info: null, animChoices: [], infoSource: null, infoSeq: 0,
    ui: { root, roster, heading, entries, source: q("source"), regions: q("regions"), basehead: root.querySelector(".basebox h2"), regionsBox: q("regions-box"), regionsHint: q("regions-hint"),
      noGame: q("no-game-hint"), noRows: q("no-rows"), pickChar: q("pick-char"), sourceNote: q("source-note"), rows: q("rows"), add, export: q("export"), blender: q("blender"), drop: q("drop") },
  };
  heading.addEventListener("click", () => {
    state.selectedGroup = g;
    state.previewRow = null;
    if (g.rows.length) selectPreviewRow(g.rows[0], true);
    else renderRoster();
  });
  g.ui.source.replaceChildren(...state.sources.map((s) => el("option", { value: s.id, textContent: s.name })));
  g.ui.source.value = String(source);
  g.ui.source.addEventListener("change", () => sourceChanged(g));
  g.ui.pickChar.addEventListener("click", async () => {
    const id = await chooseSource("Who do you want to clone?", g);
    if (id === null || id === g.source) return;
    g.ui.source.value = String(id);
    sourceChanged(g);
  });
  g.ui.add.addEventListener("click", () => serial(() => addRow(g)));
  g.ui.noRows.lastElementChild.addEventListener("click", () => serial(() => addRow(g)));
  g.ui.export.addEventListener("click", () => exportTextures(g));
  g.ui.blender.addEventListener("click", () => exportBlender(g));
  g.ui.drop.addEventListener("click", () => removeGroup(g));
  state.groups.push(g);
  $("groups").append(root);
  $("roster").append(roster);
  setGroupIds();
  updateSourceLabels();
  return g;
}

function setGroupIds() {
  const ids = { source: "source", regionsBox: "regions-box", regionsHint: "regions-hint", noGame: "no-game-hint",
    rows: "rows", add: "btn-add", export: "btn-export", blender: "btn-blender" };
  state.groups.forEach((g, i) => {
    for (const [part, id] of Object.entries(ids)) g.ui[part].id = i === 0 ? id : "";
  });
}

function dropGroup(g) {
  state.groups.splice(state.groups.indexOf(g), 1);
  g.rows.forEach(detachRow);
  g.ui.root.remove();
  g.ui.roster.remove();
  if (state.selectedGroup === g) state.selectedGroup = state.groups[0];
  setGroupIds();
  updateSourceLabels();
}

/** Slots and characters that another block uses (a slot or character can only be used once). */
function usedElsewhere(g) {
  return state.groups.filter((o) => o !== g).flatMap((o) => [o.source, ...o.rows.map((r) => r.slot)]);
}

/** The window with every face: who to clone. `g`: the block being changed (null for a new one). */
function chooseSource(title, g = null) {
  const taken = g ? usedElsewhere(g) : state.groups.flatMap((o) => [o.source, ...o.rows.map((r) => r.slot)]);
  const cloned = new Set(state.groups.filter((o) => o !== g).map((o) => o.source));
  return pickCharacter({
    title, setModal, current: g?.source ?? null,
    note: g && g.rows.length > 1 ? `All ${g.rows.length} ${sourceName(g.source)} clones change with it. They keep their colors.` : "You can clone more characters afterwards.",
    groups: [{ title: "", items: state.sources.map((s) => ({ id: s.id, name: s.name,
      used: !taken.includes(s.id) ? "" : cloned.has(s.id) ? "Has clones" : "Replaced" })) }],
  });
}

/** Whose place a clone takes. */
async function chooseSlot(row) {
  const options = [...row.slotSelect.options];
  const items = (list) => list.map((o) => {
    const id = Number(o.value), other = row.group.rows.find((r) => r !== row && r.slot === id);
    return { id, name: o.textContent.replace(/^[★×] /, ""), note: o.title, used: o.disabled || other ? "In use" : "" };
  });
  const good = (o) => o.title.includes(" — recommended");
  const id = await pickCharacter({
    title: "Whose place does it take?", setModal, current: row.slot,
    note: "The clone replaces this character in the new game. A team can have one of each kind, so for several clones on one team choose different kinds: one Toad, one Shy Guy.",
    groups: [{ title: "Good choices: extra colors of a character. The team screen stays as it is", items: items(options.filter(good)) },
      { title: "Everybody else", items: items(options.filter((o) => !good(o))) }],
  });
  if (id === null || id === row.slot) return;
  row.slotSelect.value = String(id);
  row.slotSelect.dispatchEvent(new Event("change"));
}

async function addAnother() {
  if (!state.game || state.busy) return;
  const id = await chooseSource("Who do you want to clone next?");
  if (id !== null) await addGroup(id);
}

async function addGroup(source) {
  if (!state.game || state.busy) return;
  const g = newGroup(source);
  setEnabled(false);
  await loadSource(g, true);
  state.selectedGroup = g;
  if (!g.rows.length) state.previewRow = null;
  renderRoster();
  g.ui.root.scrollIntoView({ block: "nearest" });
}

function removeGroup(g) {
  if (state.groups.length < 2 || state.busy) return;
  const previewed = g.rows.some((r) => r.id === state.previewRow);
  dropGroup(g);
  if (previewed) selectPreviewRow(state.groups[0].rows[0], true);
  renderRoster();
  (state.groups[0].rows[0]?.entry || state.groups[0].ui.add).focus();
}

/** Fetch a block's source slots and colour regions, then fit its rows (reset: the default rows). */
async function loadSource(g, reset) {
  const src = g.source, seq = ++g.infoSeq;
  if (g.infoSource !== src) showRegions(g, null, `Finding ${sourceName(src)}'s colors…`);
  let info, anims;
  try {
    info = await invoke("source_info", { source: src });
  } catch (e) {
    if (seq === g.infoSeq) showRegions(g, null, `${sourceName(src)} could not be read: ${e.error}`);
    return;
  }
  try {
    anims = await invoke("anim_choices", { source: src });
  } catch (e) {
    anims = [{ id: src, label: `${sourceName(src)} (own)`, exact: true, note: "" }];
    log(`animations: ${e.error ?? e}`);
  }
  if (seq !== g.infoSeq || !state.game) return;
  g.info = info;
  g.animChoices = anims;
  g.infoSource = src;
  showRegions(g, info.regions, `${sourceName(src)} has no colors that can be changed. Use your own textures instead.`);
  await serial(() => rebuildRows(g, reset));
  setEnabled(!state.busy);
  schedulePreview(true);
}

/** Checkboxes for the block's colour regions (the defaults ticked); `note` when there are none. */
function showRegions(g, regions, note) {
  const box = g.ui.regionsBox;
  box.replaceChildren();
  g.ticks = regions ? new Set(regions.filter((r) => r.default).map((r) => r.index)) : null;
  for (const r of (regions || []).slice(0, MAX_REGIONS)) {
    const chk = el("input", { type: "checkbox", checked: r.default, disabled: state.busy });
    chk.addEventListener("change", () => regionsChanged(g, r.index, chk));
    const swatch = el("i");
    swatch.style.background = r.swatch;
    box.append(el("div", { className: "region" }, [el("label", { className: "check" }, [chk, swatch, el("span", { textContent: r.label })])]));
  }
  g.ui.regionsHint.textContent = note;
  g.ui.regionsHint.hidden = Boolean(regions && regions.length);
}

function regionsChanged(g, index, chk) {
  if (chk.checked) g.ticks.add(index);
  else if (g.ticks.size > 1) g.ticks.delete(index);
  else chk.checked = true;            // at least one colour has to change
  const row = g.rows.find((r) => r.id === state.previewRow);
  if (row) schedulePreview();
  else if (g.rows.length) selectPreviewRow(g.rows[0], true);
}

/** Ticked region indices (the core drops them when they are exactly the defaults). */
const tickedRegions = (g) => [...(g.ticks || [])].sort((a, b) => a - b);

async function rebuildRows(g, reset) {
  g.ui.noGame.hidden = true;
  const valid = new Set(g.info.slots.map((s) => s.id));
  const used = usedElsewhere(g);
  let wanted;
  if ((reset || !g.rows.length) && state.groups.length > 1 && g !== state.groups[0]) {
    // another character starts with one clone, on the first slot no other block uses
    for (const r of g.rows) setRowTextures(r, null);
    const slot = await invoke("next_free_slot", { source: g.source, used });
    wanted = slot === null ? [] : [{ slot, colour: "blue" }];
  } else if (reset || !g.rows.length) {
    wanted = g.info.default_rows.slice(0, 1); // one clone to start; "+ Add another clone" for more
    for (const r of g.rows) setRowTextures(r, null);
  } else {
    wanted = [];
    for (const r of g.rows) {
      const slot = valid.has(r.slot) && !used.includes(r.slot)
        ? r.slot : await invoke("next_free_slot", { source: g.source, used });
      if (slot !== null) {
        wanted.push({ slot, colour: r.colour, anims: r.anims, stats: r.stats, textures: r.textures });
        used.push(slot);
      }
    }
  }
  while (g.rows.length > wanted.length) detachRow(g.rows.pop());
  g.rows.forEach((row, i) => {
    fillSlots(row);
    setRow(row, wanted[i].slot, wanted[i].colour);
    setRowAnims(row, wanted[i].anims ?? null);
    row.stats = wanted[i].stats ?? {};
    if (row.textures !== (wanted[i].textures ?? null)) setRowTextures(row, wanted[i].textures ?? null);
  });
  for (const w of wanted.slice(g.rows.length)) await addRow(g, w.slot, w.colour);
  if (!allRows().some((r) => r.id === state.previewRow) && g.rows.length) selectPreviewRow(g.rows[0]);
  updateAddLabel(g);
}

/** The block's slot list; slots another block uses are greyed out. */
function fillSlots(row) {
  const g = row.group, taken = usedElsewhere(g);
  row.slotSelect.replaceChildren(...g.info.slots.map((s) => {
    const unavailable = taken.includes(s.id);
    const name = s.label.split(" — ")[0];
    const recommended = s.label.includes(" — recommended (");
    return el("option", {
      value: s.id,
      textContent: `${unavailable ? "× " : recommended ? "★ " : ""}${name}`,
      title: unavailable ? `${s.label} (used by another character)` : s.label,
      disabled: unavailable,
    });
  }));
  row.slotSelect.value = String(row.slot);
  row.slotSelect.title = row.slotSelect.selectedOptions[0]?.title || "";
  const name = slotName(row);
  row.slotPick.replaceChildren(face(row.slot, name), el("b", { textContent: name }), el("span", { className: "change", textContent: "Change" }));
  row.slotPick.setAttribute("aria-label", `Takes the place of ${name}. Change it`);
  row.slotPick.title = row.slotSelect.title;
}

/** Refresh every block's slot lists after a slot or character changed somewhere. */
function refreshSlots() {
  for (const g of state.groups) if (g.info) for (const r of g.rows) fillSlots(r);
  renderRoster();
}

/** The row's "Animations" dropdown: the source's own, exact bone matches, then a group of
 *  characters whose animations fit with warnings (the core leaves out the ones that don't fit). */
function setRowAnims(row, anims) {
  const own = row.group.source;
  const choices = row.group.animChoices;
  if (!choices.some((c) => c.id === anims) || anims === own) anims = null;
  const option = (c) => el("option", { value: c.id, textContent: c.label, title: c.note });
  const warned = choices.filter((c) => !c.exact);
  const opts = choices.filter((c) => c.exact).map(option);
  if (warned.length) opts.push(el("optgroup", { label: "May look odd: some bones differ" }, warned.map(option)));
  row.animSelect.replaceChildren(...opts);
  row.anims = anims;
  row.animSelect.value = String(anims ?? own);
  const chosen = choices.find((c) => c.id === (anims ?? own));
  renderRoster();
  row.animSelect.title = chosen && chosen.note
    ? `Animations from ${chosen.label}. Some bones differ:\n${chosen.note}`
    : "Only characters whose animations fit are listed";
}

function fillColours(row) {
  const opts = PRESETS.map((c) => el("option", { value: c, textContent: colourLabel(c) }));
  if (isCustom(row.colour)) opts.push(el("option", { value: row.colour, textContent: colourLabel(row.colour) }));
  opts.push(el("option", { value: "custom", textContent: "Custom…" }));
  row.colourSelect.replaceChildren(...opts);
  row.colourSelect.value = row.colour;
}

function setRow(row, slot, colour) {
  row.slot = slot;
  row.colour = colour;
  row.slotSelect.value = String(slot);
  fillColours(row);
  row.swatch.style.background = colourSwatch(colour);
  renderRoster();
}

async function addRow(g, slot = null, colour = null) {
  if (!state.game || !g.info) return;
  if (slot === null) {
    slot = await invoke("next_free_slot", { source: g.source, used: usedElsewhere(g).concat(g.rows.map((r) => r.slot)) });
    if (slot === null) {
      await showInfo("No place left", "Every character that can be replaced already has a clone.");
      return;
    }
  }
  if (colour === null) {
    const taken = new Set(g.rows.map((r) => r.colour));
    colour = NEW_ROW_COLOURS.find((c) => !taken.has(c)) || "blue";
  }
  const row = { id: ++state.rowSeq, group: g, stats: {} };
  row.radio = el("input", { type: "radio", name: "preview-row", title: "Show this clone in the preview" });
  row.slotSelect = el("select", { ariaLabel: "Slot it takes over" });
  row.colourSelect = el("select", { ariaLabel: "Colour" });
  row.swatch = el("div", { className: "swatch" });
  row.animSelect = el("select", { className: "anims", ariaLabel: "Animations" });
  row.slotPick = el("button", { className: "pickbtn pick-slot", ariaHasPopup: "dialog" });
  row.slotPick.addEventListener("click", () => chooseSlot(row));
  row.texturesPick = el("button", { className: "pick" });
  row.texturesClear = el("button", { className: "icon clear", textContent: "×", title: "Stop using these textures", ariaLabel: "Stop using these textures" });
  row.texturesBox = el("div", { className: "textures" }, [row.texturesPick, row.texturesClear]);
  row.remove = el("button", { className: "remove danger quiet", textContent: "Remove this clone" });
  // the choices live in the roster, the swatches and the character window; these keep the values
  row.radio.hidden = row.colourSelect.hidden = row.swatch.hidden = row.slotSelect.hidden = true;
  row.swatches = el("div", { className: "swatches", role: "group", ariaLabel: "Colors" });
  for (const c of [...PRESETS, "custom"]) {
    const name = c === "custom" ? "Another color…" : colourLabel(c);
    const b = el("button", { className: "sw" + (c === "custom" ? " custom" : ""), title: name, ariaLabel: name });
    if (c !== "custom") b.style.setProperty("--s", colourSwatch(c));
    b.dataset.colour = c;
    b.addEventListener("click", () => {
      row.colourSelect.value = c;
      colourChanged(row);
    });
    row.swatches.append(b);
  }
  const part = (title, controls, className = "") => el("section", { className: "part " + className }, [el("h2", { textContent: title }), ...controls]);
  row.lookColour = el("button", { textContent: "New color" });
  row.lookPaint = el("button", { textContent: "My own textures" });
  row.lookColour.addEventListener("click", () => showLook(row, "colour", true));
  row.lookPaint.addEventListener("click", () => showLook(row, "paint", true));
  row.colourTitle = el("span", { className: "picked" });
  row.finetune = el("details", { className: "fold" }, [el("summary", { textContent: "Light and shadow" })]);
  row.colourField = el("div", { className: "field" }, [el("span", { className: "lab" }, ["Color ", row.colourTitle]), row.swatches]);
  row.colourBox = el("div", { className: "look-colour" }, [row.colourField, row.finetune]);
  row.exportLink = el("button", { textContent: "Save the textures…" });
  row.exportLink.addEventListener("click", () => exportTextures(g));
  row.paintBox = el("div", { className: "look-paint" }, [el("ol", { className: "steps" }, [
    el("li", {}, [el("span", { textContent: `Save ${sourceName(g.source)}'s textures. They are ordinary pictures in a folder.` }), row.exportLink]),
    el("li", {}, [el("span", { textContent: "Paint over them in any paint program. Keep their names and sizes." })]),
    el("li", {}, [el("span", { textContent: "Choose the folder you painted in." }), row.texturesBox]),
  ])]);
  row.animField = el("div", { className: "field" }, [el("span", { className: "lab", textContent: "Moves like" }), row.animSelect,
    el("span", { className: "hint", textContent: "Another character's moves can look odd and may change how the clone swings, fields and catches. This is not well tested yet." })]);
  row.moreNow = el("span", { className: "now" });
  row.more = el("details", { className: "fold part" }, [el("summary", {}, [el("span", { textContent: "Moves and stats" }), row.moreNow]), row.animField]);
  row.el = el("div", { className: "clone-row" }, [row.radio, row.slotSelect, row.colourSelect, row.swatch,
    part("Look", [el("div", { className: "pair", role: "group", ariaLabel: "How it gets its look" }, [row.lookColour, row.lookPaint]), row.colourBox, row.paintBox]),
    part("Takes the place of", [row.slotPick]),
    row.more, row.remove]);
  row.entry = el("button", { className: "entry", tabIndex: -1 });
  row.entry.addEventListener("click", () => selectPreviewRow(row, true));
  row.entry.addEventListener("keydown", (e) => {
    const rows = allRows(), index = rows.indexOf(row);
    const next = e.key === "ArrowDown" ? rows[(index + 1) % rows.length]
      : e.key === "ArrowUp" ? rows[(index + rows.length - 1) % rows.length]
      : e.key === "Home" ? rows[0] : e.key === "End" ? rows[rows.length - 1] : null;
    if (!next) return;
    e.preventDefault();
    selectPreviewRow(next, true);
    next.entry.focus();
  });
  row.radio.addEventListener("change", () => selectPreviewRow(row, true));
  row.slotSelect.addEventListener("change", () => {
    row.slot = Number(row.slotSelect.value);
    refreshSlots();
    selectPreviewRow(row, true);
  });
  row.colourSelect.addEventListener("change", () => colourChanged(row));
  row.animSelect.addEventListener("change", () => {
    setRowAnims(row, Number(row.animSelect.value));
    selectPreviewRow(row, true);
  });
  row.remove.addEventListener("click", () => removeRow(row));
  row.texturesPick.addEventListener("click", () => pickRowTextures(row));
  row.texturesClear.addEventListener("click", () => setRowTextures(row, null));
  row.slot = slot;
  fillSlots(row);
  setRow(row, slot, colour);
  setRowAnims(row, null);
  setRowTextures(row, null);
  showLook(row, "colour");
  g.rows.push(row);
  g.ui.rows.append(row.el);
  if (!allRows().some((r) => r.id === state.previewRow) || g.rows.length === 1) selectPreviewRow(row);
  updateAddLabel(g);
  refreshSlots();
  schedulePreview();
}

function removeRow(row) {
  const g = row.group;
  const focused = row.el.contains(document.activeElement) || row.entry === document.activeElement;
  detachRow(row);
  g.rows.splice(g.rows.indexOf(row), 1);
  if (state.previewRow === row.id) {
    const next = g.rows[0];
    state.previewRow = null;
    state.selectedGroup = g;
    if (next) selectPreviewRow(next);
  }
  updateAddLabel(g);
  refreshSlots();
  if (focused) (g.rows[0]?.entry || g.ui.add).focus();
  schedulePreview();
}

/** Return shared controls to their owners and remove this clone from both inspector tabs and the dock. */
function detachRow(row) {
  if (row.el.contains(row.group.ui.regions)) row.group.ui.basehead.after(row.group.ui.regions);
  if (row.el.contains($("shading-box"))) $("adv").after($("shading-box"));
  if (row.el.contains($("stats-box"))) $("adv").after($("stats-box"));
  $("shading-box").hidden = !$("groups").contains($("shading-box"));
  $("stats-box").hidden = !$("groups").contains($("stats-box"));
  row.el.remove();
  row.entry.remove();
}

function updateAddLabel(g) {
  g.ui.add.textContent = `Add a ${sourceName(g.source)} clone`;
  g.ui.noRows.hidden = !g.info || g.rows.length > 0;
  renderRoster();
}

function selectPreviewRow(row, refresh = false) {
  if (!row) return;
  if (state.previewRow !== row.id) ++state.previewSeq;
  state.previewRow = row.id;
  state.selectedGroup = row.group;
  row.radio.checked = true;
  renderRoster();
  if (refresh) schedulePreview();
}

/** The roster selects the same row used by the texture preview and its editor. */
function renderRoster() {
  const rows = allRows(), selected = rows.find((r) => r.id === state.previewRow);
  const activeGroup = selected?.group || state.selectedGroup || state.groups[0];
  updateStatsButtons(selected);
  const conflicts = new Set();
  for (const g of state.groups) {
    g.ui.root.hidden = g !== activeGroup;
    const base = sourceName(g.source);
    if (g.ui.heading.dataset.base !== base) {
      g.ui.heading.dataset.base = base;
      g.ui.heading.replaceChildren(face(g.source, base), el("span", { textContent: base }));
    }
    g.ui.heading.title = base;
    g.ui.heading.classList.toggle("cur", g === activeGroup);
    g.ui.heading.classList.toggle("bare", !g.rows.length);
    g.ui.add.title = `Add a ${base} clone`;
    for (const r of g.rows) {
      const on = r === selected;
      const slot = slotName(r), name = cloneName(r);
      const conflict = rows.some((other) => other !== r && other.slot === r.slot) || state.groups.some((other) => other.source === r.slot);
      const subtitle = conflict ? `${slot} is used twice` : `Replaces ${slot}`;
      r.entry.classList.toggle("on", on);
      r.entry.tabIndex = on || (!selected && r === rows[0]) ? 0 : -1;
      r.entry.setAttribute("aria-pressed", String(on));
      r.entry.setAttribute("aria-label", `${name}, ${subtitle}`);
      if (conflict) conflicts.add(slot);
      r.entry.title = `${name}: ${subtitle}`;
      r.entry.classList.toggle("warn", conflict);
      const shown = [name, subtitle, r.colour, g.source, conflict].join("|");
      if (r.shown !== shown) { // only when something changed: this runs on every choice
        r.shown = shown;
        const dot = el("i", { className: "dot" + (r.textures ? " painted" : "") }, [face(g.source, base)]);
        dot.style.setProperty("--c", colourSwatch(r.colour));
        r.entry.replaceChildren(dot, el("span", {}, [el("b", { textContent: name }), el("small", { className: conflict ? "warn" : "", textContent: subtitle })]),
          el("i", { className: "mark", textContent: conflict ? "!" : "", ariaHidden: "true" }));
      }
      if (r.entry.parentElement !== g.ui.entries) g.ui.entries.append(r.entry);
      r.el.hidden = !on;
      r.radio.checked = on;
      r.colourTitle.textContent = colourLabel(r.colour);
      for (const b of r.swatches.children) {
        const picked = b.dataset.colour === r.colour || (b.dataset.colour === "custom" && isCustom(r.colour));
        b.classList.toggle("on", picked);
        b.setAttribute("aria-pressed", String(picked));
        b.disabled = Boolean(r.textures) || !state.inputsEnabled;
      }
      const edits = Object.keys(r.stats).length;
      r.moreNow.textContent = `${r.anims === null ? "Same as " + base : sourceName(r.anims) + "'s moves"}${edits ? `, ${edits} changed` : ""}`;
      if (on) {
        // shared controls follow the selected clone
        r.colourField.after(g.ui.regions);
        r.finetune.append($("shading-box"));
        r.more.append($("stats-box"));
        $("shading-box").hidden = $("stats-box").hidden = false;
        $("stats-now").textContent = edits ? `${edits} changed` : copySourceStats ? `Same as ${base}` : `Same as ${slot}`;
        const others = g.rows.length > 1;
        g.ui.regions.querySelector(".regions-note").textContent = others ? `The same for all ${g.rows.length} ${base} clones` : "";
        g.ui.sourceNote.textContent = others ? `The same for all ${g.rows.length} ${base} clones` : "";
        document.documentElement.style.setProperty("--clone", colourSwatch(r.colour));
        $("clone-name").textContent = name;
        $("ghost-name").textContent = base;
        $("clone-subtitle").textContent = `Replaces ${slot} in the new game`;
      }
    }
    if (g === activeGroup && !g.rows.length) g.ui.sourceNote.textContent = "";
  }
  $("tab-base-count").textContent = activeGroup ? (activeGroup.rows.length === 1 ? "1 clone" : `${activeGroup.rows.length} clones`) : "";
  $("checks").hidden = !conflicts.size;
  $("checks").classList.toggle("bad", conflicts.size > 0);
  $("checks-count").textContent = conflicts.size ? (conflicts.size === 1 ? "1 to fix" : `${conflicts.size} to fix`) : "All good";
  $("checks-text").textContent = conflicts.size
    ? `More than one clone takes the place of ${[...conflicts].join(", ")}. Give one of them another place.`
    : rows.length === 1 ? "Your clone is ready." : `All ${rows.length} clones are ready.`;
  if (!selected) {
    ++state.previewSeq; // discard a preview for a removed row
    $("clone-name").textContent = "No clone yet";
    $("ghost-name").textContent = activeGroup ? sourceName(activeGroup.source) : "";
    $("clone-subtitle").textContent = state.game ? "Add one to see it here." : "Choose your game to start.";
    $("img-before").hidden = $("img-after").hidden = true;
    $("img-before").nextElementSibling.hidden = false;
    stage.then((s) => s?.clear());
  }
}

/** "Custom…" opens the system colour picker (only the hue is used); cancelling keeps the colour. */
function colourChanged(row) {
  const v = row.colourSelect.value;
  if (v !== "custom") {
    setRow(row, row.slot, v);
    selectPreviewRow(row, true);
    return;
  }
  const picker = $("picker");
  picker.value = colourSwatch(row.colour);
  picker.onchange = () => {
    setRow(row, row.slot, picker.value.toLowerCase());
    selectPreviewRow(row, true);
  };
  row.colourSelect.value = row.colour;
  const at = row.swatches?.querySelector(".sw.custom")?.getBoundingClientRect();
  if (at) Object.assign(picker.style, { left: at.left + "px", top: at.bottom + "px" });
  picker.click();
}

// ---------------------------------------------------------------- clone stats
let statsEditor = null;
let copySourceStats = true;
const studioStatAccess = bindStatAccess(
  $("clone-stats").querySelector("form"), $("stats-fields"), $("stats-reset"), $("stats-save"), $("stats-cancel")
);

function updateStatsButtons(row) {
  const count = row ? Object.keys(row.stats).length : 0;
  $("chk-stats").disabled = !state.inputsEnabled || !canEditStats();
  $("advanced-stats-access").disabled = !state.inputsEnabled || !row;
  $("advanced-stats-access").hidden = canEditStats();
  for (const id of ["nav-stats", "btn-stats"]) {
    const button = $(id);
    button.disabled = !state.inputsEnabled || !row;
    button.querySelector("span").textContent = id === "btn-stats" ? "See stats…" : "Stats of this clone…";
    button.title = row ? (count ? count + " changed" : "") : "Select a clone first";
  }
}

function closeCloneStats() {
  statsEditor = null;
  setModal($("clone-stats"), false);
}

async function openCloneStats() {
  const row = allRows().find((r) => r.id === state.previewRow);
  if (!state.inputsEnabled || !row) return;
  const character = copySourceStats ? row.group.source : row.slot;
  const editor = { row };
  statsEditor = editor;
  $("stats-title").textContent = "Stats for " + $("clone-name").textContent;
  $("stats-note").textContent = "Loading " + sourceName(character) + "'s stats…";
  $("stats-fields").replaceChildren();
  studioStatAccess.open();
  setModal($("clone-stats"), true);
  $("stats-cancel").focus();
  try {
    const { fields } = await invoke("character_stats", { character });
    if (statsEditor !== editor) return;
    for (const field of fields) {
      const { key, label, min, max, value } = field;
      const input = statControl(field, row.stats[key]);
      const controls = [el("span", { className: "lab", textContent: label }), input];
      if (input.tagName !== "SELECT") {
        controls.push(el("small", { className: "hint", textContent: "Now " + value + ", from " + min + " to " + max }));
      }
      $("stats-fields").append(el("label", { className: "field" }, controls));
    }
    $("stats-note").textContent = "An empty field keeps " + sourceName(character) + "'s own value.";
    studioStatAccess.refresh();
  } catch (e) {
    if (statsEditor === editor) $("stats-note").textContent = "The stats could not be read. " + (e.error ?? String(e));
  }
}

function bindCloneStats() {
  for (const id of ["nav-stats", "btn-stats", "advanced-stats-access"]) $(id).addEventListener("click", openCloneStats);
  onStatAccessChange(() => updateStatsButtons(allRows().find(row => row.id === state.previewRow)));
  $("chk-stats").addEventListener("change", () => {
    if (canEditStats() && state.inputsEnabled) copySourceStats = $("chk-stats").checked;
    $("chk-stats").checked = copySourceStats;
    renderRoster();
  });
  $("stats-cancel").addEventListener("click", closeCloneStats);
  $("clone-stats").addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      closeCloneStats();
    }
  });
  $("clone-stats").querySelector("form").addEventListener("submit", (event) => {
    event.preventDefault();
    if (!canEditStats() || !statsEditor || $("stats-save").disabled || !event.target.reportValidity()) return;
    statsEditor.row.stats = readStatOverrides($("stats-fields"));
    closeCloneStats();
    renderRoster();
  });
}

// ---------------------------------------------------------------- painted textures
/** Save the shown source's textures as PNGs into a new "<Name> textures" folder inside `folder`. */
async function exportTextures(g = state.groups[0], folder = null) {
  if (!state.game || state.busy) return null;
  const name = sourceName(g.source);
  if (folder === null) {
    folder = await dialog.open({ title: `Choose where to save ${name}'s textures (a "${name} textures" folder is made there)`, directory: true });
    if (!folder) return null;
  }
  let res;
  try {
    res = await invoke("export_textures", { source: g.source, folder });
  } catch (e) {
    await showError(APP_TITLE, e.error ?? String(e));
    return null;
  }
  state.lastExport = res.folder;
  log(`exported ${res.count} textures of ${name} to ${res.folder}`);
  await showInfo("Textures saved", `Saved ${res.count} pictures of ${name} to\n${res.folder}\n\n`
    + "Paint over them in any paint program. Keep each picture's size and file name. Then choose "
    + "that folder under Look, My own textures. README.txt in the folder has the details.");
  return res;
}

// ---------------------------------------------------------------- Blender
/** Choose a character (default: the block's) and whether to include every animation, then save it
 *  as a .gltf for Blender. `path` skips the save dialog (the self-test). */
async function exportBlender(g = state.groups[0], path = null) {
  if (!state.game || state.busy) return null;
  const box = $("blender"), select = $("blender-source"), all = $("blender-all");
  const go = $("blender-go"), cancelButton = $("blender-cancel"), note = $("blender-note");
  const controls = [select, all, go, cancelButton];
  const reset = () => {
    setModal(box, false);
    for (const c of controls) c.disabled = false;
    go.textContent = "Save as…";
  };
  select.replaceChildren(...state.sources.map((s) => el("option", { value: s.id, textContent: s.name })));
  select.value = String(g.source);
  all.checked = true;
  note.textContent = "One .gltf file with the body, its textures, the skeleton and the animations. Blender opens it.";
  setModal(box, true);
  go.focus();
  const confirmed = await new Promise((resolve) => {
    const close = (v) => {
      document.removeEventListener("keydown", keys, true);
      resolve(v);
    };
    const keys = (e) => {
      if (e.key === "Escape") close(false);
      else if (e.key === "Enter") close(true);
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    document.addEventListener("keydown", keys, true);
    go.onclick = () => close(true);
    cancelButton.onclick = () => close(false);
  });
  const source = Number(select.value), name = sourceName(source);
  if (confirmed && path === null) {
    path = await dialog.save({
      title: `Save ${name} for Blender as`,
      defaultPath: name.replace(/[.\s]+$/, "") + ".gltf",
      filters: [{ name: "glTF 2.0 (Blender: File > Import > glTF 2.0)", extensions: ["gltf"] }],
    });
    if (path && !/\.gltf$/i.test(path)) path += ".gltf";
  }
  if (!confirmed || !path) {
    reset();
    return null;
  }
  for (const c of controls) c.disabled = true;
  go.textContent = "Saving…";
  note.textContent = `Saving ${name}…`;
  let res;
  try {
    res = await invoke("export_gltf", { source, allAnimations: all.checked, path });
  } catch (e) {
    reset();
    await showError(APP_TITLE, e.error ?? String(e));
    return null;
  }
  reset();
  log(`exported ${name} for Blender (${res.animations} animation${res.animations === 1 ? "" : "s"}) to ${res.path}`);
  const closed = showInfo("3D model saved", `Saved ${name} to\n${res.path}\n\n`
    + `${res.bones} bones, ${res.animations} animation${res.animations === 1 ? "" : "s"}.\n\n`
    + "Open in Blender: File > Import > glTF 2.0\n\n"
    + "The file contains the game's models and textures: keep it to yourself.\n\n");
  const guide = el("a", { textContent: "How to play another animation (user guide)", href: "#" });
  guide.addEventListener("click", (e) => {
    e.preventDefault();
    invoke("open_blender_guide");
  });
  $("dialog-text").append(guide);
  await closed;
  return res;
}

async function pickRowTextures(row) {
  const folder = await dialog.open({
    title: "Choose the folder with your painted textures",
    directory: true,
    defaultPath: row.textures || state.lastExport || undefined,
  });
  if (folder) setRowTextures(row, folder);
}

/** A clone row's painted texture folder (null: recolour only), shown by its folder name. */
function setRowTextures(row, folder) {
  row.textures = folder || null;
  row.texturesBox.classList.toggle("set", Boolean(row.textures));
  row.texturesPick.textContent = row.textures ? fileName(row.textures.replace(/[\\/]+$/, "")) : "Choose the folder…";
  row.texturesPick.title = row.textures
    ? `Painted textures from ${row.textures}\nClick to choose another folder.` : "";
  row.texturesClear.hidden = !row.textures;
  if (row.textures) {
    row.painted = row.textures; // offered again after trying a color
    showLook(row, "paint");
  }
  renderRoster();
  if (row.radio.checked) schedulePreview(true);
}

/** The Look part shows the colors or the steps for own textures. `choose`: the user pressed the button,
 *  so a color takes the painted folder off the clone and "My own textures" puts it back on. */
function showLook(row, look, choose = false) {
  row.colourBox.hidden = look !== "colour";
  row.paintBox.hidden = look !== "paint";
  row.lookColour.ariaPressed = String(look === "colour");
  row.lookPaint.ariaPressed = String(look === "paint");
  if (!choose) return;
  if (look === "colour" && row.textures) setRowTextures(row, null);
  else if (look === "paint" && !row.textures && row.painted) setRowTextures(row, row.painted);
}

function sourceChanged(g) {
  const src = Number(g.ui.source.value);
  if (usedElsewhere(g).includes(src)) {
    g.ui.source.value = String(g.source);
    showInfo("Already in this game", `${sourceName(src)} already has clones or is replaced by one. Choose somebody else.`);
    return;
  }
  g.source = src;
  for (const r of g.rows) {
    r.painted = null; // painted for somebody else
    r.paintBox.querySelector("li span").textContent = `Save ${sourceName(src)}'s textures. They are ordinary pictures in a folder.`;
  }
  updateSourceLabels();
  if (state.game) loadSource(g, false);
}

// ---------------------------------------------------------------- preview
/** Ask for a new preview; quick successive changes (dragging the slider) coalesce. */
function schedulePreview(now = false) {
  clearTimeout(state.previewTimer);
  state.previewTimer = setTimeout(requestPreview, now ? 1 : 40);
}

async function requestPreview() {
  const row = allRows().find((r) => r.id === state.previewRow);
  if (!state.game || !row || row.group.infoSource !== row.group.source) return;
  const g = row.group, src = g.source, seq = ++state.previewSeq;
  if (!state.previewed.has(src)) $("preview-caption").textContent = `Loading ${sourceName(src)}'s textures…`;
  const request = { source: src, slot: row.slot, colour: row.colour, keeplum: keeplum(), regions: tickedRegions(g), textures: row.textures, anims: row.anims };
  let res, failure;
  try {
    res = await invoke("preview", { request });
  } catch (e) {
    failure = e.error ?? String(e);
  }
  if (seq !== state.previewSeq) return;     // a newer request is on its way
  const before = $("img-before"), after = $("img-after");
  if (failure) {
    $("preview-caption").textContent = `This clone can't be shown: ${failure}`;
    $("preview-caption").classList.remove("offscreen"); // the reason stands under the stage
    before.hidden = after.hidden = true;
    stage.then((s) => s?.clear("fallback"));
    return;
  }
  state.previewed.add(src);
  stage.then((s) => s?.show(src, res.textures));
  before.src = "data:image/png;base64," + res.before_png;
  after.src = "data:image/png;base64," + res.after_png;
  before.hidden = after.hidden = false;
  before.nextElementSibling.hidden = true;
  $("preview-chip").textContent = sourceName(src);
  $("preview-caption").classList.add("offscreen");
  $("preview-caption").textContent = res.caption;
}

const keeplum = () => Math.round(Number($("keeplum").value) * 100) / 100;

// ---------------------------------------------------------------- advanced
/** "Options" in the bar: the tab with the choices for the new game, and back. */
function toggleAdvanced() {
  setTab($("groups").dataset.tab === "base" ? "clone" : "base");
  document.querySelector(".insp").scrollTop = 0;
}

// ---------------------------------------------------------------- output + run
async function chooseOutput() {
  const cur = $("out-path").value.trim();
  const p = await dialog.save({
    title: "Save the new game as",
    defaultPath: cur || "Mario Superstar Baseball - Clones.iso",
    filters: [{ name: "GameCube disc image", extensions: ["iso"] }],
  });
  if (p) setOutput(p);
  return p;
}

/** Shows where the new game goes, with the file name in view. */
function setOutput(path) {
  const box = $("out-path");
  box.value = box.title = path;
  box.scrollLeft = box.scrollWidth;
}

function makeJob() {
  const [first, ...others] = state.groups;
  const clones = (g, extra) => g.rows.map((r) => {
    const clone = { slot: r.slot, colour: r.colour, ...extra };
    if (r.textures) clone.textures = r.textures;
    if (Object.keys(r.stats).length) clone.stats = { ...r.stats };
    if (r.anims !== null) clone.anims = r.anims;
    return clone;
  });
  return {
    game: $("game-path").value,
    output: $("out-path").value.trim(),
    source: first.source,
    clones: clones(first, {}).concat(...others.map((g) => clones(g, { source: g.source, regions: tickedRegions(g) }))),
    keeplum: keeplum(),
    regions: tickedRegions(first),
    ui_source: $("chk-ui").checked,
    copy_stats: copySourceStats,
    keep_colour_word: $("chk-colour").checked,
    keep_work: $("chk-keep").checked,
  };
}

async function prepareJob() {
  if (!$("out-path").value.trim()) {
    await chooseOutput();
    if (!$("out-path").value.trim()) return null;
  }
  const job = makeJob();
  const invalid = await invoke("validate_job", { job });
  if (invalid) {
    await showError("Not ready yet", invalid.error);
    return null;
  }
  if (!(await invoke("path_exists", { path: job.output }))) return job;
  const answer = await showDialog("Replace the file?", `${fileName(job.output)} already exists. Your own game is a different file and stays as it is.`,
    "Question", "neutral", [["Cancel", "cancel", false], ["Replace it", "replace", false], ["Use another name…", "rename", true]]);
  if (answer === "replace") return job;
  return answer === "rename" && (await chooseOutput()) ? prepareJob() : null;
}

async function create() {
  if (!state.game || state.busy || state.groups.some((g) => g.infoSource !== g.source)) return;
  state.busy = true;
  setEnabled(false);
  try {
    const job = await prepareJob();
    if (!job) {
      finish();
      return;
    }
    state.cancelling = false;
    setPill("Creating the game…", GOLD);
    $("progress-bar").style.width = "0";
    $("progress-label").textContent = "Starting…";
    $("btn-cancel").disabled = false;
    $("run-box").hidden = false;
    $("card-save").classList.add("busy");
    $("btn-cancel").focus();
    log("---- creating " + job.output);
    log("the full log is also saved to " + withSuffix(job.output, ".log"));
    await invoke("create", { job });
  } catch (e) {
    finish();
    setPill("Not created", RED);
    showError("The new game was not created", e.error ?? String(e));
  }
}

function cancel() {
  state.cancelling = true;
  invoke("cancel");
  $("btn-cancel").disabled = true;
  $("progress-label").textContent = "Cancelling…";
}

function finish() {
  state.busy = false;
  $("run-box").hidden = true;
  $("card-save").classList.remove("busy");
  setEnabled(state.game !== null);
  if (document.activeElement === $("btn-cancel")) $("btn-go").focus();
}

async function gameReady(iso, hint, extra = "") {
  const answer = await showDialog("Your new game is ready", `Saved as ${iso}\n\nTo play, open it in Project Rio or Dolphin: File → Open…\n\n${hint}${extra}`,
    "✓", "green", [["Show the file", "show", false], ["Done", true, true]], true);
  if (answer === "show") invoke("show_file", { path: iso });
}

function listenToJob() {
  listen("log", (e) => log(e.payload.line));
  listen("progress", ({ payload: { fraction, label } }) => {
    if (!state.cancelling) $("progress-label").textContent = `${label}… ${Math.trunc(fraction * 100)}%`;
    $("progress-bar").style.width = `${fraction * 100}%`;
  });
  listen("done", ({ payload: { iso, work, hint } }) => {
    finish();
    setPill("Game created", GREEN);
    const extra = work ? `\n\nThe working folder was kept: ${work}` : "";
    gameReady(iso, hint, extra);
  });
  listen("error", ({ payload: { message, cancelled } }) => {
    finish();
    if (cancelled) {
      setPill("Cancelled", GREY);
      log(message);
      return;
    }
    setPill("Not created", RED);
    log("ERROR: " + message);
    showError("The new game was not created", message);
  });
}

// ---------------------------------------------------------------- start
async function main() {
  state.sources = await invoke("sources");
  newGroup(state.sources[0].id);
  setEnabled(false);

  $("btn-iso").addEventListener("click", chooseIso);
  $("btn-dir").addEventListener("click", chooseFolder);
  $("menu-iso").addEventListener("click", chooseIso);
  $("menu-dir").addEventListener("click", chooseFolder);
  $("menu-restart").addEventListener("click", startOver);
  $("btn-group").addEventListener("click", addAnother);
  $("btn-adv").addEventListener("click", toggleAdvanced);
  $("btn-log").addEventListener("click", () => {
    $("log-drawer").hidden = !$("log-drawer").hidden;
    $("btn-log").ariaExpanded = String(!$("log-drawer").hidden);
    $("btn-log").textContent = $("log-drawer").hidden ? "Show the log" : "Hide the log";
    if (!$("log-drawer").hidden) $("log-drawer").scrollIntoView({ block: "nearest" });
  });
  $("btn-enlarge").addEventListener("click", () => setMode("tex"));
  bindCloneStats();
  $("chk-ui").addEventListener("change", () => { $("chk-colour").disabled = !$("chk-ui").checked || state.busy || !state.game; });
  $("keeplum").addEventListener("input", () => {
    $("keeplum-value").textContent = Number($("keeplum").value).toFixed(2);
    schedulePreview();
  });
  stage.then((s) => (stageCtl = s));
  document.addEventListener("contextmenu", showContextMenu);
  const hideMenu = () => ($("ctxmenu").hidden = true);
  addEventListener("pointerdown", (e) => !$("ctxmenu").contains(e.target) && hideMenu(), true);
  addEventListener("blur", (e) => e.target === window && hideMenu()); // the window, not a control inside it
  addEventListener("resize", hideMenu);
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") $("ctxmenu").hidden = true;
    // F5 / Ctrl+R / Cmd+R would reload the window and lose everything: ask first
    if (e.key === "F5" || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "r")) {
      e.preventDefault();
      startOver();
    }
  });
  bindMenu();
  bindHelp();
  const roomy = matchMedia("(min-width: 1180px)"); // below that the names would cover the stage
  const fitDock = () => setDock(roomy.matches && remembered("names") !== "hidden");
  roomy.addEventListener("change", fitDock);
  fitDock();
  setTheme({ gold: "honey" }[remembered("theme")] || remembered("theme") || "night"); // Gold became Honey
  $("btn-tour").addEventListener("click", () => startTour());
  $("theme").addEventListener("change", () => setTheme($("theme").value));
  for (const tab of ["clone", "base"]) $("tab-" + tab).addEventListener("click", () => setTab(tab));
  $("btn-dock").addEventListener("click", () => {
    setDock(!document.body.classList.contains("dock-open"));
    if (roomy.matches) remember("names", document.body.classList.contains("dock-open") ? "shown" : "hidden");
  });
  for (const b of document.querySelectorAll(".modes [data-mode]")) b.addEventListener("click", () => setMode(b.dataset.mode));
  stage.then((s) => {
    if (!s) return;
    const marks = document.querySelectorAll(".turn [data-yaw].gtxt");
    const learned = () => document.querySelector(".stage").classList.add("turned"); // the hint has done its job
    if (remembered("turned")) learned();
    document.querySelector("canvas.model").addEventListener("pointermove", (e) => {
      if (!e.buttons) return;
      learned();
      remember("turned", "yes");
    });
    s.onturn = (yaw) => {
      for (const b of marks) b.classList.toggle("on", Math.abs(yaw - Number(b.dataset.yaw)) < 0.01);
    };
    s.onturn(0);
    for (const b of document.querySelectorAll(".turn [data-yaw]")) b.addEventListener("click", () => s.turn(Number(b.dataset.yaw)));
    for (const b of document.querySelectorAll(".turn [data-turn]")) b.addEventListener("click", () => s.turn(s.yaw + Number(b.dataset.turn)));
    $("btn-spin").addEventListener("click", () => {
      s.spin(!s.spinning);
      $("btn-spin").classList.toggle("on", s.spinning);
      $("btn-spin").ariaPressed = String(s.spinning);
    });
  });
  $("btn-out").addEventListener("click", chooseOutput);
  $("btn-go").addEventListener("click", create);
  $("btn-cancel").addEventListener("click", cancel);
  listenToJob();

  getCurrentWindow().onCloseRequested(async (event) => {
    if (state.busy && !(await askToLose("Quit before the game is finished?", "The new game is still being made.\n\n"
        + "A folder named MSSB-Clone-Maker-work-… stays beside it. You can delete that folder.", "Quit", "Keep going"))) {
      event.preventDefault();
    }
  });

  const options = await invoke("launch_options");
  state.selftest = options.selftest;
  $("feedback").addEventListener("click", () => invoke("open_feedback"));
  if (!options.selftest) checkForUpdate();
  if (options.selftest) {
    await import("./selftest.js").then((m) => m.run(options, { state, makeJob, startLoad, exportTextures, exportBlender, setRowTextures, showInfo, stage }));
  }
}

// ---------------------------------------------------------------- tour
/** A first-time walk through the screen, one part at a time. Shown after the first game loads;
 *  "Show me around" in the menu and the right-click menu shows it again. */
const TOUR = [
  [".rail", "Your clones", "Every copy you make is listed here. Click one to change it. Add more of the same character, or clone somebody else."],
  [".stage", "How it will look", "This is your clone as the game shows it. Drag it to turn it round. Textures shows what it wears, original and new."],
  [".insp", "Make it yours", "Choose who to copy, a new color or your own textures, and whose place the clone takes in the game."],
  [".bar", "Create the new game", "This saves a new game with your clones, usually in about a minute. Your own game is never changed."],
  ["#menu", "Everything else", "Themes, help, another game and this tour are in this menu. A right-click on a clone or on the character works, too."],
];

function startTour(step = 0) {
  const tour = $("tour"), spot = tour.querySelector(".spot"), card = tour.querySelector(".card");
  if (step >= TOUR.length) {
    setModal(tour, false);
    remember("toured", "yes");
    return;
  }
  const [sel, title, text] = TOUR[step], target = document.querySelector(sel);
  if (!target?.getClientRects().length) return startTour(step + 1);
  $("tour-title").textContent = title;
  $("tour-text").textContent = text;
  $("tour-step").textContent = `${step + 1} of ${TOUR.length}`;
  $("tour-next").textContent = step === TOUR.length - 1 ? "Done" : "Next";
  $("tour-skip").hidden = step === TOUR.length - 1;
  $("tour-next").onclick = () => startTour(step + 1);
  $("tour-skip").onclick = () => startTour(TOUR.length);
  setModal(tour, true);
  const r = target.getBoundingClientRect(), pad = 6;
  Object.assign(spot.style, { left: r.left - pad + "px", top: r.top - pad + "px", width: r.width + 2 * pad + "px", height: r.height + 2 * pad + "px" });
  // the card goes beside the part: right of it, else left, else above or below
  const cw = card.offsetWidth, ch = card.offsetHeight, gap = 14;
  let x = r.right + gap, y = r.top;
  if (x + cw > innerWidth - 8) x = r.left - gap - cw;
  if (x < 8) {
    x = Math.min(Math.max(8, r.left), innerWidth - cw - 8);
    y = r.top - gap - ch >= 8 ? r.top - gap - ch : r.bottom + gap;
  }
  Object.assign(card.style, { left: x + "px", top: Math.min(Math.max(8, y), innerHeight - ch - 8) + "px" });
  $("tour-next").focus();
}

/** A remembered preference; storage can be missing or blocked, which only means it's not remembered. */
function remembered(key) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function remember(key, value) {
  try {
    localStorage.setItem(key, value);
  } catch {}
}

// ---------------------------------------------------------------- right-click menus
/** Our own right-click menus instead of the web view's (whose Reload threw the session away).
 *  Text fields keep the system menu for copy and paste. */
function contextItems(target) {
  const ready = state.inputsEnabled && !state.busy;
  const row = allRows().find((r) => r.entry.contains(target) || r.el.contains(target));
  const g = row?.group || state.groups.find((x) => x.ui.roster.contains(target) || x.ui.root.contains(target));
  const s = stageCtl, onModel = s && target.closest(".stage") && document.querySelector(".stage").dataset.mode !== "tex";
  const items = [];
  if (row) {
    items.push([`Remove ${cloneName(row)}`, () => removeRow(row), ready]);
  }
  if (g) {
    const base = sourceName(g.source);
    items.push([`Add a ${base} clone`, () => serial(() => addRow(g)), ready],
      [`Save ${base}'s textures…`, () => exportTextures(g), ready],
      [`Save ${base}'s 3D model…`, () => exportBlender(g), ready]);
    if (state.groups.length > 1) items.push([`Remove ${base} and its clones`, () => removeGroup(g), ready]);
  }
  if (onModel) {
    if (items.length) items.push(null);
    items.push(["Front", () => s.turn(0)], ["Side", () => s.turn(Math.PI / 2)], ["Back", () => s.turn(Math.PI)],
      [s.spinning ? "Stop spinning" : "Spin slowly", () => $("btn-spin").click()]);
  }
  if (target.closest(".stage")) items.push(document.querySelector(".stage").dataset.mode === "tex"
    ? ["Show the character", () => setMode("model")] : ["Show the textures", () => setMode("tex")]);
  if (items.length) items.push(null);
  items.push(["Clone another character…", addAnother, ready], ["Choose another game…", chooseIso, !state.busy], null,
    ["Show me around", () => startTour()], ["Start over…", startOver, !state.busy]);
  return items;
}

function showContextMenu(e) {
  if (e.target.closest("input:not([type=checkbox]):not([type=radio]):not([type=range]), textarea, #log")) return;
  e.preventDefault();
  if (document.querySelector(".modal:not([hidden])")) return;
  const menu = $("ctxmenu");
  menu.replaceChildren(...contextItems(e.target).map((item) => {
    if (!item) return el("hr");
    const [label, act, enabled = true] = item;
    const b = el("button", { textContent: label, disabled: !enabled, role: "menuitem" });
    b.addEventListener("click", () => {
      menu.hidden = true;
      act();
    });
    return b;
  }));
  menu.hidden = false;
  const { width, height } = menu.getBoundingClientRect();
  menu.style.left = Math.min(e.clientX, innerWidth - width - 4) + "px";
  menu.style.top = Math.min(e.clientY, innerHeight - height - 4) + "px";
  menu.querySelector("button:not(:disabled)")?.focus();
}

/** Clears every clone and choice, after asking: what the web view's Reload did without asking. */
async function startOver() {
  if (state.busy) return;
  if (await askToLose("Start over?", "This clears every clone and choice you have made. Your game and everything you saved stay as they are.", "Start over", "Keep my clones")) location.reload();
}

/** The menu closes after a choice, a click elsewhere or Escape. */
function bindMenu() {
  const menu = $("menu");
  addEventListener("pointerdown", (e) => !menu.contains(e.target) && (menu.open = false), true);
  addEventListener("blur", (e) => e.target === window && (menu.open = false));
  menu.addEventListener("click", (e) => {
    if (!e.target.closest("button")) return;
    menu.open = false;
    menu.firstElementChild.focus(); // a window opened from here gives the focus back to the menu
  }, true);
  menu.addEventListener("keydown", (e) => {
    if (e.key !== "Escape" || !menu.open) return;
    menu.open = false;
    menu.firstElementChild.focus();
    e.stopPropagation();
  });
}

/** Version and help: the version and the computer, ready to paste into a report. */
async function bindHelp() {
  const box = $("help-box"), lines = $("help-lines");
  const about = await invoke("about").catch(() => ({ version: "", computer: "" }));
  $("version").textContent = about.version;
  const close = () => {
    document.removeEventListener("keydown", keys, true);
    setModal(box, false);
  };
  const keys = (e) => {
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    close();
  };
  $("help").addEventListener("click", () => {
    const clones = state.groups.filter((g) => g.rows.length).map((g) => `${g.rows.length} ${sourceName(g.source)}`).join(", ");
    lines.textContent = [`Clone Maker ${about.version}`, about.computer, navigator.userAgent,
      `Game: ${state.game ? "USA version, ready" : $("pill").textContent}`, `Clones: ${state.game && clones ? clones : "none"}`].join("\n");
    $("help-copied").textContent = "";
    setModal(box, true);
    $("help-copy").focus();
    document.addEventListener("keydown", keys, true);
  });
  $("help-close").addEventListener("click", close);
  $("help-report").addEventListener("click", () => invoke("open_feedback"));
  $("help-copy").addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(lines.textContent);
    } catch { // no clipboard access in some web views: copy the marked lines
      getSelection().selectAllChildren(lines);
      if (!document.execCommand("copy")) {
        $("help-copied").textContent = "The lines are marked. Press Ctrl+C, or Command+C on a Mac.";
        return;
      }
    }
    $("help-copied").textContent = "Copied. Paste them into your report.";
  });
}

/** The list of clones: slim (faces on their color) or with names. */
function setDock(open) {
  document.body.classList.toggle("dock-open", open);
  $("btn-dock").ariaExpanded = String(open);
  $("btn-dock").title = $("btn-dock").ariaLabel = open ? "Hide the names" : "Show the names";
}

/** The panel shows the selected clone, or its character's files and the options for the new game. */
function setTab(tab) {
  $("groups").dataset.tab = tab;
  $("adv").hidden = tab !== "base";
  $("btn-adv").ariaExpanded = String(tab === "base");
  for (const t of ["clone", "base"]) {
    $("tab-" + t).classList.toggle("on", t === tab);
    $("tab-" + t).ariaSelected = String(t === tab);
  }
}

/** Night (the default), Honey, Ballpark, Light or Strawberry milk; remembered. */
function setTheme(theme) {
  document.documentElement.dataset.theme = $("theme").value = theme;
  remember("theme", theme);
}

/** The stage shows the model, or the before/after textures at full size. */
function setMode(mode) {
  document.querySelector(".stage").dataset.mode = mode;
  for (const b of document.querySelectorAll(".modes [data-mode]")) {
    b.classList.toggle("on", b.dataset.mode === mode);
    b.ariaPressed = String(b.dataset.mode === mode);
  }
}

/** Show a header button when GitHub has a newer release; quietly does nothing offline. */
async function checkForUpdate() {
  const parse = (v) => v.replace(/^v/, "").split(/[.-]/).slice(0, 3).map(Number);
  const newer = (a, b) => { for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return a[i] > b[i]; return false; };
  try {
    const res = await fetch("https://api.github.com/repos/Cjericho4/mssb-modding/releases/latest");
    if (!res.ok) return;
    const tag = (await res.json()).tag_name;
    if (!newer(parse(tag), parse(await window.__TAURI__.app.getVersion()))) return;
    const button = $("update");
    button.textContent = `Get version ${tag.replace(/^v/, "")}`;
    button.title = "Open the download page";
    button.hidden = false;
    button.addEventListener("click", () => invoke("open_releases"));
  } catch {
    // offline or rate-limited: try again next start
  }
}

main();
