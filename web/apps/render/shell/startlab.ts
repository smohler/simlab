// The lab as the Start view edits it (lib/labsheet/kinds.ts): how many of each kind of instrument,
// on how many benches, mixed or specialized. ONE lab, the editor's: the Start card's "Edit this
// lab" and "Is this your lab?" both change it. On the random layout, benches and arrangement are
// its own settings (`bpa_num`, `dist_balance`); a count makes it a declared lab, as the Lab sheet's
// first edit does. A lab of workcells is edited in the Lab sheet, which keeps its zones.
import { walkable, type Lab } from "../../../lib/labmodel.js";
import { WORK_LAB, balanceOf, everyClass, kindsOf, labForWork, withKinds, type Kind } from "../../../lib/labsheet/kinds.js";
import { labSketch, moreText } from "../../../lib/week/start.js";
import { num, setValue } from "../../../lib/settings/store.js";
import { describe_experiments } from "../../../wasm.js";
import { workSource } from "../../../lib/work/expfile.js";
import { toSubmission } from "../../../lib/work/explist.js";
import { mismatch } from "../../../lib/work/typelab.js";
import { collectParams, readSeed } from "../state.js";
import { button, el } from "../editor/dom.js";
import { currentLab, labDraft, setLab } from "../editor/store.js";
import { classIcon } from "../widgets/classicon.js";
import { listedNow } from "../work/listpane.js";
import { numField } from "../work/stages.js";

/** One bench of the drawing: its name, then a line of icons per class it holds. */
export function benchTile(b: ReturnType<typeof labSketch>["benches"][number]): HTMLElement {
  const box = el("div", "start-bench");
  box.append(el("span", "start-bench-name", b.name));
  for (const line of b.lines) {
    const dots = el("span", "start-dots");
    dots.append(...line.map((id) => classIcon(id)));
    box.appendChild(dots);
  }
  return box;
}

/** Opens the Lab sheet in Exact, for a lab of workcells: handed in by the Start view, which has it. */
let toLabSheet: () => void = () => {};
export function onWorkcells(open: () => void): void {
  toLabSheet = open;
}

const running = () => (workSource() === "list" ? listedNow().filter((e) => !e.off) : []);
const benchesNow = (lab: Lab): number => (labDraft() ? lab.bench.length : num("bpa_num"));
const balanceNow = (lab: Lab): number => (labDraft() ? balanceOf(lab) : num("dist_balance"));

/** Make the lab this, unless it could not run, which is said instead. A lab for the work, once
 * changed, is the person's own. */
function apply(next: Lab, say: (t: string) => void): void {
  const why = walkable(next);
  if (why) return say(`Not changed: ${why}.`);
  say("");
  setLab(next.lab.name === WORK_LAB ? { ...next, lab: { ...next.lab, name: "Your lab" } } : next);
}

/** Benches and arrangement: the random layout's own settings, or the declared lab's benches. */
function arrange(benches: number, balance: number, say: (t: string) => void): void {
  const lab = labDraft();
  if (lab) return apply(withKinds(lab, kindsOf(lab), benches, balance), say);
  setValue("bpa_num", benches);
  setValue("dist_balance", balance);
}

function kindRow(lab: Lab, k: Kind, i: number, say: (t: string) => void): HTMLElement {
  const row = el("label", "lab-kind");
  const set = (n: number) => apply(withKinds(lab, kindsOf(lab).map((x, j) => (j === i ? { ...x, n } : x)).filter((x) => x.n > 0), benchesNow(lab), balanceNow(lab)), say);
  row.append(classIcon(k.id), el("span", "lab-kind-name", k.name), numField(k.n, `${k.name}: how many`, 0, true, set));
  return row;
}

/** The kinds the work uses that the lab lacks, and every class's everyday one, to add. */
function addPick(lab: Lab, say: (t: string) => void): HTMLSelectElement {
  const have = new Set(kindsOf(lab).map((k) => k.name));
  const offer = [...kindsOf(labForWork(running())), ...everyClass()].filter((k) => !have.has(k.name) && have.add(k.name));
  const pick = el("select", "pick");
  pick.setAttribute("aria-label", "Add an instrument");
  pick.append(Object.assign(el("option", "", "+ Add an instrument"), { value: "" }), ...offer.map((k, i) => Object.assign(el("option", "", k.name), { value: String(i) })));
  pick.addEventListener("change", () => pick.value && apply(withKinds(lab, [...kindsOf(lab), { ...offer[Number(pick.value)], n: 1 }], benchesNow(lab), balanceNow(lab)), say));
  return pick;
}

function arrangement(lab: Lab, say: (t: string) => void): HTMLElement[] {
  const benches = el("label", "lab-kind");
  benches.append(el("span", "lab-kind-name", "Benches"), numField(benchesNow(lab), "Benches", 1, true, (n) => arrange(n, balanceNow(lab), say)));
  const spread = el("label", "lab-balance");
  const range = Object.assign(el("input", ""), { type: "range", min: "0", max: "1", step: "0.25", value: String(balanceNow(lab)) });
  range.setAttribute("aria-label", "Mixed or specialized benches");
  range.addEventListener("change", () => arrange(benchesNow(lab), Number(range.value), say));
  spread.append("Mixed", range, "Specialized");
  return [benches, spread];
}

/** The editor: a count per kind, one to add, the benches and how they are arranged; a lab of
 * workcells is sent to the Lab sheet instead. */
export function labEditor(): HTMLElement {
  const box = el("div", "lab-edit");
  const lab = currentLab();
  if (!lab) return box;
  const note = el("p", "sheet-notice");
  const say = (t: string) => (note.textContent = t);
  if (lab.zone?.length) {
    box.append(el("span", "", "This lab has workcells."), button("Edit it in the Lab sheet", () => toLabSheet()));
    return box;
  }
  box.append(...kindsOf(lab).map((k, i) => kindRow(lab, k, i, say)), addPick(lab, say), ...arrangement(lab, say), note);
  return box;
}

/** "Is this your lab?": where it starts from, the lab drawn, the editor, what the work needs that
 * it lacks, and "Show my week". */
export function labView(done: () => void): HTMLElement {
  const box = el("div", "check");
  const lab = currentLab();
  const sketch = labSketch(lab, 20);
  const drawn = el("div", "start-benches lab-benches");
  drawn.append(...sketch.benches.map(benchTile));
  const lacks = el("p", "lab-lacks", mismatch(lab, running()));
  lacks.hidden = !lacks.textContent;
  const next = el("div", "check-next");
  next.append(button("Show my week", done, true));
  box.append(startFrom(), drawn, el("p", "start-more", moreText(sketch.more)), labEditor(), lacks, next);
  return box;
}

/** The lab set up before the Start view replaced it, so "Yours" brings it back. */
let yours: Lab | null = null;
const FROM: [string, string][] = [["yours", "Yours"], ["work", "A lab for this work"], ["random", "Random layout"]];

function fromNow(): string {
  const lab = labDraft();
  return !lab ? "random" : lab.lab.name === WORK_LAB ? "work" : "yours";
}

/** Whether the random layout takes the work: the engine's own check of it there, as a run on it
 * would make. A list read on a class the layout holds none of (a Single/Short plate reader) is refused. */
function randomTakes(): boolean {
  const list = running();
  if (!list.length) return true;
  const out = JSON.parse(describe_experiments(JSON.stringify(collectParams()), toSubmission(list), "", BigInt(readSeed())));
  return !("error" in out);
}

/** Start from your own lab, a lab for this work (a list's only), or the random layout when it takes the work. */
function startFrom(): HTMLElement {
  const now = fromNow();
  if (now === "yours") yours = labDraft();
  const pick = el("select", "pick");
  pick.setAttribute("aria-label", "Start from");
  const offered = FROM.filter(([v]) => (v !== "yours" || yours) && (v !== "work" || running().length) && (v !== "random" || randomTakes()));
  pick.append(...offered.map(([v, t]) => Object.assign(el("option", "", t), { value: v })));
  pick.value = now;
  pick.addEventListener("change", () => setLab(pick.value === "work" ? labForWork(running()) : pick.value === "yours" ? yours : null));
  const box = el("label", "check-field");
  box.append("Start from", pick);
  return box;
}

/** The lab the work will run on, for the check of the work and for "Is this your lab?": with no lab
 * of one's own, or one for the work no one has changed, one for the work as it now is, when it is a
 * list. A lab someone set up or changed is kept, and what it lacks is said. */
export function startLab(): void {
  const lab = labDraft();
  if ((lab && lab.lab.name !== WORK_LAB) || !running().length) return;
  const next = labForWork(running());
  if (JSON.stringify(next) !== JSON.stringify(lab)) setLab(next);
}
