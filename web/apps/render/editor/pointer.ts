// Pointer input on the 2D facility: click an instrument to inspect it (the Lab sheet opens on it), drag one onto another
// bench to move it there. Everything else on the canvas keeps doing what it did.
//
// One gesture decides which it was: a press that travels less than DRAG_PX is a click. The
// canvas draws in CSS pixels (`sizeCanvas` scales the context by devicePixelRatio), so
// `offsetX/Y` are already in layout coordinates.
import type { Layout, Pt } from "../../../lib/types.js";
import { benchOf, move, refOf } from "../../../lib/labmodel.js";
import type { RenderState } from "../state.js";
import { currentLab, edit, inspect, select } from "./store.js";

const DRAG_PX = 4;
/** Forgiveness around a node's drawn radius: a 2px node is not a 2px target. */
const HIT_SLOP = 4;

interface Drag {
  node: number;
  from: Pt;
  at: Pt;
  moved: boolean;
}

let drag: Drag | null = null;

/** The drag in progress, for the overlay to draw; `null` when there is none or it is a click. */
export function dragging(): { node: number; at: Pt } | null {
  return drag?.moved ? { node: drag.node, at: drag.at } : null;
}

export function nodeAt(layout: Layout, p: Pt, nodeR: number): number | null {
  let best: number | null = null;
  let bestD = nodeR + HIT_SLOP;
  for (const [id, q] of layout.pos) {
    const d = Math.hypot(q.x - p.x, q.y - p.y);
    if (d <= bestD) [best, bestD] = [id, d];
  }
  return best;
}

export function benchAt(layout: Layout, p: Pt): number | null {
  const i = layout.benches.findIndex((r) => p.x >= r.x && p.x <= r.x + r.w && p.y >= r.y && p.y <= r.y + r.h);
  return i < 0 ? null : i;
}

const at = (e: PointerEvent): Pt => ({ x: e.offsetX, y: e.offsetY });

function editable(state: RenderState): Layout | null {
  return state.viewMode === "2d" && state.simData ? state.layout : null;
}

function press(state: RenderState, canvas: HTMLCanvasElement, e: PointerEvent): void {
  const layout = editable(state);
  if (!layout) return;
  const node = nodeAt(layout, at(e), state.nodeR);
  if (node === null) return select(null);
  drag = { node, from: at(e), at: at(e), moved: false };
  canvas.setPointerCapture(e.pointerId);
}

function travel(state: RenderState, canvas: HTMLCanvasElement, e: PointerEvent): void {
  const layout = editable(state);
  if (!drag) {
    canvas.classList.toggle("over-node", !!layout && nodeAt(layout, at(e), state.nodeR) !== null);
    return;
  }
  drag.at = at(e);
  drag.moved ||= Math.hypot(drag.at.x - drag.from.x, drag.at.y - drag.from.y) > DRAG_PX;
}

function release(state: RenderState): void {
  const done = drag;
  drag = null;
  const layout = editable(state);
  const lab = currentLab();
  if (!done || !layout || !lab) return;
  const ref = refOf(lab, done.node);
  if (!ref) return;
  if (!done.moved) return inspect(ref);
  const rect = benchAt(layout, done.at);
  // A drill-in lays out one bench, so its one rect is that bench, not bench 0 (layout.ts). Both
  // count BUILT benches, each copy of a zone's once: the file's bench is the one it copies.
  const built = rect === null ? null : (layout.benchIds?.[rect] ?? rect);
  const bench = built === null ? null : benchOf(lab, built);
  if (bench !== null) edit((l) => move(l, ref, bench));
}

export function bindPointer(state: RenderState, canvas: HTMLCanvasElement): void {
  canvas.addEventListener("pointerdown", (e) => press(state, canvas, e));
  canvas.addEventListener("pointermove", (e) => travel(state, canvas, e));
  canvas.addEventListener("pointerup", () => release(state));
  canvas.addEventListener("pointercancel", () => (drag = null));
}
