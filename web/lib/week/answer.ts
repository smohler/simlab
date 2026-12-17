// "Your lab, this week": the run on screen as the Start view's answer. How long results took, as
// the spread of every finished experiment's time from submission to result; and how busy each
// kind of instrument was, busiest first (by type on a lab that types its instruments, else by
// class). Figures only, nothing graded: the person reads them. Pure numbers; shell/startanswer.ts
// draws them.
import type { Results } from "../types.js";
import { exampleName, type ClassId } from "../labsheet/classes.js";
import { toneOf } from "../work/daglayout.js";
import type { Ended, Point, Rung } from "../analysis/sizing.js";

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

/** How many of `times` fall in each bin of `width` minutes, from 0. */
export function binned(times: readonly number[], width: number): number[] {
  const counts = Array<number>(Math.floor(Math.max(0, ...times) / width) + 1).fill(0);
  for (const t of times) counts[Math.floor(t / width)]++;
  return counts;
}

/** `times` spread over `bins` bins, or over bins of `width` minutes when given (so a second week
 * can be read on the same bins). */
export function spread(times: readonly number[], bins = 12, width = 0): Spread | null {
  if (!times.length) return null;
  const sorted = [...times].sort((a, b) => a - b);
  width ||= niceWidth(sorted[sorted.length - 1], bins);
  const counts = binned(sorted, width);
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

/** What a run's busy shares are read from: the run's whole results, or a batch's summary of them. */
type Use = { class: string; type?: string | null; instruments: number; busy_pct: number };

/** Each kind's busy share, busiest first: by type when the lab types its instruments. */
export function busiest(r: { type_use?: readonly Use[]; class_use?: readonly Use[] }): Busy[] {
  const rows = r.type_use?.length ? r.type_use : (r.class_use ?? []);
  return rows.map((u) => {
    // The engine names the trash's class "Trash/Short"; every other is capacity x duration.
    const id = (u.class.startsWith("Trash") ? "tr" : toneOf(u.class)) as ClassId;
    const type = u.type ?? null;
    return { id, name: type || exampleName(id), instruments: u.instruments, pct: u.busy_pct };
  }).sort((a, b) => b.pct - a.pct);
}

/** "1.4 h", "35 min". */
export const minutesText = (m: number): string => (m >= 90 ? `${(m / 60).toFixed(1)} h` : `${Math.round(m)} min`);

/** Why the list of labs ends where it does, said on its last. */
const ENDS: Record<Ended, string> = { nothing_short: "short of nothing", limit: "your limit", on_time: "every due time met" };

/** Each lab's own word on the curve of labs: the first is one of each, the picked one says what it
 * added to the one before, and the last why the list ends there, which says more when it is both. */
export function rungMarks(rungs: readonly Rung[], picked: number | null, ended: Ended | null): Map<number, string> {
  const marks = new Map<number, string>();
  if (!rungs.length) return marks;
  if (picked !== null && picked > 0) marks.set(picked, `+ ${addedAt(rungs, picked).toLowerCase()}`);
  if (ended) marks.set(rungs.length - 1, ENDS[ended]);
  marks.set(0, "1 of each");
  return marks;
}

/** The kind lab `i` has one more of than the lab before it. */
export const addedAt = (rungs: readonly Rung[], i: number): string => rungs[i - 1]?.kinds[rungs[i - 1].next ?? -1]?.name ?? "";

/** What a lab holds, in words: "2 liquid handlers, 1 incubator". */
export function holdsText(r: Rung): string {
  return r.kinds.map((k) => `${k.instruments} ${k.name.toLowerCase()}${k.instruments === 1 ? "" : "s"}`).join(", ");
}

/** A lab's busiest kind, with its busy share. */
export function busiestKind(r: Rung): Rung["kinds"][number] | undefined {
  return r.kinds.reduce<Rung["kinds"][number] | undefined>((a, k) => (!a || k.busy_pct > a.busy_pct ? k : a), undefined);
}

/** A kind's share of the week in `r`, "82%", when `r` has it. */
export function shareIn(r: Rung | undefined, kind: string): string | null {
  const k = r?.kinds.find((x) => x.name === kind);
  return k ? `${Math.round(k.busy_pct)}%` : null;
}

/** The lab of `instruments` in a what-if's list, when the list reached it. */
export const rungOf = (rungs: readonly Rung[], instruments: number): Rung | undefined => rungs.find((r) => r.instruments === instruments);

/** A load point at `multiple` times the week, when it was measured. */
export const pointAt = (points: readonly Point[], multiple: number): Point | undefined => points.find((p) => p.multiple === multiple);

/** Minutes as hours on a curve's axis. */
export const hours = (m: number): number => m / 60;

/** Whether an experiment file states a due time for any entry (`due_in` or `deadline`): then a lab
 * can be grown until it meets them. Generated work states none. */
export function statesDue(experiments: string | null): boolean {
  if (!experiments) return false;
  const all: { due_in?: number; deadline?: number }[] = JSON.parse(experiments).experiments ?? [];
  return all.some((e) => (e.due_in ?? 0) > 0 || e.deadline !== undefined);
}
