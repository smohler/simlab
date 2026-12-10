// "One experiment": the three starting points the Work sheet offers, and the
// dependency-graph shape that is fixed in this version (crates/workload/src/paths/plan/draw.rs), as it reads.
import { setting } from "../settings/registry.js";
import type { Value } from "../settings/types.js";

type Get = (key: string) => Value;

export interface Preset {
  id: "simple" | "routine" | "screens";
  label: string;
  values: Readonly<Record<string, number>>;
}

/** One plate, one round: what the simple-assays counterfactual runs (shell/whatif.ts). */
export const SIMPLE_WORK = { samples_min: 1, samples_max: 1, steps_min: 1, steps_max: 1 } as const;

export const PRESETS: readonly Preset[] = [
  { id: "simple", label: "Simple assays: 1 plate, 1 round", values: SIMPLE_WORK },
  { id: "routine", label: "Routine: 1 to 2 plates, 2 to 3 rounds", values: { samples_min: 1, samples_max: 2, steps_min: 2, steps_max: 3 } },
  { id: "screens", label: "Screens: 2 to 3 plates, 3 to 5 rounds", values: { samples_min: 2, samples_max: 3, steps_min: 3, steps_max: 5 } },
];

/** The preset `id` names. */
export function preset(id: Preset["id"]): Preset {
  return PRESETS.find((p) => p.id === id)!;
}

/** The preset the store's ranges are exactly, else `null`. */
export function activePreset(get: Get): Preset["id"] | null {
  const match = (p: Preset) => Object.entries(p.values).every(([k, v]) => get(k) === v);
  return PRESETS.find(match)?.id ?? null;
}

const fixed = (key: string): number => setting(key)!.def as number;
const pct = (x: number): string => `${Math.round(x * 100)}%`;

/** The three graph constants as the sheet states them. A round keeps its plates together
 * with CONVERGE_PROB, so "plates split up" is the complement. */
export function graphShape(): [string, string][] {
  return [
    ["rounds run alongside the previous one", pct(fixed("CONCURRENT_ROUND_PROB"))],
    ["plates split up", pct(1 - fixed("CONVERGE_PROB"))],
    ["widest split", String(fixed("MAX_FANOUT"))],
  ];
}
