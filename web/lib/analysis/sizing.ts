// "What lab do I need?" and "How much can my lab do?" as the page shows them: the engine's rows
// (crates/analysis/src/sizing/), worded into columns; sizecurve.ts draws them. Figures only; nothing is graded and no row is
// called best. The engine's goal for the week picks which columns come first; it changes no figure,
// so the page offers no switch for it (issue #53: one only swapped the two charts).
import type { Lab } from "../labmodel.js";
import type { Deadlines } from "../types.js";
import { count, minutes, pct } from "../week/sentences.js";
import type { Job } from "./protocol.js";

export type Goal = "throughput" | "time_to_result";

/** What is asked: labs up to `most` instruments (ending at the first on time, with `until`), the lab on hand with 1, 2, ... copies of one of
 * its zones (`zone_step`), or the lab on hand at rising counts. */
export type Study = { kind: "grow"; job: Job; most: number; until?: "on-time" } | { kind: "zone"; job: Job; zone: string; most: number } | { kind: "load"; job: Job };

export interface Figures {
  experiments: number;
  execution_efficiency: number;
  utilization: number;
  system_efficiency: number;
  finish: number;
  avg_result_time: number;
  p90_result_time: number;
  waiting: number;
  /** Of the average, the minutes spent with the lab closed and none of its plates at work. */
  closed_wait: number;
  deadlines: Deadlines;
}

export interface Rung {
  instruments: number;
  kinds: { name: string; instruments: number; busy_pct: number }[];
  figures: Figures;
  next: number | null;
  lab: Lab;
}

export type Ended = "nothing_short" | "limit" | "on_time";

export interface GrowRow {
  goal: Goal;
  row: { rung: Rung; next: number[] | null; ended: Ended | null };
}

/** One instrument type and its busy share, 0-100 (`sizing::Busy`). */
export interface Busy {
  name: string;
  busy_pct: number;
}

/** The lab at one count (`load::Point`): its figures, its busiest type, and the types it was short of. */
export interface Point {
  multiple: number;
  figures: Figures;
  busiest: Busy | null;
  short: Busy[];
}

/** `window` is the engine's name for the span the arrivals were drawn over ("a week", "in 14.0
 * days"); `timed`, how entries at a fixed minute were scaled, when the file has any. */
export interface LoadRow {
  goal: Goal;
  row: { point: Point; of: number; window: string; timed: string | null };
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

/** Each copy count of a zone: its copies, its figures, and the instruments the lab then holds. */
export function zoneTable(rungs: readonly Rung[], goal: Goal): StudyTable {
  const cols = columns(goal, rungs.map((r) => r.figures));
  return {
    head: ["Copies", ...cols.map(([name]) => name), "Instruments"],
    rows: rungs.map((r) => [count(copiesOf(r)), ...cols.map(([, say]) => say(r.figures)), count(r.instruments)]),
  };
}

/** A zone's row holds one kind, the zone, and its instruments are the copies. */
export const copiesOf = (r: Rung): number => r.kinds[0]?.instruments ?? 0;

/** "Incubator 93.1%": the type with the greatest busy share. A measure, not a verdict. */
const busiestText = (p: Point): string => (p.busiest ? `${p.busiest.name} ${pct(p.busiest.busy_pct)}` : "");

/** The types short, busiest first: all of them, or the first `most` and how many more. */
function shortText(short: readonly Busy[], most = Infinity): string {
  if (!short.length) return "none";
  const names = short.slice(0, most).map((b) => b.name).join(", ");
  return short.length > most ? `${names} +${short.length - most}` : names;
}

/** What the two type columns are, opened on click beside the charts. */
export const TYPES_NOTE = "Busiest: the type with the greatest busy share at that count. Short of: each type all of whose instruments were occupied while a plate waited for one.";

/** The window as a column's head: "A week", "In 14.0 days". */
const windowHead = (window: string): string => (window ? `${window[0].toUpperCase()}${window.slice(1)}` : "Experiments");

/** Each count: how many in `window`, their figures, the busiest type and the types short. `most`
 * shortens the list of types short, for the figures read beside the charts. */
export function loadTable(points: readonly Point[], goal: Goal, window: string, most = Infinity): StudyTable {
  const cols = columns(goal, points.map((p) => p.figures));
  return {
    head: [windowHead(window), ...cols.map(([name]) => name), "Busiest", "Short of"],
    rows: points.map((p) => [count(p.figures.experiments), ...cols.map(([, say]) => say(p.figures)), busiestText(p), shortText(p.short, most)]),
  };
}

/** What a lab holds: "Incubator × 6, 51.7% busy". */
export function holds(r: Rung): string[] {
  return r.kinds.map((k) => `${k.name} × ${count(k.instruments)}, ${pct(k.busy_pct)} busy`);
}

/** Why the list ends where it does. */
export function endedText(ended: Ended, instruments: number): string {
  if (ended === "on_time") return `Ends at ${count(instruments)}: every due time met.`;
  return ended === "limit" ? `Ends at your limit, ${count(instruments)} instruments.` : `Ends at ${count(instruments)}: no kind was ever all busy with a plate waiting.`;
}

/** Why a zone's list ends where it does (`bycell.rs`): the limit, or nothing of it was short. */
export function zoneEndedText(ended: Ended, r: Rung): string {
  if (ended === "limit") return endedText(ended, r.instruments);
  return `Ends at ${count(copiesOf(r))} copies: no kind in it was ever all busy with a plate waiting, and no experiment waited to start.`;
}
