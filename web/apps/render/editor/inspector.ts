// The instrument inspector: a card under the selected instrument's row in the Lab sheet — its name,
// its class (capacity x duration), its bench, and its processing time (its own, or its
// class's default from the params store's class time). Every change is an `edit` on the store, which
// re-runs the simulation; nothing here runs anything itself.
//
// The card is REBUILT only when what it shows changes shape — another instrument, another
// class, a time switched on or off — and never for its own keystrokes, or typing a name
// would rebuild the input under the cursor on every re-run.
import {
  className, classKey, duplicate, instrumentAt, move, nodeIdOf, remove, renameBench, update,
  type Instrument, type Lab, type Ref,
} from "../../../lib/labmodel.js";
import { fromDist, meanMinutes, toDist } from "../../../lib/labtiming.js";
import { classIcon } from "../widgets/classicon.js";
import { createDistControl } from "../widgets/distcontrol.js";
import { classDefault } from "./effective.js";
import { currentLab, edit, onViewChange, refusal, select, selection, setLab } from "./store.js";

const CLASSES = [
  { label: "Storage", capacity: "storage", duration: undefined },
  { label: "Single/Short", capacity: "single", duration: "short" },
  { label: "Single/Long", capacity: "single", duration: "long" },
  { label: "Multi/Short", capacity: "multi", duration: "short" },
  { label: "Multi/Long", capacity: "multi", duration: "long" },
  { label: "Trash", capacity: "trash", duration: undefined },
] as const;

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls: string, text = ""): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  e.className = cls;
  if (text) e.textContent = text;
  return e;
}

function field(label: string, control: HTMLElement): HTMLElement {
  const row = el("label", "lab-field");
  row.append(el("span", "cell-label", label), control);
  return row;
}

function choose(options: string[], value: number, onPick: (i: number) => void): HTMLSelectElement {
  const s = el("select", "apollo-input");
  options.forEach((o, i) => s.add(new Option(o, String(i), false, i === value)));
  s.addEventListener("change", () => onPick(Number(s.value)));
  return s;
}

function typed(value: string, onType: (v: string) => void): HTMLInputElement {
  const i = el("input", "apollo-input");
  i.value = value;
  i.addEventListener("input", () => onType(i.value));
  return i;
}

function classField(ref: Ref, inst: Instrument): HTMLElement {
  const at = CLASSES.findIndex((c) => className(c) === className(inst));
  return field("class", choose(CLASSES.map((c) => c.label), at, (i) =>
    edit((l) => update(l, ref, { capacity: CLASSES[i].capacity, duration: CLASSES[i].duration }))));
}

/** Its type within its class: what a step may require by name. */
function typeField(ref: Ref, inst: Instrument): HTMLElement[] {
  if (inst.capacity === "trash") return [];
  const input = typed(inst.type ?? "", () => {});
  input.placeholder = "any";
  input.addEventListener("change", () => edit((l) => update(l, ref, { type: input.value.trim() })));
  return [field("type", input)];
}

function benchFields(lab: Lab, ref: Ref): HTMLElement[] {
  const names = lab.bench.map((b) => b.name);
  const pick = choose(names, ref.bench, (b) => edit((l) => move(l, ref, b)));
  const rename = typed(names[ref.bench], (v) => {
    const l = currentLab();
    if (l) setLab(renameBench(l, ref.bench, v), selection());
    pick.options[ref.bench].text = v;
  });
  return [field("bench", pick), field("bench name", rename)];
}

function timeFields(ref: Ref, inst: Instrument): HTMLElement[] {
  const key = classKey(inst);
  const fallback = key ? classDefault(key) : { type: "constant", params: { value: 1 } };
  const own = el("input", "lab-check");
  own.type = "checkbox";
  own.checked = inst.processing_time !== undefined;
  own.addEventListener("change", () =>
    edit((l) => update(l, ref, { processing_time: own.checked ? fromDist(fallback) : undefined })));
  const rows = [field("own time", own)];
  if (inst.processing_time === undefined) {
    const mins = meanMinutes(fromDist(fallback)).toFixed(1);
    rows.push(el("p", "lab-hint", `${key ? "class default" : "trash default"} · ${mins} min mean`));
    return rows;
  }
  const d = toDist(inst.processing_time);
  const ctl = createDistControl(d.type, meanMinutes(inst.processing_time), d.params);
  ctl.el.open = true;
  const write = () => edit((l) => update(l, ref, { processing_time: fromDist(ctl.value()) }));
  ctl.el.addEventListener("input", write);
  ctl.el.addEventListener("change", write);
  return [...rows, field("minutes", ctl.el)];
}

function actions(ref: Ref): HTMLElement {
  const row = el("div", "lab-actions");
  const button = (text: string, act: () => void) => {
    const b = el("button", "apollo-btn apollo-btn-secondary", text);
    b.type = "button";
    b.addEventListener("click", act);
    return b;
  };
  row.append(
    button("Duplicate", () => edit((l) => duplicate(l, ref))),
    button("Delete", () => edit((l) => remove(l, ref))),
    button("Close", () => select(null)),
  );
  return row;
}

function build(card: HTMLElement, lab: Lab, ref: Ref, inst: Instrument): void {
  const head = el("div", "lab-head");
  head.append(classIcon(classKey(inst) ?? "tr"), el("span", "section-header", "instrument"), el("span", "lab-id", `#${nodeIdOf(lab, ref)}`));
  const name = field("name", typed(inst.name, (v) => edit((l) => update(l, ref, { name: v }))));
  // The notice right under the head: a refused edit changed nothing, so its reason is the
  // first thing to read, not something below the fold of a scrolled sidebar.
  card.replaceChildren(head, el("p", "lab-notice"), name, classField(ref, inst), ...typeField(ref, inst), ...benchFields(lab, ref),
    ...timeFields(ref, inst), actions(ref));
}

/** What the card shows, as a string: equal means the card already shows it. */
function shape(lab: Lab, ref: Ref, inst: Instrument): string {
  return JSON.stringify([ref, className(inst), inst.processing_time === undefined, lab.bench.length]);
}

/** The card, unplaced: the Lab sheet's Exact table puts it under the selected instrument's row. */
export function mountInspector(): HTMLElement {
  const card = el("aside", "lab-inspector");
  card.hidden = true;
  let shown = "";
  onViewChange(() => {
    const ref = selection();
    const lab = ref && currentLab();
    const inst = lab && ref ? instrumentAt(lab, ref) : undefined;
    card.hidden = !inst;
    if (!lab || !ref || !inst) return void (shown = "");
    const now = shape(lab, ref, inst);
    if (now !== shown) build(card, lab, ref, inst);
    shown = now;
    card.querySelector(".lab-notice")!.textContent = refusal() ?? "";
  });
  return card;
}
