// One experiment's stages (lib/work/explist.ts) as tiles: a column per stage, its steps stacked, the
// measurement last. Under them, when the work splits, the graph the engine will run, drawn as the
// random week's are (graphs.ts).
import { CLASS_NAME, READ_CLASSES, READ_NAME, STEP_CLASSES, addBeside, chained, platesText, readClass, readPlates, removeStep, type ListExperiment, type ListStep, type ReadClass, type StepClass } from "../../../lib/work/explist.js";
import { layoutDag } from "../../../lib/work/daglayout.js";
import { minutesText, minutesTitle, readMinutes } from "../../../lib/work/stepmins.js";
import { fromDist, meanMinutes, toDist } from "../../../lib/labtiming.js";
import type { Timing } from "../../../lib/labmodel.js";
import { createDistControl } from "../widgets/distcontrol.js";
import { button, el } from "../editor/dom.js";
import { classIcon } from "../widgets/classicon.js";
import { drawing } from "./graphs.js";

/** What an edit does next: `value` re-runs the week, `shape` redraws the cards first. */
export interface Edits {
  value(): void;
  shape(act: () => void): void;
}

export function textField(value: string, label: string, cls: string, write: (v: string) => void): HTMLInputElement {
  const i = el("input", cls);
  i.value = value;
  i.setAttribute("aria-label", label);
  i.addEventListener("change", () => write(i.value));
  return i;
}

export function numField(value: number, label: string, min: number, whole: boolean, write: (v: number) => void): HTMLInputElement {
  const i = el("input", "num exp-num");
  i.type = "number";
  i.min = String(min);
  i.step = whole ? "1" : "any";
  i.value = String(value);
  i.setAttribute("aria-label", label);
  i.addEventListener("change", () => {
    const v = Number.isFinite(i.valueAsNumber) ? Math.max(min, i.valueAsNumber) : min;
    i.value = String(whole ? Math.round(v) : v);
    write(Number(i.value));
  });
  return i;
}

export function cross(label: string, act: () => void): HTMLButtonElement {
  const b = el("button", "exp-cross", "×");
  b.type = "button";
  b.setAttribute("aria-label", label);
  b.addEventListener("click", act);
  return b;
}

function classPick(s: ListStep, edits: Edits): HTMLSelectElement {
  const pick = el("select", "exp-class");
  pick.setAttribute("aria-label", `${s.name}: class`);
  for (const c of STEP_CLASSES) pick.add(new Option(CLASS_NAME[c], c, false, c === s.cls));
  pick.addEventListener("change", () => edits.shape(() => (s.cls = pick.value as StepClass)));
  return pick;
}

/** Which plates the step takes; what names none of them goes back to what it was. */
function platesField(e: ListExperiment, s: ListStep, edits: Edits): HTMLElement {
  const row = el("label", "exp-mins");
  const field = textField(platesText(s, e.plates), `${s.name}: plates`, "cell exp-plates", (v) => {
    const plates = readPlates(v, e.plates);
    edits.shape(() => plates !== undefined && (s.plates = plates));
  });
  row.append("plates", field);
  return row;
}

function minutes(s: { name: string; minutes: number }, edits: Edits): HTMLElement {
  const mins = el("span", "exp-mins");
  mins.append(numField(s.minutes, `${s.name}: minutes`, 0, false, (v) => ((s.minutes = v), edits.value())), "min");
  return mins;
}

/** A step's minutes: typed as a number, a range or a spread (stepmins.ts), or set to any family
 * through the distribution control that "~" opens under it. What the field cannot read reverts. */
function stepMinutes(s: ListStep, edits: Edits): HTMLElement {
  const box = el("div", "exp-time");
  const mins = el("span", "exp-mins");
  const field = textField("", `${s.name}: minutes, a number or a range`, "cell exp-range", (v) => set(readMinutes(v) ?? s.minutes));
  const more = el("button", "exp-dist-btn", "~");
  more.type = "button";
  more.setAttribute("aria-label", `${s.name}: minutes as a distribution`);
  more.setAttribute("aria-expanded", "false");
  const holder = el("div", "exp-dist");
  holder.hidden = true;
  const show = (t: Timing): void => {
    field.value = minutesText(t);
    field.title = minutesTitle(t);
  };
  const set = (t: Timing): void => {
    show(t);
    if (JSON.stringify(t) === JSON.stringify(s.minutes)) return;
    s.minutes = t;
    edits.value();
  };
  more.addEventListener("click", () => {
    holder.hidden = !holder.hidden;
    more.setAttribute("aria-expanded", String(!holder.hidden));
    if (!holder.hidden) holder.replaceChildren(distFor(s.minutes, set));
  });
  show(s.minutes);
  mins.append(field, "min", more);
  box.append(mins, holder);
  return box;
}

function distFor(t: Timing, set: (t: Timing) => void): HTMLElement {
  const d = toDist(t);
  const ctl = createDistControl(d.type, meanMinutes(t), d.params, (v) => set(fromDist(v)));
  (ctl.el as HTMLDetailsElement).open = true;
  return ctl.el;
}

/** A tile's name and instrument type, in fields. */
function named(s: { name: string; type: string }, icon: SVGSVGElement, edits: Edits): [HTMLElement, HTMLElement] {
  const head = el("span", "exp-step-head");
  head.append(icon, textField(s.name, "Step name", "cell exp-step-name", (v) => ((s.name = v), edits.value())));
  return [head, textField(s.type, `${s.name}: instrument type`, "cell exp-instrument", (v) => ((s.type = v), edits.value()))];
}

function stepTile(e: ListExperiment, k: number, i: number, edits: Edits): HTMLElement {
  const s = e.stages[k][i];
  const tile = el("div", "exp-step");
  const [head, instrument] = named(s, classIcon(s.cls), edits);
  if (e.stages.flat().length > 1) head.append(cross(`Remove ${s.name}`, () => edits.shape(() => removeStep(e, k, i))));
  tile.append(head, instrument, classPick(s, edits), stepMinutes(s, edits));
  if (e.plates > 1) tile.append(platesField(e, s, edits));
  return tile;
}

/** The measurement's class: a reader of one plate at a time, or one loaded with several. */
function readPick(e: ListExperiment, edits: Edits): HTMLSelectElement {
  const pick = el("select", "exp-class");
  pick.setAttribute("aria-label", `${e.read.name}: class`);
  for (const c of READ_CLASSES) pick.add(new Option(READ_NAME[c], c, false, c === readClass(e.read)));
  pick.addEventListener("change", () => edits.shape(() => (e.read.cls = pick.value as ReadClass)));
  return pick;
}

function readTile(e: ListExperiment, edits: Edits): HTMLElement {
  const tile = el("div", "exp-step");
  tile.append(...named(e.read, classIcon(readClass(e.read)), edits), readPick(e, edits), minutes(e.read, edits));
  return tile;
}

function plus(text: string, says: string, act: () => void): HTMLButtonElement {
  const b = button(text, act);
  b.title = says;
  b.setAttribute("aria-label", says);
  return b;
}

function stage(e: ListExperiment, k: number, edits: Edits): HTMLElement {
  const col = el("div", "exp-stage");
  col.append(...e.stages[k].map((_, i) => stepTile(e, k, i, edits)), plus("+ Parallel", "Add a step beside this one", () => edits.shape(() => addBeside(e, k))));
  return col;
}

function addStage(e: ListExperiment): void {
  const before = e.stages[e.stages.length - 1][0];
  e.stages.push([{ ...before, name: "Step", plates: null }]);
}

/** The graph it makes, when it is more than one step after another. */
function graph(e: ListExperiment): HTMLElement[] {
  if (e.stages.every((g) => g.length === 1)) return [];
  const steps = chained(e).map((c) => ({ class: CLASS_NAME[c.step.cls], samples: c.samples, deps: c.deps }));
  const box = el("div", "dag-scroll");
  box.appendChild(drawing(layoutDag({ samples: e.plates, rounds: e.stages.length, steps })));
  return [box];
}

export function stages(e: ListExperiment, edits: Edits): HTMLElement[] {
  const row = el("div", "exp-steps");
  e.stages.forEach((_, k) => row.append(...(k ? [el("span", "exp-arrow", "→")] : []), stage(e, k, edits)));
  row.append(plus("+", "Add a step", () => edits.shape(() => addStage(e))), readTile(e, edits));
  return [row, ...graph(e)];
}
