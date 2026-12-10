// What every instrument is doing at one simulated minute, for the Lab view's bench overview
// (apps/render/shell/benchgrid.ts): each instrument is one mark, and the mark says one of four
// states. Read straight off the run's recorded visit stamps; nothing is predicted.
//
// A plate holds an instrument over `[arrivals[i] + idles[i], departures[i])` and waits for it over
// `[arrivals[i], arrivals[i] + idles[i])`, the same split the engine's occupancy uses
// (crates/engine/src/engine/runner/occupancy.rs). So an instrument is:
//
// - down    while a failure holds it (`Failure.time` to `.end`), whatever else is true;
// - waiting while plates wait there and one is being worked on: a queue has formed;
// - queued  while plates wait there and none is: the lab is closed (or the instrument only just
//           came free);
// - busy    while a plate is being worked on there and none waits;
// - idle    otherwise.
import type { Failure, Outcome } from "./types.js";

export type NodeState = "idle" | "busy" | "queued" | "waiting" | "down";

/** What an instrument is once `add` is known of it too. */
function join(now: NodeState, add: NodeState): NodeState {
  if (now === "down" || add === "down") return "down";
  if (now === "idle" || now === add) return add;
  return "waiting"; // worked on and waited for
}

function raise(states: NodeState[], node: number, to: NodeState): void {
  if (node >= 0 && node < states.length) states[node] = join(states[node], to);
}

/** The state a plate's visit `i` puts its instrument in at `t`, or null when it is not there. */
function visitState(arrive: number, wait: number, depart: number, t: number): NodeState | null {
  if (t < arrive || t >= depart) return null;
  return t < arrive + wait ? "queued" : "busy";
}

function markVisits(states: NodeState[], o: Outcome, t: number): void {
  for (const dot of o.path.dots) {
    for (let i = 0; i < dot.steps.length; i++) {
      const s = visitState(dot.arrivals[i], dot.idles?.[i] ?? 0, dot.departures[i], t);
      if (s) raise(states, dot.steps[i], s);
    }
  }
}

/** One state per instrument id, `0..count`, at simulated minute `t`. `busyNodes` are marked busy
 * whatever the stamps say: a cloud run's devices with an operation open right now (live/). */
export function nodeStates(
  count: number,
  exps: Outcome[],
  failures: Failure[],
  t: number,
  busyNodes: number[] = [],
): NodeState[] {
  const states: NodeState[] = new Array(count).fill("idle");
  for (const o of exps) if (o.arrival <= t && t <= o.finish) markVisits(states, o, t);
  for (const n of busyNodes) raise(states, n, "busy");
  for (const f of failures) if (t >= f.time && t <= f.end) raise(states, f.node, "down");
  return states;
}
