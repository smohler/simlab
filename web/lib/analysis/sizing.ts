// "What lab do I need?" and "How much can my lab do?" as the page shows them: the engine's rows
// (crates/analysis/src/sizing/), worded into columns; sizecurve.ts draws them. Figures only; nothing is graded and no row is
// called best. The engine's goal for the week picks which columns come first; it changes no figure,
// so the page offers no switch for it (issue #53: one only swapped the two charts).
import type { Lab } from "../labmodel.js";
import type { Deadlines } from "../types.js";
import { count, minutes, pct } from "../week/sentences.js";
import type { Job } from "./protocol.js";

export type Goal = "throughput" | "time_to_result";

/** What is asked: labs up to `most` instruments, or the lab on hand at rising counts. */
export type Study = { kind: "grow"; job: Job; most: number } | { kind: "load"; job: Job };

export interface Figures {
  experiments: number;
  execution_efficiency: number;
  utilization: number;
  system_efficiency: number;
  finish: number;
  avg_result_time: number;
  p90_result_time: number;
  waiting: number;
  deadlines: Deadlines;
}

export interface Rung {
  instruments: number;
  kinds: { name: string; instruments: number; busy_pct: number }[];
  figures: Figures;
  next: number | null;
  lab: Lab;
}

export type Ended = "nothing_short" | "limit";

export interface GrowRow {
  goal: Goal;
  row: { rung: Rung; next: number[] | null; ended: Ended | null };
}

export interface LoadRow {
  goal: Goal;
  row: { point: { multiple: number; figures: Figures }; of: number };
}

export type StudyRow = GrowRow | LoadRow;

// One unit down a column, so its rows can be read against each other.
const mins = (m: number): string => `${minutes(m)} min`;
const days = (m: number): string => `${(m / 1440).toFixed(1)} days`;

type Column = [string, (f: Figures) => string];

const THROUGHPUT: Column[] = [
  ["Efficiency", (f) => pct(f.execution_efficiency)], ["Utilization", (f) => pct(f.utilization)], ["Balance", (f) => pct(f.system_efficiency)],
  ["Finished", (f) => days(f.finish)],
];
const TIME: Column[] = [
  ["Average", (f) => mins(f.avg_result_time)], ["90% within", (f) => mins(f.p90_result_time)], ["Waiting", (f) => pct(f.waiting)],
];
const DUE: Column = ["On time", (f) => (f.deadlines.with > 0 ? `${count(f.deadlines.met)}/${count(f.deadlines.with)}` : "")];

/** The columns in the goal's order; on time only when some experiment is due. */
export function columns(goal: Goal, figures: readonly Figures[]): Column[] {
  const time = figures.some((f) => f.deadlines.with > 0) ? [...TIME, DUE] : TIME;
  return goal === "throughput" ? [...THROUGHPUT, ...time] : [...time, ...THROUGHPUT];
}

export interface StudyTable {
  head: string[];
  rows: string[][];
}

/** Each lab: its size, its figures, and what it has that the one before it had not. */
export function growTable(rungs: readonly Rung[], goal: Goal): StudyTable {
  const cols = columns(goal, rungs.map((r) => r.figures));
  const added = (i: number): string => {
    const before = rungs[i - 1];
    return before ? (before.kinds[before.next ?? -1]?.name ?? "") : "one of each";
  };
  return {
    head: ["Instruments", ...cols.map(([name]) => name), "Added"],
    rows: rungs.map((r, i) => [count(r.instruments), ...cols.map(([, say]) => say(r.figures)), added(i)]),
  };
}

/** Each count: how many a week, and their figures. */
export function loadTable(figures: readonly Figures[], goal: Goal): StudyTable {
  const cols = columns(goal, figures);
  return { head: ["A week", ...cols.map(([name]) => name)], rows: figures.map((f) => [count(f.experiments), ...cols.map(([, say]) => say(f))]) };
}

/** What a lab holds: "Incubator × 6, 51.7% busy". */
export function holds(r: Rung): string[] {
  return r.kinds.map((k) => `${k.name} × ${count(k.instruments)}, ${pct(k.busy_pct)} busy`);
}

/** Why the list ends where it does. */
export function endedText(ended: Ended, instruments: number): string {
  return ended === "limit" ? `Ends at your limit, ${count(instruments)} instruments.` : `Ends at ${count(instruments)}: no kind was ever all busy with a plate waiting.`;
}
