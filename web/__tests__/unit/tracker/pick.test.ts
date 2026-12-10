import { describe, it, expect } from "vitest";
import { pickTracked, getTracked, isTrackedStale } from "../../../apps/tracker/state";
import type { Outcome, SimOutput } from "../../../lib/types";

// Dots enter the canvas at arrivals[0], not at the experiment's arrival: an
// experiment queued for storage has no motion to show, and a finished one has
// none left. Both used to be pickable.
function exp(id: number, arrival: number, finish: number, dotStart: number, dotEnd: number): Outcome {
  return {
    path: {
      experiment_id: id,
      dots: [{ dot_id: 0, steps: [0, 1], arrivals: [dotStart, dotStart + 1], departures: [dotStart + 1, dotEnd], measured: true, trashed: false }],
      total_time: finish - arrival, total_idle_time: 0, overhead_pct: 0,
      rerouted: false, samples: 1, steps: 1, failures: [],
    },
    requested: arrival, arrival, finish, backlog_time: 0, priority: 0,
  } as Outcome;
}

const output = (exps: Outcome[]) => ({ results: { experiments: exps } }) as SimOutput;

describe("tracker picking", () => {
  const queued = exp(1, 0, 900, 500, 800);
  const moving = exp(2, 100, 600, 200, 400);
  const done = exp(3, 0, 50, 0, 40);

  it("skips queued and finished experiments", () => {
    const data = output([done, queued, moving]);
    pickTracked(data, 300);
    expect(getTracked(data)?.path.experiment_id).toBe(2);
    const idle = output([queued, done]);
    pickTracked(idle, 100);
    expect(getTracked(idle)).toBeNull();
  });

  it("goes stale once the tracked dots land, before finish", () => {
    const data = output([moving]);
    pickTracked(data, 300);
    expect(isTrackedStale(data, 300)).toBe(false);
    expect(isTrackedStale(data, 500)).toBe(true);
  });
});
