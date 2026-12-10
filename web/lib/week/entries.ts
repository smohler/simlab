// Each entry of the experiment file, as the table its chip opens (lib/week/strip.ts): the engine's
// own figures (`Results.by_experiment`), worded. Times run from submission to result.
import type { EntryResult, Results } from "../types.js";
import { HOURS_FROM, count, finite, minutes, pct } from "./sentences.js";

/** Rows past this many are only counted. */
export const MOST_ENTRIES = 12;

export interface EntryTable {
  head: string[];
  rows: string[][];
  /** "and 3 more", or "". */
  more: string;
}

/** Minutes, or hours once it is long enough to be read in hours. */
export function duration(m: number): string {
  return m >= HOURS_FROM ? `${(m / 60).toFixed(1)} h` : `${minutes(m)} min`;
}

function row(e: EntryResult, due: boolean): string[] {
  const avg = finite(e.avg_result_time);
  const d = e.deadlines;
  const onTime = d.with > 0 ? `${count(d.met)}/${count(d.with)}` : "";
  const cells = [e.name, count(e.experiments), duration(avg), duration(finite(e.p90_result_time)), pct(avg > 0 ? (100 * finite(e.avg_wait_time)) / avg : 0)];
  return due ? [...cells, onTime] : cells;
}

/** The table, or null when no entry is reported (a generated week). */
export function entryTable(r: Results): EntryTable | null {
  const all = r.by_experiment ?? [];
  if (!all.length) return null;
  const due = all.some((e) => e.deadlines.with > 0);
  const over = all.length - MOST_ENTRIES;
  return {
    head: ["Experiment", "Count", "Average", "90% within", "Waiting", ...(due ? ["On time"] : [])],
    rows: all.slice(0, MOST_ENTRIES).map((e) => row(e, due)),
    more: over > 0 ? `and ${count(over)} more` : "",
  };
}
