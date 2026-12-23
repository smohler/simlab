import { describe, it, expect } from "vitest";
import { levers, ruleLever, share } from "../../../lib/analysis/levers.js";
import { scaleDist, scaleLab, scaleTransit } from "../../../lib/analysis/scale.js";
import type { Lab } from "../../../lib/labmodel.js";
import { base } from "./fixtures.js";

const LAB: Lab = {
  lab: { name: "Small" },
  transit: { within_bench: 1, between_benches: 4 },
  bench: [
    { name: "Prep", instruments: [{ name: "Hotel", capacity: "storage", processing_time: 2 }] },
    { name: "Read", instruments: [
      { name: "Reader", capacity: "single", duration: "short", processing_time: { distribution: "normal", mean: 10, std_dev: 2 } },
      { name: "Bin", capacity: "trash" },
    ] },
  ],
};

/** A file that puts its one experiment at a minute of its own. */
const FIXED = '{"experiments":[{"samples":1,"submit_time":5,"steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}]}';

describe("one change at a time", () => {
  it("words each lever from the lab's own values", () => {
    expect(levers(base()).map((l) => l.change)).toEqual([
      "+5 instruments", "+20% per week", "100, not 50", "20% shorter",
      "half", "one type per bench", "0.5% of steps, not 2%",
    ]);
  });

  it("changes exactly one thing per run", () => {
    const [bench, more, storage, , transit, arrangement, failures] = levers(base());
    expect(bench.job!.params.bpa_num).toBe(6);
    expect(more.job!.params.total_experiments).toBe(1080);
    expect(storage.job!.params.storage_capacity).toBe(100);
    expect([transit.job!.params.i2i_time, transit.job!.params.b2b_time]).toEqual([0.25, 1.25]);
    expect(arrangement.job!.params.dist_balance).toBe(1);
    expect(failures.job!.params.fail_rate).toBe(0.005);
    expect(bench.job!.seed).toBe(42);
  });

  // Storage and Single/Short have a time each (#129): "faster instruments" names both, as it
  // scales a declared lab's storage and a file's retrievals and returns.
  it("speeds storage and Single/Short each by its own time", () => {
    const fast = levers(base({}, { single_short_time: 10 })).find((l) => l.id === "faster")!;
    expect([fast.job!.params.storage_time, fast.job!.params.single_short_time]).toEqual([{ type: "constant", params: { value: 4 } }, 8]);
  });

  it("offers mixed benches to a lab already specialized, and nothing for failures at zero", () => {
    const ls = levers(base({}, { dist_balance: 1, fail_rate: 0 }));
    expect(ls[5].name).toBe("Mixed benches");
    expect(ls[5].job!.params.dist_balance).toBe(0);
    expect(ls[6]).toMatchObject({ change: "none fail already", job: null });
  });

  it("copies the last bench of a declared lab, and has no arrangement to switch there", () => {
    const ls = levers(base({ lab: LAB }));
    expect(ls[0].change).toBe("a copy of Read");
    expect(ls[0].job!.lab!.bench.map((b) => b.name)).toEqual(["Prep", "Read", "Bench 3"]);
    expect(ls[5].job).toBeNull();
  });

  it("leaves the work alone when an experiment file sets it", () => {
    const ls = levers(base({ experiments: FIXED }));
    expect(ls[1]).toMatchObject({ change: "the file fixes each arrival", job: null });
    expect(ls[2].job!.experiments).toBe(FIXED);
  });

  it("names the fastest rule against the one in use", () => {
    expect(ruleLever(base(), "heft")).toMatchObject({ name: "HEFT rule", change: "instead of Random" });
    expect(ruleLever(base(), "random").change).toBe("already in use: Random");
    expect(share(0.02)).toBe("2%");
  });

  it("says the fastest rule is of the rules that ran when a file refused some", () => {
    expect(ruleLever(base(), "heft", ["edf", "rms"]).change).toBe("instead of Random; fastest of the 33 rules that ran; EDF, RMS did not");
    expect(ruleLever(base(), "random", ["edf"]).change).toBe("already in use: Random; fastest of the 34 rules that ran; EDF did not");
  });
});

describe("scaling a time", () => {
  it("multiplies locations and scales, shifts a log-normal, divides a rate", () => {
    expect(scaleDist({ type: "normal", params: { mean: 15, std_dev: 4 } }, 0.5)).toEqual({ type: "normal", params: { mean: 7.5, std_dev: 2 } });
    expect(scaleDist({ type: "lognormal", params: { mu: 1, sigma: 0.5 } }, Math.E)).toEqual({ type: "lognormal", params: { mu: 2, sigma: 0.5 } });
    expect(scaleDist({ type: "exponential", params: { lambda: 0.1 } }, 2)).toEqual({ type: "exponential", params: { lambda: 0.05 } });
    expect(scaleDist({ type: "gamma", params: { shape: 2, scale: 3 } }, 2)).toEqual({ type: "gamma", params: { shape: 2, scale: 6 } });
    expect(scaleDist(45, 0.8)).toBe(36);
  });

  it("scales a lab's own times and only the carry times it states", () => {
    const fast = scaleLab(LAB, 0.5);
    expect(fast.bench[0].instruments[0].processing_time).toBe(1);
    expect(fast.bench[1].instruments[0].processing_time).toEqual({ distribution: "normal", mean: 5, std_dev: 1 });
    expect("processing_time" in fast.bench[1].instruments[1]).toBe(false);
    expect(scaleTransit({ ...LAB, transit: { within_bench: 2 } }, 0.5).transit).toEqual({ within_bench: 1 });
  });
});
