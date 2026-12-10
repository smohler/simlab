// UI controls and event handlers
import type { RenderState } from "./state.js";
import { startSim, readSeed } from "./state.js";
import { stopRun } from "../analysis/runworker.js";
import { refitCanvas, sizeCanvasForView } from "./canvas.js";
import { debounce } from "../../lib/debounce.js";
import { fidelityMode, onFidelityChange, reactiveRunsAllowed } from "../../lib/fidelitymode.js";
import { showAwaitingRun } from "./runstatus.js";
import { pressPlay, updatePlayBtn } from "./playbtn.js";
import type { Fidelity } from "./computeroute.js";
import { watchFleet } from "./live/index.js";
import { onStoreChange } from "../../lib/settings/store.js";
import { PARAM_KEYS } from "../../lib/settings/registry.js";

const RERUN_DEBOUNCE_MS = 150;

// Run recomputes the week and is the ONE control that may dispatch cloud work (issue #14):
// in Local a settings change re-runs by itself and Play replays, so Run is shown in Cloud only.
function showRun(mode: Fidelity): void {
  const run = document.getElementById("run");
  if (run) run.hidden = mode !== "cloud";
}

function sliderToSpeed(val: number): number {
  // Map 0-100 slider to 1-100x speed
  return Math.max(1, Math.round(val));
}

// Re-run the sim on any change to what a run takes (S-144's rule, now off the params store
// rather than the ribbon's input events): debounced so a drag fires once, and suppressed in
// Cloud, where a drag would dispatch real work to real containers — the hazard S-106b removed
// the fidelity control for. The other flags (fidelity, the cloud clocks, the file names) are
// not run inputs here, so they never re-run.
const RUN_INPUTS = new Set(["seed", ...PARAM_KEYS]);

function bindReactiveRerun(state: RenderState, canvas: HTMLCanvasElement): void {
  const rerun = debounce(() => {
    startSim(state, canvas, readSeed());
  }, RERUN_DEBOUNCE_MS);
  onStoreChange((keys) => {
    if (!keys.some((k) => RUN_INPUTS.has(k))) return;
    if (!reactiveRunsAllowed()) return;
    rerun();
  });
}

// Switching Local/Cloud throws away the run on screen. It has to: the dots belong to
// whichever mode computed them, and a Cloud page showing a local run is the exact claim
// the user does not believe (S-144). Back in Local there is no Run to press, so the week
// is computed again locally, as a settings change would; nothing reaches a fleet.
function bindModeSwitch(state: RenderState, canvas: HTMLCanvasElement, renderFn: () => void): void {
  showRun(fidelityMode());
  onFidelityChange((mode) => {
    showRun(mode);
    showAwaitingRun(state, mode === "cloud");
    // A local run still computing would land on the Cloud page's empty screen (#81): stop it.
    if (mode === "cloud") stopRun();
    if (mode === "local") startSim(state, canvas, readSeed());
    updatePlayBtn(state);
    renderFn();
  });
}

const VIEWS: [string, RenderState["viewMode"]][] = [
  ["view-2d", "2d"],
  ["view-gantt-jobs", "gantt-jobs"],
  ["view-gantt-resources", "gantt-resources"],
];

// Bind the view switcher over one list, so the button and the mode it selects
// cannot drift apart. `active` used to be a static class on view-2d alone, which
// left it lit whatever view you were on; it is toggled over the same list now.
function bindViews(
  state: RenderState,
  canvas: HTMLCanvasElement,
  renderFn: () => void,
): void {
  const setView = (id: string, mode: RenderState["viewMode"]) => {
    state.viewMode = mode;
    for (const [b] of VIEWS)
      document.getElementById(b)?.classList.toggle("active", b === id);
    sizeCanvasForView(state, canvas);
    renderFn();
  };
  for (const [id, mode] of VIEWS)
    document.getElementById(id)?.addEventListener("click", () => setView(id, mode));
}

export function bindControls(
  state: RenderState,
  canvas: HTMLCanvasElement,
  renderFn: () => void,
): void {
  const speedEl = document.getElementById("speed") as HTMLInputElement;
  const speedVal = document.getElementById("speedval") as HTMLSpanElement;
  speedEl.addEventListener("input", () => {
    state.speed = sliderToSpeed(speedEl.valueAsNumber);
    speedVal.textContent = String(state.speed);
  });

  document.getElementById("play")!.addEventListener("click", () => pressPlay(state));

  // The only entry point that can ask for `cloud`, so the only one that needs watching
  // (S-164); shown in Cloud only (`showRun`): a cloud run's request stays open for the whole run, and `watchFleet` polls the
  // fleet's progress until it answers. In `local` it returns the same promise untouched.
  document
    .getElementById("run")!
    .addEventListener("click", () =>
      watchFleet(startSim(state, canvas, readSeed(), fidelityMode()), state, canvas),
    );

  bindViews(state, canvas, renderFn);

  window.addEventListener("resize", () => {
    refitCanvas(state, canvas);
    renderFn();
  });

  bindReactiveRerun(state, canvas);
  bindModeSwitch(state, canvas, renderFn);
}
