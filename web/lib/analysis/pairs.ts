// The two side-by-side comparisons: "Bench arrangement" (the same week on mixed and on
// specialized benches) and "Failure rate" (today's rate against ten times it). Each verdict is
// computed from the two runs' figures — how much faster or slower, and whether waiting
// dominates both — so it says "no real difference" only when there is none.
import { minutes } from "../week/sentences.js";
import { jobWith, share, type Base } from "./levers.js";
import type { Closing } from "./leverrows.js";
import type { Job, Summary } from "./protocol.js";

interface Fig {
  label: string;
  value: string;
}

export interface Side {
  title: string;
  how: string;
  figs: Fig[];
}

export interface Pair {
  verdict: string;
  sub: string;
  sides: [Side, Side];
  closing: Closing;
}

/** Within this share of each other, two average times are the same. */
const SAME = 0.02;

const count = (n: number): string => Math.round(n).toLocaleString("en-US");

export function figs(s: Summary): Fig[] {
  return [
    { label: "Average experiment", value: `${minutes(s.avg_time)} min` },
    { label: "Waiting", value: `${minutes(s.avg_idle_time)} min` },
    { label: "Rerouted", value: count(s.rerouted) },
    { label: "Busy", value: `${s.facility_utilization.toFixed(1)}%` },
  ];
}

/** How much shorter the faster average is than the slower, as a whole percentage. */
function faster(a: number, b: number): string {
  const slow = Math.max(a, b);
  return slow > 0 ? `${Math.round((Math.abs(a - b) / slow) * 100)}%` : "0%";
}

const waits = (s: Summary): boolean => s.avg_idle_time > s.avg_time / 2;

// ---- Bench arrangement ----

/** Why the arrangement cannot be compared on this lab, or `null` when it can. */
export function arrangementUnavailable(b: Base): string | null {
  return b.lab ? "A declared lab fixes its own arrangement." : null;
}

/** Storage, the four processing classes and trash, in the class table's order (lib/labsheet/classes.ts). */
const CLASSES = ["st", "ss", "sl", "ms", "ml", "tr"] as const;
export type ClassTone = (typeof CLASSES)[number];

/** A sketch of the benches: each column a bench, each dot an instrument's class. Mixed benches
 * show each class once (how many of each is the lab's mix); specialized benches hold one class each. */
export function benchSketch(special: boolean, benches: number, perBench: number): ClassTone[][] {
  const cols = Math.max(1, Math.min(benches, 6));
  const rows = Math.max(1, Math.min(perBench, special ? 6 : CLASSES.length));
  return Array.from({ length: cols }, (_, j) => Array.from({ length: rows }, (_, i) => CLASSES[(special ? j : i) % CLASSES.length]));
}

export function arrangementJobs(b: Base): [Job, Job] {
  return [jobWith(b, { dist_balance: 0 }), jobWith(b, { dist_balance: 1 })];
}

function arrangementClosing(mixed: Summary, special: Summary, same: boolean, b: Base): Closing {
  if (same && waits(mixed) && waits(special)) {
    const text = "It may matter in a less busy lab. Try simple assays.";
    return { text, label: "Open lab", act: { kind: "lab" } };
  }
  if (same) return { text: "Arrange benches however is easiest.", label: "Open lab", act: { kind: "lab" } };
  const winner = special.avg_time < mixed.avg_time ? 1 : 0;
  const word = winner ? "specialized" : "mixed";
  if (Math.abs(b.params.dist_balance - winner) < 0.01) return { text: `Your benches are already ${word}.`, label: "Open lab", act: { kind: "lab" } };
  return { text: `Yours are not fully ${word}.`, label: `Use ${word} benches`, act: { kind: "set", patch: { dist_balance: winner } } };
}

export function arrangementPair(mixed: Summary, special: Summary, b: Base): Pair {
  const rel = (special.avg_time - mixed.avg_time) / (mixed.avg_time || 1);
  const same = Math.abs(rel) < SAME;
  const verdict = same
    ? "No real difference here."
    : `${rel < 0 ? "Specialized" : "Mixed"} benches finish experiments ${faster(mixed.avg_time, special.avg_time)} faster here.`;
  const sub = `The same ${count(mixed.total)} experiments on ${count(mixed.total_instruments)} instruments, ${share(b.params.fail_rate)} of steps failing.`;
  const sides: [Side, Side] = [
    { title: "Mixed benches", how: "All types on each bench", figs: figs(mixed) },
    { title: "Specialized benches", how: "One type per bench", figs: figs(special) },
  ];
  return { verdict, sub, sides, closing: arrangementClosing(mixed, special, same, b) };
}

// ---- Failure rate ----

/** Ten times today's rate, capped at every visit; with none failing today, 2% (the default). */
export function moreFailures(rate: number): number {
  return rate > 0 ? Math.min(1, rate * 10) : 0.02;
}

export function failureJobs(b: Base): [Job, Job] {
  return [jobWith(b), jobWith(b, { fail_rate: moreFailures(b.params.fail_rate) })];
}

/** What ten times the failures did to the average, measured: never whether it matters, which is
 * the person's to judge. */
function failureVerdict(rel: number, pct: string): string {
  return `Ten times the failures: ${pct} ${rel < 0 ? "faster" : "slower"}.`;
}

function failureSub(now: Summary, more: Summary, rate: number): string {
  const verb = more.avg_time >= now.avg_time ? "rises" : "falls";
  const head = `At ${share(rate)} of steps failing, ${count(more.rerouted)} experiments reroute instead of ${count(now.rerouted)}, and the average ${verb} from ${minutes(now.avg_time)} to ${minutes(more.avg_time)} minutes.`;
  return waits(now) && waits(more) ? `${head} Most of their time is waiting either way.` : head;
}

export function failurePair(now: Summary, more: Summary, b: Base): Pair {
  const rate = moreFailures(b.params.fail_rate);
  const rel = (more.avg_time - now.avg_time) / (now.avg_time || 1);
  const pct = rel >= 0 ? `${Math.round(rel * 100)}%` : faster(now.avg_time, more.avg_time);
  const sides: [Side, Side] = [
    { title: `${share(b.params.fail_rate)} of steps fail`, how: "Today’s setting", figs: figs(now) },
    { title: `${share(rate)} of steps fail`, how: b.params.fail_rate > 0 ? "Ten times as many failures" : "Failures switched on", figs: figs(more) },
  ];
  const closing: Closing = waits(now)
    ? { text: "The waiting comes from the work.", label: "Look at the work", act: { kind: "sheet", id: "work" } }
    : { text: "Failure rate and downtime are settings.", label: "Failure settings", act: { kind: "settings", group: "Failures" } };
  return { verdict: failureVerdict(rel, pct), sub: failureSub(now, more, rate), sides, closing };
}
