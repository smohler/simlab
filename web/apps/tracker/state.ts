// Tracker state management
import type { SimOutput, Outcome, DotPath } from "../../lib/types.js";

let trackedIdx: number | null = null;

export function getTracked(data: SimOutput): Outcome | null {
  if (trackedIdx === null) return null;
  return data.results.experiments[trackedIdx] ?? null;
}

// A dot is only drawn while it sits at a node or rides between two, i.e.
// inside [first arrival, last departure]. An experiment sits inside
// [arrival, finish) long before and after that: it can be queued for storage
// with nothing on the canvas yet, which is what made the tracker open on
// experiments showing no motion.
function dotSpan(dot: DotPath): [number, number] | null {
  const start = dot.arrivals[0];
  const end = dot.departures[dot.departures.length - 1];
  return start === undefined || end === undefined ? null : [start, end];
}

export function isMoving(exp: Outcome, t: number): boolean {
  for (const dot of exp.path.dots) {
    const span = dotSpan(dot);
    if (span && t >= span[0] && t <= span[1]) return true;
  }
  return false;
}

function motionStart(exp: Outcome): number {
  let start = Infinity;
  for (const dot of exp.path.dots) {
    const span = dotSpan(dot);
    if (span && span[0] < start) start = span[0];
  }
  return start;
}

// Newest mover wins; no candidate leaves the panel on "waiting…" rather than
// falling back to experiment 0, which is finished for most of the run.
export function pickTracked(data: SimOutput, t: number): void {
  const exps = data.results.experiments;
  let best: number | null = null;
  let bestStart = -Infinity;
  for (let i = 0; i < exps.length; i++) {
    if (!isMoving(exps[i], t)) continue;
    const start = motionStart(exps[i]);
    if (start > bestStart) [best, bestStart] = [i, start];
  }
  trackedIdx = best;
}

export function isTrackedStale(data: SimOutput, t: number): boolean {
  const tr = getTracked(data);
  return tr ? !isMoving(tr, t) : true;
}

export function trackerWidth(): number {
  return 280;
}
