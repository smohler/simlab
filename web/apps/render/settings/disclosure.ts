// The two settings whose value is more than one figure — a distribution, the instrument mix — shown
// as a button that says the value ("Constant, 5 min", "Evenly", "0.2, 0.2, 0.2, 0.2, 0.2")
// and opens to its editor, as the approved All settings shows them. Split out of controls.ts,
// which built them as an always-open editor; the store binding is unchanged.
import { getValue, lockReason, setValue } from "../../../lib/settings/store.js";
import { normalizeRatios, RATIO_LABELS } from "../../../lib/settings/ratios.js";
import { valueFace } from "../../../lib/settings/summary.js";
import { fromDist, meanMinutes } from "../../../lib/labtiming.js";
import type { DistValue, Setting } from "../../../lib/settings/types.js";
import { createDistControl } from "../widgets/distcontrol.js";
import type { Control } from "./controls.js";

// A lock closes the editor and stops it opening: the face still says the value.
function guard(el: HTMLDetailsElement, s: Setting): void {
  const why = lockReason(s.key);
  el.classList.toggle("locked", why !== null);
  el.title = why ?? "";
  if (why !== null) el.open = false;
}

function face(el: HTMLElement, s: Setting): void {
  const summary = el.querySelector("summary");
  if (summary) summary.textContent = valueFace(s, getValue(s.key));
}

// The mean a fresh variant is seeded at: the value's own for a time, the range's middle for a
// count shape (samples_distribution starts from samples_min..max).
function seedMean(s: Setting, v: DistValue | null): number {
  if (v) return meanMinutes(fromDist(v));
  const base = s.key.replace("_distribution", "");
  return ((getValue(`${base}_min`) as number) + (getValue(`${base}_max`) as number)) / 2;
}

export function distControl(s: Setting): Control {
  const el = document.createElement("div");
  el.className = "dist-host";
  const write = (v: DistValue) => {
    setValue(s.key, v.type === "none" ? null : v, el);
    face(el, s);
  };
  const build = () => {
    const v = getValue(s.key) as DistValue | null;
    el.replaceChildren(createDistControl(v ? v.type : "none", seedMean(s, v), v?.params, write, !!s.optional).el);
    face(el, s);
  };
  const sync = (origin?: unknown) => {
    if (origin !== el) build();
    guard(el.firstElementChild as HTMLDetailsElement, s);
  };
  el.addEventListener("toggle", () => guard(el.firstElementChild as HTMLDetailsElement, s), true);
  return { el, sync };
}

function share(s: Setting, label: string): [HTMLLabelElement, HTMLInputElement] {
  const cell = document.createElement("label");
  cell.className = "dist-field";
  const name = document.createElement("span");
  name.className = "dist-field-label";
  name.textContent = label;
  const input = document.createElement("input");
  input.type = "number";
  input.className = "num num-small";
  input.step = "0.05";
  input.min = "0";
  input.max = "1";
  input.setAttribute("aria-label", `${s.label}: ${label}`);
  cell.append(name, input);
  return [cell, input];
}

export function ratioControl(s: Setting): Control {
  const el = document.createElement("details");
  el.className = "dist-control ratio-control";
  const summary = document.createElement("summary");
  summary.className = "dist-summary";
  const fields = document.createElement("div");
  fields.className = "dist-fields";
  const cells = RATIO_LABELS.map((label) => share(s, label));
  fields.append(...cells.map(([cell]) => cell));
  el.append(summary, fields);
  // On `change`, not `input`: normalizing while a share is half-typed would rewrite it.
  fields.addEventListener("change", () => setValue(s.key, normalizeRatios(cells.map(([, c]) => c.valueAsNumber)), el));
  el.addEventListener("toggle", () => guard(el, s));
  // Always repainted, its own edit included: the store holds the NORMALIZED shares.
  const sync = () => {
    const v = getValue(s.key) as number[];
    cells.forEach(([, c], i) => (c.value = v[i].toFixed(2)));
    summary.textContent = valueFace(s, v);
    guard(el, s);
  };
  return { el, sync };
}
