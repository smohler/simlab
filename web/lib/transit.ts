// Plates carried between benches, read off a run's recorded stamps. A plate's gap between two
// visits is not all movement: it stands where it was, waiting for its siblings, and is carried
// over the hop's own transit minutes (the graph's edge), which end at the next arrival. So a carry
// is the last `transit` minutes of the gap, and only that is drawn as motion.
//
// A cross-bench gap SHORTER than its hop is not drawn: a failure moved that visit, and the record
// keeps the first arrival beside the final instrument (crates/engine/src/engine/core/record.rs),
// so no carry between those two took place then.
import type { Graph, SimOutput } from "./types.js";

export interface Leg {
  from: number;
  to: number;
  start: number;
  end: number;
  rerouted: boolean;
}

/** A leg at a minute: how far along it the plate is (1 = delivered) and how faded its trail is. */
export interface Carry extends Leg {
  at: number;
  /** 1 while under way, then down to 0. */
  glow: number;
}

type Hop = (a: number, b: number) => number;

/** Minutes to carry a plate from one instrument to another: the graph's own edge weights. */
function hopMinutes(graph: Graph): Hop {
  const key = (a: number, b: number): number => Math.min(a, b) * graph.nodes.length + Math.max(a, b);
  const weights = new Map(graph.edges.map((e) => [key(e.from, e.to), e.weight]));
  return (a, b) => (a === b ? 0 : (weights.get(key(a, b)) ?? 0));
}

/** When the plate sets off on a hop that ends at `arrival`, having been free since `free`. */
export function setsOff(free: number, arrival: number, hop: number): number {
  return Math.max(free, arrival - hop);
}

/** How plates move in a lab: a hop's minutes, and whether it joins two benches. */
export interface Moves {
  hop: Hop;
  crosses(a: number, b: number): boolean;
}

const moves = new WeakMap<Graph, Moves>();

export function movesOf(graph: Graph): Moves {
  let m = moves.get(graph);
  if (!m) {
    const bench = new Map(graph.nodes.map((n) => [n.id, n.bench]));
    moves.set(graph, (m = { hop: hopMinutes(graph), crosses: (a, b) => bench.get(a) !== bench.get(b) }));
  }
  return m;
}

const SLACK = 1e-6;
const legs = new WeakMap<SimOutput["results"], Leg[]>();

function legsOfRun(data: SimOutput): Leg[] {
  const { hop, crosses } = movesOf(data.graph);
  const out: Leg[] = [];
  for (const { path } of data.results.experiments) {
    for (const dot of path.dots) {
      for (let i = 0; i + 1 < dot.arrivals.length; i++) {
        const [from, to, end] = [dot.steps[i], dot.steps[i + 1], dot.arrivals[i + 1]];
        const minutes = hop(from, to);
        if (!crosses(from, to) || end - dot.departures[i] < minutes - SLACK) continue;
        out.push({ from, to, start: setsOff(dot.departures[i], end, minutes), end, rerouted: path.rerouted });
      }
    }
  }
  return out.sort((a, b) => a.end - b.end);
}

/** Every bench-to-bench carry of the run, in order of delivery. */
export function legsOf(data: SimOutput): Leg[] {
  let found = legs.get(data.results);
  if (!found) legs.set(data.results, (found = legsOfRun(data)));
  return found;
}

/** First leg delivered at or after `t`. */
function firstEnding(all: Leg[], t: number): number {
  let [lo, hi] = [0, all.length];
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (all[mid].end < t) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/** The carries on screen at `t`: under way, or delivered within the last `linger` minutes. */
export function carriesAt(data: SimOutput, t: number, linger: number): Carry[] {
  const all = legsOf(data);
  const horizon = t + longestHop(data.graph);
  const out: Carry[] = [];
  for (let i = firstEnding(all, t - linger); i < all.length; i++) {
    const leg = all[i];
    if (leg.end > horizon) break;
    if (leg.start > t) continue;
    const span = leg.end - leg.start;
    const at = span > 0 ? Math.min(1, (t - leg.start) / span) : 1;
    out.push({ ...leg, at, glow: t <= leg.end ? 1 : 1 - (t - leg.end) / linger });
  }
  return out;
}

const longest = new WeakMap<Graph, number>();

function longestHop(graph: Graph): number {
  let max = longest.get(graph);
  if (max === undefined) longest.set(graph, (max = graph.edges.reduce((m, e) => Math.max(m, e.weight), 0)));
  return max;
}
