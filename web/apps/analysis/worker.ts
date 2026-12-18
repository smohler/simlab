// The analysis worker, bundled on its own as web/analysis.js: batches of runs — all 34 rules, a
// lever table, a sweep, a side-by-side pair — off the page's thread, in the same WASM package
// the page runs a single week in. Each run is WASM `summarize` (wasm/src/summary.rs): the
// headline figures only, never the recorded visits a single run animates.
//
// A study (lib/analysis/sizing.ts) is measured the same way, one row at a time.
//
// It also runs the page's single weeks (#81), in an instance of its own (apps/analysis/runworker.ts):
// a run of 8 000 experiments takes seconds, and on the page's thread it froze the tab for all of
// them, and a panic there left the page stuck. Here it costs one run.
//
// One batch at a time, in the order they were posted; between two runs the worker yields, so a
// `cancel` posted meanwhile is heard before the next run starts rather than after the batch.
import init, { lab_step, load_point, simulate, simulate_experiments, simulate_lab, summarize, wasmUrl, zone_step } from "../../wasm.js";
import type { GrowRow, LoadRow, Study, StudyRow } from "../../lib/analysis/sizing.js";
import { clean, type Job, type Outcome, type Reply, type Request, type RunReply, type RunRequest } from "../../lib/analysis/protocol.js";

const ready = init({ module_or_path: wasmUrl() });
const cancelled = new Set<number>();
let queue: Promise<void> = Promise.resolve();

const post = (r: Reply): void => (self as unknown as Worker).postMessage(r);
const breathe = (): Promise<void> => new Promise((r) => setTimeout(r, 0));

function runOne(job: Job): Outcome {
  try {
    const lab = job.lab ? JSON.stringify(job.lab) : "";
    const out = summarize(JSON.stringify(job.params), lab, job.experiments ?? "", BigInt(job.seed));
    return clean(JSON.parse(out));
  } catch (e) {
    // A panic inside the engine: this run is lost, the batch goes on.
    return { error: String(e instanceof Error ? e.message : e) };
  }
}

async function batch(id: number, jobs: Job[]): Promise<void> {
  await ready;
  for (let index = 0; index < jobs.length && !cancelled.has(id); index++) {
    post({ id, index, outcome: runOne(jobs[index]) });
    await breathe();
  }
  cancelled.delete(id);
  post({ id, finished: true });
}

/** The study's rows in order, until it says it has ended. */
function* rowsOf(s: Study): Generator<StudyRow> {
  const { params, lab, experiments, seed } = s.job;
  const week = [JSON.stringify(params), lab ? JSON.stringify(lab) : "", experiments ?? "", BigInt(seed)] as const;
  const ask = <T>(text: string): T => {
    const out = JSON.parse(text);
    if (out.error) throw new Error(out.error);
    return out;
  };
  if (s.kind === "load") {
    for (let i = 0, of = 1; i < of; i++) {
      const r = ask<LoadRow>(load_point(...week, i));
      of = r.row.of;
      yield r;
    }
    return;
  }
  // A zone's next is its copies plus one, as a list of one.
  const step = (counts: number[]): string => (s.kind === "zone" ? zone_step(...week, s.zone, counts[0], s.most) : lab_step(...week, JSON.stringify(counts), s.most, s.until ?? ""));
  for (let counts: number[] | null = s.kind === "zone" ? [1] : []; counts; ) {
    const r: GrowRow = ask<GrowRow>(step(counts));
    counts = r.row.next;
    yield r;
  }
}

async function study(id: number, s: Study): Promise<void> {
  await ready;
  let why: string | undefined;
  try {
    for (const row of rowsOf(s)) {
      if (cancelled.has(id)) break;
      post({ id, row });
      await breathe();
    }
  } catch (e) {
    why = String(e instanceof Error ? e.message : e);
  }
  cancelled.delete(id);
  post({ id, finished: true, why });
}

/** A single run's JSON text, as the page's own WASM call used to return it. */
function simulateJob(job: Job): string {
  const p = JSON.stringify(job.params);
  const lab = job.lab ? JSON.stringify(job.lab) : "";
  if (job.experiments !== null) return simulate_experiments(p, job.experiments, lab, BigInt(job.seed));
  return job.lab ? simulate_lab(p, lab, BigInt(job.seed)) : simulate(p, BigInt(job.seed));
}

async function single(id: number, job: Job): Promise<void> {
  await ready;
  let reply: RunReply;
  try {
    reply = { id, json: simulateJob(job) };
  } catch (e) {
    reply = { id, error: String(e instanceof Error ? e.message : e) };
  }
  (self as unknown as Worker).postMessage(reply);
}

self.onmessage = (e: MessageEvent<Request | RunRequest>) => {
  const m = e.data;
  if ("run" in m) single(m.id, m.run);
  else if ("cancel" in m) cancelled.add(m.cancel);
  else queue = queue.then(() => ("study" in m ? study(m.id, m.study) : batch(m.id, m.jobs)));
};
