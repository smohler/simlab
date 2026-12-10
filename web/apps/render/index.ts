// Main simulation renderer entry point
import "../report/boot.js"; // first: it records what the rest of the page does, even failing
import init, { wasmUrl } from "../../wasm.js";
import type { Ctx } from "../../lib/types.js";
import { DESIGN } from "../../lib/design-tokens.js";
import { initTooltips } from "../../lib/tooltips.js";
import { scaleNodes } from "./layout.js";
import { clear } from "./drawing.js";
import { renderGanttView, renderFacilityView } from "./views.js";
import { type RenderState, readSeed, startSim } from "./state.js";
import { canvasHeight, canvasWidth, refitCanvas } from "./canvas.js";
import { hideRunStatus } from "./runstatus.js";
import { bindControls } from "./controls.js";
import { updatePlayBtn } from "./playbtn.js";
import { applyTooltips } from "./descriptions.js";
import { initDocs } from "../docs/index.js";
import { buildLegend } from "./legend.js";
import { mountReadout, updateReadout } from "./readout.js";
import { fleetContainers } from "./deploy.js";
import { drawFleet, fleetCells } from "./live/index.js";
import { fidelityMode } from "../../lib/fidelitymode.js";
import * as tracker from "../tracker/index.js";
import { drawEditorOverlay, mountEditor } from "./editor/index.js";
import { debounce } from "../../lib/debounce.js";
import { reactiveRunsAllowed } from "../../lib/fidelitymode.js";
import { mountShell } from "./shell/index.js";
import { clockText } from "../../lib/settings/summary.js";
import { mountWeek, paintWeek } from "./shell/week.js";
import { mountBenchGrid, paintBenches } from "./shell/benchgrid.js";
import { onWorkChange } from "../../lib/work/expfile.js";
import { offerRunFacts } from "../report/runfacts.js";

let canvas: HTMLCanvasElement;
let ctx: Ctx;
let readoutEl: HTMLElement;

const state: RenderState = {
  simData: null,
  layout: null,
  simTime: 0,
  speed: 10,
  playing: false,
  lastFrame: 0,
  viewMode: "2d",
  nodeR: DESIGN.canvas.nodeRadius,
  dotR: DESIGN.canvas.dotRadius,
  owner: "local",
};

// The Deploy tab's count, and only in Cloud (S-163): a local run has no containers, and the
// tab's number would otherwise survive a switch to Local and describe a run it had no part in.
// Gating on the CURRENT mode is sound because a switch clears the readout and `simData` both
// (`showAwaitingRun`), so what is on screen always belongs to the mode asking.
function adoptedCount(): number | null {
  return fidelityMode() === "cloud" ? fleetContainers() : null;
}

function render(): void {
  const w = canvasWidth();
  const h = canvasHeight();

  if (!state.simData || !state.layout) {
    clear(ctx, w, h);
    return;
  }

  hideRunStatus();
  const isGantt =
    state.viewMode === "gantt-jobs" || state.viewMode === "gantt-resources";

  if (isGantt) {
    // Gantt canvas is taller than the viewport; clear its full drawn height so
    // rows below the fold don't leave stale pixels.
    clear(ctx, w, canvas.clientHeight);
    renderGanttView(ctx, state.simData, w, state.simTime, state.viewMode);
  } else {
    clear(ctx, w, h);
    // Node and dot radii from the layout: per bench, over the instruments the layout places, and
    // larger when one bench has the stage to itself (a drill-in).
    if (state.layout.benches.length > 0) {
      const ipb = Math.ceil(state.layout.pos.size / state.layout.benches.length);
      const maxR = state.layout.benchIds ? DESIGN.canvas.focusNodeRadius : DESIGN.canvas.nodeRadius;
      const scaled = scaleNodes(state.layout.benches, ipb, maxR);
      state.nodeR = scaled.nodeR;
      state.dotR = scaled.dotR;
    }

    const live = renderFacilityView(
      ctx,
      state.simData,
      state.layout,
      w,
      h,
      state.simTime,
      state.speed,
      state.nodeR,
      state.dotR,
    );
    // After the facility, before the tracker: a ring marks an instrument a container has an
    // operation open on right now, so a cloud run moves while its request is still open (S-164).
    drawFleet(ctx, state.layout.pos, state.nodeR);
    drawEditorOverlay(ctx, state);
    updateReadout(
      readoutEl, state.simData.results, live, state.simData.fleet, adoptedCount(), fleetCells(),
    );
    if (tracker.trackerOpen()) tracker.drawHighlight(ctx, state.simData, state.layout.pos, state.simTime, state.nodeR);
    if (tracker.trackerOpen()) tracker.updatePanel(state.simData, state.simTime);
  }
}

function cycleTracker(): void {
  if (!state.simData) return;
  if (tracker.isTrackedStale(state.simData, state.simTime))
    tracker.pickTracked(state.simData, state.simTime);
}

function paintClock(): void {
  const clock = document.getElementById("sim-clock");
  if (clock) clock.textContent = clockText(state.simTime);
}

function tick(now: number): void {
  if (state.playing && state.simData) {
    const dt = Math.min((now - state.lastFrame) / 1000, 0.1);
    state.lastFrame = now;
    state.simTime += dt * state.speed;

    if (state.simTime >= state.simData.results.sim_span) {
      state.simTime = state.simData.results.sim_span;
      state.playing = false;
    }

    cycleTracker();
  }

  render();
  paintBenches(state);
  paintClock();
  updatePlayBtn(state);
  paintWeek(state);
  requestAnimationFrame(tick);
}

// The canvas follows its stage, whatever resized it: the window, a sheet opening beside it
// (the stage becomes the narrow preview), or a view switch that first gives it a size.
function followStage(): void {
  const stage = document.getElementById("stage");
  if (stage) new ResizeObserver(() => (refitCanvas(state, canvas), render())).observe(stage);
}

async function boot(): Promise<void> {
  offerRunFacts(state);
  await init({ module_or_path: wasmUrl() });
  canvas = document.getElementById("canvas") as HTMLCanvasElement;
  ctx = canvas.getContext("2d")!;

  mountShell();
  const week = document.getElementById("week-body")!;
  mountWeek(week);
  readoutEl = mountReadout(week);
  document.getElementById("legend")?.replaceWith(buildLegend());
  tracker.mountTracker(() => state.simData && tracker.pickTracked(state.simData, state.simTime));
  followStage();

  bindControls(state, canvas, render);
  // Into one bench of a big lab, and back out (shell/benchgrid.ts): the layout changes with it.
  mountBenchGrid(state, (bench) => {
    state.focus = bench;
    refitCanvas(state, canvas);
    render();
  });
  // Every lab edit re-runs, debounced as a parameter change is (controls.ts) and suppressed
  // where a parameter change is: in Cloud, where a run is real work on a real fleet.
  const rerun = debounce(() => reactiveRunsAllowed() && startSim(state, canvas, readSeed()), 150);
  mountEditor(state, canvas, rerun);
  // An experiment file coming into force (or leaving) changes the week: run it.
  onWorkChange(rerun);
  applyTooltips(document.body);
  initTooltips();
  initDocs();
  startSim(state, canvas, readSeed());
  requestAnimationFrame(tick);
}

boot();
