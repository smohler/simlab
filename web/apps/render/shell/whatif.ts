// The one extra run behind "Try simple assays": the same lab, the same week, with every
// experiment one plate and one round (samples 1-1, steps 1-1). Its average experiment time is
// the counterfactual the suggestion quotes.
//
// Run once per configuration and remembered, in the background: routed as a single run is
// (computeroute.ts) — in WASM, though in the analysis worker rather than this tab's thread
// (apps/analysis/client.ts), or on the server past the WASM ceilings; a static build has no
// server, so there it is not run at all (#76). Always `local`: it is an estimate, never fleet
// work.
import { configKey } from "../../../lib/week/ranking.js";
import { SIMPLE_WORK } from "../../../lib/work/presets.js";
import { computeRoute, type RouteParams } from "../computeroute.js";
import { labDraft } from "../editor/store.js";
import { collectParams, labScale, readSeed, runOnServer } from "../state.js";
import type { Lab } from "../../../lib/labmodel.js";
import { refused } from "../../../lib/analysis/protocol.js";
import { runOnce } from "../../analysis/client.js";
import { isStatic } from "../../../lib/staticmode.js";


/** Average minutes by configuration; `null` while the run is out (or after it failed). */
const known = new Map<string, number | null>();
let landed: () => void = () => {};

/** The average experiment time of the run, or `null` when it did not run. */
async function compute(params: Record<string, any>, lab: Lab | null, seed: number): Promise<number | null> {
  const sized = lab ? { ...params, ...labScale(lab) } : params;
  if (computeRoute(sized as RouteParams) === "wasm") {
    const o = await runOnce({ params, lab, experiments: null, seed });
    return o && !refused(o) ? o.avg_time : null;
  }
  if (isStatic()) return null;
  return (await runOnServer(params, seed, "local", lab)).results.avg_time;
}

async function run(key: string, params: Record<string, any>, lab: Lab | null, seed: number): Promise<void> {
  const avg = await compute(params, lab, seed).catch(() => null);
  if (avg === null || !Number.isFinite(avg)) return;
  known.set(key, avg);
  landed();
}

/** The simple-assay average for the configuration in the store now, or `null` until it is
 * known. The first ask for a configuration starts its run. */
export function simpleAverage(): number | null {
  const params = { ...collectParams(), ...SIMPLE_WORK };
  const lab = labDraft();
  const seed = readSeed();
  const key = configKey(params, lab, seed);
  if (known.has(key)) return known.get(key)!;
  known.set(key, null);
  setTimeout(() => void run(key, params, lab, seed), 0);
  return null;
}

/** Called whenever a counterfactual lands, to repaint what quotes it. */
export function onSimpleAverage(fn: () => void): void {
  landed = fn;
}
