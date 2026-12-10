// The distribution shape sampling.ts draws from. (defaults.ts, and the DistributionState it
// filled, went with the ribbon: the params store holds the class defaults now.)
//
// DIST_CONFIGS lived here: a 102-line table of per-variant labels, tooltips and
// param defaults/min/max/step. Its only reader was the deleted modal editor in
// ui.ts. Recover the tooltip and range prose from git if it should be wired into
// VARIANT_FIELDS — the live control currently has neither tooltips nor per-param clamps.

export interface DistributionConfig {
  type: string;
  params: Record<string, number>;
}


// The field list per variant IS the contract with the Rust deserializer
// (crates/model/src/distributions.rs DistributionParams) — a rename on either side breaks it. Moved
// here from apps/render/widgets/distcontrol.ts (behaviour-preserving) so the params.json
// reader (lib/settings/paramsfile.ts) checks a file against the same table the control
// edits with. NOTE: beta MUST carry alpha/beta or it collapses to Uniform (the serde gotcha).
export const VARIANT_FIELDS: Record<string, string[]> = {
  constant: ["value"],
  normal: ["mean", "std_dev"],
  lognormal: ["mu", "sigma"],
  beta: ["alpha", "beta", "min", "max"],
  uniform: ["min", "max"],
  exponential: ["lambda"],
  gamma: ["shape", "scale"],
};

export const VARIANTS = Object.keys(VARIANT_FIELDS);
