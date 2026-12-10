// Every run a comparison has finished, filed by its configuration (params, lab, seed), so a
// second look at the same lab — switching Compare tabs and back, reopening the ranking, the
// lever table reusing the ranking's runs — costs nothing. A run is a pure function of its key
// (the engine is seeded), so a cached figure is exactly what running again would give.
import { configKey } from "../week/ranking.js";
import type { Job, Outcome } from "./protocol.js";

export function jobKey(job: Job): string {
  return configKey({ ...job.params, experiments: job.experiments }, job.lab, job.seed);
}

/** Past this many runs the oldest are forgotten; a sweep or a ranking is ~30. */
const LIMIT = 2000;

const known = new Map<string, Outcome>();

export function cached(job: Job): Outcome | undefined {
  return known.get(jobKey(job));
}

export function remember(job: Job, outcome: Outcome): void {
  const key = jobKey(job);
  known.delete(key);
  known.set(key, outcome);
  if (known.size > LIMIT) known.delete(known.keys().next().value as string);
}

/** The jobs not yet known, each once, by index into `jobs`: what a batch must actually run. */
export function missing(jobs: readonly Job[]): number[] {
  const seen = new Set<string>();
  const out: number[] = [];
  jobs.forEach((job, i) => {
    const key = jobKey(job);
    if (known.has(key) || seen.has(key)) return;
    seen.add(key);
    out.push(i);
  });
  return out;
}

/** Test seam. */
export function forgetAll(): void {
  known.clear();
}
