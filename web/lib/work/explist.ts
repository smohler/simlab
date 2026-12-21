// The week as a list of experiments, each with how many times it runs: one experiment 800 times,
// or a few with counts. Each is a row of stages; the steps of a stage stand side by side, each on
// its own plates. A plate goes through its steps in order and nothing else is declared: a step
// waits for the last earlier step of each of its plates, which is what makes work split and come
// back together. A step's type is what kind
// of instrument it needs within its class ("Incubator"): on a lab that gives its instruments types it runs only on one of it. It becomes an
// experiment file (`toSubmission`), so it runs through the same engine path as one a person wrote:
// the engine draws each copy's arrival (crates/workload/src/protocol/counts.rs).
import type { Timing } from "../labmodel.js";

/** The classes a processing step may name: the four of capacity x duration, in the class table's
 * order (lib/labsheet/classes.ts). A single-plate reader's step is Single/Short like any other. */
export const STEP_CLASSES = ["ss", "sl", "ms", "ml"] as const;
export type StepClass = (typeof STEP_CLASSES)[number];

export const CLASS_NAME: Readonly<Record<StepClass, string>> = { ss: "Single/Short", sl: "Single/Long", ms: "Multi/Short", ml: "Multi/Long" };
/** The file format's name for each (crates/workload/src/protocol/kinds.rs). Single/Short has no kind
 * word there, so the file names it by its class label, which the engine reads as well. */
const KIND: Readonly<Record<StepClass, string>> = { ss: "Single/Short", sl: "incubate", ms: "liquid", ml: "liquidslow" };

/** The classes a measurement may run on: the same four. A reader of one plate at a time (Single/Short,
 * or Single/Long for a long read), or one loaded with several plates before its read (a stacker reader, Multi). */
export const READ_CLASSES = STEP_CLASSES;
export type ReadClass = StepClass;
export const READ_NAME = CLASS_NAME;

/** A measurement's class: Single/Long unless it says otherwise, as the engine's own default. */
export const readClass = (r: ListExperiment["read"]): ReadClass => r.cls ?? "sl";

export interface ListStep {
  name: string;
  type: string;
  cls: StepClass;
  /** The file's `duration`: minutes (0 = the instrument's own time), or a distribution (stepmins.ts). */
  minutes: Timing;
  /** The plates it takes, from 0; null = every plate. */
  plates: number[] | null;
}

export interface ListExperiment {
  name: string;
  count: number;
  plates: number;
  /** Hours after arrival it is due; 0 = no due time. */
  dueHours: number;
  /** In order; the steps of one stage run side by side. Never empty, nor is a stage. */
  stages: ListStep[][];
  /** The measurement every experiment ends on: on an instrument of its type and class (`cls`,
   * Single/Long when absent; the file's `measure_kind`). */
  read: { name: string; type: string; minutes: number; cls?: ReadClass };
  /** The workcell zone it runs in (a lab bench's `zone`); absent: any bench. */
  zone?: string;
  /** The plates discarded after their last step, from 0: never measured or returned. The lab
   * then needs a trash instrument (crates/workload/src/protocol/format.rs `trash`). */
  trash?: number[];
  /** Switched off: kept in the list, left out of the week. */
  off?: boolean;
}

export const step = (name: string, type: string, cls: StepClass, minutes: Timing, plates: number[] | null = null): ListStep => ({ name, type, cls, minutes, plates });
const read = (): ListExperiment["read"] => ({ name: "Read", type: "Plate reader", minutes: 10, cls: "ss" });

/** Concrete starting points, in the order "Add an experiment" offers them. */
export const EXAMPLES: readonly ListExperiment[] = [
  { name: "Viability assay", count: 400, plates: 1, dueHours: 8, read: read(),
    stages: [[step("Dispense", "Liquid handler", "ml", 15)], [step("Incubate", "Incubator", "sl", 60)]] },
  { name: "Time course", count: 100, plates: 2, dueHours: 8, read: read(),
    stages: [[step("Dispense", "Liquid handler", "ml", 15)],
      [step("Incubate 1 h", "Incubator", "sl", 60, [0]), step("Incubate 2 h", "Incubator", "sl", 120, [1])],
      [step("Stain", "Liquid handler", "ml", 10)]] },
  { name: "Sample prep", count: 100, plates: 2, dueHours: 12, read: read(),
    stages: [[step("Lyse", "Liquid handler", "ml", 15)], [step("Extract", "Extraction robot", "ml", 45)], [step("Elute", "Liquid handler", "ml", 15)]] },
];

const copyStep = (s: ListStep): ListStep => ({ ...s, minutes: structuredClone(s.minutes), plates: s.plates && [...s.plates] });

export const copyOf = (e: ListExperiment): ListExperiment => ({ ...e, stages: e.stages.map((g) => g.map(copyStep)), read: { ...e.read }, ...(e.trash ? { trash: [...e.trash] } : {}) });

/** The example "Add an experiment" adds: the first not in the list, else the first again. */
export function nextExample(list: readonly ListExperiment[]): ListExperiment {
  return copyOf(EXAMPLES.find((x) => !list.some((e) => e.name === x.name)) ?? EXAMPLES[0]);
}

const every = (n: number): number[] => Array.from({ length: n }, (_, p) => p);

/** A step's plates on an experiment of `n`: the ones it names that exist, else every one. */
export function platesOf(s: ListStep, n: number): number[] {
  const held = (s.plates ?? []).filter((p) => p < n);
  return held.length ? held : every(n);
}

/** "all", "1", "1-3, 5": the plates a step takes, counted from 1 as people count. */
export function platesText(s: ListStep, n: number): string {
  const ps = platesOf(s, n);
  if (ps.length === n) return "all";
  const runs: number[][] = [];
  for (const p of ps) {
    const last = runs[runs.length - 1];
    if (last && p === last[last.length - 1] + 1) last.push(p);
    else runs.push([p]);
  }
  return runs.map((r) => (r.length > 1 ? `${r[0] + 1}-${r[r.length - 1] + 1}` : String(r[0] + 1))).join(", ");
}

/** What someone typed, as plates from 0: null for all, undefined when it names none of `n`. */
export function readPlates(text: string, n: number): number[] | null | undefined {
  const t = text.trim().toLowerCase();
  if (t === "" || t === "all") return null;
  const found = new Set<number>();
  for (const part of t.split(",")) {
    const m = part.trim().match(/^(\d+)(?:\s*-\s*(\d+))?$/);
    if (!m) return undefined;
    for (let p = Number(m[1]); p <= Math.min(Number(m[2] ?? m[1]), n); p++) if (p >= 1 && p <= n) found.add(p - 1);
  }
  if (!found.size) return undefined;
  return found.size === n ? null : [...found].sort((a, b) => a - b);
}

/** A step beside stage `k`'s: the stage's plates are dealt out again, one more plate if it needs it. */
export function addBeside(e: ListExperiment, k: number): void {
  const stage = e.stages[k];
  stage.push(copyStep(stage[stage.length - 1]));
  e.plates = Math.max(e.plates, stage.length);
  stage.forEach((s, i) => (s.plates = every(e.plates).filter((p) => p % stage.length === i)));
}

/** Take a step out; a stage left with one step takes every plate, one left with none goes. */
export function removeStep(e: ListExperiment, k: number, i: number): void {
  e.stages[k].splice(i, 1);
  if (e.stages[k].length === 1) e.stages[k][0].plates = null;
  if (!e.stages[k].length) e.stages.splice(k, 1);
}

export interface Chained {
  step: ListStep;
  samples: number[];
  deps: number[];
}

/** Every step in order with the steps it waits for: the last earlier one of each of its plates. */
export function chained(e: ListExperiment): Chained[] {
  const last = new Map<number, number>();
  return e.stages.flat().map((s, i) => {
    const samples = platesOf(s, e.plates);
    const deps = [...new Set(samples.flatMap((p) => last.get(p) ?? []))].sort((a, b) => a - b);
    samples.forEach((p) => last.set(p, i));
    return { step: s, samples, deps };
  });
}

/** A type, when one is named: the engine refuses a blank one. */
const named = (field: string, type: string): Record<string, string> => (type.trim() ? { [field]: type.trim() } : {});

/** `measure_kind` when the measurement is not on the engine's default class, Single/Long. */
const measureKind = (e: ListExperiment): { measure_kind?: string } => (readClass(e.read) === "sl" ? {} : { measure_kind: READ_NAME[readClass(e.read)] });

/** `trash` as the file states it: the plates that exist, once each, in order; nothing when none is. */
function trashOf(e: ListExperiment): { trash?: number[] } {
  const ps = [...new Set((e.trash ?? []).filter((p) => p >= 0 && p < e.plates))].sort((a, b) => a - b);
  return ps.length ? { trash: ps } : {};
}

/** The list as the file `simlab --experiments` runs. */
export function toSubmission(list: readonly ListExperiment[]): string {
  const experiments = list.filter((e) => !e.off).map((e) => ({
    name: e.name, count: e.count, samples: e.plates, ...(e.dueHours > 0 ? { due_in: e.dueHours * 60 } : {}), ...(e.zone ? { zone: e.zone } : {}),
    steps: chained(e).map(({ step: s, samples, deps }) => ({ name: s.name, ...named("type", s.type), kind: KIND[s.cls], samples, deps, duration: s.minutes })),
    measure_min: e.read.minutes, ...named("measure_type", e.read.type), ...measureKind(e), ...trashOf(e),
  }));
  return `${JSON.stringify({ experiments }, null, 1)}\n`;
}

/** "Viability assay × 400", "Viability assay × 400 and 2 more". */
export function listSummary(all: readonly ListExperiment[]): string {
  const list = all.filter((e) => !e.off), [first] = list;
  if (!first) return "";
  const head = `${first.name} × ${first.count.toLocaleString("en-US")}`;
  return list.length === 1 ? head : `${head} and ${list.length - 1} more`;
}
