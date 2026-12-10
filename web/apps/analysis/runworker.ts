// The page's single runs, off its thread (#81). A week of 8 000 experiments takes seconds in
// WASM; on the page's thread that froze the tab for all of them, and an engine panic there left
// the page stuck. Each run now goes to a worker of its own (the analysis bundle, worker.ts, in a
// second instance, so a single run never waits behind a ranking), and the tab stays live.
//
// One run at a time: a newer run stops the one still running where it stands (the worker is
// terminated, so its answer can never land late), and a run lost to a panic takes its worker with
// it, because the engine's memory after a panic is in no known state. Either way the next run
// starts a fresh worker.
import { workerUrl, type Job, type RunReply, type RunRequest } from "../../lib/analysis/protocol.js";
import type { SimOutput } from "../../lib/types.js";

/** A run's answer: its output, a refusal or a lost run's reason, or `null` when a newer run
 * took its place. */
export type RunAnswer = SimOutput | { error: string } | null;

interface InFlight {
  id: number;
  resolve: (a: RunAnswer) => void;
}

let makeWorker = (): Worker => new Worker(workerUrl(), { type: "module" });
let worker: Worker | null = null;
let current: InFlight | null = null;
let nextId = 1;

function retire(): void {
  worker?.terminate();
  worker = null;
}

function settle(answer: RunAnswer, retireWorker: boolean): void {
  const c = current;
  current = null;
  if (retireWorker) retire();
  c?.resolve(answer);
}

function hear(r: RunReply): void {
  if (!current || r.id !== current.id) return;
  if ("error" in r) return settle({ error: `the run was lost: ${r.error}` }, true);
  settle(JSON.parse(r.json), false);
}

function spawn(): Worker {
  if (worker) return worker;
  worker = makeWorker();
  worker.onmessage = (e: MessageEvent<RunReply>) => hear(e.data);
  worker.onerror = (e) => (e.preventDefault?.(), settle({ error: "the run worker could not start" }, true));
  return worker;
}

/** Stop the run in flight, if any: its promise answers `null`. */
export function stopRun(): void {
  if (current) settle(null, true);
}

/** Run one week off the page's thread, in place of any run still going. */
export function runInWorker(job: Job): Promise<RunAnswer> {
  stopRun();
  const id = nextId++;
  const done = new Promise<RunAnswer>((resolve) => (current = { id, resolve }));
  spawn().postMessage({ id, run: job } satisfies RunRequest);
  return done;
}

/** Test seam: build workers with `make` from now on, and forget the one running. */
export function useRunWorkerFactory(make: () => Worker): void {
  makeWorker = make;
  worker = null;
  current = null;
}
