// The bench overview's transport: plates carried from tile to tile, on a canvas laid over the
// tiles (`#transit`), which takes no clicks. Only carries under way or just delivered are drawn, so
// fifty benches stay readable: the tiles have no history of paths (benchgrid.ts).
import type { Pt, SimOutput } from "../../../lib/types.js";
import { DESIGN } from "../../../lib/design-tokens.js";
import { carriesNow, drawCarries } from "./transit.js";

let anchors: Map<number, Pt> | null = null;

/** The marks may have moved: a refit, a scroll, a resize. */
export function marksMoved(): void {
  anchors = null;
}

const layer = (): HTMLCanvasElement | null => document.getElementById("transit") as HTMLCanvasElement | null;

/** Each mark's centre, in the layer's own pixels, measured once per layout. */
function measure(grid: HTMLElement, canvas: HTMLCanvasElement): Map<number, Pt> {
  const [w, h] = [grid.clientWidth, grid.clientHeight];
  canvas.width = w * devicePixelRatio;
  canvas.height = h * devicePixelRatio;
  const box = grid.getBoundingClientRect();
  const found = new Map<number, Pt>();
  grid.querySelectorAll<HTMLElement>(".mark[data-node]").forEach((m) => {
    const r = m.getBoundingClientRect();
    found.set(Number(m.dataset.node), { x: r.left - box.left + r.width / 2, y: r.top - box.top + r.height / 2 });
  });
  return found;
}

export function hideTransit(): void {
  const canvas = layer();
  if (canvas) canvas.hidden = true;
}

/** One frame over the tiles. */
export function paintTransit(grid: HTMLElement, data: SimOutput, t: number, speed: number): void {
  const canvas = layer();
  const ctx = canvas?.getContext("2d");
  if (!canvas || !ctx) return;
  canvas.hidden = false;
  anchors ??= measure(grid, canvas);
  ctx.setTransform(devicePixelRatio, 0, 0, devicePixelRatio, 0, 0);
  ctx.clearRect(0, 0, grid.clientWidth, grid.clientHeight);
  const at = anchors;
  drawCarries(ctx, carriesNow(data, t, speed), (n) => at.get(n) ?? null, DESIGN.canvas.dotRadius);
}
