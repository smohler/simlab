// The results strip under the Lab view's stage: the week in ONE row of numbers, replacing the
// sentences that used to sit there at rest (user, 2026-11-29). Each figure carries the sentence
// that explains it (lib/week/sentences.ts), shown only when the figure is clicked; the inputs
// the run supplied and its time-sensitive steps are chips, each opening its full line.
//
// DOM-free, so what the strip says is testable; apps/render/shell/week.ts builds it.
import type { Results } from "../types.js";
import { entryTable, duration, type EntryTable } from "./entries.js";
import { planChip } from "./plan.js";
import { classLines, count, deadlinesLine, explain, figures, finite, inputsLine, pct, stepsLine } from "./sentences.js";

export interface Figure {
  /** Stable, for the page to find a figure again: avg, wait, busy, rerouted, deadlines. */
  key: string;
  value: string;
  label: string;
  /** The sentence opened from it. */
  say: string;
  /** Further lines of the opened panel, after `say`. */
  lines?: string[];
}

export interface Chip {
  key: string;
  label: string;
  say: string;
  /** A table of the opened panel, after `say`. */
  table?: EntryTable;
}

export interface Strip {
  /** Said instead of the figures when there are none to show: no run, or nothing finished. */
  note: string;
  figures: Figure[];
  chips: Chip[];
}

const plural = (n: number, one: string, many = `${one}s`): string => `${count(n)} ${n === 1 ? one : many}`;

function deadlines(r: Results): Figure[] {
  const d = r.deadlines;
  const say = deadlinesLine(r);
  if (!d || !say) return [];
  return [{ key: "deadlines", value: `${count(finite(d.met))}/${count(finite(d.with))}`, label: "on time", say }];
}

/** "3 late steps", "12 time-sensitive steps", "2 visits given up": what `stepsLine` is about. */
function stepsLabel(r: Results): string {
  const t = r.time_sensitive;
  const parts: string[] = [];
  if (t && t.steps > 0) parts.push(t.late > 0 ? plural(t.late, "late step") : plural(t.steps, "time-sensitive step"));
  if ((r.abandoned ?? 0) > 0) parts.push(`${plural(r.abandoned ?? 0, "visit")} given up`);
  return parts.join(", ");
}

function chips(r: Results): Chip[] {
  const out: Chip[] = [];
  const table = entryTable(r);
  if (table) out.push({ key: "entries", label: "by experiment", say: "Submission to result.", table });
  const supplied = r.inputs ?? [];
  if (supplied.length) out.push({ key: "inputs", label: `${plural(supplied.length, "input")} supplied`, say: inputsLine(r) });
  const steps = stepsLine(r);
  if (steps) out.push({ key: "steps", label: stepsLabel(r), say: steps });
  const plan = planChip(r);
  if (plan) out.push(plan);
  return out;
}

/** `refusal`: why the last run did not happen; said in place of figures, never beside old ones. */
export function strip(r: Results | null, refusal: string | null = null): Strip {
  if (refusal) return { note: refusal, figures: [], chips: [] };
  if (!r) return { note: "No week has run yet.", figures: [], chips: [] };
  const f = figures(r);
  const said = explain(r);
  const busy: Figure = { key: "busy", value: pct(f.busy), label: "busy", say: said.busy, lines: classLines(r) };
  if (f.completed === 0) return { note: "No experiment finished this week.", figures: [busy], chips: chips(r) };
  const waitShare = f.avg > 0 ? (100 * f.wait) / f.avg : 0;
  return {
    note: "",
    figures: [
      { key: "avg", value: duration(f.avg), label: "average", say: said.avg },
      { key: "wait", value: pct(waitShare), label: "waiting", say: said.wait },
      busy,
      { key: "exec", value: pct(f.exec), label: "efficient", say: said.exec },
      { key: "rerouted", value: pct(f.reroutedPct), label: "rerouted", say: said.rerouted },
      ...deadlines(r),
    ],
    chips: chips(r),
  };
}
