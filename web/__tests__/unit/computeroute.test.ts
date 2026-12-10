import { describe, it, expect } from "vitest";
import {
  ROUTE_THRESHOLDS,
  computeRoute,
  estimateVisits,
  exceedsViewer,
} from "../../apps/render/computeroute.js";

const { MAX_WASM_EXPERIMENTS } = ROUTE_THRESHOLDS;

// A medium 10x10 facility at default volume — the common case, stays in-browser.
const light = { total_experiments: 900, bpa_num: 10, ipb_num: 10 };

describe("computeRoute", () => {
  it("offloads exactly past the experiment ceiling", () => {
    expect(computeRoute({ ...light, total_experiments: MAX_WASM_EXPERIMENTS })).toBe("wasm");
    expect(computeRoute({ ...light, total_experiments: MAX_WASM_EXPERIMENTS + 1 })).toBe("server");
  });

  it("offloads exactly past the 400-instrument ceiling", () => {
    expect(computeRoute({ ...light, bpa_num: 20, ipb_num: 20 })).toBe("wasm");
    expect(computeRoute({ ...light, bpa_num: 21, ipb_num: 20 })).toBe("server");
  });

  // The workload multiplies the payload the experiment count cannot see: 900
  // experiments at 40 samples x 20 steps blocked the main thread 5s in WASM.
  it("offloads a heavy workload even at a light experiment count", () => {
    expect(computeRoute({ ...light, samples_max: 3, steps_max: 5 })).toBe("wasm");
    expect(computeRoute({ ...light, samples_max: 40, steps_max: 20 })).toBe("server");
  });

  it("counts visits as experiments x dots x legs, absent fields as 1", () => {
    expect(estimateVisits({ ...light, samples_max: 3, steps_max: 5 })).toBe(13_500);
    expect(estimateVisits(light)).toBe(900);
  });
});

// Measured: 900 x 100 x 20 returned 101MB of JSON and killed the page.
it("the viewer refuses the run that crashed the tab, and nothing lighter", () => {
  expect(exceedsViewer({ ...light, samples_max: 100, steps_max: 20 })).toBe(true);
  expect(exceedsViewer({ ...light, samples_max: 40, steps_max: 20 })).toBe(false);
});
