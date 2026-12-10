// Where the week's experiments come from: named experiments with counts (explist.ts, handed over
// as the file they make), generated from the pattern in the params store, or
// an experiment file (`--experiments`) the person brought in. The file's text is held here,
// as read — the engine parses and validates it (WASM `describe_experiments`), never the page —
// and while it is in force it IS the demand: every run posts it (apps/render/state.ts).
//
// DOM-free state with listeners, like the params store; `resetWorkFile` is the test seam.

/** What a valid file holds, as `protocol::describe` reports it. */
export interface Described {
  experiments: number;
  samples: [number, number];
  steps: [number, number];
  /** The last arrival, in minutes from the start. */
  last_arrival: number;
}

export interface ExperimentFile {
  name: string;
  text: string;
  described: Described;
}

export type Source = "list" | "pattern" | "file";

/** What the list of experiments saves as. */
export const LIST_FILE = "experiments.json";

let file: ExperimentFile | null = null;
let list: ExperimentFile | null = null;
let listed = "";
let source: Source = "pattern";
let saved: { text: string; caveats: string[] } | null = null;
const listeners = new Set<() => void>();

function emit(): void {
  for (const fn of [...listeners]) fn();
}

export function resetWorkFile(): void {
  file = null;
  list = null;
  source = "pattern";
  saved = null;
  listeners.clear();
}

/** Hear of every change to the file or the source. */
export function onWorkChange(fn: () => void): void {
  listeners.add(fn);
}

export function workSource(): Source {
  return source;
}

export function setWorkSource(next: Source): void {
  if (next === source) return;
  source = next;
  emit();
}

/** The loaded file, whichever source is chosen. */
export function experimentFile(): ExperimentFile | null {
  return file;
}

/** A loaded file becomes the source. `null` forgets it and returns to the pattern. */
export function setExperimentFile(next: ExperimentFile | null): void {
  file = next;
  source = next ? "file" : "pattern";
  emit();
}

/** The list of experiments, as the file it makes and as one line; it runs while it is chosen. */
export function setListFile(next: ExperimentFile, summary: string): void {
  const same = list?.text === next.text;
  (list = next), (listed = summary);
  if (!same && source === "list") emit();
}

/** The list in one line while it is the week, else "". */
export function listInForce(): string {
  return source === "list" && list ? listed : "";
}

/** The file (or the list's file) runs only while it is there AND chosen. */
export function activeExperimentFile(): ExperimentFile | null {
  if (source === "pattern") return null;
  return source === "file" ? file : list;
}

/** "Save as a file" remembers what it wrote, so loading that file back can say it is the
 * generated week (and what the format could not carry). */
export function noteSaved(text: string, caveats: string[]): void {
  saved = { text, caveats };
}

/** The caveats of the saved week this text is, or `null` when it is not one. */
export function savedCaveats(text: string): string[] | null {
  return saved && saved.text === text ? saved.caveats : null;
}

const count = (n: number, one: string, many = `${one}s`): string => `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;
const range = ([lo, hi]: [number, number], one: string, many: string): string => (lo === hi ? count(lo, one, many) : `${lo} to ${hi} ${many}`);

function when(lastArrival: number): string {
  if (lastArrival <= 0) return "all arriving at the start";
  return `across ${count(Math.max(1, Math.ceil(lastArrival / 1440)), "day")}`;
}

/** "900 experiments across 7 days, each 2 to 3 plates and 3 to 14 processing steps."
 *
 * A file counts processing STEPS (one per `steps[]` entry), where the Work pattern counts
 * ROUNDS (crates/workload/src/protocol/export.rs), so a saved 3-to-5-round week reads 3 to 14 here. Saying
 * "processing steps" keeps the two figures from reading as a contradiction on one screen. */
export function fileSentence(d: Described): string {
  const plates = range(d.samples, "plate", "plates");
  const steps = range(d.steps, "processing step", "processing steps");
  if (d.experiments === 1) return `1 experiment, ${arriving(d.last_arrival)}, with ${plates} and ${steps}.`;
  return `${count(d.experiments, "experiment")} ${when(d.last_arrival)}, each ${plates} and ${steps}.`;
}

function arriving(at: number): string {
  return at <= 0 ? "arriving at the start" : `arriving on day ${Math.floor(at / 1440) + 1}`;
}

/** What a saved week is, said after its sentence; empty for any other file. */
export function savedSentence(caveats: string[] | null): string {
  if (caveats === null) return "";
  if (!caveats.length) return "The generated week, saved: results match exactly.";
  return `The generated week, saved. ${caveats.join(" ")}`;
}

/** The file's size in the terms the WASM/server routing reads (computeroute.ts). */
export function fileScale(d: Described): { total_experiments: number; samples_max: number; steps_max: number } {
  return { total_experiments: d.experiments, samples_max: d.samples[1], steps_max: d.steps[1] };
}
