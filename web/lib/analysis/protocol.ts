// What crosses between the page and the analysis worker (apps/analysis/worker.ts): a batch of
// runs out, progress and figures back. The worker answers each run with WASM `summarize`
// (wasm/src/summary.rs) — the headline figures only, never the recorded visits a single run
// animates — so a batch of thirty costs thirty runs, not thirty megabyte parses.
import type { Lab } from "../labmodel.js";
import { versioned } from "../http/version.js";
import type { Study, StudyRow } from "./sizing.js";

/** The worker's bundle (apps/analysis/worker.ts), for every instance the page starts: this
 * build's own copy (#78). */
export function workerUrl(): string {
  return versioned("analysis.js");
}

/** One run: params as a run posts them, a declared lab or none, an experiment file's text or
 * none (a file in force IS the week), and the seed. */
export interface Job {
  params: Record<string, unknown>;
  lab: Lab | null;
  experiments: string | null;
  seed: number;
}

/** A run's headline figures, as `engine::Results` holds them (percentages 0-100). */
export interface Summary {
  total: number;
  completed: number;
  rerouted: number;
  avg_time: number;
  avg_idle_time: number;
  avg_backlog_time: number;
  /** Submission to finish, the wait for room at the gate included: what rules rank on. */
  avg_result_time: number;
  execution_efficiency: number;
  facility_utilization: number;
  /** The geometric mean of execution efficiency and utilization: the CLI's "System eff". */
  system_efficiency: number;
  total_instruments: number;
  /** Busy share per instrument class (`Results.class_use`); optional for older fixtures. */
  class_use?: { class: string; instruments: number; busy_pct: number }[];
  /** Busy share per instrument type (`Results.type_use`), on a lab that types its instruments. */
  type_use?: { class: string; type: string | null; instruments: number; busy_pct: number }[];
  /** Each finished experiment's minutes from submission to result. */
  result_times?: number[];
  /** The lab's one-batch cells (`Graph::one_batch_cells`); absent for most labs. */
  one_batch_cells?: string[];
}

/** A run the engine refused: the message it gave. */
interface Refusal {
  error: string;
}

export type Outcome = Summary | Refusal;

export function refused(o: Outcome): o is Refusal {
  return "error" in o;
}

/** Page → worker: run these, or measure a study row by row, or stop running `cancel`. */
export type Request = { id: number; jobs: Job[] } | { id: number; study: Study } | { cancel: number };

/** Worker → page: each run's outcome as it finishes (by index into the batch's jobs), then
 * `finished` once the batch is through — or was cancelled part way. Sent one by one so the
 * page can show progress and keep what a cancelled batch had already run. */
export type Reply = { id: number; index: number; outcome: Outcome } | { id: number; row: StudyRow } | { id: number; finished: true; why?: string };

/** Page → worker: one single run, recorded visits and all, as the Lab view animates it
 * (apps/analysis/runworker.ts). Sent to a worker of its own, never queued behind a batch. */
export type RunRequest = { id: number; run: Job };

/** Worker → page: the run's JSON text as WASM wrote it (an engine refusal is `{"error": ..}`
 * inside it), or `error` when the engine panicked and the run was lost. */
export type RunReply = { id: number; json: string } | { id: number; error: string };

/** The figures a batch reads, made finite: Rust NaN reaches JSON as `null`. */
export function clean(o: Outcome): Outcome {
  if (refused(o)) return o;
  const out = { ...o };
  for (const k of Object.keys(out) as (keyof Summary)[]) if (out[k] === null || (typeof out[k] === "number" && !Number.isFinite(out[k]))) (out as Record<string, unknown>)[k] = 0;
  return out;
}
