// The size questions as curves: the system curve (efficiency, utilization and their geometric mean)
// and the time to result, each against instruments or experiments a week. Two charts, never two
// scales on one. No point is marked as the one to pick.
import { CHART } from "./sweep.js";
import type { Figures, Goal } from "./sizing.js";

export interface Series {
  name: string;
  line: string;
  swatch: string;
  of(f: Figures): number;
}

/** An axis: its ends, and whether equal distances are equal ratios. */
export interface Scale {
  lo: number;
  hi: number;
  log: boolean;
}

export interface Curve {
  title: string;
  series: Series[];
  scale(figures: readonly Figures[]): Scale;
  /** After each number on the axis. */
  unit: string;
}

const SYSTEM: Curve = {
  title: "System curve",
  series: [
    { name: "Execution efficiency", line: "chart-line line-exec", swatch: "legend-swatch swatch-exec", of: (f) => f.execution_efficiency },
    { name: "Utilization", line: "chart-line line-util", swatch: "legend-swatch swatch-util", of: (f) => f.utilization },
    { name: "Balance", line: "chart-line line-sys", swatch: "legend-swatch swatch-sys", of: (f) => f.system_efficiency },
  ],
  scale: () => ({ lo: 0, hi: 100, log: false }),
  unit: "%",
};

const RESULT: Curve = {
  title: "Time to result, hours (log scale)",
  series: [
    { name: "Average", line: "chart-line line-avg", swatch: "legend-swatch swatch-avg", of: (f) => f.avg_result_time / 60 },
    { name: "90% within", line: "chart-line line-p90", swatch: "legend-swatch swatch-p90", of: (f) => f.p90_result_time / 60 },
  ],
  scale: (figures) => decades(figures.flatMap((f) => RESULT.series.map((s) => s.of(f))).filter((v) => v > 0)),
  unit: "",
};

/** Both charts, the goal's first. */
export const curvesFor = (goal: Goal): Curve[] => (goal === "throughput" ? [SYSTEM, RESULT] : [RESULT, SYSTEM]);

/** The smallest round step that cuts `span` into at most `most` parts. */
export function niceStep(span: number, most: number): number {
  const raw = span / most;
  const unit = 10 ** Math.floor(Math.log10(raw));
  return unit * ([1, 2, 5].find((m) => m * unit >= raw) ?? 10);
}

/** Whole powers of ten around `values`: a queue that clears takes a time from weeks to hours, and an
 * even scale would draw every lab past the first few as flat. */
function decades(values: readonly number[]): Scale {
  if (!values.length) return { lo: 1, hi: 10, log: true };
  const lo = Math.floor(Math.log10(Math.min(...values)));
  return { lo: 10 ** lo, hi: 10 ** Math.max(lo + 1, Math.ceil(Math.log10(Math.max(...values)))), log: true };
}

/** Where `x` sits between the first and last of `xs`, which ascend: distance is in proportion. */
export function xOf(x: number, xs: readonly number[]): number {
  const [lo, hi] = [xs[0], xs[xs.length - 1]];
  return hi > lo ? CHART.left + ((x - lo) / (hi - lo)) * (CHART.right - CHART.left) : (CHART.left + CHART.right) / 2;
}

export function yOf(v: number, s: Scale): number {
  const put = s.log ? Math.log10 : (x: number): number => x;
  const share = (put(Math.min(s.hi, Math.max(s.lo, v))) - put(s.lo)) / (put(s.hi) - put(s.lo));
  return CHART.bottom - share * (CHART.bottom - CHART.top);
}

/** Round values inside the range of `xs`. */
export function xTicks(xs: readonly number[]): number[] {
  const [lo, hi] = [xs[0], xs[xs.length - 1]];
  if (!(hi > lo)) return xs.slice(0, 1);
  const step = Math.max(1, niceStep(hi - lo, 8));
  const out: number[] = [];
  for (let x = Math.ceil(lo / step) * step; x <= hi; x += step) out.push(x);
  return out;
}

export function yTicks(s: Scale): number[] {
  if (s.log) return Array.from({ length: Math.round(Math.log10(s.hi / s.lo)) + 1 }, (_, i) => Number((s.lo * 10 ** i).toPrecision(1)));
  const step = niceStep(s.hi - s.lo, 4);
  return Array.from({ length: Math.round((s.hi - s.lo) / step) + 1 }, (_, i) => s.lo + i * step);
}

/** The index of the point nearest `at`, a place along the chart's width. */
export function nearest(at: number, xs: readonly number[]): number {
  const off = xs.map((x) => Math.abs(xOf(x, xs) - at));
  return off.indexOf(Math.min(...off));
}

export function polyline(s: Series, figures: readonly Figures[], xs: readonly number[], scale: Scale): string {
  return figures.map((f, i) => `${xOf(xs[i], xs).toFixed(1)},${yOf(s.of(f), scale).toFixed(1)}`).join(" ");
}
