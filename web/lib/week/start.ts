// The Start view, as data: what the lab runs and which one, the work shown back, whether there is a
// lab, which answer (what to ask of an answer next is the answer's own: apps/render/shell/startplan.ts
// and startanswer.ts), and the small drawing of the lab on screen in its "Your lab" card. DOM-free so the copy and the
// drawing's shape are testable; apps/render/shell/start.ts builds them.
import { classKey, type Lab } from "../labmodel.js";
import { CLASS_ROWS, exampleName, type ClassId } from "../labsheet/classes.js";
import type { Choice } from "../workflows/choice.js";
import type { ListExperiment } from "../work/explist.js";
import { LABS, ONE } from "../workflows/index.js";
import { SHAPES } from "../workflows/shapes.js";

/** What the lab runs: the first click. It asks which one (`ask`, then a choice that sets the week
 * up), then shows the work back. */
export interface Branch {
  id: "one" | "few" | "many";
  title: string;
  detail: string;
  ask: string;
  choices: readonly Choice[];
}

export const BRANCHES: readonly Branch[] = [
  { id: "one", title: "One experiment, many times", detail: "The same steps, hundreds of times a week.", ask: "Which experiment?", choices: ONE },
  { id: "few", title: "A few different experiments", detail: "Each with its own steps and its own count.", ask: "What kind of lab?", choices: LABS },
  { id: "many", title: "Something different every time", detail: "Drawn at random from the ranges you give.", ask: "What shape is the work?", choices: SHAPES },
];

/** Where the Start list stands: nothing chosen yet, a branch, a branch and its choice; whether
 * the work it set up has been checked ("Close enough"); whether there is a lab, and whether it
 * has been checked too ("Show my week"). */
export interface At {
  branch: Branch | null;
  choice: Choice | null;
  checked?: boolean;
  have?: boolean;
  labChecked?: boolean;
  /** "Not yet": the labs of every size, measured on the Start view. */
  planning?: boolean;
}

export const TOP: At = { branch: null, choice: null };

/** A row's click: move the list on, setting the week up first for a choice. */
export interface Act {
  to: At;
  sets?: Choice;
}

export interface Row {
  title: string;
  tip: string;
  id: string;
  act: Act;
  /** The one experiment a choice sets up, drawn beside its title as plate lanes. */
  preview?: ListExperiment;
}

/** A choice's experiment, when it sets up exactly one. */
const oneOf = (c: Choice): ListExperiment | undefined => (c.setup.kind === "list" && c.setup.list.length === 1 ? c.setup.list[0] : undefined);

/** The list at `at`: its heading, its way back (one level up, `null` at the top) and what it
 * shows: its rows, the work set up to be checked ("work"), or the lab to be checked ("lab"). */
export interface Level {
  heading: string;
  crumb: string;
  up: At | null;
  rows: Row[];
  view: "rows" | "work" | "lab" | "plan" | "have";
}

/** Planning a lab measures the labs of every size; having one, it is shown to be checked. */
function labRows(at: At): Row[] {
  return [
    { title: "Not yet, I'm planning one", tip: "Labs of every size, the same week on each.", id: "plan", act: { to: { ...at, planning: true } } },
    { title: "Yes", tip: "Your lab, to check its instruments and benches.", id: "have", act: { to: { ...at, have: true } } },
  ];
}

export function levelAt(at: At): Level {
  const { branch: b, choice: c } = at;
  if (!b) return { heading: "What does your lab run?", crumb: "", up: null, view: "rows", rows: BRANCHES.map((x) => ({ title: x.title, tip: x.detail, id: x.id, act: { to: { branch: x, choice: null } } })) };
  if (!c) return { heading: b.ask, crumb: `← ${b.title}`, up: TOP, view: "rows", rows: b.choices.map((x) => ({ title: x.title, tip: x.detail, id: `${b.id}-${x.id}`, act: { to: { branch: b, choice: x }, sets: x }, preview: oneOf(x) })) };
  const crumb = `← ${c.title}`, here = { branch: b, choice: c };
  // Whatever the choice set up, a list or a shape, is shown back; then the lab; then the answer.
  if (!at.checked) return { heading: b.id === "one" ? "Is this your experiment?" : "Is this your work?", crumb, up: { branch: b, choice: null }, view: "work", rows: [] };
  if (at.planning) return { heading: "What lab does this work need?", crumb, up: { ...here, checked: true }, view: "plan", rows: [] };
  if (!at.have) return { heading: "Do you have a lab yet?", crumb, up: here, view: "rows", rows: labRows(at) };
  if (!at.labChecked) return { heading: "Is this your lab?", crumb, up: { ...here, checked: true }, view: "lab", rows: [] };
  return { heading: "Your lab, this week", crumb, up: { ...here, checked: true, have: true }, view: "have", rows: [] };
}

export interface KeyRow {
  id: ClassId;
  name: string;
  count: number;
}

export interface BenchSketch {
  name: string;
  /** One line per class the bench holds, in the class table's order; each entry one instrument. */
  lines: ClassId[][];
}

export interface LabSketch {
  benches: BenchSketch[];
  /** Benches past the ones drawn, said under the drawing instead of drawn. */
  more: number;
  /** What each icon is, and how many the lab holds; only the classes it holds. */
  key: KeyRow[];
}

const ORDER: ClassId[] = CLASS_ROWS.map((r) => r.id);

/** More names than this in one class is a list, not a key: it goes back to the class's example. */
const FEW = 4;

/** A class's rows: one per name, numbers aside, when it has a few; else one for the class. */
function rowsOf(id: ClassId, names: string[]): KeyRow[] {
  const counts = new Map<string, number>();
  for (const n of names) {
    const bare = n.replace(/[\s#-]*\d+$/, "").trim();
    counts.set(bare, (counts.get(bare) ?? 0) + 1);
  }
  if (counts.size > FEW || counts.has("")) return [{ id, name: exampleName(id), count: names.length }];
  return [...counts].map(([name, count]) => ({ id, name, count }));
}

function labKey(lab: Lab): KeyRow[] {
  const all = lab.bench.flatMap((b) => b.instruments);
  return ORDER.flatMap((id) => {
    const names = all.filter((i) => (classKey(i) ?? "tr") === id).map((i) => i.name);
    return names.length ? rowsOf(id, names) : [];
  });
}

function sketchBench(bench: Lab["bench"][number]): BenchSketch {
  const ids = bench.instruments.map((i) => classKey(i) ?? "tr");
  const lines = ORDER.map((c) => ids.filter((id) => id === c)).filter((line) => line.length > 0);
  return { name: bench.name, lines };
}

/** The lab drawn bench by bench, each instrument a dot in its class's colour; past `most`
 * benches the rest are counted, so a 12-bench lab does not push the card off the screen. */
export function labSketch(lab: Lab | null, most = 9): LabSketch {
  if (!lab) return { benches: [], more: 0, key: [] };
  return { benches: lab.bench.slice(0, most).map(sketchBench), more: Math.max(0, lab.bench.length - most), key: labKey(lab) };
}

/** "And 3 more benches", under a drawing that stopped early. */
export function moreText(n: number): string {
  return n === 0 ? "" : `+${n} bench${n === 1 ? "" : "es"}`;
}
