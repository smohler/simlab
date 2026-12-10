// The size curves' geometry: distance in proportion, one scale per chart, round ticks.
import { describe, expect, it } from "vitest";
import { curvesFor, nearest, niceStep, xOf, xTicks, yOf, yTicks } from "../../../lib/analysis/sizecurve.js";
import { CHART } from "../../../lib/analysis/sweep.js";
import type { Figures } from "../../../lib/analysis/sizing.js";

const f = (avg: number, p90: number): Figures => ({
  experiments: 1, execution_efficiency: 60, utilization: 40, system_efficiency: 49, finish: 1, avg_result_time: avg, p90_result_time: p90, waiting: 0,
  deadlines: { with: 0, met: 0, missed: 0, max_lateness: 0 },
});

describe("the size curves", () => {
  it("puts the goal's chart first", () => {
    expect(curvesFor("throughput").map((c) => c.title)).toEqual(["System curve", "Time to result, hours (log scale)"]);
    expect(curvesFor("time_to_result")[0].title).toBe("Time to result, hours (log scale)");
  });

  it("spaces points by their value, so uneven steps are not drawn even", () => {
    const xs = [10, 20, 50];
    expect(xOf(20, xs) - CHART.left).toBeCloseTo((CHART.right - CHART.left) / 4);
    expect(nearest(xOf(20, xs) + 3, xs)).toBe(1);
    expect(xOf(7, [7])).toBe((CHART.left + CHART.right) / 2);
  });

  it("draws the system curve from 0 to 100, and time in equal ratios", () => {
    const [system, result] = curvesFor("throughput");
    expect(system.scale([f(60, 60)])).toEqual({ lo: 0, hi: 100, log: false });
    const hours = result.scale([f(2 * 60, 490 * 60)]);
    expect(hours).toEqual({ lo: 1, hi: 1000, log: true });
    expect(yTicks(hours)).toEqual([1, 10, 100, 1000]);
    expect(yOf(10, hours) - yOf(100, hours)).toBeCloseTo(yOf(1, hours) - yOf(10, hours));
    expect(result.scale([])).toEqual({ lo: 1, hi: 10, log: true });
    expect(yTicks(result.scale([f(6, 30)]))).toEqual([0.1, 1]);
  });

  it("ticks at round values inside the range", () => {
    expect(xTicks([6, 49])).toEqual([10, 20, 30, 40]);
    expect(yTicks({ lo: 0, hi: 100, log: false })).toEqual([0, 50, 100]);
    expect(niceStep(43, 8)).toBe(10);
  });
});
