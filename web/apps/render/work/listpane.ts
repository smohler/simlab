// The Work sheet's "Experiments": the week as named experiments with counts (lib/work/explist.ts),
// each a card with its stages in a row (stages.ts). Every edit is written as an experiment file, checked by the
// engine exactly as a run would check it, and becomes the week; a refusal is the engine's own
// sentence and changes nothing on screen but the notice.
//
// A card is rebuilt only when its shape changes (a step or an experiment added or removed, a class
// changed); a value is committed where it stands, so typing never loses its field.
import { describe_experiments } from "../../../wasm.js";
import { copyOf, EXAMPLES, listSummary, nextExample, toSubmission, type ListExperiment } from "../../../lib/work/explist.js";
import { LIST_FILE, onWorkChange, setListFile, setWorkSource, workSource } from "../../../lib/work/expfile.js";
import { mismatch, typeLab } from "../../../lib/work/typelab.js";
import { zonesOf } from "../../../lib/labsheet/zones.js";
import { button, el } from "../editor/dom.js";
import { currentLab, onViewChange, setLab } from "../editor/store.js";
import { collectParams, onRunApplied, readSeed } from "../state.js";
import { labJson } from "./filepane.js";
import { cross, numField, stages, textField, type Edits } from "./stages.js";

const list: ListExperiment[] = [copyOf(EXAMPLES[0])];
/** Someone has written in it: from then on nothing but them changes it. */
let touched = false;
/** The experiments that run: the week is never left with none, so the last one cannot go off. */
const running = (): ListExperiment[] => list.filter((e) => !e.off);
let say: (t: string) => void = () => {};
let rebuild: () => void = () => {};

let paintLine: () => void = () => {};

/** The lab changed under the list: a type it no longer has is said, one it now has is cleared. */
let checked = "";
function recheck(): void {
  const lab = labJson();
  if (lab === checked) return;
  commit();
}

/** Hand the list to the engine; in force at once when it passes. */
function commit(): void {
  checked = labJson();
  paintLine();
  const text = toSubmission(list);
  const out = JSON.parse(describe_experiments(JSON.stringify(collectParams()), text, labJson(), BigInt(readSeed())));
  // A type the lab lacks is said above the cards, with what to do about it.
  if ("error" in out) return say(mismatch(currentLab(), running()) ? "" : out.error);
  say("");
  setListFile({ name: LIST_FILE, text, described: out }, listSummary(list));
}

function edited(): void {
  touched = true;
  commit();
}

/** A change that alters what cards there are. */
function reshape(act: () => void): void {
  act();
  rebuild();
  edited();
}

/** The week becomes the list: these experiments, or what someone has already written. */
export function startList(chosen: readonly ListExperiment[]): void {
  if (!touched) {
    list.splice(0, list.length, ...chosen.map(copyOf));
    rebuild();
  }
  if (workSource() === "list") return commit();
  setWorkSource("list");
}

const edits: Edits = { value: edited, shape: reshape };

/** The experiments in force, for the Start view's check; it changes nothing but through `setCount`. */
export function listedNow(): readonly ListExperiment[] {
  return list;
}

/** How many of one a week, set from the Start view: written in, so a later choice keeps it. */
export function setCount(i: number, n: number): void {
  list[i].count = n;
  rebuild();
  edited();
}

export const canSwitchOff = (i: number): boolean => !!list[i] && (list[i].off || running().length > 1);

/** Switch one on or off; off keeps it in the list and out of the week. */
export function setOn(i: number, on: boolean): void {
  if (!on && !canSwitchOff(i)) return;
  reshape(() => (list[i].off = !on || undefined));
}

/** Add one, a copy, to the list and the week. */
export function addExperiment(e: ListExperiment): void {
  reshape(() => list.push(copyOf(e)));
}

function card(e: ListExperiment, i: number): HTMLElement {
  const box = el("section", e.off ? "exp-card exp-card-off" : "exp-card");
  box.setAttribute("aria-label", e.name);
  const head = el("div", "exp-head");
  const pair = (field: HTMLElement, unit: string): HTMLElement => {
    const p = el("label", "exp-pair");
    p.append(field, unit);
    return p;
  };
  head.append(textField(e.name, "Experiment name", "cell exp-name", (v) => ((e.name = v), edited())), "×",
    pair(numField(e.count, "How many a week", 1, true, (v) => ((e.count = v), edited())), "a week"),
    pair(numField(e.plates, "Plates", 1, true, (v) => reshape(() => (e.plates = v))), "plates"),
    pair(numField(e.dueHours, "Due within hours, 0 for no due time", 0, false, (v) => ((e.dueHours = v), edited())), "h to result"));
  head.append(...zonePick(e), runs(i));
  box.append(head, ...stages(e, edits));
  if (list.length > 1) box.append(cross(`Remove ${e.name}`, () => reshape(() => list.splice(i, 1))));
  return box;
}

/** Whether it runs this week; the last one running cannot be switched off. */
function runs(i: number): HTMLLabelElement {
  const box = el("label", "exp-runs");
  const tick = el("input", "");
  tick.type = "checkbox";
  tick.checked = !list[i].off;
  tick.disabled = !canSwitchOff(i);
  tick.setAttribute("aria-label", `${list[i].name} runs`);
  tick.addEventListener("change", () => setOn(i, tick.checked));
  box.append(tick, "runs");
  return box;
}

/** The lab's workcell zones, by name. */
function labZones(): string[] {
  const lab = currentLab();
  return lab ? zonesOf(lab).map((z) => z.name) : [];
}

/** Which zone it runs in, offered once the lab has zones (or it names one the lab has lost). */
function zonePick(e: ListExperiment): HTMLElement[] {
  const names = labZones();
  if (e.zone && !names.includes(e.zone)) names.push(e.zone);
  if (!names.length) return [];
  const pick = el("select", "exp-zone");
  pick.setAttribute("aria-label", `${e.name}: zone`);
  pick.add(new Option("any zone", "", false, !e.zone));
  for (const n of names) pick.add(new Option(n, n, false, n === e.zone));
  pick.addEventListener("change", () => ((e.zone = pick.value || undefined), edited()));
  return [pick];
}

/** The cards again when the lab's zones change, so each offers the zones there are. */
let zonesShown = "";
function rezone(): void {
  const now = labZones().join("\u0000");
  if (now !== zonesShown) ((zonesShown = now), rebuild());
}

/** When several types share a class and the lab's instruments do not say which they are, any serves
 * any: say so, and offer to make them; the same for a type the lab has none of. */
function typesLine(): [HTMLElement, () => void] {
  const line = el("div", "exp-types");
  const why = el("span", "sheet-notice");
  const give = button("Give my lab these instruments", () => {
    const lab = currentLab();
    const out = lab && typeLab(lab, running());
    if (!out) return;
    if ("refused" in out) return void (why.textContent = `One class ${out.refused}.`);
    setLab(out);
  }, true);
  const says = el("span", "");
  line.append(says, give, why);
  return [line, () => {
    says.textContent = mismatch(currentLab(), running());
    line.hidden = !says.textContent;
    why.textContent = "";
  }];
}

/** The pane's cards and its "Add an experiment". */
export function mountList(): HTMLElement {
  const pane = el("div", "exp-list");
  const notice = el("p", "sheet-notice");
  const cards = el("div", "exp-cards");
  say = (t) => (notice.textContent = t);
  rebuild = () => cards.replaceChildren(...list.map(card));
  const add = el("span", "");
  add.appendChild(button("Add an experiment", () => reshape(() => list.push(nextExample(list)))));
  const [types, paintTypes] = typesLine();
  paintLine = paintTypes;
  pane.append(notice, types, cards, add);
  rebuild();
  onViewChange(() => (paintTypes(), rezone(), workSource() === "list" && recheck()));
  onRunApplied(paintTypes);
  // Chosen for the first time, or again: what is on screen is what runs.
  let on = false;
  onWorkChange(() => {
    const now = workSource() === "list";
    if (now && !on) ((on = true), commit());
    on = now;
  });
  return pane;
}
