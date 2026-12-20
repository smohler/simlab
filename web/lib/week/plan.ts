// A planned day's chip on the results strip (issue #83): the plan the day started from, beside
// what happened, opened on click like every chip. Figures only: the gap is the person's to read.
//
// DOM-free, like strip.ts, which shows it.
import type { Results } from "../types.js";
import { ruleName } from "../settings/schedulers.js";
import { duration, type EntryTable } from "./entries.js";
import { count } from "./sentences.js";

export interface PlanChip {
  key: string;
  label: string;
  say: string;
  table: EntryTable;
}

const shown = (m: number | null | undefined): string => (m === null || m === undefined ? "none" : duration(m));

/** The chip, or null when the rule decided as it went. */
export function planChip(r: Results): PlanChip | null {
  const p = r.plan;
  if (!p) return null;
  const by = p.planner === "cpsat" ? "CP-SAT" : ruleName(p.planner);
  const again = p.replans === 1 ? "once" : `${count(p.replans)} times`;
  const revised = p.repair === "insertion" ? `repaired by insertion ${again}` : `planned again ${again}`;
  return {
    key: "plan",
    label: "day plan",
    say: `Planned by ${by} at the start of the day, and ${revised} at failures.`,
    table: {
      head: ["", "Planned", "Happened"],
      rows: [
        ["Time to result, mean", shown(p.result_time), shown(r.avg_result_time)],
        ["Makespan", shown(p.makespan), shown(r.makespan)],
      ],
      more: "",
    },
  };
}
