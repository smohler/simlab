// Issue #14: one Play / Pause / Replay button, and Run only in Cloud, the one control that may
// dispatch cloud work. `startSim` and `watchFleet` are mocked: the question is whether they are
// CALLED, and with which fidelity, not what they compute.
import { it, expect, beforeEach, vi } from "vitest";
import { buildModeToggle } from "../../../lib/modetoggle.js";
import { resetFidelityMode, setFidelityMode } from "../../../lib/fidelitymode.js";
import { resetStore } from "../../../lib/settings/store.js";
import type { RenderState } from "../../../apps/render/state.js";
import { idleState } from "./harness.js";

vi.mock("../../../apps/render/state.js", async (orig) => ({
  ...(await orig<typeof import("../../../apps/render/state.js")>()),
  startSim: vi.fn(() => Promise.resolve(null)),
}));
vi.mock("../../../apps/render/live/index.js", async (orig) => ({
  ...(await orig<typeof import("../../../apps/render/live/index.js")>()),
  watchFleet: vi.fn((run: Promise<string | null>) => run),
}));
vi.mock("../../../apps/render/canvas.js", async (orig) => ({
  ...(await orig<typeof import("../../../apps/render/canvas.js")>()),
  sizeCanvas: vi.fn(),
  sizeCanvasForView: vi.fn(),
  refitCanvas: vi.fn(),
}));

const { startSim } = await import("../../../apps/render/state.js");
const { watchFleet } = await import("../../../apps/render/live/index.js");
const { bindControls } = await import("../../../apps/render/controls.js");
const { updatePlayBtn } = await import("../../../apps/render/playbtn.js");

const SPAN = 600;
let state: RenderState;
const play = () => document.getElementById("play") as HTMLButtonElement;
const run = () => document.getElementById("run") as HTMLButtonElement;

/** A run on screen, its replay stopped at the week's end the way `tick` stops it. */
function atWeekEnd(s: RenderState): void {
  s.simData = { graph: { nodes: [], edges: [] }, results: { sim_span: SPAN } } as unknown as RenderState["simData"];
  s.simTime = SPAN;
  s.playing = false;
  updatePlayBtn(s);
}

beforeEach(() => {
  document.body.replaceChildren();
  resetFidelityMode();
  vi.mocked(startSim).mockClear();
  vi.mocked(watchFleet).mockClear();
  for (const [tag, id] of [["input", "speed"], ["span", "speedval"], ["button", "play"],
    ["button", "run"], ["div", "run-status"]] as const) {
    document.body.appendChild(Object.assign(document.createElement(tag), { id }));
  }
  resetStore();
  document.body.appendChild(buildModeToggle());
  state = idleState();
  bindControls(state, document.createElement("canvas"), () => {});
});

it("Play becomes Replay at the week's end, and Replay restarts playback from minute 0", () => {
  state.simData = { results: { sim_span: SPAN } } as unknown as RenderState["simData"];
  state.playing = true;
  state.simTime = 300;
  updatePlayBtn(state);
  expect(play().getAttribute("aria-label")).toBe("Pause");

  atWeekEnd(state);
  expect(play().getAttribute("aria-label")).toBe("Replay");
  expect(play().textContent).toContain("Replay");

  play().click();
  expect(state.simTime).toBe(0);
  expect(state.playing).toBe(true);
  expect(play().getAttribute("aria-label")).toBe("Pause");
  expect(startSim).not.toHaveBeenCalled();
});

it("Pause then Play resumes where it stopped, not from the start", () => {
  state.simData = { results: { sim_span: SPAN } } as unknown as RenderState["simData"];
  state.playing = true;
  state.simTime = 250;
  play().click();
  expect(play().getAttribute("aria-label")).toBe("Play");
  play().click();
  expect(state.simTime).toBe(250);
  expect(state.playing).toBe(true);
});

it("Run is hidden in Local, shown in Cloud, and hidden again back in Local", () => {
  expect(run().hidden).toBe(true);
  document.getElementById("mode-cloud")!.click();
  expect(run().hidden).toBe(false);
  document.getElementById("mode-local")!.click();
  expect(run().hidden).toBe(true);
});

it("Replay in Cloud never dispatches; only Run does", () => {
  setFidelityMode("cloud");
  atWeekEnd(state);
  play().click();
  play().click();
  expect(startSim).not.toHaveBeenCalled();
  expect(watchFleet).not.toHaveBeenCalled();

  run().click();
  expect(watchFleet).toHaveBeenCalledTimes(1);
  expect(startSim).toHaveBeenCalledWith(state, expect.anything(), expect.any(Number), "cloud");
});

// With Run hidden in Local, the week a switch back to Local throws away is computed again by
// itself, and locally: the switch is not a way to reach the fleet.
it("switching back to Local re-runs the week locally, and switching to Cloud runs nothing", () => {
  setFidelityMode("cloud");
  expect(startSim).not.toHaveBeenCalled();
  setFidelityMode("local");
  expect(startSim).toHaveBeenCalledTimes(1);
  expect(vi.mocked(startSim).mock.calls[0][3] ?? "local").toBe("local");
  expect(watchFleet).not.toHaveBeenCalled();
});
