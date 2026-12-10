// The chart under the lab: the run hour by hour. Arrivals on top, then one row per instrument type
// (per class on a lab that types nothing), its class's icon at the left, shaded by how busy it was in that hour (lib/week/hours.ts), with
// its share in the hour being played at the right. It replaced one facility-wide line, a running
// average that flattened whatever the lab did (user, 2026-11-30): here a quiet night is dark, and
// a class with a backlog stays lit through it.
import type { Ctx, Results, Rect } from "../../../lib/types.js";
import { DESIGN } from "../../../lib/design-tokens.js";
import { CLASS_COLORS } from "../../../lib/icons.js";
import { hourChart, type HourChart, type HourRow } from "../../../lib/week/hours.js";
import { drawIcon } from "../../../utils/canvas.js";

const DAY = 1440;
const ARRIVALS_H = 22;
const GAP = 4;
/** Columns narrower than this cannot be told apart. */
const COLUMN = 2;

const charts = new WeakMap<Results, { w: number; chart: HourChart | null }>();

function chartFor(r: Results, w: number): HourChart | null {
  let held = charts.get(r);
  if (held?.w !== w) charts.set(r, (held = { w, chart: hourChart(r, Math.floor(w / COLUMN)) }));
  return held!.chart;
}

export function cursorX(simTime: number, span: number, x: number, w: number): number {
  return span > 0 ? x + w * Math.min(1, Math.max(0, simTime / span)) : x;
}

/** Each row's strip, top to bottom, under the arrivals. */
export function rowRects(box: Rect, rows: number): Rect[] {
  const pitch = (box.h - ARRIVALS_H - GAP) / rows;
  return Array.from({ length: rows }, (_, i) => ({ x: box.x, y: box.y + ARRIVALS_H + GAP + i * pitch, w: box.w, h: pitch - 2 }));
}

function drawArrivals(ctx: Ctx, box: Rect, shares: readonly number[]): void {
  const w = box.w / shares.length;
  ctx.fillStyle = DESIGN.colors.muted;
  shares.forEach((s, i) => ctx.fillRect(box.x + i * w, box.y + ARRIVALS_H * (1 - s), Math.max(1, w - 0.5), ARRIVALS_H * s));
}

function drawRow(ctx: Ctx, at: Rect, row: HourRow): void {
  const color = CLASS_COLORS[row.id];
  ctx.fillStyle = DESIGN.colors.rule;
  ctx.globalAlpha = 0.4;
  ctx.fillRect(at.x, at.y, at.w, at.h);
  const w = at.w / row.busy.length;
  ctx.fillStyle = color;
  row.busy.forEach((b, i) => {
    ctx.globalAlpha = b;
    ctx.fillRect(at.x + i * w, at.y, w + 0.25, at.h);
  });
  ctx.globalAlpha = 1;
  drawIcon(ctx, { x: at.x - 14, y: at.y + at.h / 2 }, row.id, at.h / 2 + 2, { fill: color, ground: DESIGN.colors.field });
  if (row.name) drawName(ctx, at, row.name);
}

/** A type's name at the left of its row, outlined so it reads over any shade. */
function drawName(ctx: Ctx, at: Rect, name: string): void {
  ctx.font = DESIGN.canvas.flowLabelFont;
  ctx.strokeStyle = DESIGN.colors.field;
  ctx.lineWidth = 3;
  ctx.strokeText(name, at.x + 4, at.y + at.h / 2 + 3);
  ctx.fillStyle = DESIGN.colors.ink;
  ctx.fillText(name, at.x + 4, at.y + at.h / 2 + 3);
}

function drawDays(ctx: Ctx, box: Rect, span: number): void {
  const days = Math.ceil(span / DAY);
  const every = Math.max(1, Math.ceil((days * 20) / box.w));
  ctx.fillStyle = DESIGN.colors.subtle;
  ctx.font = DESIGN.canvas.flowLabelFont;
  for (let d = 0; d < days; d += every) ctx.fillText(d === 0 ? "Day 1" : String(d + 1), cursorX(d * DAY, span, box.x, box.w), box.y - 4);
}

/** The closed hours, struck across every row. */
function drawClosed(ctx: Ctx, box: Rect, c: HourChart): void {
  ctx.fillStyle = DESIGN.colors.closed;
  for (const [from, to] of c.closed) {
    const x = cursorX(from, c.span, box.x, box.w);
    ctx.fillRect(x, box.y + ARRIVALS_H, cursorX(to, c.span, box.x, box.w) - x, box.h - ARRIVALS_H);
  }
}

function drawNow(ctx: Ctx, box: Rect, c: HourChart, rects: Rect[], simTime: number): void {
  const cx = cursorX(simTime, c.span, box.x, box.w);
  ctx.strokeStyle = DESIGN.colors.accent;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(cx, box.y);
  ctx.lineTo(cx, box.y + box.h);
  ctx.stroke();
  ctx.fillStyle = DESIGN.colors.muted;
  ctx.font = DESIGN.canvas.flowLabelFont;
  c.rows.forEach((row, i) => {
    const col = Math.min(row.busy.length - 1, Math.floor((simTime / c.span) * row.busy.length));
    ctx.fillText(`${Math.round(row.busy[col] * 100)}%`, box.x + box.w + 6, rects[i].y + rects[i].h / 2 + 3);
  });
}

export function drawHourChart(ctx: Ctx, results: Results, box: Rect, simTime: number): void {
  const chart = chartFor(results, box.w);
  if (!chart) return;
  const rects = rowRects(box, chart.rows.length);
  drawDays(ctx, box, chart.span);
  drawArrivals(ctx, box, chart.arrivals);
  chart.rows.forEach((row, i) => drawRow(ctx, rects[i], row));
  drawClosed(ctx, box, chart);
  drawNow(ctx, box, chart, rects, simTime);
}
