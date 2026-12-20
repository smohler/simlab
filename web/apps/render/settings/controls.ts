// One control per registry kind (lib/settings/types.ts), each bound to the params store: it
// writes on edit, passing itself as the origin, and `sync` repaints it from the store when
// someone ELSE moved the value (another view, an import, the lab editor). A control never
// repaints its own edit, which is what would otherwise reset a field mid-keystroke.
import { getValue, lockReason, setValue } from "../../../lib/settings/store.js";
import { valueText } from "../../../lib/settings/summary.js";
import type { Setting } from "../../../lib/settings/types.js";
import { fitNumber } from "../../../lib/settings/registry.js";
import { bindRulePicker, option } from "../widgets/rulepicker.js";
import { dayPlanPicker } from "../widgets/dayplanpicker.js";
import { openSheet } from "../shell/sheets.js";
import { setWorkSource } from "../../../lib/work/expfile.js";
import { distControl, ratioControl } from "./disclosure.js";

export interface Control {
  el: HTMLElement;
  /** Repaint from the store. `origin` is who changed it; a control skips its own edits. */
  sync(origin?: unknown): void;
}

function input(s: Setting): HTMLInputElement {
  const el = document.createElement("input");
  el.type = "number";
  el.className = "num";
  el.setAttribute("aria-label", s.label);
  if (s.step !== undefined) el.step = String(s.step);
  if (s.min !== undefined) el.min = String(s.min);
  if (s.max !== undefined) el.max = String(s.max);
  return el;
}

function locked(el: HTMLInputElement | HTMLSelectElement | HTMLButtonElement, s: Setting): void {
  const why = s.scope === "fixed" ? "Fixed in this version" : lockReason(s.key);
  el.disabled = why !== null;
  el.title = why ?? "";
}

// An optional number shows none as an empty field, and an emptied field writes none.
const numberText = (v: unknown): string => (v === null ? "" : String(v));

function numberControl(s: Setting): Control {
  const el = input(s);
  el.addEventListener("input", () => {
    if (Number.isFinite(el.valueAsNumber)) setValue(s.key, fitNumber(s, el.valueAsNumber), el);
    else if (s.optional && el.value === "") setValue(s.key, null, el);
  });
  // Mid-keystroke the field keeps what was typed; leaving it shows what the store holds.
  el.addEventListener("change", () => (el.value = numberText(getValue(s.key))));
  const sync = (origin?: unknown) => {
    if (origin !== el) el.value = numberText(getValue(s.key));
    locked(el, s);
  };
  return { el, sync };
}

// Three weights, one box each (Single/Long, Multi/Short, Multi/Long), written as one array.
function mixControl(s: Setting): Control {
  const el = document.createElement("span");
  const boxes = ["Single/Long", "Multi/Short", "Multi/Long", "Single/Short"].map((name, i) => {
    const box = input({ ...s, label: `${s.label}: ${name}`, step: 0.5 });
    box.addEventListener("input", () => {
      const now = [...(getValue(s.key) as number[]), 0, 0, 0, 0].slice(0, 4);
      if (Number.isFinite(box.valueAsNumber) && box.valueAsNumber >= 0) now[i] = box.valueAsNumber;
      setValue(s.key, now, box);
    });
    return box;
  });
  el.append(...boxes);
  return { el, sync: (origin) => boxes.forEach((b, i) => origin !== b && (b.value = String((getValue(s.key) as number[])[i] ?? 0))) };
}

function enumControl(s: Setting): Control {
  const el = document.createElement("select");
  el.className = "pick pick-narrow";
  el.setAttribute("aria-label", s.label);
  for (const o of s.options ?? []) el.appendChild(option(o, o));
  el.addEventListener("change", () => setValue(s.key, el.value, el));
  return { el, sync: () => ((el.value = getValue(s.key) as string), locked(el, s)) };
}

// A file is chosen where its kind is brought in: a lab in the Import a lab sheet,
// experiments in the Work sheet's "From a file".
function fileControl(s: Setting): Control {
  const el = document.createElement("button");
  el.type = "button";
  el.className = "btn btn-compact";
  el.addEventListener("click", () => {
    if (s.key === "lab") return openSheet("importlab");
    setWorkSource("file");
    openSheet("work");
  });
  return { el, sync: () => (el.textContent = valueText(getValue(s.key))) };
}

// The rule, and the day plan beside it (widgets/dayplanpicker.ts): one name in the store.
function schedulerControl(): Control {
  const rule = bindRulePicker();
  rule.className = "pick pick-narrow";
  const el = document.createElement("span");
  el.append(rule, ...dayPlanPicker());
  return { el, sync: () => {} };
}

export function controlFor(s: Setting): Control {
  if (s.kind === "distribution") return distControl(s);
  if (s.kind === "ratios") return ratioControl(s);
  if (s.kind === "mix") return mixControl(s);
  if (s.kind === "enum") return enumControl(s);
  if (s.kind === "file") return fileControl(s);
  if (s.kind === "scheduler") return schedulerControl();
  return numberControl(s);
}
