import { describe, it, expect } from "vitest";
import { hourlyCounts, histogram, histogramLabel } from "../../../lib/work/arrivals.js";

describe("arrivals per hour", () => {
  it("bins each arrival into its hour across the week", () => {
    const c = hourlyCounts([0, 59.9, 60, 10079, 20000], 10080);
    expect(c).toHaveLength(168);
    expect([c[0], c[1], c[167]]).toEqual([2, 1, 2]);
  });

  it("scales the busiest hour to the full height and keeps a tick for an empty one", () => {
    const h = histogram([4, 0, 2], 64);
    expect(h.bars.map((b) => b.h)).toEqual([64, 1, 32]);
    expect(h.bars.map((b) => b.y)).toEqual([0, 63, 32]);
  });

  it("leaves a wider gap at each day boundary", () => {
    const h = histogram(new Array(48).fill(1), 10);
    const step = h.bars[1].x - h.bars[0].x;
    expect(h.bars[24].x - h.bars[23].x).toBeGreaterThan(step);
    expect(h.width).toBe(h.bars[47].x + h.bars[47].w);
  });

  it("names the chart by its total and its busiest hour", () => {
    expect(histogramLabel([3, 0, 5])).toBe("Arrivals per hour across the run: 8 in all, at most 5 in one hour");
  });
});
