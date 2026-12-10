// Bench-to-bench transport, drawn: a plate on its way and the trail of one just delivered, from
// lib/transit.ts. The facility canvas, the drill-in and the bench overview's layer all draw
// through here; they differ only in where an instrument stands.
import type { Ctx, Layout, Pt, Rect, SimOutput } from "../../../lib/types.js";
import { DESIGN } from "../../../lib/design-tokens.js";
import { carriesAt, type Carry } from "../../../lib/transit.js";
import { drawDot } from "../../../utils/canvas.js";

/** A delivered carry's trail lasts about this long on the viewer's clock, whatever the playback
 * speed, and never more than `LINGER_MAX` simulated minutes, or a fast replay is all trails. */
const LINGER_SECONDS = 1.2;
const LINGER_MAX = 20;
/** How far a carry bows off the straight line, as a share of its length: two benches' traffic
 * each way then reads as two arcs, and a line is not hidden by the instruments along it. */
const BOW = 0.12;

type Where = (node: number) => Pt | null;

export function carriesNow(data: SimOutput, t: number, speed: number): Carry[] {
  return carriesAt(data, t, Math.min(LINGER_MAX, Math.max(1, speed * LINGER_SECONDS)));
}

function control(a: Pt, b: Pt): Pt {
  return { x: (a.x + b.x) / 2 + (b.y - a.y) * BOW, y: (a.y + b.y) / 2 - (b.x - a.x) * BOW };
}

/** The quadratic's point at `u`. */
function along(a: Pt, c: Pt, b: Pt, u: number): Pt {
  const v = 1 - u;
  return { x: v * v * a.x + 2 * v * u * c.x + u * u * b.x, y: v * v * a.y + 2 * v * u * c.y + u * u * b.y };
}

/** Faint where it left, full where it is going: the direction without an arrowhead. */
function trail(ctx: Ctx, a: Pt, b: Pt, c: Carry): void {
  const [tail, head] = c.rerouted ? [DESIGN.colors.carryTailRerouted, DESIGN.colors.dotRerouted] : [DESIGN.colors.carryTail, DESIGN.colors.dot];
  const ramp = ctx.createLinearGradient(a.x, a.y, b.x, b.y);
  ramp.addColorStop(0, tail);
  ramp.addColorStop(1, head);
  const bow = control(a, b);
  ctx.beginPath();
  ctx.moveTo(a.x, a.y);
  ctx.quadraticCurveTo(bow.x, bow.y, b.x, b.y);
  ctx.strokeStyle = ramp;
  ctx.lineWidth = DESIGN.canvas.carryWidth;
  ctx.stroke();
}

export function drawCarries(ctx: Ctx, carries: Carry[], where: Where, plateR: number): void {
  for (const c of carries) {
    const [a, b] = [where(c.from), where(c.to)];
    if (!a || !b) continue;
    ctx.globalAlpha = c.glow;
    trail(ctx, a, b, c);
    if (c.at < 1) drawDot(ctx, along(a, control(a, b), b, c.at), plateR, c.rerouted ? DESIGN.colors.dotRerouted : DESIGN.colors.dot);
    ctx.globalAlpha = 1;
  }
}

/** Where a bench not drawn would be, on the drilled-into bench's right edge, in bench order. */
function door(rect: Rect, bench: number, benches: number): Pt {
  return { x: rect.x + rect.w, y: rect.y + ((bench + 1) * rect.h) / (benches + 1) };
}

function doorLabel(ctx: Ctx, at: Pt, name: string): void {
  ctx.font = DESIGN.canvas.flowLabelFont;
  ctx.fillStyle = DESIGN.colors.muted;
  ctx.textAlign = "right";
  ctx.fillText(name, at.x - 6, at.y - 6);
  ctx.textAlign = "start";
}

/** On one drilled-into bench: the carries that leave it or reach it, through the edge, named. */
function drawDoors(ctx: Ctx, data: SimOutput, layout: Layout, carries: Carry[], plateR: number, name: (bench: number) => string): void {
  const own = layout.benchIds![0];
  const benchOf = new Map(data.graph.nodes.map((n) => [n.id, n.bench]));
  const benches = Math.max(...benchOf.values()) + 1;
  const at = (node: number): Pt => layout.pos.get(node) ?? door(layout.benches[0], benchOf.get(node)!, benches);
  const mine = carries.filter((c) => benchOf.get(c.from) === own || benchOf.get(c.to) === own);
  drawCarries(ctx, mine, at, plateR);
  const others = new Set(mine.flatMap((c) => [benchOf.get(c.from)!, benchOf.get(c.to)!]).filter((b) => b !== own));
  for (const b of others) doorLabel(ctx, door(layout.benches[0], b, benches), name(b));
}

/** The canvas's transport: between the benches drawn, or through the one bench's edge. */
export function drawTransit(ctx: Ctx, data: SimOutput, layout: Layout, t: number, speed: number, plateR: number, name: (bench: number) => string): void {
  const carries = carriesNow(data, t, speed);
  if (layout.benchIds) return drawDoors(ctx, data, layout, carries, plateR, name);
  drawCarries(ctx, carries, (n) => layout.pos.get(n) ?? null, plateR);
}
