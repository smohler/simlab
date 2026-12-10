// S-144: the page's Local/Cloud mode. The assertions that matter are the hazards S-106b
// removed a fidelity control for — Cloud must not re-run on a slider, and the mode must not
// survive a reload — plus the user's objection that a mode switch left the last run animating.
import { it, expect, beforeEach } from "vitest";
import {
  fidelityMode, reactiveRunsAllowed, resetFidelityMode, setFidelityMode,
} from "../../../lib/fidelitymode.js";
import { bindControls } from "../../../apps/render/controls.js";
import type { RenderState } from "../../../apps/render/state.js";

beforeEach(() => {
  resetFidelityMode();
  document.body.replaceChildren();
});

// A fresh load must not address a fleet, and a slider drag in Cloud would dispatch to real
// containers. No localStorage/sessionStorage either: reload starts Local.
it("starts Local, forbids reactive re-runs in Cloud, and persists nothing", () => {
  expect(fidelityMode()).toBe("local");
  expect(reactiveRunsAllowed()).toBe(true);
  setFidelityMode("cloud");
  expect(reactiveRunsAllowed()).toBe(false);
  expect(Object.keys(localStorage)).toHaveLength(0);
});

// "Toggling to Cloud left the local run's dots moving, which reads as containers doing work
// they never did."
it("switching mode stops playback and drops the run on screen", () => {
  for (const [tag, id] of [["input", "speed"], ["span", "speedval"], ["button", "play"],
    ["button", "run"], ["div", "control-panel"], ["div", "run-status"]] as const) {
    document.body.appendChild(Object.assign(document.createElement(tag), { id }));
  }
  const state: RenderState = {
    simData: { graph: { nodes: [], edges: [] } } as unknown as RenderState["simData"],
    layout: [] as unknown as RenderState["layout"],
    simTime: 400, speed: 10, playing: true, lastFrame: 0,
    viewMode: "2d", nodeR: 8, dotR: 3, owner: "local",
  };
  bindControls(state, document.createElement("canvas"), () => {});

  setFidelityMode("cloud");

  expect(state.simData).toBeNull();
  expect(state.playing).toBe(false);
  expect(document.getElementById("run-status")!.textContent)
    .toContain("nothing has run on a fleet yet");
});
