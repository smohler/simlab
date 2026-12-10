import { describe, it, expect } from "vitest";
import { readFileSync } from "fs";
import { resolve } from "path";
import { collectParams } from "../../apps/render/state.js";
import { resetStore, setValues } from "../../lib/settings/store.js";

// The SAME fixture the Rust contract test (tests/paramscontract.rs) asserts on.
// One file, two runners: Rust proves each field deserializes non-default; this
// proves the panel emits exactly that key set. A rename on either side breaks one.
const fixture = JSON.parse(
  readFileSync(resolve(__dirname, "../../../tests/fixtures/allparams.json"), "utf8"),
);

// collectParams reads the params store, never the DOM: set a few values there the way a
// control would, and the rest stay at their defaults — but the KEY is always present.
function seedStore(): void {
  resetStore();
  setValues({
    bpa_num: 4, ipb_num: 8, dist_balance: 0.5, b2b_time: 3.5, i2i_time: 0.75, fail_rate: 0.07,
    downtime: 120, total_experiments: 1234, storage_capacity: 25, scheduler_type: "edf",
  });
}

describe("param contract", () => {
  it("collectParams emits exactly the fixture's keys (no deprecated burst_size)", () => {
    seedStore();
    const emitted = Object.keys(collectParams()).sort();
    expect(emitted).toEqual(Object.keys(fixture).sort());
    expect(emitted).not.toContain("burst_size");
  });

  it("reads existing controls and defaults the rest to Rust's values", () => {
    seedStore();
    const p = collectParams();
    expect(p.bpa_num).toBe(4);
    expect(p.scheduler_type).toBe("edf");
    expect(p.sim_duration).toBe(10080);
    expect(p.node_type_ratios).toHaveLength(5);
  });

  it("node_type_ratios is a 5-slot array summing to 1", () => {
    const r = fixture.node_type_ratios;
    expect(r).toHaveLength(5);
    expect(r.reduce((a: number, b: number) => a + b, 0)).toBeCloseTo(1.0, 6);
  });

  it("Beta carries alpha/beta in {type, params} so it can't collapse to Uniform", () => {
    // The Beta-before-Uniform serde gotcha: {min,max} alone matches Uniform.
    expect(fixture.multi_long_time.type).toBe("beta");
    expect(fixture.multi_long_time.params).toHaveProperty("alpha");
    expect(fixture.multi_long_time.params).toHaveProperty("beta");
  });
});
