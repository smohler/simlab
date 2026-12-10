// Canvas highlight rendering for tracked experiment
import type { SimOutput, Ctx, Pt } from "../../lib/types.js";
import { DESIGN } from "../../lib/design-tokens.js";
import {
  drawPath as drawCanvasPath,
  drawDot as drawCanvasDot,
  iconRing,
  pathRuns,
} from "../../utils/canvas.js";
import { getTracked, isMoving } from "./state.js";

/** A hop from ring edge to ring edge, so its line crosses no icon; null when the rings touch. */
function betweenRings(a: Pt, b: Pt, ring: number): [Pt, Pt] | null {
  const d = Math.hypot(b.x - a.x, b.y - a.y);
  if (d <= 2 * ring) return null;
  const [ux, uy] = [((b.x - a.x) / d) * ring, ((b.y - a.y) / d) * ring];
  return [{ x: a.x + ux, y: a.y + uy }, { x: b.x - ux, y: b.y - uy }];
}

// A ring, not a filled dot. Filled, this painted over every node the tracked
// experiment visits, so the node's own kind-color was unreadable at exactly the
// nodes the user is looking at.
function drawTrackedRing(ctx: Ctx, pts: Pt[], ring: number): void {
  for (let i = 1; i < pts.length; i++) {
    const hop = betweenRings(pts[i - 1], pts[i], ring);
    if (hop) drawCanvasPath(ctx, hop, DESIGN.colors.trackedStroke, 1.5);
  }
  for (const pt of pts) {
    drawCanvasDot(ctx, pt, ring, "transparent", DESIGN.colors.dot, 2);
  }
}

export function drawHighlight(
  ctx: Ctx,
  data: SimOutput,
  pos: Map<number, Pt>,
  t: number,
  nodeR: number,
): void {
  const exp = getTracked(data);
  if (!exp || !isMoving(exp, t)) return;
  for (const dot of exp.path.dots) {
    for (const run of pathRuns(dot.steps, pos)) drawTrackedRing(ctx, run, iconRing(nodeR));
  }
}
