// Flow diagram visualization for tracker panel: the canvas half. Layer
// assignment and height fitting live in flowlayout.ts (split at 277 LOC against
// the 250 limit; behavior-preserving).
//
// Sized by the caller (panel.ts) rather than a fixed 280x600, and the per-dot
// `hsla(190 + i*40)` rainbow is gone: dots here are the same near-white payload
// and brick-red anomaly they are on the facility canvas, so the two views share
// one vocabulary. Individual dots are no longer told apart by hue.
//
// Drawn as the main stage draws (#13): its instrument icons (render/drawing.ts `drawNode`, the
// class icons through `drawIcon`), its line and dot primitives (utils/canvas.ts), round caps and
// joins, and the tracked path as one polyline per plate rather than a segment per hop, so it
// bends where the plate turned instead of overlapping square ends. What it shows is unchanged.
import type { Outcome, SimOutput, Pt, Ctx, DotPath } from "../../lib/types.js";
import { DESIGN } from "../../lib/design-tokens.js";
import { drawDot, drawPath, interpolateDotPosition, pathRuns } from "../../utils/canvas.js";
import { drawNode } from "../render/drawing.js";
import { build, type GraphNode } from "./flowlayout.js";

export { fitHeight } from "./flowlayout.js";

function drawEdges(ctx: Ctx, edges: Set<string>, pos: Map<number, Pt>) {
  for (const e of edges) {
    const [a, b] = e.split("-").map((x) => parseInt(x));
    const pa = pos.get(a);
    const pb = pos.get(b);
    if (pa && pb) drawPath(ctx, [pa, pb], DESIGN.colors.rule, 1);
  }
}

function drawNodes(ctx: Ctx, nodes: GraphNode[], data: SimOutput, size: number) {
  for (const node of nodes) {
    const gn = data.graph.nodes.find((n) => n.id === node.id);
    if (!gn) continue;
    drawNode(ctx, node, gn.traits, false, size);
    ctx.fillStyle = DESIGN.colors.subtle;
    ctx.font = DESIGN.canvas.flowLabelFont;
    ctx.fillText(`n${node.id}`, node.x + size + 4, node.y + 3);
  }
}

/** The steps a plate has set out for by `t`: every hop it has departed on, the one under way included. */
function stepsBegun(dot: DotPath, t: number): number[] {
  let hops = 0;
  while (hops < dot.arrivals.length - 1 && t >= dot.departures[hops]) hops++;
  return dot.steps.slice(0, hops + 1);
}

function drawHistory(ctx: Ctx, exp: Outcome, pos: Map<number, Pt>, t: number) {
  for (const dot of exp.path.dots) {
    for (const run of pathRuns(stepsBegun(dot, t), pos)) drawPath(ctx, run, DESIGN.colors.trackedStroke, 1.5);
  }
}

function markTrashed(ctx: Ctx, pt: Pt) {
  ctx.strokeStyle = DESIGN.colors.field;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(pt.x - 2, pt.y - 2);
  ctx.lineTo(pt.x + 2, pt.y + 2);
  ctx.moveTo(pt.x + 2, pt.y - 2);
  ctx.lineTo(pt.x - 2, pt.y + 2);
  ctx.stroke();
}

function drawDots(ctx: Ctx, exp: Outcome, pos: Map<number, Pt>, t: number, r: number) {
  for (const dot of exp.path.dots) {
    const pt = dotPt(dot, t, pos);
    if (!pt) continue;
    drawDot(ctx, pt, r, dot.trashed ? DESIGN.colors.dotRerouted : DESIGN.colors.dot, DESIGN.colors.field, 1);
    if (dot.trashed) markTrashed(ctx, pt);
  }
}

function dotPt(dot: DotPath, t: number, pos: Map<number, Pt>): Pt | null {
  for (let i = 0; i < dot.steps.length; i++) {
    if (t >= dot.arrivals[i] && t < dot.departures[i]) {
      return pos.get(dot.steps[i]) || null;
    }
  }
  return interpolateDotPosition(dot, t, pos);
}

export function render(
  ctx: Ctx,
  exp: Outcome,
  data: SimOutput,
  t: number,
  w = 280,
  h = 600,
) {
  const { nodes, edges } = build(exp, w, h);
  const pos = new Map<number, Pt>();
  nodes.forEach((n) => pos.set(n.id, { x: n.x, y: n.y }));
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = DESIGN.colors.field;
  ctx.fillRect(0, 0, w, h);
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  drawEdges(ctx, edges, pos);
  drawNodes(ctx, nodes, data, 9);
  drawHistory(ctx, exp, pos, t);
  drawDots(ctx, exp, pos, t, 3.5);
}
