import { describe, it, expect } from "vitest";
import { metricRows } from "../../apps/render/metrics.js";
import type { Results } from "../../lib/types.js";

function results(exec: number, util: number, complexity: number): Results {
  return {
    total: 1, completed: 1, rerouted: 0, avg_time: 0, sim_span: 100,
    execution_efficiency: exec,
    facility_utilization: util,
    avg_complexity: complexity,
    experiments: [], failures: [], timeline: [],
  };
}

const bands = (e: number, u: number, c: number) => metricRows(results(e, u, c)).map((r) => r.band);

// The bands are the readout's own (pending #97): exec eff 60-80%, utilization 40-70%,
// complexity on the moderate 10-20 visits/exp tier. Edges are in-band.
describe("metricRows", () => {
  it("formats the three headline metrics in order", () => {
    const rows = metricRows(results(68.476, 58.79, 33.27));
    expect(rows.map((r) => r.label)).toEqual(["exec efficiency", "facility util", "complexity"]);
    expect(rows.map((r) => r.value)).toEqual(["68.5%", "58.8%", "33.3 visits/exp"]);
  });

  it("bands each metric against its band, edges inclusive", () => {
    expect(bands(50, 30, 6)).toEqual(["low", "low", "low"]);
    expect(bands(60, 40, 10)).toEqual(["ok", "ok", "ok"]);
    expect(bands(80, 70, 20)).toEqual(["ok", "ok", "ok"]);
    expect(bands(90, 85, 50)).toEqual(["high", "high", "high"]);
  });

  // Rust NaN serializes as JSON null, so a metric is nullable on the wire no
  // matter what Results says. This formatter runs inside the animation frame:
  // it used to throw here on `null.toFixed(1)` and take the render loop down
  // with it, so a single degenerate run froze the whole page.
  it("renders a dash instead of throwing on a null or non-finite metric", () => {
    const nulled = results(null as unknown as number, NaN, Infinity);
    expect(metricRows(nulled).map((r) => r.value)).toEqual(["—", "—", "—"]);
  });
});
