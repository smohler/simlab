import { it, expect } from "vitest";
import { timingHtml } from "../../../apps/tracker/panel";
import type { Outcome } from "../../../lib/types";

function exp(overhead: number): Outcome {
  return {
    path: {
      experiment_id: 1, dots: [], total_time: 100, total_idle_time: 5,
      overhead_pct: overhead, rerouted: false, samples: 1, steps: 1, failures: [],
    },
    requested: 0, arrival: 0, finish: 100, backlog_time: 0, priority: 0,
  };
}

// Execution efficiency is the complement of the engine's overhead_pct, not a
// second formula: the tracker must agree with the headline metric.
it("tracker renders exec eff as 100 - overhead_pct", () => {
  expect(timingHtml(exp(30), 50)).toContain("exec eff");
  expect(timingHtml(exp(30), 50)).toContain("70.0%");
  expect(timingHtml(exp(75), 50)).toContain("25.0%");
});

// The arrival minute was cut (#11): elapsed already says where the experiment is.
it("tracker does not say when the experiment arrived", () => {
  expect(timingHtml(exp(30), 50)).not.toContain("arrived");
  expect(timingHtml(exp(30), 50)).toContain("elapsed");
});
