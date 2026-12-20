// The Lab sheet's "Approximate": the random layout's benches, instruments per bench
// and spread, and the classes it draws instruments from — each with its share and its
// time (Single/Short, which shares storage's time, says so). Every control is bound to
// the params store, the same values All settings edits.
//
// While a declared lab is in force these describe a facility that is not the one running, so
// the store holds them locked (labsheet.ts) and a notice offers the way back.
import { setting } from "../../../lib/settings/registry.js";
import { getValue, onStoreChange } from "../../../lib/settings/store.js";
import { CLASS_ROWS, TRASH_MINUTES, classShares } from "../../../lib/labsheet/classes.js";
import { controlFor, type Control } from "../settings/controls.js";
import { type Sync, unitSlider } from "../widgets/unitslider.js";
import { labDraft, onViewChange, setLab } from "./store.js";
import { classIcon } from "../widgets/classicon.js";
import { el, textButton } from "./dom.js";

function field(label: string, control: HTMLElement, cls = "sheet-field"): HTMLLabelElement {
  const f = el("label", cls, label);
  f.appendChild(control);
  return f;
}

function layoutFields(syncs: Map<string, Sync>): HTMLElement {
  const row = el("div", "sheet-fields");
  for (const [key, label] of [["bpa_num", "Benches"], ["ipb_num", "Instruments per bench"]]) {
    const c: Control = controlFor(setting(key)!);
    row.appendChild(field(label, c.el));
    syncs.set(key, c.sync);
  }
  // Spread is a slider here, as the approved sheet draws it; the store holds 0-1.
  const [f, sync] = unitSlider("dist_balance", "Spread", ["Mixed", "Specialized"]);
  row.appendChild(f);
  syncs.set("dist_balance", sync);
  return row;
}

function classRow(i: number, shares: HTMLElement[], syncs: Map<string, Sync>): HTMLElement {
  const c = CLASS_ROWS[i];
  const name = el("span", "class-name");
  name.append(classIcon(c.id), el("span", "", c.name));
  shares[i] = el("span", "class-share");
  const row = el("div", "class-row");
  row.append(name, el("span", "class-job", c.example), shares[i]);
  if (!c.timeKey) row.appendChild(el("span", "class-fixed", `${TRASH_MINUTES} min`));
  else if (syncs.has(c.timeKey)) row.appendChild(el("span", "class-fixed", "Storage's time"));
  else {
    const t = controlFor(setting(c.timeKey)!);
    row.appendChild(t.el);
    syncs.set(c.timeKey, t.sync);
  }
  return row;
}

function declaredNotice(): HTMLElement {
  const p = el("p", "sheet-callout-line", "Your declared lab sets these. ");
  p.appendChild(textButton("Discard edits", () => setLab(null)));
  p.append(" for a random layout.");
  return p;
}

/** The pane. */
export function mountApprox(): HTMLElement {
  const pane = el("div", "sheet-section");
  const syncs = new Map<string, Sync>();
  const notice = declaredNotice();
  const table = el("div", "class-table");
  const shares: HTMLElement[] = [];
  CLASS_ROWS.forEach((_, i) => table.appendChild(classRow(i, shares, syncs)));
  pane.append(notice, layoutFields(syncs), table);
  const paintShares = () => {
    const s = classShares(getValue("node_type_ratios") as number[], labDraft());
    shares.forEach((cell, i) => (cell.textContent = s[i]));
    notice.hidden = !labDraft();
  };
  onStoreChange((keys, origin) => {
    keys.forEach((k) => syncs.get(k)?.(origin));
    if (keys.includes("node_type_ratios")) paintShares();
  });
  onViewChange(paintShares);
  syncs.forEach((sync) => sync());
  paintShares();
  return pane;
}
