// "Your lab, this week": the run on screen as the Start view's answer. How long results took, as
// the spread of every finished experiment's time from submission to result; and how busy each
// kind of instrument was, busiest first (by type on a lab that types its instruments, else by
// class). Figures only, nothing graded: the person reads them. Pure numbers; shell/startanswer.ts
// draws them.
import type { Results, TypeUse } from "../types.js";
import { exampleName, type ClassId } from "../labsheet/classes.js";
import { toneOf } from "../work/daglayout.js";

/** Minutes from submission to result, for each experiment that finished. */
export function resultTimes(r: Results): number[] {
  return r.experiments.filter((e) => Number.isFinite(e.finish) && e.finish >= e.requested).map((e) => e.finish - e.requested);
}

export interface Spread {
  /** Minutes. */
  avg: number;
  /** Minutes: nine in ten took at most this long (nearest rank). */
  p90: number;
  /** How many fell in each bin, from 0. */
  bins: number[];
  /** Minutes per bin. */
  width: number;
}

/** A bin width people read: 1, 2 or 5 times a power of ten minutes. */
export function niceWidth(span: number, bins: number): number {
  const raw = Math.max(1, span / bins), power = 10 ** Math.floor(Math.log10(raw));
  return [1, 2, 5, 10].map((k) => k * power).find((w) => w >= raw)!;
}

export function spread(times: readonly number[], bins = 12): Spread | null {
  if (!times.length) return null;
  const sorted = [...times].sort((a, b) => a - b);
  const width = niceWidth(sorted[sorted.length - 1], bins);
  const counts = Array<number>(Math.floor(sorted[sorted.length - 1] / width) + 1).fill(0);
  for (const t of sorted) counts[Math.floor(t / width)]++;
  const avg = sorted.reduce((a, b) => a + b, 0) / sorted.length;
  return { avg, p90: sorted[Math.ceil(0.9 * sorted.length) - 1], bins: counts, width };
}

export interface Busy {
  id: ClassId;
  name: string;
  instruments: number;
  /** 0-100 of the active span. */
  pct: number;
}

/** Each kind's busy share, busiest first: by type when the lab types its instruments. */
export function busiest(r: Results): Busy[] {
  const rows = r.type_use?.length ? r.type_use : (r.class_use ?? []);
  return rows.map((u) => {
    // The engine names the trash's class "Trash/Short"; every other is capacity x duration.
    const id = (u.class.startsWith("Trash") ? "tr" : toneOf(u.class)) as ClassId;
    const type = "type" in u ? (u as TypeUse).type : null;
    return { id, name: type || exampleName(id), instruments: u.instruments, pct: u.busy_pct };
  }).sort((a, b) => b.pct - a.pct);
}

/** "1.4 h", "35 min". */
export const minutesText = (m: number): string => (m >= 90 ? `${(m / 60).toFixed(1)} h` : `${Math.round(m)} min`);
