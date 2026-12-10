// The page's side of the analysis worker (worker.ts, served as analysis.js): hand it a batch
// of runs, hear each one finish, get the outcomes back in job order. Every finished run is filed
// in the cache (lib/analysis/cache.ts) as it lands, so a batch only sends the runs nobody has
// run yet, and a cancelled batch still keeps what it ran.
//
// A CHANNEL is one consumer — the ranking, the lever table, the sweep: a new batch on a channel
// cancels the one before it, because nothing will read that answer any more.
import { cached, missing, remember } from "../../lib/analysis/cache.js";
import { workerUrl, type Job, type Outcome, type Reply, type Request } from "../../lib/analysis/protocol.js";
import type { Study, StudyRow } from "../../lib/analysis/sizing.js";

export interface Progress {
  done: number;
  total: number;
}

/** Outcomes in job order, or `null` when the batch was cancelled before it finished. */
type Outcomes = (Outcome | undefined)[] | null;

interface Pending {
  jobs: Job[];
  /** Index into `jobs` of each job the worker was sent, in the order sent. */
  sent: number[];
  done: number;
  /** False once cancelled: its runs are still filed as they land, but nobody is told. */
  live: boolean;
  progress: (p: Progress) => void;
  resolve: (o: Outcomes) => void;
}

let worker: Worker | null = null;
let makeWorker = (): Worker => new Worker(workerUrl(), { type: "module" });
let nextId = 1;
const pending = new Map<number, Pending>();
const channels = new Map<string, number>();

/** Rows of a study, heard as they land; `end` hears why it stopped, if the engine refused it. */
interface Heard {
  row: (r: StudyRow) => void;
  end: (why: string | undefined) => void;
}
const studies = new Map<number, Heard>();
let studying: number | null = null;

// Not cached: a worker that failed to load says nothing about the runs, and the next batch
// spawns a new one to try again.
function failAll(why: string): void {
  for (const [id] of pending) finish(id, { error: why });
  for (const s of studies.values()) s.end(why);
  studies.clear();
  worker = null;
}

function spawn(): Worker {
  if (worker) return worker;
  worker = makeWorker();
  worker.onmessage = (e: MessageEvent<Reply>) => receive(e.data);
  worker.onerror = (e) => (e.preventDefault?.(), failAll("the analysis worker could not start"));
  return worker;
}

function finish(id: number, failed?: Outcome): void {
  const p = pending.get(id);
  if (!p) return;
  pending.delete(id);
  p.resolve(p.jobs.map((j) => cached(j) ?? failed));
}

function hear(s: Heard, r: Reply): void {
  if ("row" in r) return s.row(r.row);
  if (!("finished" in r)) return;
  studies.delete(r.id);
  s.end(r.why);
}

function receive(r: Reply): void {
  const s = studies.get(r.id);
  if (s) return hear(s, r);
  const p = pending.get(r.id);
  if (!p) return;
  if ("finished" in r) return finish(r.id);
  if ("row" in r) return;
  remember(p.jobs[p.sent[r.index]], r.outcome);
  p.done += 1;
  if (p.live) p.progress({ done: p.done, total: p.sent.length });
}

/** Run `jobs` (each distinct configuration once), reporting progress as runs finish. */
function runBatch(jobs: Job[], progress: (p: Progress) => void = () => {}): { id: number; done: Promise<Outcomes> } {
  const id = nextId++;
  const sent = missing(jobs);
  if (!sent.length) return { id, done: Promise.resolve(jobs.map(cached)) };
  const done = new Promise<Outcomes>((resolve) => pending.set(id, { jobs, sent, done: 0, live: true, progress, resolve }));
  progress({ done: 0, total: sent.length });
  spawn().postMessage({ id, jobs: sent.map((i) => jobs[i]) } satisfies Request);
  return { id, done };
}

/** Stop a batch: its promise answers `null`; the runs it finished stay cached. */
function cancelBatch(id: number): void {
  const p = pending.get(id);
  if (!p || !p.live) return;
  p.live = false;
  worker?.postMessage({ cancel: id } satisfies Request);
  p.resolve(null);
}

/** Run `jobs` on `channel`, cancelling whatever that channel was still running. */
export function runLatest(channel: string, jobs: Job[], progress?: (p: Progress) => void): Promise<Outcomes> {
  const before = channels.get(channel);
  if (before !== undefined) cancelBatch(before);
  const { id, done } = runBatch(jobs, progress);
  channels.set(channel, id);
  return done;
}

/** Stop the study being measured; nothing more of it is heard. */
export function stopStudy(): void {
  if (studying === null || !studies.delete(studying)) return;
  worker?.postMessage({ cancel: studying } satisfies Request);
}

/** Measure a study, in place of the one before it. */
export function runStudy(study: Study, heard: Heard): void {
  stopStudy();
  studying = nextId++;
  studies.set(studying, heard);
  spawn().postMessage({ id: studying, study } satisfies Request);
}

/** Test seam: build workers with `make` from now on, and forget the one running. */
export function useWorkerFactory(make: () => Worker): void {
  makeWorker = make;
  worker = null;
  pending.clear();
  studies.clear();
  channels.clear();
}

/** One run on no channel (nothing supersedes it): its outcome, or `undefined` when cancelled. */
export async function runOnce(job: Job): Promise<Outcome | undefined> {
  const out = await runBatch([job]).done;
  return out?.[0];
}
