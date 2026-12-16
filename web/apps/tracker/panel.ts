// Tracker panel rendering and DOM manipulation
//
// Rows use the same .readout-* vocabulary as the sim readout above them. They
// were ad-hoc tailwind (`flex justify-between text-xs`) plus `text-accent-red`
// and `text-accent-blue`, so the sidebar had two row styles stacked on each
// other and two of the three status colors did not exist in the theme.
import type { Graph, SimOutput, Outcome } from "../../lib/types.js";
import { ranIn } from "../../lib/labsheet/cells.js";
import { getTracked } from "./state.js";
import { render as renderFlowDiagram, fitHeight } from "./flowdiagram.js";
import { fitBacking } from "../../utils/canvas.js";

function statusLabel(exp: Outcome, t: number): string {
  if (t < exp.arrival) return "pending";
  if (t >= exp.finish) return "complete";
  return "active";
}

/** A name from the lab file, as text inside the panel's HTML. */
const escaped = (s: string): string => s.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);

function row(label: string, value: string): string {
  return `<div class="readout-row"><span>${label}</span><span class="readout-val">${value}</span></div>`;
}

function headerHtml(exp: Outcome, t: number): string {
  const st = statusLabel(exp, t);
  let h = `<div class="tracked-id">experiment #${exp.path.experiment_id}</div>`;
  h += `<div class="tracked-status status-${st}">${st}</div>`;
  if (exp.path.rerouted)
    h += '<div class="tracked-status status-rerouted">rerouted</div>';
  return h;
}

export function timingHtml(exp: Outcome, t: number, graph?: Graph): string {
  const cell = graph ? ranIn(exp, graph) : null;
  const elapsed = Math.max(0, Math.min(t - exp.arrival, exp.path.total_time));
  let h = row("elapsed", `${elapsed.toFixed(1)} of ${exp.path.total_time.toFixed(1)} min`);
  h += row("exec eff", (100 - exp.path.overhead_pct).toFixed(1) + "%");
  h += row("idle, all plates", exp.path.total_idle_time.toFixed(1) + " min");
  if (cell) h += row("ran in", escaped(cell));
  if (exp.backlog_time > 0) {
    h += row("backlog", exp.backlog_time.toFixed(1) + " min");
  }
  return h;
}

// The diagram is sized to whatever vertical room the text left, so the sidebar
// fits its column. It was a hardcoded 280x600 canvas appended below a full
// screen of rows, which put the one picture of the tracked experiment reliably
// below the fold. Its backing store is at the screen's density, as the main
// canvas's is (#13); the panel is rebuilt every frame, so a resize or a move to
// another screen is picked up on the next one. The height is measured before the
// canvas joins the column, the width after (the column's own, CSS width 100%).
export function mountCanvas(host: HTMLElement, exp: Outcome, data: SimOutput, t: number, dpr?: number): HTMLCanvasElement {
  const h = fitHeight(exp, host.parentElement);
  const canvas = document.createElement("canvas");
  canvas.id = "flow-canvas";
  canvas.className = "flow-canvas";
  host.appendChild(canvas);
  const w = canvas.clientWidth || host.clientWidth || 280;
  const ctx = fitBacking(canvas, w, h, dpr);
  if (ctx) renderFlowDiagram(ctx, exp, data, t, w, h);
  return canvas;
}

export function updatePanel(data: SimOutput, t: number): void {
  const el = document.getElementById("tracker-content");
  if (!el) return;
  const exp = getTracked(data);
  if (!exp) {
    el.innerHTML = '<span class="tracked-status status-pending">waiting…</span>';
    return;
  }
  el.innerHTML = headerHtml(exp, t) + timingHtml(exp, t, data.graph);
  mountCanvas(el, exp, data, t);
}
