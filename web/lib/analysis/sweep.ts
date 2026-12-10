// The sweep beside the lever table: one lever of the table stepped across a range around the lab's
// own value, plotting execution efficiency, utilization and balance (their geometric mean, the
// CLI's "System eff") at each step, with "your lab" marked. Which three levers are offered follows
// the table (`topSweeps`): the ones that move utilization most on this lab. The range always holds
// the lab's own value, so the chart brackets it; the line under the chart is read off the points,
// never written in advance.
import type { LeverRow } from "./leverrows.js";
import { carryJob, jobWith, share, timesJob, weekly, weeklyJob, type Base } from "./levers.js";
import { refused, type Job, type Outcome } from "./protocol.js";

/** The table's levers that are numbers; the scheduling rule is not one. */
export type SweepLever = "bench" | "experiments" | "storage" | "faster" | "transit" | "arrangement" | "failures";

export interface Sweep {
  lever: SweepLever;
  axis: string;
  xs: number[];
  /** Index of the lab as it stands. */
  you: number;
  jobs: Job[];
}

export interface Point {
  x: number;
  exec: number;
  util: number;
  sys: number;
}

const plain = (x: number): string => x.toLocaleString("en-US");
const percent = (x: number): string => `${Math.round(x * 100)}%`;

interface Def {
  tab: string;
  axis: string;
  /** "The number of experiments barely moves utilization." */
  noun: string;
  /** What going right along the axis is: "More experiments: efficiency down, ...". */
  more: string;
  tick(x: number): string;
  /** Multiples of the lab's value, or the values themselves when `at` reads them as they are. */
  range: number[];
  /** The lab's own value. */
  now(b: Base): number;
  job(b: Base, x: number): Job;
  /** Whole values only, from this one up: a count. */
  from?: number;
  /** `range` holds values, not multiples. */
  fixed?: boolean;
  /** Why it cannot run on this lab or this work. */
  off?(b: Base): string | null;
}

const declared = (what: string) => (b: Base): string | null => (b.lab ? what : null);

// At 900 experiments a week the first are 150, 300, 450, 600, 900, 1,350, 2,000 and 3,000.
const DEFS: Readonly<Record<SweepLever, Def>> = {
  experiments: {
    tab: "Experiments", axis: "Experiments per week", noun: "The number of experiments", more: "More experiments", tick: plain, from: 1,
    range: [1 / 6, 1 / 3, 1 / 2, 2 / 3, 1, 1.5, 20 / 9, 10 / 3],
    now: (b) => weekly(b) ?? 0, job: weeklyJob,
    off: (b) => (weekly(b) === null ? "The file fixes each arrival, so there is no count to sweep." : null),
  },
  bench: {
    tab: "Benches", axis: "Benches in the lab", noun: "The number of benches", more: "More benches", tick: plain, from: 2,
    range: [0.4, 0.6, 1, 1.6, 2.4, 3.6, 5.2, 8],
    now: (b) => b.params.bpa_num, job: (b, x) => jobWith(b, { bpa_num: x }), off: declared("A declared lab sets its own; edit it in the Lab sheet."),
  },
  storage: {
    tab: "Storage", axis: "Plates each storage instrument holds", noun: "Storage", more: "More storage", tick: plain, from: 1,
    range: [0.1, 0.2, 0.5, 1, 2, 4, 8],
    now: (b) => b.params.storage_capacity, job: (b, x) => jobWith(b, { storage_capacity: x }),
  },
  faster: {
    tab: "Instrument times", axis: "Instrument times, against today’s", noun: "Instrument speed", more: "Slower instruments", tick: percent, fixed: true,
    range: [0.4, 0.6, 0.8, 1, 1.25, 1.5, 2], now: () => 1, job: timesJob,
  },
  transit: {
    tab: "Carrying time", axis: "Carrying time, against today’s", noun: "Carrying time", more: "Longer carries", tick: percent, fixed: true,
    range: [0.25, 0.5, 1, 2, 4, 8], now: () => 1, job: carryJob,
  },
  arrangement: {
    tab: "Specialization", axis: "Specialization: 0 mixed benches, 100% one class each", noun: "How benches are arranged", more: "More specialized", tick: percent, fixed: true,
    range: [0, 0.25, 0.5, 0.75, 1], now: (b) => b.params.dist_balance, job: (b, x) => jobWith(b, { dist_balance: x }), off: declared("A declared lab fixes its own arrangement."),
  },
  failures: {
    tab: "Failures", axis: "Steps that fail", noun: "The failure rate", more: "More failures", tick: share, fixed: true,
    range: [0, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2], now: (b) => b.params.fail_rate, job: (b, x) => jobWith(b, { fail_rate: x }),
  },
};

const isSweep = (id: string): id is SweepLever => id in DEFS;

export function sweepTab(lever: SweepLever): string {
  return DEFS[lever].tab;
}

/** The levers worth a chart: the `most` that move utilization most, either way, of those that are
 * numbers and can run here; balance breaks a tie. */
export function topSweeps(rows: readonly LeverRow[], b: Base, most = 3): SweepLever[] {
  const can = rows.filter((r) => r.du !== null && isSweep(r.id) && !DEFS[r.id as SweepLever].off?.(b));
  const size = (x: number | null): number => Math.round(Math.abs(x ?? 0) * 10);
  return can.sort((x, y) => size(y.du) - size(x.du) || size(y.ds) - size(x.ds)).slice(0, most).map((r) => r.id as SweepLever);
}

/** The axis values, each once, ascending, the lab's own among them. */
function steps(d: Def, now: number): number[] {
  const all = d.range.map((r) => (d.fixed ? r : Math.max(d.from ?? 0, Math.round(now * r))));
  return [...new Set([...all, now])].sort((x, y) => x - y);
}

/** The sweep for `lever` on this lab, or why it cannot run on it. */
export function sweep(lever: SweepLever, b: Base): Sweep | { unavailable: string } {
  const d = DEFS[lever];
  const why = d.off?.(b);
  if (why) return { unavailable: why };
  const now = d.now(b);
  const xs = steps(d, now);
  return { lever, axis: d.axis, xs, you: xs.indexOf(now), jobs: xs.map((x) => d.job(b, x)) };
}

/** The steps that ran, in order; a step the engine refused is left out of the line. */
export function points(s: Sweep, outcomes: readonly (Outcome | undefined)[]): Point[] {
  const out: Point[] = [];
  s.xs.forEach((x, i) => {
    const o = outcomes[i];
    if (o && !refused(o)) out.push({ x, exec: o.execution_efficiency, util: o.facility_utilization, sys: o.system_efficiency });
  });
  return out;
}

/** Where the lab as it stands sits among `pts`; -1 when its own run was refused. */
export function youAt(s: Sweep, pts: readonly Point[]): number {
  return pts.findIndex((p) => p.x === s.xs[s.you]);
}

/** Chart geometry, in the approved chart's 600-wide viewBox: 0-100% over y 260..20, and the
 * x-axis labels on a row of their own at `labels`. */
export const CHART = { width: 600, height: 296, left: 44, right: 584, top: 20, bottom: 260, labels: 286 } as const;

export function xAt(i: number, n: number): number {
  return n < 2 ? (CHART.left + CHART.right) / 2 : CHART.left + (i * (CHART.right - CHART.left)) / (n - 1);
}

export function yAt(v: number): number {
  const c = Math.min(100, Math.max(0, v));
  return CHART.bottom - (c * (CHART.bottom - CHART.top)) / 100;
}

/** An SVG polyline's `points` for one series. */
export function line(pts: readonly Point[], key: "exec" | "util" | "sys"): string {
  return pts.map((p, i) => `${xAt(i, pts.length).toFixed(1)},${yAt(p[key]).toFixed(1)}`).join(" ");
}

/** Tick labels and the x each sits at. */
export function ticks(lever: SweepLever, pts: readonly Point[]): { label: string; x: number }[] {
  return pts.map((p, i) => ({ label: DEFS[lever].tick(p.x), x: xAt(i, pts.length) }));
}

/** Less than this many points across the whole sweep is "flat". */
const FLAT = 2;

/** Utilization that moves less than this share of its own peak "barely moves": four points
 * matter on a lab 10% busy, not on one 40% busy. */
const BARELY = 0.12;

const direction = (d: number): string => (d > FLAT ? "up" : d < -FLAT ? "down" : "flat");

/** Where utilization first comes within 5% of its peak, if it rose to get there and the peak is
 * not simply the last step: past it, more work no longer fills the lab. */
function knee(pts: readonly Point[]): Point | null {
  const peak = Math.max(...pts.map((p) => p.util));
  const k = pts.findIndex((p) => p.util >= peak * 0.95);
  if (k <= 0 || k === pts.length - 1 || pts[k].util - pts[0].util < FLAT) return null;
  return pts[k];
}

/** The one line under the chart, read off the points. */
export function takeaway(lever: SweepLever, pts: readonly Point[]): string {
  if (pts.length < 2) return "";
  const first = pts[0];
  const last = pts[pts.length - 1];
  const k = lever === "experiments" ? knee(pts) : null;
  if (k) return `Utilization stops rising near ${k.x.toLocaleString("en-US")} a week: the lab is full.`;
  const dU = last.util - first.util;
  const peak = Math.max(...pts.map((p) => p.util));
  if (Math.abs(dU) < Math.max(FLAT, BARELY * peak)) return `${DEFS[lever].noun} barely moves utilization.`;
  return `${DEFS[lever].more}: efficiency ${direction(last.exec - first.exec)}, utilization ${direction(dU)}.`;
}
