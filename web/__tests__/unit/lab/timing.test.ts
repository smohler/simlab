import { it, expect } from "vitest";
import { bake, fromDist, meanMinutes, toDist } from "../../../lib/labtiming.js";
import type { Lab } from "../../../lib/labmodel.js";

it("converts between the control's shape and the manifest's, exponential by mean", () => {
  expect(fromDist({ type: "constant", params: { value: 7 } })).toBe(7);
  expect(fromDist({ type: "exponential", params: { lambda: 0.25 } })).toEqual({ distribution: "exponential", mean: 4 });
  const normal = { distribution: "normal", mean: 12, std_dev: 2 };
  expect(fromDist(toDist(normal))).toEqual(normal);
  expect(toDist({ distribution: "exponential", mean: 4 })).toEqual({ type: "exponential", params: { lambda: 0.25 } });
});

it("states the mean the engine will draw around", () => {
  expect(meanMinutes(5)).toBe(5);
  expect(meanMinutes({ distribution: "uniform", min: 4, max: 8 })).toBe(6);
  expect(meanMinutes({ distribution: "gamma", shape: 2, scale: 3 })).toBe(6);
  expect(meanMinutes({ distribution: "beta", alpha: 1, beta: 3, min: 0, max: 8 })).toBe(2);
});

it("bakes what ran into the export: class defaults and transit become the file's own", () => {
  const lab: Lab = {
    lab: {}, transit: {},
    bench: [{ name: "A", instruments: [
      { name: "own", capacity: "single", duration: "short", processing_time: 3 },
      { name: "default", capacity: "multi", duration: "long" },
      { name: "bin", capacity: "trash" },
    ] }],
  };
  const c = (value: number) => ({ type: "constant", params: { value } });
  const out = bake(lab, { classes: { ss: c(5), sl: c(30), ms: c(15), ml: c(45) }, i2i: 0.5, b2b: 2 });
  expect(out.bench[0].instruments.map((i) => i.processing_time)).toEqual([3, 45, undefined]);
  expect(out.transit).toEqual({ within_bench: 0.5, between_benches: 2 });
  expect(lab.bench[0].instruments[1].processing_time).toBeUndefined();
});
