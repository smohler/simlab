import { describe, it, expect } from "vitest";
import { CHART, line, points, sweep, sweepTab, takeaway, ticks, topSweeps, youAt, type Point, type Sweep, type SweepLever } from "../../../lib/analysis/sweep.js";
import { base, summary } from "./fixtures.js";

const pts = (rows: [number, number, number, number][]): Point[] => rows.map(([x, exec, util, sys]) => ({ x, exec, util, sys }));

// The approved prototype's three sweeps, measured by the CLI on its 5x5 lab running screens.
const EXPERIMENTS = pts([[150, 79.4, 15.6, 35.2], [300, 73.9, 30.9, 47.8], [450, 69.5, 38.2, 51.6], [600, 67.9, 39.4, 51.7], [900, 68.4, 38.2, 51.1], [1350, 67.9, 39.8, 52.0], [2000, 68.7, 39.6, 52.2], [3000, 69.1, 40.5, 52.9]]);
const INSTRUMENTS = pts([[10, 71.1, 41.8, 54.5], [15, 70.3, 40.7, 53.5], [25, 68.4, 38.2, 51.1], [40, 67.9, 37.6, 50.5], [60, 69.3, 34.6, 49.0], [90, 74.2, 25.5, 43.5], [130, 77.0, 17.6, 36.9], [200, 79.6, 11.5, 30.3]]);
const STORAGE = pts([[5, 74.0, 34.1, 50.2], [10, 71.8, 37.3, 51.7], [25, 70.0, 38.4, 51.9], [50, 68.4, 38.2, 51.1], [100, 66.8, 38.2, 50.5], [200, 62.9, 38.1, 49.0], [400, 61.3, 38.0, 48.3]]);

/** A file that puts its one experiment at a minute of its own. */
const FIXED = '{"experiments":[{"samples":1,"submit_time":5,"steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}]}';

describe("sweeping one lever", () => {
  it("steps around the lab's own value and marks it", () => {
    const s = sweep("experiments", base()) as Sweep;
    expect(s.xs).toEqual([150, 300, 450, 600, 900, 1350, 2000, 3000]);
    expect(s.xs[s.you]).toBe(900);
    expect(s.jobs.map((j) => j.params.total_experiments)).toEqual(s.xs);
    const inst = sweep("bench", base()) as Sweep;
    expect(inst.xs[inst.you]).toBe(5);
    expect(inst.jobs[inst.you].params.bpa_num).toBe(5);
    expect((sweep("storage", base()) as Sweep).xs).toEqual([5, 10, 25, 50, 100, 200, 400]);
  });

  it("refuses what the lab or the work fixes", () => {
    expect(sweep("bench", base({ lab: { lab: {}, transit: {}, bench: [] } }))).toHaveProperty("unavailable");
    expect(sweep("experiments", base({ experiments: FIXED }))).toHaveProperty("unavailable");
    expect(sweep("storage", base({ experiments: FIXED }))).not.toHaveProperty("unavailable");
  });

  it("sweeps every numeric lever through the lab's own value, changing only that", () => {
    for (const id of ["bench", "experiments", "storage", "faster", "transit", "arrangement", "failures"] as SweepLever[]) {
      const s = sweep(id, base()) as Sweep;
      expect(s.you, id).toBeGreaterThanOrEqual(0);
      expect(s.xs, id).toEqual([...new Set(s.xs)].sort((a, b) => a - b));
      expect(s.jobs[s.you].params, id).toEqual(base().params);
    }
    const t = sweep("faster", base()) as Sweep;
    expect(t.jobs[0].params.single_long_time).not.toEqual(base().params.single_long_time);
    expect(ticks("failures", pts([[0.005, 1, 1, 1], [0.02, 1, 1, 1]])).map((x) => x.label)).toEqual(["0.5%", "2%"]);
  });

  it("offers the three that move utilization most, either way, that can be swept here", () => {
    const row = (id: string, du: number | null, ds = 0) => ({ id, name: id, change: "", du, ds, neg: 0, pos: 0, strong: false });
    const rows = [row("bench", 0.1), row("experiments", 1.3), row("storage", 0.1, 3.4), row("faster", -2), row("transit", 0.1), row("failures", 1.4), row("rule", 9)];
    expect(topSweeps(rows, base())).toEqual(["faster", "failures", "experiments"]);
    expect(topSweeps(rows, base({ experiments: FIXED }))).toEqual(["faster", "failures", "storage"]);
    expect(topSweeps([row("rule", 9), row("bench", null)], base())).toEqual([]);
    expect(topSweeps(rows, base()).map(sweepTab)).toEqual(["Instrument times", "Failures", "Experiments"]);
  });

  it("leaves a refused step out of the line and finds the lab among the rest", () => {
    const s = sweep("storage", base()) as Sweep;
    const outs = s.xs.map((x) => (x === 10 ? { error: "no" } : summary({ facility_utilization: x / 10 })));
    const p = points(s, outs);
    expect(p.map((q) => q.x)).toEqual([5, 25, 50, 100, 200, 400]);
    expect(youAt(s, p)).toBe(2);
  });

  it("says the approved line for each lever from the approved numbers", () => {
    expect(takeaway("experiments", EXPERIMENTS)).toBe("Utilization stops rising near 600 a week: the lab is full.");
    expect(takeaway("bench", INSTRUMENTS)).toBe("More benches: efficiency up, utilization down.");
    expect(takeaway("storage", STORAGE)).toBe("Storage barely moves utilization.");
  });

  it("weighs a move in utilization against how busy the lab is", () => {
    const quiet = pts([[5, 70, 5, 18], [50, 70, 9, 25]]);
    expect(takeaway("storage", quiet)).toBe("More storage: efficiency flat, utilization up.");
  });

  it("draws in the approved geometry", () => {
    expect(line(EXPERIMENTS.slice(0, 2), "util")).toBe("44.0,222.6 584.0,185.8");
    expect(ticks("storage", STORAGE)[0]).toEqual({ label: "5", x: CHART.left });
    expect(ticks("experiments", EXPERIMENTS)[7].label).toBe("3,000");
  });
});
