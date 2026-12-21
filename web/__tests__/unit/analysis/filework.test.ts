// The levers on written experiments change the file, which is what the engine reads.
import { describe, it, expect } from "vitest";
import { counted, withTimes, withTotal } from "../../../lib/analysis/filework.js";
import { levers } from "../../../lib/analysis/levers.js";
import { sweep, type Sweep } from "../../../lib/analysis/sweep.js";
import { EXAMPLES, toSubmission } from "../../../lib/work/explist.js";
import { base } from "./fixtures.js";

const TEXT = toSubmission(EXAMPLES);
const of = (t: string) => JSON.parse(t).experiments;

describe("written experiments under a lever", () => {
  it("counts them, and scales the counts together, never to none", () => {
    expect(counted(TEXT)).toBe(600);
    expect(of(withTotal(TEXT, 300)).map((e: { count: number }) => e.count)).toEqual([200, 50, 50]);
    expect(of(withTotal(TEXT, 1)).every((e: { count: number }) => e.count === 1)).toBe(true);
    expect(withTotal(TEXT, 600)).toBe(TEXT);
    expect(counted('{"experiments":[{"count":3,"steps":[]},{"submit_time":1,"steps":[]}]}')).toBeNull();
  });

  it("scales every minute stated, and leaves the instrument's own time alone", () => {
    const text = '{"experiments":[{"samples":1,"measure_min":10,"retrieve_min":[4],"steps":[{"kind":"Multi/Short","duration":20},{"kind":"Multi/Short","duration":0}]}]}';
    expect(of(withTimes(text, 0.5))[0]).toEqual({ samples: 1, measure_min: 5, retrieve_min: [2], steps: [{ kind: "Multi/Short", duration: 10 }, { kind: "Multi/Short", duration: 0 }] });
    expect(withTimes(text, 1)).toBe(text);
  });

  it("scales a step's distribution by its minutes, not to NaN", () => {
    const steps = [
      { kind: "Multi/Short", duration: { distribution: "uniform", min: 10, max: 20 } },
      { kind: "Multi/Short", duration: { distribution: "normal", mean: 30, std_dev: 4 } },
      { kind: "Multi/Short", duration: { distribution: "lognormal", mu: 2, sigma: 0.5 } },
      { kind: "Multi/Short", duration: { distribution: "gamma", shape: 3, scale: 8 } },
    ];
    const text = JSON.stringify({ experiments: [{ samples: 1, steps }] });
    const out = of(withTimes(text, 0.5))[0].steps.map((s: { duration: Record<string, number> }) => s.duration);
    expect(out.slice(0, 2)).toEqual([{ distribution: "uniform", min: 5, max: 10 }, { distribution: "normal", mean: 15, std_dev: 2 }]);
    expect(out[2].mu).toBeCloseTo(2 + Math.log(0.5));
    expect([out[2].sigma, out[3].shape, out[3].scale]).toEqual([0.5, 3, 4]);
  });

  it("gives the lever table and the sweep the same two levers on them", () => {
    const b = base({ experiments: TEXT });
    const [more, faster] = ["experiments", "faster"].map((id) => levers(b).find((l) => l.id === id)!);
    expect(counted(more.job!.experiments!)).toBe(720);
    expect(of(faster.job!.experiments!)[0].steps[1].duration).toBe(48);
    const s = sweep("experiments", b) as Sweep;
    expect([s.xs[s.you], s.jobs[s.you].experiments]).toEqual([600, TEXT]);
  });
});
