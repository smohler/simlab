// "This week": a finished run's results written as sentences — the average experiment, how much
// of it was waiting, how many were rerouted, how busy the instruments were. Since 2026-11-29 the
// Lab view no longer prints them at rest ("so much statically displayed text on the simulation
// for god sakes", user): the results strip (lib/week/strip.ts) shows the figures, and each
// figure's sentence here is what opens when it is clicked. One line of it is the preview beside an
// open sheet.
//
// Pure text from `Results`; nothing is recomputed. "Waiting" is `avg_idle_time`, the minutes
// a plate stood at an instrument waiting for it (the CLI's "Avg idle time"), and the reroute
// share is over COMPLETED experiments, as `simlab` prints it (src/cli/output.rs).
import type { ClassUse, Results } from "../types.js";

export interface WeekFigures {
  total: number;
  completed: number;
  avg: number;
  wait: number;
  rerouted: number;
  /** Rerouted as a percentage of completed, 0-100. */
  reroutedPct: number;
  /** Facility utilization, 0-100. */
  busy: number;
  /** Execution efficiency, 0-100. */
  exec: number;
}

/** Past this many minutes the average is also said in hours. */
export const HOURS_FROM = 600;

// Rust NaN reaches JSON as `null`; a sentence must never say "NaN minutes".
export const finite = (x: number | null | undefined): number => (Number.isFinite(x) ? (x as number) : 0);

export function figures(r: Results): WeekFigures {
  const completed = finite(r.completed);
  const rerouted = finite(r.rerouted);
  return {
    total: finite(r.total),
    completed,
    avg: finite(r.avg_time),
    wait: finite(r.avg_idle_time),
    rerouted,
    reroutedPct: completed > 0 ? (100 * rerouted) / completed : 0,
    busy: finite(r.facility_utilization),
    exec: finite(r.execution_efficiency),
  };
}

/** Minutes as the sentences print them: "2,723.0". */
export function minutes(x: number): string {
  return x.toLocaleString("en-US", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
}

export const count = (n: number): string => n.toLocaleString("en-US");
export const pct = (x: number): string => `${x.toFixed(1)}%`;

/** ", about 45 hours" once the average is long enough to be easier read in hours. */
function inHours(avg: number): string {
  return avg >= HOURS_FROM ? `, about ${count(Math.round(avg / 60))} hours` : "";
}

function timeSentence(f: WeekFigures): string {
  const who = f.completed === f.total
    ? `All ${count(f.total)} experiments`
    : `The ${count(f.completed)} of ${count(f.total)} experiments that finished`;
  return `${who} took ${minutes(f.avg)} minutes on average, arrival to finish${inHours(f.avg)}.`;
}

function rerouteSentence(f: WeekFigures): string {
  if (f.rerouted === 0) return "No experiment was rerouted.";
  const [noun, verb] = f.rerouted === 1 ? ["experiment", "was"] : ["experiments", "were"];
  return `${count(f.rerouted)} ${noun} (${pct(f.reroutedPct)}) ${verb} rerouted after a failure.`;
}

/** One sentence per figure of the results strip, said when that figure is opened. */
export interface Explained {
  avg: string;
  wait: string;
  busy: string;
  rerouted: string;
  exec: string;
}

export function explain(r: Results): Explained {
  const f = figures(r);
  const busy = `Instruments were busy ${pct(f.busy)} of the time.`;
  const exec = `${pct(f.exec)} of the time from first start to finish was work; the rest was transit and waiting.`;
  if (f.completed === 0) {
    const none = "No experiment finished this week.";
    return { avg: none, wait: none, busy, rerouted: none, exec: none };
  }
  const wait = `${minutes(f.wait)} of those ${minutes(f.avg)} minutes were waiting for an instrument.`;
  return { avg: timeSentence(f), wait, busy, rerouted: rerouteSentence(f), exec };
}

const busyLine = (name: string, u: ClassUse): string => `${name}: ${count(finite(u.instruments))} instrument${u.instruments === 1 ? "" : "s"}, ${pct(finite(u.busy_pct))} busy`;

/** One line per instrument class the lab holds, for the "busy" figure's popover: its name, how
 * many instruments it has and how busy they were; a class the lab types has a line per type
 * instead. Empty when the run carries no split. */
export function classLines(r: Results): string[] {
  return (r.class_use ?? []).flatMap((c) => {
    const types = (r.type_use ?? []).filter((t) => t.class === c.class);
    if (!types.some((t) => t.type)) return [busyLine(c.class, c)];
    return types.map((t) => busyLine(t.type ?? `Other ${c.class}`, t));
  });
}

/** What the run supplied for its rule, or stood in for, as the CLI summary's "Inputs
 * supplied:" says it; empty when every input the rule ranks on was the person's own. */
export function inputsLine(r: Results): string {
  const notes = (r.inputs ?? []).map((s) => s.note);
  return notes.length ? `Inputs supplied: ${notes.join("; ")}.` : "";
}

/** How the week fared against its deadlines, as the CLI summary's "Deadlines:" line says it;
 * empty when no experiment carries one. Whatever the rule, so one that ignores deadlines shows. */
export function deadlinesLine(r: Results): string {
  const d = r.deadlines;
  if (!d || finite(d.with) === 0) return "";
  const head = `${count(finite(d.met))} of ${count(finite(d.with))} experiments finished by their deadline`;
  if (finite(d.missed) === 0) return `${head}.`;
  return `${head}; ${count(finite(d.missed))} missed it, the worst by ${minutes(finite(d.max_lateness))} minutes.`;
}

/** Time-sensitive steps and visits given up on, as the CLI summary's "Time-sensitive:" and
 * "Not performed:" lines say them; empty when the week has neither. */
export function stepsLine(r: Results): string {
  const t = r.time_sensitive;
  const parts: string[] = [];
  if (t && finite(t.steps) > 0) {
    const late = finite(t.late) === 0 ? "none later than its max_wait" : `${count(finite(t.late))} later than max_wait, the worst by ${minutes(finite(t.worst_lateness))} minutes`;
    parts.push(`${count(finite(t.steps))} time-sensitive steps started, ${late}.`);
  }
  if (finite(r.abandoned ?? 0) > 0) parts.push(`${count(finite(r.abandoned ?? 0))} visits were given up after repeated failures.`);
  return parts.join(" ");
}

/** The same run in one line, for the preview beside a sheet. */
export function oneLine(r: Results | null): string {
  if (!r) return "No week has run yet.";
  const f = figures(r);
  if (f.completed === 0) return "No experiment finished this week.";
  return `${minutes(f.avg)} min per experiment, ${minutes(f.wait)} of it waiting.`;
}
