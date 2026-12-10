// Canvas geometry: how large the drawing surface is, and re-fitting it when the chrome
// around it changes size. Moved out of state.ts (S-177), which was at 263 of its 250 lines
// and already owned both halves of the resize.
import { computeLayout } from "./layout.js";
import { ganttContentHeight, type GanttViewMode } from "../../lib/gantt.js";
import type { RenderState } from "./state.js";
import { fitBacking } from "../../utils/canvas.js";

// The canvas fills the Lab view's stage (`#stage`), wherever the layout puts it: the wide middle
// column, or the narrow preview column beside an open sheet. So its size is the stage's, read
// off the stage — not the window minus whatever chrome happened to surround it, which is how
// the ribbon era sized it (`--panel-h`, S-177). Before the stage has a size (a hidden view, or
// happy-dom, which has no layout) the window stands in.
function stage(): HTMLElement | null {
  return document.getElementById("stage");
}

export function canvasWidth(): number {
  return stage()?.clientWidth || window.innerWidth;
}

export function canvasHeight(): number {
  return stage()?.clientHeight || window.innerHeight;
}

// Bottom reserve for the hourly chart's band only — the text readout
// moved to the sidebar (readout.ts), so the benches reclaim that space and just
// clear the plot strip. Keep in sync with SERIES_H in views.ts.
export function chartsTop(height: number): number {
  return height - 96 - 8;
}

// The backing store at the screen's density (utils/canvas.ts `fitBacking`, shared with the
// sample experiment's flow diagram).
export function sizeCanvas(c: HTMLCanvasElement, h = canvasHeight()): void {
  fitBacking(c, canvasWidth(), h);
}

// Gantt views draw one row per job/node and can far exceed the stage, so size the canvas to
// the taller of stage and content and let the stage scroll. 2D always fits the stage.
export function sizeCanvasForView(state: RenderState, c: HTMLCanvasElement): void {
  // Named, not `!== "2d"` (S-106b): the deploy view is DOM, not a canvas, and the
  // negation would have sized the canvas to a gantt's content height for it and
  // left the page scrolling over a hidden canvas.
  const isGantt =
    state.viewMode === "gantt-jobs" || state.viewMode === "gantt-resources";
  const mode = state.viewMode === "gantt-resources" ? "resources" : "jobs";
  const content = isGantt ? ganttContentHeight(state.simData, mode as GanttViewMode) : 0;
  stage()?.classList.toggle("stage-scroll", isGantt);
  sizeCanvas(c, Math.max(canvasHeight(), content));
}

// The bench layout is a function of the drawable height, so every resize has to recompute
// it. Sizing alone is what S-177 warns against in its second half: the canvas shrinks and
// the benches stay laid out for the old height, which trades a scroll for clipping.
export function relayout(state: RenderState): void {
  if (!state.simData) return;
  state.layout = computeLayout(
    state.simData.graph,
    canvasWidth(),
    chartsTop(canvasHeight()),
    state.focus ?? null,
  );
}

// Both halves, for every source of a size change: the window, a sheet opening or closing, the
// stage itself resizing (S-177). `sizeCanvas` writes `style.width`/`height` in PIXELS, so a
// size change nobody refits for leaves a canvas laid out for the old stage.
export function refitCanvas(state: RenderState, c: HTMLCanvasElement): void {
  sizeCanvasForView(state, c);
  relayout(state);
}
