// A day planned before it runs (issue #83), as the rule's name says it, the same name the command
// line takes: `planned:<planner>` follows the day's plan with right-shift repair,
// `replanned:<planner>` plans the rest of the day again at each failure, and
// `reinserted:<planner>` moves only the failed instrument's work, each step to where inserting it
// costs least (insertion repair); `planned-nd:<planner>` and `reinserted-nd:<planner>` follow
// those two non-delay (no instrument idles while a plate waits in its queue). The planner is a rule
// (its own run of the day with no failures, recorded), or `cpsat`: CP-SAT, which links OR-tools.
// OR-tools has no wasm build, so CP-SAT is never offered by the web page; the desktop app's window
// says when its server has it (`window.simlabCpSat`, crates/desktop/src/window.rs), and a run
// planned by it goes to that server (computeroute.ts).
//
// DOM-free: the rule picker and All settings compose and split the name through these.
import { SCHEDULER_NAMES } from "./schedulers.js";

/** Who plans the day: no one (the rule decides as it goes), the rule's own run, or CP-SAT. */
export type Planner = "none" | "rule" | "cpsat";
/** How a failure is met: the rest shifts right in the plan's order, the rest is planned again, or
 * the failed instrument's work is inserted again where it costs least; the first and the last
 * also non-delay (`-nd`): no instrument idles while a plate waits. */
export type Repair = "shift" | "replan" | "insert" | "shift-nd" | "insert-nd";

export interface DayPlan {
  /** The rule chosen in the picker; CP-SAT's name does not carry it. */
  rule: string;
  planner: Planner;
  repair: Repair;
}

const CPSAT = "cpsat";
const FORMS: Record<Repair, string> = {
  shift: "planned:", replan: "replanned:", insert: "reinserted:", "shift-nd": "planned-nd:", "insert-nd": "reinserted-nd:",
};

/** Does the desktop app's server here plan with CP-SAT? Never on the web page. */
export function hasCpSat(): boolean {
  return (globalThis as { simlabCpSat?: unknown }).simlabCpSat === true;
}

/** `name` split into its parts; `rule` is the one given when the name carries none (CP-SAT's). */
export function splitRule(name: string, rule = "fcfs"): DayPlan {
  for (const repair of ["replan", "insert", "shift", "shift-nd", "insert-nd"] as const) {
    if (!name.startsWith(FORMS[repair])) continue;
    const planner = name.slice(FORMS[repair].length);
    return planner === CPSAT ? { rule, planner: "cpsat", repair } : { rule: planner, planner: "rule", repair };
  }
  return { rule: name, planner: "none", repair: "shift" };
}

/** The name the engine is given for `p`. */
export function ruleOf(p: DayPlan): string {
  if (p.planner === "none") return p.rule;
  return FORMS[p.repair] + (p.planner === "cpsat" ? CPSAT : p.rule);
}

/** Is `name` a rule this page can run: one of the 34, planned or not, or CP-SAT where the app has it. */
export function isKnownRule(name: string): boolean {
  const p = splitRule(name);
  return p.planner === "cpsat" ? hasCpSat() : SCHEDULER_NAMES.includes(p.rule);
}

/** A run planned by CP-SAT needs the app's server: the browser's engine has no OR-tools. */
export function needsServer(name: string): boolean {
  return splitRule(name).planner === "cpsat";
}
