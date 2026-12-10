// The scheduling-rule picker: all 29 rules, grouped Basic/Priority/Timing/Advanced as the Rust
// registry groups them, shown by their plain names, bound to the params store's
// `scheduler_type`. The Lab view's Rules section and All settings each hold one; both follow
// the store, so picking in one moves the other. Each option's title, and the note beside the
// Lab view's picker, say what the rule does (`ruleLabel`). An old name a params.json may hold
// (`greedy`, `critical`) is read as the rule it is now, so the store only ever holds an offered rule.
import { SCHEDULER_GROUPS, ruleLabel, ruleName } from "../../../lib/settings/schedulers.js";
import { getValue, lockReason, onStoreChange, setValue } from "../../../lib/settings/store.js";

const KEY = "scheduler_type";

function group(label: string, names: readonly string[]): HTMLOptGroupElement {
  const g = document.createElement("optgroup");
  g.label = label;
  for (const n of names) {
    const o = option(ruleName(n), n);
    o.title = ruleLabel(n);
    g.appendChild(o);
  }
  return g;
}

function sync(sel: HTMLSelectElement): void {
  const held = getValue(KEY) as string;
  sel.value = held;
  const why = lockReason(KEY);
  sel.disabled = why !== null;
  sel.title = why ?? "";
}

/** Fill `sel` (or a new select) with the 29 rules and bind it to the store. */
export function bindRulePicker(sel: HTMLSelectElement = document.createElement("select")): HTMLSelectElement {
  sel.replaceChildren(...Object.entries(SCHEDULER_GROUPS).map(([label, names]) => group(label, names)));
  sel.addEventListener("change", () => setValue(KEY, sel.value, sel));
  onStoreChange((keys) => {
    if (keys.includes(KEY)) sync(sel);
  });
  sync(sel);
  return sel;
}

/** Keep `note` saying what the rule in use does. */
export function bindRuleNote(note: HTMLElement): void {
  const paint = (): void => void (note.textContent = ruleLabel(getValue(KEY) as string));
  onStoreChange((keys) => keys.includes(KEY) && paint());
  paint();
}

/** An `<option>`; built by hand because `new Option` is missing from some DOMs (happy-dom). */
export function option(text: string, value: string): HTMLOptionElement {
  const o = document.createElement("option");
  o.value = value;
  o.textContent = text;
  return o;
}
