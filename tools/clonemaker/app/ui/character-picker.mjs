// "Who?": a window with every character's face, used to choose who to clone and whose place a clone takes.
// The faces come from the player's own game (`load_roster_portraits`); without them, initials.
const $ = (id) => document.getElementById(id);
const el = (tag, props = {}, children = []) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...children);
  return e;
};

let faces = [];
const waiting = new Set(); // face boxes drawn before the pictures were there

export const initials = (name) => (name.split(/\s+/).length > 1 ? name.split(/\s+/).map((w) => w[0]).join("").slice(0, 2) : name.slice(0, 2));

/** A character's face from the game, or its initials. Decorative: the name is always beside it. */
export function face(id, name) {
  const box = el("i", { className: "face", ariaHidden: "true" });
  box.dataset.character = id;
  if (faces[id]) box.append(el("img", { alt: "", src: "data:image/png;base64," + faces[id], draggable: false }));
  else {
    box.textContent = initials(name);
    waiting.add(box);
  }
  return box;
}

/** Reads the faces once per window: from this device's copy, else from the opened game. */
export async function loadFaces(path) {
  if (faces.length) return;
  const { invoke } = window.__TAURI__.core;
  try {
    let pngs = await invoke("load_roster_portraits", { sourcePath: null });
    if (pngs?.length !== 54) pngs = await invoke("load_roster_portraits", { sourcePath: path });
    if (pngs?.length !== 54) return;
    faces = pngs;
    for (const box of waiting) {
      const png = faces[box.dataset.character];
      if (png) box.replaceChildren(el("img", { alt: "", src: "data:image/png;base64," + png, draggable: false }));
    }
    waiting.clear();
  } catch (e) {
    console.warn("faces:", e); // the initials stay
  }
}

/** Resolves with the id clicked, or null. `groups`: [{ title, items: [{ id, name, note, used }] }] */
export function pickCharacter({ title, note, groups, current, setModal }) {
  return new Promise((resolve) => {
    const box = $("picker-box"), list = $("picker-list"), find = $("picker-find");
    $("picker-title").textContent = title;
    $("picker-note").textContent = note;
    find.value = "";
    const tiles = [];
    list.replaceChildren(...groups.filter((g) => g.items.length).map((g) => {
      const grid = el("div", { className: "facegrid" }, g.items.map(({ id, name, note: why, used }) => {
        const tile = el("button", { type: "button", className: "facetile", disabled: Boolean(used), title: why || "" },
          [face(id, name), el("span", { textContent: name })]);
        if (used) tile.append(el("small", { textContent: used }));
        tile.dataset.character = id;
        if (id === current) tile.setAttribute("aria-current", "true");
        tile.addEventListener("click", () => close(id));
        tiles.push(tile);
        return tile;
      }));
      return el("section", {}, [...(g.title ? [el("h3", { textContent: g.title })] : []), grid]);
    }), el("p", { className: "none muted", textContent: "No character with that name.", hidden: true }));
    const shown = () => tiles.filter((t) => !t.hidden && !t.disabled);
    find.oninput = () => {
      const want = find.value.trim().toLowerCase();
      for (const t of tiles) {
        const name = t.children[1].textContent;
        t.hidden = !name.toLowerCase().includes(want) && initials(name).toLowerCase() !== want;
      }
      for (const s of list.querySelectorAll("section")) s.hidden = ![...s.querySelectorAll(".facetile")].some((t) => !t.hidden);
      list.querySelector(".none").hidden = tiles.some((t) => !t.hidden);
    };
    const keys = (e) => {
      if (e.key === "Escape") close(null);
      else if (e.key === "Enter" && e.target === find) shown()[0]?.click();
      else if (e.key.startsWith("Arrow") && (e.target !== find || e.key === "ArrowDown")) move(e.key);
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    const move = (key) => {
      const all = shown(), at = all.indexOf(document.activeElement);
      if (at < 0) return all[0]?.focus();
      if (key === "ArrowRight" || key === "ArrowLeft") return all[at + (key === "ArrowRight" ? 1 : -1)]?.focus();
      // up and down: the nearest tile in the next line
      const from = all[at].getBoundingClientRect(), down = key === "ArrowDown";
      const others = all.map((t) => [t, t.getBoundingClientRect()]).filter(([, r]) => (down ? r.top > from.top + 4 : r.top < from.top - 4));
      if (!others.length) return down ? undefined : find.focus();
      const row = down ? Math.min(...others.map(([, r]) => r.top)) : Math.max(...others.map(([, r]) => r.top));
      others.filter(([, r]) => Math.abs(r.top - row) < 4)
        .sort(([, a], [, b]) => Math.abs(a.left - from.left) - Math.abs(b.left - from.left))[0][0].focus();
    };
    const close = (id) => {
      document.removeEventListener("keydown", keys, true);
      setModal(box, false);
      resolve(id);
    };
    document.addEventListener("keydown", keys, true);
    $("picker-cancel").onclick = () => close(null);
    setModal(box, true);
    list.scrollTop = 0;
    (tiles.find((t) => t.hasAttribute("aria-current") && !t.disabled) || shown()[0] || find).focus();
  });
}
