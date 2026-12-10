// Canvas drawing primitives
import type { Ctx, NodeTraits, Pt, Rect } from "../../lib/types.js";
import { nodeColor } from "../../lib/types.js";
import { DESIGN } from "../../lib/design-tokens.js";
import { classIdOf } from "../../lib/icons.js";
import {
  drawIcon,
  drawPath as drawCanvasPath,
  drawDot as drawCanvasDot,
  pathRuns,
} from "../../utils/canvas.js";

export function clear(ctx: Ctx, w: number, h: number): void {
  ctx.fillStyle = DESIGN.colors.field;
  ctx.fillRect(0, 0, w, h);
}

export function drawBench(ctx: Ctx, rect: Rect): void {
  ctx.fillStyle = DESIGN.colors.field;
  ctx.strokeStyle = DESIGN.colors.rule;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.roundRect(rect.x, rect.y, rect.w, rect.h, 0);
  ctx.fill();
  ctx.stroke();
}

// The label sits ABOVE the bench, in the margin and gap layout.ts leaves between rows. It is
// drawn LAST, on a swatch of the field colour: a transit line or a plate from the bench above
// crosses that gap, and drawn first the label was overstruck by them while the week ran.
export function drawBenchLabel(ctx: Ctx, rect: Rect, label: string): void {
  ctx.font = DESIGN.canvas.benchLabelFont;
  const w = Math.min(ctx.measureText(label).width, rect.w);
  ctx.fillStyle = DESIGN.colors.field;
  ctx.fillRect(rect.x - 2, rect.y - 20, w + 4, 16);
  ctx.fillStyle = DESIGN.colors.muted;
  ctx.fillText(label, rect.x, rect.y - 7);
}

// The stroke is the field's own dark, so a path drawn under an icon stops short of it.
export function drawNode(
  ctx: Ctx,
  pt: Pt,
  traits: NodeTraits,
  down: boolean,
  nodeR: number,
): void {
  const fill = down ? DESIGN.colors.nodeDown : nodeColor(traits);
  drawIcon(ctx, pt, classIdOf(traits), nodeR, { fill, ground: DESIGN.colors.nodeStroke, stroke: DESIGN.colors.nodeStroke });
}

/** Each instrument's name under its icon, on the field's own colour so a path does not strike it. */
export function drawNames(ctx: Ctx, names: Map<number, string>, pos: Map<number, Pt>, nodeR: number): void {
  ctx.font = DESIGN.canvas.flowLabelFont;
  for (const [id, at] of pos) {
    const name = names.get(id) ?? "";
    const [w, y] = [ctx.measureText(name).width, at.y + nodeR * 1.5];
    ctx.fillStyle = DESIGN.colors.field;
    ctx.fillRect(at.x - w / 2 - 2, y - 9, w + 4, 12);
    ctx.fillStyle = DESIGN.colors.muted;
    ctx.fillText(name, at.x - w / 2, y);
  }
}

export function drawPath(
  ctx: Ctx,
  steps: number[],
  pos: Map<number, Pt>,
  rerouted: boolean,
): void {
  if (steps.length < 2) return;
  const strokeColor = rerouted
    ? DESIGN.colors.reroutedPathStroke
    : DESIGN.colors.normalPathStroke;
  for (const run of pathRuns(steps, pos)) drawCanvasPath(ctx, run, strokeColor, 1.2);
}

export function drawDot(ctx: Ctx, pt: Pt, rerouted: boolean, dotR: number): void {
  const fillColor = rerouted ? DESIGN.colors.dotRerouted : DESIGN.colors.dot;
  drawCanvasDot(ctx, pt, dotR, fillColor);
}

