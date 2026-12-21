// "What raises utilization": the lab on screen, one change at a time. Each lever is ONE run of
// the same week with one thing changed, read against the run as it stands. The levers are the
// approved list — one more bench, more experiments, more storage, faster instruments, faster
// transit, specialized benches, fewer failures, the fastest scheduling rule — each worded from
// the lab's own values ("holds 100 at once, not 50").
//
// A lever that cannot apply says so instead of running (`job: null`): a declared lab fixes its
// own arrangement, so "specialized benches" means nothing there.
import type { Lab } from "../labmodel.js";
import { SCHEDULER_NAMES, ruleName } from "../settings/schedulers.js";
import type { DistValue } from "../settings/types.js";
import { counted, withTimes, withTotal } from "./filework.js";
import type { Job } from "./protocol.js";
import { scaleDist, scaleLab, scaleTransit } from "./scale.js";

/** The configuration on screen: what every comparison changes one thing of. */
export interface Base {
  params: Record<string, any>;
  lab: Lab | null;
  /** The experiment file in force, as text; `null` for generated work. */
  experiments: string | null;
  seed: number;
}

export interface Lever {
  id: string;
  name: string;
  /** What changes, in the lab's own numbers. */
  change: string;
  job: Job | null;
}

const TIMING_KEYS = ["storage_time", "single_short_time", "single_long_time", "multi_short_time", "multi_long_time"];

export function jobWith(b: Base, patch: Record<string, unknown> = {}, lab: Lab | null = b.lab): Job {
  return { params: { ...b.params, ...patch }, lab, experiments: b.experiments, seed: b.seed };
}

/** A share 0-1 as a percentage without trailing zeros: 0.02 → "2%", 0.005 → "0.5%". */
export function share(x: number): string {
  return `${Number((x * 100).toFixed(2))}%`;
}

const count = (n: number): string => Math.round(n).toLocaleString("en-US");

function bench(b: Base): Lever {
  if (b.lab) {
    const last = b.lab.bench[b.lab.bench.length - 1];
    const copy = { ...last, name: `Bench ${b.lab.bench.length + 1}`, instruments: last.instruments.map((i) => ({ ...i })) };
    const job = jobWith(b, {}, { ...b.lab, bench: [...b.lab.bench, copy] });
    return { id: "bench", name: "One more bench", change: `a copy of ${last.name}`, job };
  }
  const job = jobWith(b, { bpa_num: b.params.bpa_num + 1 });
  return { id: "bench", name: "One more bench", change: `+${count(b.params.ipb_num)} instruments`, job };
}

function experiments(b: Base): Lever {
  const now = weekly(b);
  if (now === null) return { id: "experiments", name: "More experiments", change: "the file fixes each arrival", job: null };
  return { id: "experiments", name: "More experiments", change: "+20% per week", job: weeklyJob(b, Math.max(1, Math.round(now * 1.2))) };
}

function storage(b: Base): Lever {
  const c = b.params.storage_capacity;
  const change = `${count(c * 2)}, not ${count(c)}`;
  return { id: "storage", name: "More storage", change, job: jobWith(b, { storage_capacity: c * 2 }) };
}

/** Experiments a week, or null when a file puts each at a minute of its own. */
export function weekly(b: Base): number | null {
  return b.experiments === null ? b.params.total_experiments : counted(b.experiments);
}

/** The week with `n` experiments in it. */
export function weeklyJob(b: Base, n: number): Job {
  return b.experiments === null ? jobWith(b, { total_experiments: n }) : { ...jobWith(b), experiments: withTotal(b.experiments, n) };
}

/** The lab with every instrument's time scaled by `f`. */
export function timesJob(b: Base, f: number): Job {
  const patch = Object.fromEntries(TIMING_KEYS.map((k) => [k, scaleDist(b.params[k] as DistValue, f)]));
  return { ...jobWith(b, patch, b.lab ? scaleLab(b.lab, f) : null), experiments: b.experiments && withTimes(b.experiments, f) };
}

/** The lab with every carry scaled by `f`. */
export function carryJob(b: Base, f: number): Job {
  const patch = { i2i_time: b.params.i2i_time * f, b2b_time: b.params.b2b_time * f };
  return jobWith(b, patch, b.lab ? scaleTransit(b.lab, f) : null);
}

function faster(b: Base): Lever {
  const job = timesJob(b, 0.8);
  return { id: "faster", name: "Faster instruments", change: "20% shorter", job };
}

function transit(b: Base): Lever {
  const job = carryJob(b, 0.5);
  return { id: "transit", name: "Faster transit", change: "half", job };
}

// Already specialized, the one change left is the other way round.
function arrangement(b: Base): Lever {
  const special = b.params.dist_balance >= 0.99;
  const name = special ? "Mixed benches" : "Specialized benches";
  const change = special ? "all types per bench" : "one type per bench";
  const job = b.lab ? null : jobWith(b, { dist_balance: special ? 0 : 1 });
  return { id: "arrangement", name, change: b.lab ? "a declared lab sets its own" : change, job };
}

function failures(b: Base): Lever {
  const now = b.params.fail_rate;
  const to = now > 0.005 ? 0.005 : now / 4;
  const change = now > 0 ? `${share(to)} of steps, not ${share(now)}` : "none fail already";
  return { id: "failures", name: "Fewer failures", change, job: now > 0 ? jobWith(b, { fail_rate: to }) : null };
}

/** Every lever but the scheduling rule, which needs the ranking first (`ruleLever`). */
export function levers(b: Base): Lever[] {
  return [bench, experiments, storage, faster, transit, arrangement, failures].map((f) => f(b));
}

/** The fastest of the rules that ran as a lever; `fastest` is the ranking's winner and
 * `refused` the rules left out of the ranking (a file lacking their inputs), which the change
 * names so a winner of a subset is never passed off as the fastest of all 34. */
export function ruleLever(b: Base, fastest: string, refused: readonly string[] = []): Lever {
  const now = b.params.scheduler_type as string;
  const of = refused.length ? `; fastest of the ${SCHEDULER_NAMES.length - refused.length} rules that ran; ${refused.map(ruleName).join(", ")} did not` : "";
  if (fastest === now) return { id: "rule", name: "Fastest rule", change: `already in use: ${ruleName(now)}${of}`, job: jobWith(b) };
  const change = `instead of ${ruleName(now)}${of}`;
  return { id: "rule", name: `${ruleName(fastest)} rule`, change, job: jobWith(b, { scheduler_type: fastest }) };
}
