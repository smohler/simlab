// Bench-to-bench transport (lib/transit.ts): only the carry itself is motion. A plate that waits for
// its siblings stands still until the hop's own minutes before it arrives.
import { describe, it, expect } from "vitest";
import { carriesAt, legsOf } from "../../lib/transit.js";
import { between } from "../../apps/render/simulation.js";
import type { SimOutput } from "../../lib/types.js";

const T = { capacity: "singlesample", duration: "shortduration" };

/** Two benches: nodes 0, 1 on the first (0.5 apart), node 2 on the second (2 away). */
function run(steps: number[], arrivals: number[], departures: number[]): SimOutput {
  const nodes = [[0, 0], [1, 0], [2, 1]].map(([id, bench]) => ({ id, bench, traits: T }));
  const edges = [{ from: 0, to: 1, weight: 0.5 }, { from: 0, to: 2, weight: 2 }, { from: 1, to: 2, weight: 2 }];
  const dots = [{ dot_id: 0, steps, arrivals, departures, measured: true, trashed: false }];
  return { graph: { nodes, edges }, results: { experiments: [{ path: { dots, rerouted: false } }] } } as unknown as SimOutput;
}

describe("a carry between benches", () => {
  // Free at 5, arrives at 100 over a 2-minute hop: it waited until 98.
  const waited = run([0, 2], [0, 100], [5, 110]);

  it("is the hop's minutes before the arrival, not the whole gap", () => {
    expect(legsOf(waited)).toEqual([{ from: 0, to: 2, start: 98, end: 100, rerouted: false }]);
    expect(carriesAt(waited, 50, 5)).toEqual([]);
    expect(carriesAt(waited, 99, 5)).toMatchObject([{ at: 0.5, glow: 1 }]);
  });

  it("leaves a trail that fades after delivery, then goes", () => {
    expect(carriesAt(waited, 102, 4)).toMatchObject([{ at: 1, glow: 0.5 }]);
    expect(carriesAt(waited, 105, 4)).toEqual([]);
  });

  it("reads a hop either way round, and ignores one within a bench", () => {
    expect(legsOf(run([2, 1], [0, 7], [5, 9]))).toMatchObject([{ from: 2, to: 1, start: 5, end: 7 }]);
    expect(legsOf(run([0, 1], [0, 5.5], [5, 9]))).toEqual([]);
  });

  it("does not draw a gap too short for its hop: a failure moved that visit", () => {
    expect(legsOf(run([0, 2], [0, 5.5], [5, 9]))).toEqual([]);
  });

  it("finds one among many without missing a neighbour", () => {
    const many = run([0, 2, 0, 2], [0, 10, 20, 30], [8, 18, 28, 40]);
    expect([9, 19, 29].map((t) => carriesAt(many, t, 1).map((c) => c.end))).toEqual([[10], [20], [30]]);
  });
});

describe("a plate between visits", () => {
  it("stands at its last instrument until it sets off", () => {
    const d = run([0, 2], [0, 100], [5, 110]).results.experiments[0].path.dots[0];
    expect(between(d, 50, () => 2)).toEqual({ from: 0, to: 2, at: null });
    expect(between(d, 99, () => 2)).toEqual({ from: 0, to: 2, at: 0.5 });
    expect(between(d, 105, () => 2)).toBeNull();
  });
});
