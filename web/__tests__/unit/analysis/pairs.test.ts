import { describe, it, expect } from "vitest";
import { arrangementJobs, arrangementPair, arrangementUnavailable, benchSketch, failureJobs, failurePair, moreFailures } from "../../../lib/analysis/pairs.js";
import { base, summary } from "./fixtures.js";

// The approved prototype's two comparisons, measured by the CLI on its 5x5 lab running screens.
const MIXED = summary({ avg_time: 2711.2, avg_idle_time: 1971.0, rerouted: 302, facility_utilization: 38.4 });
const SPECIAL = summary({ avg_time: 2711.6, avg_idle_time: 1974.1, rerouted: 302, facility_utilization: 38.4 });
const NOW = summary({ avg_time: 2723.0, avg_idle_time: 2009.7, rerouted: 132, facility_utilization: 38.2 });
const TENFOLD = summary({ avg_time: 2747.2, avg_idle_time: 2021.3, rerouted: 737, facility_utilization: 38.2 });

describe("bench arrangement", () => {
  it("runs the same week mixed and specialized", () => {
    expect(arrangementJobs(base()).map((j) => j.params.dist_balance)).toEqual([0, 1]);
  });

  it("finds no real difference in the approved numbers, and says why", () => {
    const p = arrangementPair(MIXED, SPECIAL, base({}, { fail_rate: 0.05 }));
    expect(p.verdict).toBe("No real difference here.");
    expect(p.sub).toBe("The same 900 experiments on 25 instruments, 5% of steps failing.");
    expect(p.sides[1].figs.map((f) => f.value)).toEqual(["2,711.6 min", "1,974.1 min", "302", "38.4%"]);
    expect(p.closing).toEqual({
      text: "It may matter in a less busy lab. Try simple assays.",
      label: "Open lab", act: { kind: "lab" },
    });
  });

  it("names the faster arrangement by how much, and offers to switch to it", () => {
    const p = arrangementPair(summary({ avg_time: 200 }), summary({ avg_time: 150 }), base());
    expect(p.verdict).toBe("Specialized benches finish experiments 25% faster here.");
    expect(p.closing).toMatchObject({ label: "Use specialized benches", act: { kind: "set", patch: { dist_balance: 1 } } });
    const mixed = arrangementPair(summary({ avg_time: 150 }), summary({ avg_time: 200 }), base());
    expect(mixed.verdict).toBe("Mixed benches finish experiments 25% faster here.");
    expect(mixed.closing.text).toBe("Your benches are already mixed.");
  });

  it("has nothing to switch on a declared lab", () => {
    expect(arrangementUnavailable(base({ lab: { lab: {}, transit: {}, bench: [] } }))).toMatch(/declared lab/);
    expect(arrangementUnavailable(base())).toBeNull();
  });

  // Storage, all four processing classes (Single/Short too) and trash, in the class table's order.
  it("sketches one of each class per mixed bench, one class per specialized bench", () => {
    expect(benchSketch(false, 2, 3)).toEqual([["st", "ss", "sl"], ["st", "ss", "sl"]]);
    expect(benchSketch(true, 3, 2)).toEqual([["st", "st"], ["ss", "ss"], ["sl", "sl"]]);
    expect(benchSketch(true, 40, 40)).toHaveLength(6);
    expect(benchSketch(true, 40, 40).map((b) => b[0])).toEqual(["st", "ss", "sl", "ms", "ml", "tr"]);
    expect(benchSketch(false, 1, 7)).toEqual([["st", "ss", "sl", "ms", "ml", "tr"]]);
  });
});

describe("failure rate", () => {
  it("compares today's rate with ten times it, capped, or 2% from none", () => {
    expect(failureJobs(base()).map((j) => j.params.fail_rate)).toEqual([0.02, 0.2]);
    expect([moreFailures(0.5), moreFailures(0)]).toEqual([1, 0.02]);
  });

  // Measured, not graded: the verdict says what moved and by how much, never whether it matters.
  it("says what ten times the failures did, from the approved numbers", () => {
    const p = failurePair(NOW, TENFOLD, base());
    expect(p.verdict).toBe("Ten times the failures: 1% slower.");
    expect(p.sub).toBe(
      "At 20% of steps failing, 737 experiments reroute instead of 132, and the average rises from 2,723.0 to 2,747.2 minutes. Most of their time is waiting either way.",
    );
    expect(p.sides.map((s) => s.title)).toEqual(["2% of steps fail", "20% of steps fail"]);
    expect(p.closing).toMatchObject({ label: "Look at the work", act: { kind: "sheet", id: "work" } });
  });

  it("says the slowdown as it is, however large", () => {
    const b = base();
    expect(failurePair(summary({ avg_time: 100 }), summary({ avg_time: 110 }), b).verdict).toBe("Ten times the failures: 10% slower.");
    const big = failurePair(summary({ avg_time: 100 }), summary({ avg_time: 140 }), b);
    expect(big.verdict).toBe("Ten times the failures: 40% slower.");
    expect(big.sub).toMatch(/and the average rises from 100\.0 to 140\.0 minutes\.$/);
    expect(big.closing.label).toBe("Failure settings");
  });
});
