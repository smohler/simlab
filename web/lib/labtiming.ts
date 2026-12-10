// Between the page's distribution control (`DistValue`: `{type, params}`, the simulator's own
// `TimingDistribution` shape) and a manifest's `processing_time` (minutes, or
// `{distribution, ...}`). The two parameterize alike except exponential, which the
// manifest states as a mean and the control as a rate.
import type { DistValue } from "./settings/types.js";
import { classKey, type ClassKey, type Lab, type Timing } from "./labmodel.js";

export function fromDist(d: DistValue): Timing {
  if (d.type === "constant") return d.params.value;
  if (d.type === "exponential") return { distribution: "exponential", mean: 1 / d.params.lambda };
  return { distribution: d.type, ...d.params };
}

export function toDist(t: Timing): DistValue {
  if (typeof t === "number") return { type: "constant", params: { value: t } };
  const { distribution, ...rest } = t;
  const params = rest as Record<string, number>;
  if (distribution === "exponential") return { type: "exponential", params: { lambda: 1 / params.mean } };
  return { type: distribution, params };
}

/** Expected minutes, the figure the inspector shows beside a distribution. */
export function meanMinutes(t: Timing): number {
  if (typeof t === "number") return t;
  const p = t as Record<string, number>;
  switch (t.distribution) {
    case "uniform": return (p.min + p.max) / 2;
    case "lognormal": return Math.exp(p.mu + (p.sigma * p.sigma) / 2);
    case "gamma": return p.shape * p.scale;
    case "beta": return p.min + ((p.max - p.min) * p.alpha) / (p.alpha + p.beta);
    default: return p.mean;
  }
}

export interface Effective {
  /** The four class distributions (the params store's `*_time` settings). */
  classes: Record<ClassKey, DistValue>;
  i2i: number;
  b2b: number;
}

/** The lab as it RAN, for export: every instrument still on its class default takes the
 * current class distribution, and transit takes B2B/I2I. A file then runs under
 * `simlab --lab` the way it ran here, whatever that run's `-p` file says. Trash keeps its
 * fixed default; there is no control for it to have changed. */
export function bake(lab: Lab, eff: Effective): Lab {
  const bench = lab.bench.map((b) => ({
    ...b,
    instruments: b.instruments.map((i) => {
      const key = classKey(i);
      if (i.processing_time !== undefined || key === null) return i;
      return { ...i, processing_time: fromDist(eff.classes[key]) };
    }),
  }));
  const transit = { within_bench: lab.transit.within_bench ?? eff.i2i, between_benches: lab.transit.between_benches ?? eff.b2b };
  return { ...lab, transit, bench };
}
