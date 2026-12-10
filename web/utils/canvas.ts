import type { Ctx, Pt } from "../lib/types";
import { ICON_BOX, ICONS } from "../lib/icons";
import type { ClassId } from "../lib/labsheet/classes";

const shapes = new Map<ClassId, { body: Path2D; glyph: Path2D }>();

function shapeOf(id: ClassId): { body: Path2D; glyph: Path2D } {
  let s = shapes.get(id);
  if (!s) shapes.set(id, (s = { body: new Path2D(ICONS[id].body), glyph: new Path2D(ICONS[id].glyph) }));
  return s;
}

export interface IconPaint {
  fill: string;
  /** What the glyph is cut to. */
  ground: string;
  stroke?: string;
}

/** A class's icon centred on `at`, `r` from its centre to its box's edge. */
export function drawIcon(ctx: Ctx, at: Pt, id: ClassId, r: number, paint: IconPaint): void {
  const { body, glyph } = shapeOf(id);
  const scale = (2 * r) / ICON_BOX;
  ctx.save();
  ctx.translate(at.x - r, at.y - r);
  ctx.scale(scale, scale);
  if (paint.stroke) {
    ctx.strokeStyle = paint.stroke;
    ctx.lineWidth = 3 / scale;
    ctx.lineJoin = "round";
    ctx.stroke(body);
  }
  ctx.fillStyle = paint.fill;
  ctx.fill(body);
  ctx.fillStyle = paint.ground;
  ctx.fill(glyph, "evenodd");
  ctx.restore();
}

/** Size a canvas to `w` x `h` CSS pixels with a backing store of `dpr` device pixels per CSS
 * pixel, and scale its context so drawing stays in CSS pixels. A store at the CSS size is
 * upscaled by the screen on a high-density display, which is what made a canvas grainy (#13).
 * `setTransform`, not `scale`, so fitting twice never compounds. */
export function fitBacking(c: HTMLCanvasElement, w: number, h: number, dpr = window.devicePixelRatio || 1): CanvasRenderingContext2D | null {
  c.width = Math.round(w * dpr);
  c.height = Math.round(h * dpr);
  c.style.width = `${w}px`;
  c.style.height = `${h}px`;
  const ctx = c.getContext("2d");
  ctx?.setTransform(dpr, 0, 0, dpr, 0, 0);
  return ctx;
}

/** A ring's radius round an icon of radius `r`: clear of the box's corners, which a flask's foot reaches. */
export function iconRing(r: number): number {
  return r * 1.25;
}

export function drawPath(
  ctx: Ctx,
  points: Pt[],
  strokeColor: string,
  lineWidth: number,
): void {
  if (points.length < 2) return;
  ctx.beginPath();
  ctx.moveTo(points[0].x, points[0].y);
  for (let i = 1; i < points.length; i++) {
    ctx.lineTo(points[i].x, points[i].y);
  }
  ctx.strokeStyle = strokeColor;
  ctx.lineWidth = lineWidth;
  ctx.stroke();
}

export function drawDot(
  ctx: Ctx,
  pos: Pt,
  radius: number,
  fillColor: string,
  strokeColor?: string,
  strokeWidth?: number,
): void {
  ctx.beginPath();
  ctx.arc(pos.x, pos.y, radius, 0, Math.PI * 2);
  ctx.fillStyle = fillColor;
  ctx.fill();
  if (strokeColor) {
    ctx.strokeStyle = strokeColor;
    ctx.lineWidth = strokeWidth || 1.5;
    ctx.stroke();
  }
}

function interpolate(a: number, b: number, fraction: number): number {
  return a + (b - a) * fraction;
}

export function interpolatePoint(a: Pt, b: Pt, fraction: number): Pt {
  return {
    x: interpolate(a.x, b.x, fraction),
    y: interpolate(a.y, b.y, fraction),
  };
}

function isTimeInSegment(
  time: number,
  departure: number,
  arrival: number,
): boolean {
  return time > departure && time < arrival;
}

function getSegmentFraction(
  time: number,
  departure: number,
  arrival: number,
): number {
  return (time - departure) / (arrival - departure);
}

function tryInterpolateSegment(
  dot: { steps: number[]; departures: number[]; arrivals: number[] },
  i: number,
  time: number,
  positions: Map<number, Pt>,
): Pt | null {
  const a = positions.get(dot.steps[i]);
  const b = positions.get(dot.steps[i + 1]);
  if (!a || !b) return null;
  const fraction = getSegmentFraction(
    time,
    dot.departures[i],
    dot.arrivals[i + 1],
  );
  return interpolatePoint(a, b, fraction);
}

export function interpolateDotPosition(
  dot: { steps: number[]; departures: number[]; arrivals: number[] },
  time: number,
  positions: Map<number, Pt>,
): Pt | null {
  for (let i = 0; i < dot.steps.length - 1; i++) {
    if (!isTimeInSegment(time, dot.departures[i], dot.arrivals[i + 1]))
      continue;
    return tryInterpolateSegment(dot, i, time, positions);
  }
  return null;
}

/** A walk's positions split wherever a step has none, so a line never joins two instruments the
 * walk did not travel between. Every step has a position when the whole lab is drawn, and that
 * is one run; a drill-in draws one bench, and a walk that leaves it breaks there. */
export function pathRuns(steps: number[], positions: Map<number, Pt>): Pt[][] {
  const runs: Pt[][] = [];
  let run: Pt[] = [];
  for (const step of steps) {
    const pt = positions.get(step);
    if (pt) run.push(pt);
    else if (run.length) (runs.push(run), (run = []));
  }
  if (run.length) runs.push(run);
  return runs;
}
