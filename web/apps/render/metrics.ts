// First-class metrics readout: the three headline numbers the engine already
// computes (execution_efficiency, facility_utilization as PERCENTAGES 0-100;
// avg_complexity as visits/experiment). This module only FORMATS them — the
// values come straight from results, never recomputed here. The bands are
// the readout's own (exec 60-80%, util 40-70%, complexity tiered not bounded),
// pending #97.
import type { Results } from "../../lib/types.js";

export type Band = "low" | "ok" | "high";

export interface MetricRow {
  label: string;
  value: string;
  band: Band;
}

function band(value: number, lo: number, hi: number): Band {
  if (value < lo) return "low";
  if (value > hi) return "high";
  return "ok";
}

// Rust NaN serializes as JSON `null`, so every metric here is nullable on the
// wire whatever the type says. This is the one formatter all three pass through,
// and it used to call .toFixed() straight on the value: a single degenerate run
// threw here, inside the animation frame, and killed the whole render loop.
// The engine no longer emits NaN, but a dead UI is too steep a price for trust.
function fixed(value: number, digits = 1): string | null {
  return Number.isFinite(value) ? value.toFixed(digits) : null;
}

function pct(label: string, value: number, lo: number, hi: number): MetricRow {
  const num = fixed(value);
  return { label, value: num === null ? "—" : `${num}%`, band: band(value, lo, hi) };
}

// Complexity has tiers, not a target band: simple 4-8, moderate 10-20,
// complex 40-80 visits/exp. "ok" = the moderate middle, the healthy default.
function complexityRow(value: number): MetricRow {
  const num = fixed(value);
  return {
    label: "complexity",
    value: num === null ? "—" : `${num} visits/exp`,
    band: band(value, 10, 20),
  };
}

export function metricRows(results: Results): MetricRow[] {
  return [
    pct("exec efficiency", results.execution_efficiency, 60, 80),
    pct("facility util", results.facility_utilization, 40, 70),
    complexityRow(results.avg_complexity),
  ];
}
