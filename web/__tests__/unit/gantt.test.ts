import { describe, it, expect } from "vitest";
import { ganttContentHeight } from "../../lib/gantt.js";
import type { SimOutput } from "../../lib/types.js";

// TOP_MARGIN 60 + rows*ROW_HEIGHT 8 + BOTTOM_MARGIN 30.
function sim(nExp: number, nodesPerExp: number): SimOutput {
  const experiments = Array.from({ length: nExp }, (_, i) => ({
    experiment_id: i, arrival: 0, finish: 10, requested: 0,
    completed: true, rerouted: 0,
    path: {
      experiment_id: i,
      dots: [{
        steps: Array.from({ length: nodesPerExp }, (_, k) => k),
        arrivals: Array(nodesPerExp).fill(0),
        departures: Array(nodesPerExp).fill(1),
      }],
    },
  })) as unknown as SimOutput["results"]["experiments"];
  return { results: { experiments } } as unknown as SimOutput;
}

describe("ganttContentHeight", () => {
  // The cutoff fix: a fixed-height chart clipped every row past the viewport.
  it("jobs: one 8px row per experiment, so height grows with the run", () => {
    expect(ganttContentHeight(sim(100, 4), "jobs")).toBe(60 + 100 * 8 + 30);
    expect(ganttContentHeight(sim(900, 4), "jobs")).toBe(60 + 900 * 8 + 30);
  });

  it("resources: caps at 50 rows even with more nodes used", () => {
    expect(ganttContentHeight(sim(1, 200), "resources")).toBe(60 + 50 * 8 + 30);
  });
});
