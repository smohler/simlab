// What a planned day's rule does (lib/settings/dayplan.ts), one line each: the same lines as the
// command line's (crates/analysis/src/report/descs.rs, PLANNED_DESC and its seven siblings);
// __tests__/unit/settings/dayplan.test.ts pins the two copies together.
export const FORM_LABELS: Record<string, string> = {
  "planned:":
    "A day planned beforehand, then followed with right-shift repair (Abumaizar and Svestka 1997): the named rule's run of the day with no failures is recorded as a timetable (each instrument's order of work, where each step goes, the order of admission). The run then sends each step where the plan did, admits in the plan's order, and keeps each instrument to its order, idle until the step it serves next is there. A failure keeps the work at its instrument until the repair, and everything later shifts right in the same order. Storage serves the waiting plate that comes first in its plan and never waits; a pass through storage the plan did not have goes when nothing planned waits.",
  "replanned:":
    "A day planned beforehand and planned again at every failure: the named rule's run of the day with no failures is recorded as a timetable and followed as a planned rule follows it. At each failure, the rest of the day is planned again from the run as it stands: a copy of the run continues under the named rule from that instant with no further failures, and the timetable it produces replaces the plan. What started stays as it was, what the failure moved goes where the new plan sends it, and the failed instrument is out until its repair. One more simulated day per failure.",
  "planned:cpsat":
    "A day planned beforehand by CP-SAT (OR-tools' constraint solver), then followed with right-shift repair as planned:<rule> follows its plan: the day's work is posed as a flexible job shop (each operation on one of the instruments that may serve it, one at a time on each, after its predecessors and the transit between benches) and solved for the objective set (plan_objective: total time to result, or makespan) within the budget set (plan_budget, the solver's deterministic time, so one budget gives one plan). The search starts from every operation placed as early as it can go in submission order, and the plan is never worse than that start. The problem leaves out staffed hours, operators and carriers, so where a lab has them the day runs later than planned, in the plan's order.",
  "replanned:cpsat":
    "A day planned beforehand by CP-SAT, as planned:cpsat plans it, and planned again by CP-SAT at every failure: the rest of the day is posed from the run as it stands (what started is fixed, what waits is bound to its instrument, what the failure moved is free from where it stands, a failed instrument is out until its repair) and solved from the plan it replaces, within plan_budget each time.",
  "reinserted:":
    "A day planned beforehand, followed as a planned rule follows it, and repaired by insertion at every failure: only the failed instrument's work that has not started moves (the failed step, what waits there or is on its way, and what the plan gives it later), one entry at a time in its planned order, to the instrument that may serve it (the failed one included, from its repair) and the place in that instrument's remaining order where inserting it costs least. The cost is the entry's projected completion plus the delay it gives each later entry there, projected with planned minutes and absorbed by idle gaps, each weighed by the reciprocal of its experiment's priced remaining work (prw's key, as ewr weighs it). A place that would make the plan wait on itself is never taken. Nothing else in the plan moves.",
  "reinserted:cpsat":
    "A day planned beforehand by CP-SAT, as planned:cpsat plans it, followed, and repaired by insertion at every failure as reinserted:<rule> repairs its plan: only the failed instrument's work moves, each entry to the instrument and place where inserting it costs least, and nothing else in the plan changes.",
  "planned-nd:":
    "A day planned beforehand (by the named rule's run of the day with no failures, or by CP-SAT) and followed with right-shift repair as planned:<planner> follows it, but non-delay: no instrument stays idle while a plate waits in its queue. A free instrument serves the step its plan serves next if it is there; else a step the plan does not give it; else, of the steps waiting, the one that comes first in its planned order. Each step still goes where the plan sent it and experiments are admitted in the plan's order. With no failures it is the planning rule's own day.",
  "reinserted-nd:":
    "A day planned beforehand (by the named rule's run of the day with no failures, or by CP-SAT), repaired by insertion at every failure as reinserted:<planner> repairs it, and followed non-delay: no instrument stays idle while a plate waits in its queue. A free instrument serves the step its plan serves next if it is there; else a step the plan does not give it; else, of the steps waiting, the one that comes first in its planned order. Each step still goes where the latest plan sent it and experiments are admitted in the plan's order.",
};

/** The line for a planned rule's name, or null for a rule that is not planned. */
export function formLabel(name: string): string | null {
  if (name in FORM_LABELS) return FORM_LABELS[name];
  const form = ["replanned:", "reinserted:", "planned:", "planned-nd:", "reinserted-nd:"].find((f) => name.startsWith(f));
  return form ? FORM_LABELS[form] : null;
}
