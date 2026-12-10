// S-144: what may and may not trigger the debounced re-run. `startSim` is mocked because
// the question is whether it is CALLED, not what it computes. (That Cloud forbids reactive
// re-runs at all is pinned at the lower layer, in mode.test.ts.)
import { it, expect, beforeEach, vi } from "vitest";
import { buildModeToggle } from "../../../lib/modetoggle.js";
import { resetFidelityMode, setFidelityMode } from "../../../lib/fidelitymode.js";
import { resetStore, setValue } from "../../../lib/settings/store.js";
import { idleState } from "./harness.js";

vi.mock("../../../apps/render/state.js", async (orig) => ({
  ...(await orig<typeof import("../../../apps/render/state.js")>()),
  startSim: vi.fn(),
}));

// Canvas sizing moved to canvas.js with S-177; stubbed because happy-dom has no 2D context.
vi.mock("../../../apps/render/canvas.js", async (orig) => ({
  ...(await orig<typeof import("../../../apps/render/canvas.js")>()),
  sizeCanvas: vi.fn(),
  sizeCanvasForView: vi.fn(),
  refitCanvas: vi.fn(),
}));

const { startSim } = await import("../../../apps/render/state.js");
const { bindControls } = await import("../../../apps/render/controls.js");

beforeEach(() => {
  vi.useFakeTimers();
  document.body.replaceChildren();
  resetFidelityMode();
  vi.mocked(startSim).mockClear();
  for (const [tag, id] of [["input", "speed"], ["span", "speedval"], ["button", "play"],
    ["button", "run"], ["div", "run-status"]] as const) {
    document.body.appendChild(Object.assign(document.createElement(tag), { id }));
  }
  resetStore();
  document.body.appendChild(buildModeToggle());
  bindControls(idleState(), document.createElement("canvas"), () => {});
});

it("the debounced re-run fires once for a burst of parameter changes in Local", () => {
  setValue("bpa_num", 6);
  setValue("bpa_num", 7);
  vi.advanceTimersByTime(500);
  expect(startSim).toHaveBeenCalledTimes(1);
});

it("never re-runs for a flag that is not a run input", () => {
  setValue("time_factor", 4);
  setValue("lab", "small.toml");
  vi.advanceTimersByTime(500);
  expect(startSim).not.toHaveBeenCalled();
});

it("never re-runs in Cloud", () => {
  setFidelityMode("cloud");
  setValue("bpa_num", 6);
  vi.advanceTimersByTime(500);
  expect(startSim).not.toHaveBeenCalled();
});

// The radios are inside the panel and `input` bubbles BEFORE `change` flips the mode,
// so this used to queue a local run whose dots then animated under a Cloud page.
it("the debounced re-run never fires for the mode radios themselves", () => {
  document.getElementById("mode-cloud")!.click();
  vi.advanceTimersByTime(500);
  expect(startSim).not.toHaveBeenCalled();
});
