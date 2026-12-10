// Make every instrument time a factor longer or shorter — "instruments 20% faster" — whichever
// way the time is written: a params.json distribution (`{type, params}`), a lab file's
// `processing_time` (a number, or `{distribution, ...}`), or a plain number of minutes.
//
// One rule per FIELD NAME covers both parameterizations, because the two share their field
// names: location and scale fields multiply, the log-normal's `mu` shifts by ln(factor), and
// params.json's exponential RATE (`lambda`) divides. Shape fields (`alpha`, `beta`, `shape`,
// `sigma`) are left alone — scaling a time does not change its shape.
import type { Lab, Timing } from "../labmodel.js";
import type { DistValue } from "../settings/types.js";

const MULTIPLY = new Set(["value", "mean", "std_dev", "min", "max", "scale"]);

function field(name: string, v: number, f: number): number {
  if (MULTIPLY.has(name)) return v * f;
  if (name === "mu") return v + Math.log(f);
  if (name === "lambda") return v / f;
  return v;
}

function fields<T extends Record<string, unknown>>(o: T, f: number): T {
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(o)) out[k] = typeof v === "number" ? field(k, v, f) : v;
  return out as T;
}

/** A params.json timing (a distribution, or a bare number) scaled by `f`. */
export function scaleDist(v: DistValue | number, f: number): DistValue | number {
  if (typeof v === "number") return v * f;
  return { type: v.type, params: fields(v.params, f) };
}

/** A lab file's `processing_time` scaled by `f`; absent stays absent (the class time applies). */
function scaleTiming(t: Timing | undefined, f: number): Timing | undefined {
  if (t === undefined) return undefined;
  return typeof t === "number" ? t * f : fields(t, f);
}

/** The lab with every instrument's own time scaled by `f`. */
export function scaleLab(lab: Lab, f: number): Lab {
  const bench = lab.bench.map((b) => ({
    ...b,
    instruments: b.instruments.map((i) => {
      const processing_time = scaleTiming(i.processing_time, f);
      return processing_time === undefined ? { ...i } : { ...i, processing_time };
    }),
  }));
  return { ...lab, bench };
}

/** The lab with its carry times scaled by `f` (only those it states; the rest come from params). */
export function scaleTransit(lab: Lab, f: number): Lab {
  const t = lab.transit ?? {};
  const transit: Lab["transit"] = {};
  if (t.within_bench !== undefined) transit.within_bench = t.within_bench * f;
  if (t.between_benches !== undefined) transit.between_benches = t.between_benches * f;
  return { ...lab, transit };
}
