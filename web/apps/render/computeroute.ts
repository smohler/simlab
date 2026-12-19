// Where does a run compute: in-browser WASM (snappy, reactive) or a POST to
// /api/simulate (native release, no WASM ceiling)? Cost is superlinear in
// total_experiments and in facility size (bpa*ipb), so past either threshold
// the WASM path stalls the debounced loop — offload to the server instead.
// Thresholds from the profiling notes (docs/TESTING.md), before the event core: 8000 exp ~2.2s, 25000 ~19.7s.
import { needsServer } from "../../lib/settings/dayplan.js";

const MAX_WASM_EXPERIMENTS = 8000;
const MAX_WASM_INSTRUMENTS = 400; // e.g. 20x20; medium 10x10=100 stays WASM.

// Cost and payload also scale with the WORKLOAD, which the two ceilings above
// cannot see: one experiment carries `samples` dots each walking `steps` legs,
// and every visit is a recorded stamp in the returned JSON. Measured at 900
// experiments on a 10x10: 3x5 = 1.8MB, 20x15 = 17MB, 40x20 = 41MB (5.0s of
// blocked main thread in WASM), 100x20 = 101MB — which crashes the tab.
const MAX_WASM_VISITS = 200_000;
const MAX_VIEWER_VISITS = 1_000_000;

export interface RouteParams {
  total_experiments: number;
  bpa_num: number;
  ipb_num: number;
  samples_max?: number;
  steps_max?: number;
  /** A day planned by CP-SAT needs the app's server: the browser's engine has no OR-tools. */
  scheduler_type?: string;
}

export type ComputeRoute = "wasm" | "server";

/** Where a run happens: in this process, or over a container fleet (S-53). */
export type Fidelity = "local" | "cloud";

/** Upper bound on recorded node visits: dots x legs x experiments. */
export function estimateVisits(p: RouteParams): number {
  return p.total_experiments * (p.samples_max ?? 1) * (p.steps_max ?? 1);
}

export function computeRoute(p: RouteParams, fidelity: Fidelity = "local"): ComputeRoute {
  // A cloud run is never in-browser, at any size: the fleet lives behind the
  // server, and WASM has neither the bridge nor a socket to reach it with.
  if (fidelity === "cloud") return "server";
  if (p.scheduler_type !== undefined && needsServer(p.scheduler_type)) return "server";
  const heavy =
    p.total_experiments > MAX_WASM_EXPERIMENTS ||
    p.bpa_num * p.ipb_num > MAX_WASM_INSTRUMENTS ||
    estimateVisits(p) > MAX_WASM_VISITS;
  return heavy ? "server" : "wasm";
}

/** True when the result is too large to parse and animate at all — the server
 * route cannot save a run whose JSON alone exceeds what the tab can hold. */
export function exceedsViewer(p: RouteParams): boolean {
  return estimateVisits(p) > MAX_VIEWER_VISITS;
}

export const ROUTE_THRESHOLDS = {
  MAX_WASM_EXPERIMENTS,
  MAX_WASM_INSTRUMENTS,
  MAX_WASM_VISITS,
  MAX_VIEWER_VISITS,
};
