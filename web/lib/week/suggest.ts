// The suggestion under the results strip: what to try next, decided from the run's own numbers,
// never from a canned list. At most ONE, and only when it is worth acting on (user, 2026-11-29:
// "a compact single line with its action button. Not a paragraph"), so it says a short line and
// keeps its reasoning in `detail`, opened from an info control beside it. Two kinds:
//
// - The scheduling rule. When all 35 rules have been ranked on this configuration
//   (ranking.ts) and the fastest beats the current rule by more than 1%, offer to use it. When
//   an experiment file refused some rules, the detail says its fastest is of the rules that
//   ran, naming the others. While a deployed fleet holds the rule (S-180) there is nothing to
//   act on, so nothing is suggested. Each rule detail ends by saying which rules are the
//   algorithms their names say.
// - Simple assays. When the work is heavier than one plate and one round, ONE extra run of the
//   same lab with samples 1-1 and steps 1-1 says what the lab averages on simple assays; it is
//   offered when that is more than 1% faster than now.
//
// The rule comes first when both qualify: it is faster on the SAME work, where simple assays
// change the work itself. No ranking yet, or the current rule already the fastest, is not a
// suggestion: light weeks are ranked on their own (apps/analysis/ranking.ts mountAutoRank), and
// the spec column keeps its "Rank all 35" link for the rest.
//
// Pure: the page (apps/render/shell/week.ts) supplies the figures and carries out the action.
import { RULES_STATUS, SCHEDULER_NAMES, ruleName } from "../settings/schedulers.js";
import type { Ranking } from "./ranking.js";
import { minutes } from "./sentences.js";

export type Action =
  | { kind: "simple" }
  | { kind: "use-rule"; rule: string };

export interface Suggestion {
  /** The one line shown. */
  text: string;
  /** Why, opened from the info control beside it. */
  detail: string;
  label: string;
  act: Action;
}

export interface SuggestInput {
  /** The work's largest plate and round counts (`samples_max`, `steps_max`). */
  samplesMax: number;
  stepsMax: number;
  /** This run's average experiment time and waiting time, in minutes. */
  avg: number;
  wait: number;
  /** The same lab's average on simple assays; `null` until that run is back (or not run). */
  simpleAvg: number | null;
  rule: string;
  ranking: Ranking | null;
  /** Why the rule cannot change now (a deployed fleet baked it in), or absent when it can. */
  ruleLock?: string | null;
  /** The rules left out of the ranking (an experiment file lacks their inputs); absent or empty
   * when every rule ran. The detail then says its fastest is of the rules that ran. */
  refused?: readonly string[];
}

/** A rule must beat the current one by more than this share to be suggested over it. */
const RULE_MARGIN = 0.01;

/** Heavier than simple single-plate assays: more than one plate or more than one round. */
function heavierThanSimple(samplesMax: number, stepsMax: number): boolean {
  return samplesMax > 1 || stepsMax > 1;
}

function simple(i: SuggestInput): Suggestion | null {
  if (!heavierThanSimple(i.samplesMax, i.stepsMax) || i.simpleAvg === null || !(i.simpleAvg < i.avg * (1 - RULE_MARGIN))) return null;
  const lead = i.wait > i.avg / 2 ? "Mostly waiting, and the work is why. " : "";
  const detail = `${lead}With simple assays (1 plate, 1 step) this lab averages ${minutes(i.simpleAvg)} minutes.`;
  const text = `Simple assays average ${minutes(i.simpleAvg)} min, not ${minutes(i.avg)}.`;
  return { text, detail, label: "Try simple assays", act: { kind: "simple" } };
}

/** The fastest rule in a ranking; ties go to the first ranked. */
function fastest(ranking: Ranking): string | null {
  let best: string | null = null;
  for (const [rule, avg] of Object.entries(ranking)) if (Number.isFinite(avg) && (best === null || avg < ranking[best])) best = rule;
  return best;
}

function rule(i: SuggestInput): Suggestion | null {
  if (!i.ranking || i.ruleLock) return null;
  const best = fastest(i.ranking);
  const now = i.ranking[i.rule] ?? i.avg;
  if (!best || best === i.rule || !(i.ranking[best] < now * (1 - RULE_MARGIN))) return null;
  const [fast, slow] = [minutes(i.ranking[best]), minutes(now)];
  const detail = `Of ${pool(i.refused ?? [])}, ${ruleName(best)} is fastest here: ${fast} minutes against ${slow} with ${ruleName(i.rule)}. ${RULES_STATUS}`;
  const text = `${ruleName(best)} averages ${fast} min, not ${slow}.`;
  return { text, detail, label: `Use ${ruleName(best)}`, act: { kind: "use-rule", rule: best } };
}

/** Which rules a ranking covers: all of them, or only those that ran, the rest named (a file
 * refuses a rule whose input it lacks). */
function pool(refused: readonly string[]): string {
  if (!refused.length) return `the ${SCHEDULER_NAMES.length} scheduling rules`;
  const ran = SCHEDULER_NAMES.length - refused.length;
  return `the ${ran} rules that ran (${refused.map(ruleName).join(", ")} did not run)`;
}

/** The one suggestion worth acting on now, or null. */
export function suggestion(i: SuggestInput): Suggestion | null {
  return rule(i) ?? simple(i);
}
