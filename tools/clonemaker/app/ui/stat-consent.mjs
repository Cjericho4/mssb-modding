// Both editors share this flag for the current window. It never belongs to a team or draft.
let enabled = false;
const changes = new EventTarget();

export function canEditStats() {
  return enabled;
}

export function onStatAccessChange(listener) {
  changes.addEventListener("change", listener);
}

function setAccess(value) {
  enabled = value;
  changes.dispatchEvent(new Event("change"));
}

// Numeric stat ranges come from the same schema the core uses on import.
export function statControl({key, min, max, value}, override) {
  const saved = String(override ?? "");
  if (key === "magical_catch") {
    const select = document.createElement("select");
    select.name = key;
    const inherited = value === undefined ? "Inherit" : "Inherit (" + (value ? "on" : "off") + ")";
    for (const [label, setting] of [[inherited, ""], ["On", "1"], ["Off", "0"]]) {
      select.add(new Option(label, setting, setting === saved, setting === saved));
    }
    return select;
  }
  const input = document.createElement("input");
  return Object.assign(input, {type: "number", name: key, min, max, step: 1,
    placeholder: String(value ?? "Original"), defaultValue: saved});
}

export function readStatOverrides(fields) {
  const edits = {};
  for (const control of fields.querySelectorAll("input, select")) {
    if (control.value !== "") edits[control.name] = Number(control.value);
  }
  return edits;
}

export function bindStatAccess(form, fields, reset, apply, close) {
  const panel = form.querySelector(".stat-consent");
  panel.append(document.getElementById("stat-consent-controls").content.cloneNode(true));
  const locked = panel.querySelector(".stat-locked");
  const unlocked = panel.querySelector(".stat-unlocked");
  const acknowledge = panel.querySelector(".stat-acknowledge");
  const enable = panel.querySelector(".stat-enable");
  const lock = panel.querySelector(".stat-lock");

  function refresh() {
    const inputs = [...fields.querySelectorAll("input, select")];
    const dirty = inputs.some(input => input.tagName === "SELECT"
      ? !input.selectedOptions[0]?.defaultSelected
      : input.value !== input.defaultValue);
    for (const input of inputs) {
      if (input.tagName === "SELECT") input.disabled = !enabled;
      else input.readOnly = !enabled;
    }
    reset.disabled = apply.disabled = !enabled || !inputs.length;
    close.textContent = enabled ? "Cancel" : "Close";
    locked.hidden = enabled;
    unlocked.hidden = !enabled;
    enable.disabled = !acknowledge.checked || !inputs.length;
    lock.disabled = dirty;
    lock.title = dirty ? "Apply your edits or cancel them before locking." : "";
  }

  acknowledge.addEventListener("change", refresh);
  enable.addEventListener("click", () => {
    if (!enabled && acknowledge.checked && fields.childElementCount) {
      setAccess(true);
      fields.querySelector("input, select")?.focus();
    }
  });
  lock.addEventListener("click", () => {
    if (lock.disabled) return;
    setAccess(false);
    acknowledge.focus();
  });
  reset.addEventListener("click", () => {
    if (!enabled || reset.disabled) return;
    for (const input of fields.querySelectorAll("input, select")) input.value = "";
    refresh();
  });
  fields.addEventListener("input", refresh);

  // Visiting a different editor or locking always requires a fresh acknowledgement.
  function open() {
    acknowledge.checked = false;
    refresh();
  }
  onStatAccessChange(open);
  return {open, refresh};
}
