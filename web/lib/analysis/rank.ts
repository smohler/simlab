// "The rules on this lab": the same week run under every scheduling rule, fastest first.
// The runs are the analysis worker's; this turns them into the ranking the suggestion callouts
// read (lib/week/ranking.ts) and into the sheet's rows, each with a bar against the slowest.
//
// A rule that did not run is never just dropped: an experiment file refuses, by name, a rule
// whose required input it does not declare (edf with no deadlines), so on a file some rules run
// and some do not. Those are `toRefusals`' list, shown beside the ranking with the reason.
import { SCHEDULER_GROUPS, SCHEDULER_NAMES, ruleName } from "../settings/schedulers.js";
import type { Ranking, Refusals } from "../week/ranking.js";
import { minutes } from "../week/sentences.js";
import { jobWith, type Base } from "./levers.js";
import { refused, type Job, type Outcome, type Summary } from "./protocol.js";

/** One run per rule, in registry order. */
export function rankingJobs(b: Base): Job[] {
  return SCHEDULER_NAMES.map((rule) => jobWith(b, { scheduler_type: rule }));
}

/** Rule → average time to result (submission to finish, the gate's wait included: `avg_time`
 * starts at admission and misses the wait for a workcell), from `rankingJobs`' outcomes. A refused run is left out
 * here and listed by `toRefusals`. */
export function toRanking(outcomes: readonly (Outcome | undefined)[]): Ranking {
  const out: Record<string, number> = {};
  SCHEDULER_NAMES.forEach((rule, i) => {
    const o = outcomes[i];
    if (o && !refused(o) && o.completed > 0) out[rule] = o.avg_result_time;
  });
  return out;
}

/** The lab's one-batch cells, as the engine named them in the runs; empty for most labs. */
export function toCells(outcomes: readonly (Outcome | undefined)[]): string[] {
  const ran = outcomes.find((o): o is Summary => !!o && !refused(o));
  return ran?.one_batch_cells ?? [];
}

/** Rule → why it is not in `toRanking`: the engine's refusal, or that it finished nothing.
 * A run with no outcome yet (a batch cut short) is in neither. */
export function toRefusals(outcomes: readonly (Outcome | undefined)[]): Refusals {
  const out: Record<string, string> = {};
  SCHEDULER_NAMES.forEach((rule, i) => {
    const o = outcomes[i];
    if (o && refused(o)) out[rule] = o.error;
    else if (o && !refused(o) && o.completed === 0) out[rule] = "finished no experiment this week";
  });
  return out;
}

export interface RefusedRow {
  rule: string;
  name: string;
  why: string;
}

/** The rules left out of a ranking, in registry order, each with its reason. */
export function refusedRows(left: Refusals): RefusedRow[] {
  return SCHEDULER_NAMES.filter((n) => n in left).map((rule) => ({ rule, name: ruleName(rule), why: left[rule] }));
}

/** How many of the rules a ranking covers, said plainly: "every rule", or "the 19 rules that ran". */
export function rulesThatRan(left: Refusals): string {
  const out = Object.keys(left).length;
  return out === 0 ? "every rule" : `the ${SCHEDULER_NAMES.length - out} rules that ran`;
}

/** The fastest rule; a tie goes to the one the registry lists first. */
export function fastestRule(r: Ranking): string | null {
  let best: string | null = null;
  for (const rule of SCHEDULER_NAMES) if (rule in r && (best === null || r[rule] < r[best])) best = rule;
  return best;
}

const GROUP_OF: Record<string, string> = Object.fromEntries(
  Object.entries(SCHEDULER_GROUPS).flatMap(([g, names]) => names.map((n) => [n, g])),
);

export interface RankRow {
  rule: string;
  name: string;
  group: string;
  avg: string;
  /** Bar length against the slowest rule, 2-100, so the fastest never vanishes. */
  pct: number;
  current: boolean;
}

/** Fastest first; equal times keep registry order. */
export function rankRows(r: Ranking, current: string): RankRow[] {
  const order = SCHEDULER_NAMES.filter((n) => n in r).sort((a, b) => r[a] - r[b]);
  const worst = Math.max(...order.map((n) => r[n]), 0);
  return order.map((rule) => ({
    rule,
    name: ruleName(rule),
    group: GROUP_OF[rule],
    avg: `${minutes(r[rule])} min`,
    pct: worst > 0 ? Math.max(2, Math.round((r[rule] / worst) * 100)) : 2,
    current: rule === current,
  }));
}
