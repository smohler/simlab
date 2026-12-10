// The preview histogram draws whatever lib/distributions/sampling returns, and
// generateSample falls back to 0 for an unknown type — silently. That is how
// beta shipped with no generator: every draw was 0, so the preview drew one
// full-height bar in bin 0 and looked blank. The first test is the guard.
import { describe, it, expect } from "vitest";
import { SAMPLE_GENERATORS, betaSample, generateSamples } from "../../lib/distributions/sampling.js";
import { variantFields } from "../../apps/render/widgets/distcontrol.js";
import { VARIANT_FIELDS } from "../../lib/distributions/types.js";

function mean(vals: number[]): number {
  return vals.reduce((a, b) => a + b, 0) / vals.length;
}

describe("sampler covers the control's variants", () => {
  it("has a generator for every variant the dropdown offers", () => {
    const missing = Object.keys(VARIANT_FIELDS).filter((v) => !SAMPLE_GENERATORS[v]);
    expect(missing, `variants with no sampler: ${missing.join(", ")}`).toEqual([]);
  });

  it("draws finite, varying values from every variant's seed params", () => {
    const seeds = variantFields(10);
    for (const type of Object.keys(VARIANT_FIELDS)) {
      const vals = generateSamples({ type, params: seeds[type] }, 200);
      expect(vals.every(Number.isFinite), `${type} drew a non-finite value`).toBe(true);
      const spread = new Set(vals).size;
      expect(spread, `${type} is stuck on one value`).toBeGreaterThan(type === "constant" ? 0 : 1);
    }
  });
});

// Mirrors the assertion in crates/model/src/sampling.rs: the two shapes must land on
// opposite ends of [min, max], which is what a flat Uniform fallback loses.
it("beta pushes mass low for Beta(1,9) and high for Beta(9,1)", () => {
  const low = mean(Array.from({ length: 400 }, () => betaSample(1, 9, 1, 8)));
  const high = mean(Array.from({ length: 400 }, () => betaSample(9, 1, 1, 8)));
  expect(low).toBeLessThan(3);
  expect(high).toBeGreaterThan(6);
});
