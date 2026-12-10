// Simulation state and dot placement logic
import type { Ctx, DotPath, Failure, Outcome, Pt } from "../../lib/types.js";
import { setsOff, type Moves } from "../../lib/transit.js";
import { interpolatePoint } from "../../utils/canvas.js";
import { drawDot, drawPath } from "./drawing.js";

export function dotNodeId(dot: DotPath, time: number): number | null {
  for (let i = 0; i < dot.steps.length; i++) {
    if (time >= dot.arrivals[i] && time <= dot.departures[i])
      return dot.steps[i];
  }
  return null;
}

/** Between two visits a plate stands where it was until its carry sets off (lib/transit.ts), then
 * moves: on a hop within a bench as a dot here, on one between benches in apps/render/stage/transit.ts. */
interface Between {
  from: number;
  /** How far along the hop, 0 to 1; null while it still waits at `from`. */
  at: number | null;
  to: number;
}

export function between(dot: DotPath, time: number, hop: Moves["hop"]): Between | null {
  for (let i = 0; i + 1 < dot.steps.length; i++) {
    const [free, arrival] = [dot.departures[i], dot.arrivals[i + 1]];
    if (time <= free || time >= arrival) continue;
    const [from, to] = [dot.steps[i], dot.steps[i + 1]];
    const start = setsOff(free, arrival, hop(from, to));
    return { from, to, at: time < start ? null : (time - start) / (arrival - start) };
  }
  return null;
}

// The first plate stands at the icon's shoulder, where the bench overview puts a waiting one, so
// the glyph under it still reads; any others go round the icon.
function ringOffset(center: Pt, index: number, nodeR: number, dotR: number): Pt {
  if (index === 0) return { x: center.x + nodeR * 0.75, y: center.y - nodeR * 0.75 };
  const ring = Math.ceil(index / 6);
  const slot = (index - 1) % 6;
  const angle = slot * (Math.PI / 3) + ring * 0.3;
  const radius = nodeR + dotR * 2.5 * ring;
  return {
    x: center.x + Math.cos(angle) * radius,
    y: center.y + Math.sin(angle) * radius,
  };
}

function drawDotAtNode(
  ctx: Ctx,
  node: number,
  pos: Map<number, Pt>,
  rerouted: boolean,
  slots: Map<number, number>,
  nodeR: number,
  dotR: number,
): void {
  const base = pos.get(node);
  if (!base) return;
  const idx = slots.get(node) || 0;
  slots.set(node, idx + 1);
  drawDot(ctx, ringOffset(base, idx, nodeR, dotR), rerouted, dotR);
}

function placeDotAt(
  ctx: Ctx,
  dot: DotPath,
  time: number,
  pos: Map<number, Pt>,
  rerouted: boolean,
  slots: Map<number, number>,
  nodeR: number,
  dotR: number,
  moves: Moves,
): void {
  const gap = between(dot, time, moves.hop);
  const node = gap ? (gap.at === null ? gap.from : null) : dotNodeId(dot, time);
  if (node !== null) return drawDotAtNode(ctx, node, pos, rerouted, slots, nodeR, dotR);
  if (!gap || gap.at === null || moves.crosses(gap.from, gap.to)) return;
  const [a, b] = [pos.get(gap.from), pos.get(gap.to)];
  if (a && b) drawDot(ctx, interpolatePoint(a, b, gap.at), rerouted, dotR);
}

function isExperimentActive(outcome: Outcome, time: number): boolean {
  return outcome.arrival <= time && outcome.finish > time;
}

/** The paths of every experiment finished or under way: drawn under the instruments. */
export function drawPaths(
  ctx: Ctx,
  exps: Outcome[],
  pos: Map<number, Pt>,
  time: number,
): void {
  for (const outcome of exps) {
    if (outcome.finish > time && !isExperimentActive(outcome, time)) continue;
    for (const dot of outcome.path.dots)
      drawPath(ctx, dot.steps, pos, outcome.path.rerouted);
  }
}

/** The plates under way, over the instruments. */
export function drawPlates(
  ctx: Ctx,
  exps: Outcome[],
  pos: Map<number, Pt>,
  time: number,
  nodeR: number,
  dotR: number,
  moves: Moves,
): void {
  const slots = new Map<number, number>();
  for (const outcome of exps) {
    if (!isExperimentActive(outcome, time)) continue;
    for (const dot of outcome.path.dots) {
      placeDotAt(ctx, dot, time, pos, outcome.path.rerouted, slots, nodeR, dotR, moves);
    }
  }
}

function isExperimentDone(outcome: Outcome, time: number): boolean {
  return outcome.finish <= time;
}

function accumulateStats(
  outcome: Outcome,
  stats: { done: number; rerouted: number; sum: number },
) {
  stats.done++;
  stats.sum += outcome.path.total_time;
  if (outcome.path.rerouted) stats.rerouted++;
}

export function liveStats(exps: Outcome[], time: number): [number, number, number] {
  const stats = { done: 0, rerouted: 0, sum: 0 };
  for (const outcome of exps) {
    if (!isExperimentDone(outcome, time)) continue;
    accumulateStats(outcome, stats);
  }
  return [
    stats.done,
    stats.rerouted,
    stats.done > 0 ? stats.sum / stats.done : 0,
  ];
}

export function downNodes(failures: Failure[], time: number): Set<number> {
  const down = new Set<number>();
  for (const failure of failures) {
    if (time >= failure.time && time <= failure.end) down.add(failure.node);
  }
  return down;
}
