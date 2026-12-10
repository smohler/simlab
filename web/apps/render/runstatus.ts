// The two "no run to show" renderers, moved verbatim out of state.ts (S-53) when it
// crossed the 250-LOC file limit. Behavior-preserving: both still clear simData,
// stop playback, and write the reason over the stage (#run-status).
import { ROUTE_THRESHOLDS, estimateVisits, type RouteParams } from "./computeroute.js";
import type { RenderState } from "./state.js";
import { clearReadout } from "./readout.js";
import { note } from "../../lib/bugreport/trail.js";

/** A run is on screen: nothing left to say about the lack of one. */
export function hideRunStatus(): void {
  const el = document.getElementById("run-status");
  if (el && !el.hidden) el.hidden = true;
}

// Every way a run leaves the screen passes here, so a report says which one it was.
function clear(state: RenderState, why: string): HTMLElement | null {
  note("said", `${state.simData ? "run cleared from the screen" : "no run on screen"}: ${why}`);
  state.simData = null;
  state.playing = false;
  const el = document.getElementById("run-status");
  if (el) el.hidden = false;
  return el;
}

// Refusing beats rendering nothing: past the viewer ceiling the result JSON is
// ~100MB and the tab dies parsing it, which read as "the viewer shows nothing at
// high samples and steps". Clear the canvas and say what to lower.
export function showRunLimit(state: RenderState, p: RouteParams): void {
  const el = clear(state, "too large to view");
  const visits = Math.round(estimateVisits(p)).toLocaleString();
  const cap = ROUTE_THRESHOLDS.MAX_VIEWER_VISITS.toLocaleString();
  if (el)
    el.innerHTML =
      `<div class="tracked-status status-rerouted">run too large to view</div>` +
      `<div class="readout-row"><span>~${visits} visits</span><span class="readout-val">cap ${cap}</span></div>` +
      `<div class="readout-row"><span>lower samples, steps or experiments</span></div>`;
}

// A cloud run fails for reasons the browser cannot fix (no bridge binary, a fleet
// that never became healthy, a queue that refused) and the server sends them as a
// 500 body. Showing the reason beats a canvas that silently keeps the last run.
// The reason is TEXT, set as text: it can carry a server's or a file's own words.
export function showRunError(state: RenderState, why: string): void {
  const el = clear(state, why);
  state.runError = why;
  if (!el) return;
  el.innerHTML = `<div class="tracked-status status-rerouted">run failed</div><div class="readout-row"><span></span></div>`;
  el.querySelector(".readout-row span")!.textContent = why;
}

// S-144. A mode switch INVALIDATES whatever the canvas is animating: those dots were
// computed by the mode that produced them, so letting them keep moving in the other one
// asserts work that never happened — "I start to see dots move but I highly doubt they
// are being scheduled and orchestrated by the containers" (user, 2026-09-03).
export function showAwaitingRun(state: RenderState, cloud: boolean): void {
  const el = clear(state, `waiting for a ${cloud ? "cloud" : "local"} run`);
  state.simTime = 0;
  clearReadout();
  const how = cloud ? "deploy a fleet, then press Run" : "running the week";
  if (el)
    el.innerHTML =
      `<div class="tracked-status status-rerouted">nothing has run ${cloud ? "on a fleet" : "locally"} yet</div>` +
      `<div class="readout-row"><span>${how}</span></div>`;
}
