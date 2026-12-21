import { describe, it, expect } from "vitest";
import { createDistControl } from "../../../apps/render/widgets/distcontrol.js";
import { VARIANT_FIELDS, VARIANTS } from "../../../lib/distributions/types.js";
import { SETTINGS } from "../../../lib/settings/registry.js";
import type { DistValue } from "../../../lib/settings/types.js";

// The web side of the DistributionParams serde contract: names and fields per variant.
it("VARIANT_FIELDS matches the 7 Rust DistributionParams variants and fields", () => {
  expect([...VARIANTS].sort()).toEqual(
    ["beta", "constant", "exponential", "gamma", "lognormal", "normal", "uniform"],
  );
  // Beta carries alpha/beta so it can't collapse to Uniform (untagged serde order).
  expect(VARIANT_FIELDS.beta).toEqual(["alpha", "beta", "min", "max"]);
  expect(VARIANT_FIELDS.normal).toEqual(["mean", "std_dev"]);
  expect(VARIANT_FIELDS.lognormal).toEqual(["mu", "sigma"]);
  expect(VARIANT_FIELDS.gamma).toEqual(["shape", "scale"]);
  expect(VARIANT_FIELDS.exponential).toEqual(["lambda"]);
  expect(VARIANT_FIELDS.constant).toEqual(["value"]);
});

// Mirrors crates/model/src/moments.rs mean_from_params. Kept here rather than imported
// because the point is to check the TS seeds against the Rust formulas — a
// shared helper would let both drift together.
const MEANS: Record<string, (p: Record<string, number>) => number> = {
  constant: (p) => p.value,
  normal: (p) => p.mean,
  lognormal: (p) => Math.exp(p.mu + p.sigma ** 2 / 2),
  beta: (p) => p.min + (p.alpha / (p.alpha + p.beta)) * (p.max - p.min),
  uniform: (p) => (p.min + p.max) / 2,
  exponential: (p) => 1 / p.lambda,
  gamma: (p) => p.shape * p.scale,
};

describe("createDistControl", () => {
  // The bug: fields fell back to 0 for any key the caller had no value for, so
  // switching to exponential emitted lambda: 0. Rust's Exp::new(0.0) succeeds
  // and draws +inf; durations went infinite and the metrics came back NaN,
  // which serde writes as JSON null and the readout died formatting it.
  it("emits the exact Rust field set, all finite, for every variant", () => {
    for (const variant of VARIANTS) {
      const params = createDistControl(variant, 30).value().params;
      expect(Object.keys(params), variant).toEqual(VARIANT_FIELDS[variant]);
      for (const [key, v] of Object.entries(params)) {
        expect(Number.isFinite(v), `${variant}.${key} must be finite`).toBe(true);
      }
    }
  });

  // Switching type must change the SHAPE, not the magnitude — otherwise picking
  // "exponential" silently rescales the whole facility's timing. A mean of 0 or
  // inf is the degenerate case that produced the NaN metrics.
  it("seeds every variant at the mean it was given", () => {
    for (const variant of VARIANTS) {
      const mean = MEANS[variant](createDistControl(variant, 20).value().params);
      expect(mean, variant).toBeCloseTo(20, 6);
    }
  });

  it("falls back to a usable mean when handed a degenerate one", () => {
    for (const mean of [0, -5, NaN, Infinity]) {
      const c = createDistControl("exponential", mean);
      expect(c.value().params.lambda, `mean ${mean}`).toBeGreaterThan(0);
    }
  });
});

// Regression: constant controls left at 0 emitted zero processing time, which
// craters facility utilization to near-idle (~2.8%). Every duration must be > 0.
it("seeds every processing duration with a nonzero constant", () => {
  const times = SETTINGS.filter((s) => s.kind === "distribution" && !s.optional);
  expect(times.map((s) => s.key)).toEqual(["storage_time", "single_short_time", "single_long_time", "multi_short_time", "multi_long_time"]);
  for (const s of times) {
    const v = s.def as DistValue;
    expect(v.type).toBe("constant");
    expect(v.params.value, `${s.key} duration must be > 0`).toBeGreaterThan(0);
  }
});

it("tells its owner every edit, with the value it now holds", () => {
  const heard: DistValue[] = [];
  const c = createDistControl("none", 2, undefined, (v) => heard.push(v));
  const sel = c.el.querySelector("select")!;
  sel.value = "gamma";
  sel.dispatchEvent(new Event("change"));
  expect(heard.at(-1)!.type).toBe("gamma");
  expect(Object.keys(heard.at(-1)!.params)).toEqual(["shape", "scale"]);
});
