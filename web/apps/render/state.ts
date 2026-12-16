// Simulation state management
import type { Graph, Layout, SimOutput } from "../../lib/types.js";
import { num } from "../../lib/settings/store.js";
import { runParams } from "../../lib/settings/params.js";
import { relayout, sizeCanvas } from "./canvas.js";
import { pickTracked } from "../tracker/index.js";
import {
  computeRoute,
  exceedsViewer,
  type Fidelity,
  type RouteParams,
} from "./computeroute.js";
import { showRunError, showRunLimit } from "./runstatus.js";
import { labDraft } from "./editor/store.js";
import { builtBenches, type Lab } from "../../lib/labmodel.js";
import { activeExperimentFile, fileScale, type ExperimentFile } from "../../lib/work/expfile.js";
import type { Job } from "../../lib/analysis/protocol.js";
import { runInWorker, stopRun } from "../analysis/runworker.js";
import { isStatic, TOO_LARGE_FOR_BROWSER } from "../../lib/staticmode.js";
import { answerJson } from "../../lib/http/answer.js";

export interface RenderState {
  simData: SimOutput | null;
  layout: Layout | null;
  simTime: number;
  speed: number;
  playing: boolean;
  lastFrame: number;
  viewMode: "2d" | "gantt-jobs" | "gantt-resources";
  nodeR: number;
  dotR: number;
  /** Which run OWNS what is on screen (S-168). A page runs a local sim on load and re-runs on
   * every parameter change, so a local result can land in the middle of a cloud run and did:
   * measured, three of another run's metrics beside the fleet's true counts for 3+ minutes.
   * `applySimData` writes only for the owner, so every cell on screen comes from one run. */
  owner: Fidelity;
  /** Why the last run did not happen (an engine refusal), shown by the results strip while no
   * run is on screen; cleared when a run lands. */
  runError?: string | null;
  /** The bench drilled into on a lab past `DETAIL_MAX_BENCHES` (layout.ts); null or absent for
   * the overview. Kept across runs while the bench still exists, so a re-run after an edit
   * stays on the bench being edited. */
  focus?: number | null;
}

export function readSeed(): number {
  return num("seed");
}

// Fidelity is no longer read from a control (S-106b): the Layout tab's select is
// gone, and the Deploy view asks for `cloud` per invocation. That is deliberate —
// a persistent "cloud" setting made every debounced re-run on every slider drag
// dispatch work to a fleet, and a reload could bring one up unattended.

// Every live param, read from the params store (lib/settings/store.ts) — never from the DOM.
// The shape is the one this function has always returned: tests/fixtures/allparams.json's key
// set, pinned on both sides (paramscontract.test.ts, tests/paramscontract.rs).
export function collectParams(): Record<string, any> {
  return runParams();
}

// `fidelity` defaults to `local` for every caller that does not name one — the Run
// button, the debounced re-run, boot. Only the Deploy view's RUN step passes
// `cloud`, and it passes it per press.
//
// Resolves with the reason it did NOT run, or `null` when it did. It RESOLVES on
// failure rather than rejecting: the reason is already rendered (runstatus.ts), and
// a rejection would be unhandled at the three call sites that only fire and forget.
//
// Every new run first stops a worker run still computing, whichever path this one takes: a run
// refused here or sent to the server must not be replaced later by the older answer.
export function startSim(
  state: RenderState,
  canvas: HTMLCanvasElement,
  seed: number,
  fidelity: Fidelity = "local",
): Promise<string | null> {
  stopRun();
  const params = collectParams();
  const lab = labDraft();
  const file = activeExperimentFile();
  const sized = runSize(params, lab, file);
  if (exceedsViewer(sized)) {
    showRunLimit(state, sized);
    return Promise.resolve("run too large to view");
  }
  if (lab && fidelity === "cloud") return refuse(state, LAB_IS_LOCAL);
  if (computeRoute(sized, fidelity) === "server") {
    return serverRun(state, canvas, () => runOnServer(params, seed, fidelity, lab, file?.text), fidelity);
  }
  return runLocal(state, canvas, { params, lab, experiments: file?.text ?? null, seed }, fidelity);
}

/** A run in this browser, off the page's thread (runworker.ts, #81). One a newer run replaced
 * answers why it did not run and says nothing on screen: the newer run owns it. */
function runLocal(state: RenderState, canvas: HTMLCanvasElement, job: Job, fidelity: Fidelity): Promise<string | null> {
  return runInWorker(job).then((out) => {
    if (out === null) return SUPERSEDED;
    if ("error" in out) return refuse(state, out.error);
    applySimData(state, canvas, out, fidelity);
    return null;
  });
}

const SUPERSEDED = "a newer run took its place";

// A run past the WASM ceilings, or a cloud run, goes to the server. A static build has none
// (#76), so it is refused by name rather than sent to a 404.
function serverRun(
  state: RenderState,
  canvas: HTMLCanvasElement,
  send: () => Promise<SimOutput>,
  fidelity: Fidelity,
): Promise<string | null> {
  if (isStatic()) return refuse(state, TOO_LARGE_FOR_BROWSER);
  return send()
    .then((data) => (applySimData(state, canvas, data, fidelity), null))
    .catch((e) => refuse(state, String(e instanceof Error ? e.message : e)));
}

/** The size the routing reads: a declared lab's own, and an experiment file's own week. */
export function runSize(params: Record<string, any>, lab: Lab | null, file: ExperimentFile | null): RouteParams {
  return { ...params, ...(lab ? labScale(lab) : {}), ...(file ? fileScale(file.described) : {}) } as RouteParams;
}

// The same rule as the CLI's `--lab` and `/api/simulate`: device identity in a fleet is
// bench-major on one `ipb_num`, which a declared lab's benches need not share.
const LAB_IS_LOCAL = "a declared lab runs locally for now; Discard edits to deploy the random layout";

function refuse(state: RenderState, why: string): Promise<string> {
  showRunError(state, why);
  return Promise.resolve(why);
}

// A declared lab's own size, for the WASM/server routing decision (`computeRoute` reads
// `bpa_num * ipb_num`). Rust overwrites both from the lab anyway (`graph::lab::apply`).
export function labScale(lab: Lab): { bpa_num: number; ipb_num: number } {
  return { bpa_num: builtBenches(lab), ipb_num: Math.max(...lab.bench.map((b) => b.instruments.length)) };
}

// POST /api/simulate for heavy runs the WASM build can't do snappily — and for every
// cloud run, whatever its size, since the fleet is only reachable from the server.
export async function runOnServer(
  params: Record<string, any>,
  seed: number,
  fidelity: Fidelity,
  lab: Lab | null,
  experiments?: string,
): Promise<SimOutput> {
  const body: Record<string, unknown> = { params, seed, fidelity };
  if (lab) body.lab = lab;
  if (experiments !== undefined) body.experiments = JSON.parse(experiments);
  const res = await fetch("/api/simulate", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
  return answerJson<SimOutput>(res);
}

// Only the OWNER may write the screen (S-168). A local run that resolves during a cloud watch
// restores real metrics and `playing = true` — the two things the cloud watch deliberately
// zeroes — and the strip then reads one run's 82.1% beside another's live fleet counts. Dropped
// silently: nothing asked for this run any more, and its own numbers are not an error.
function applySimData(
  state: RenderState,
  canvas: HTMLCanvasElement,
  data: SimOutput,
  fidelity: Fidelity,
): void {
  if (fidelity !== state.owner) return;
  state.simData = data;
  state.runError = null;
  sizeCanvas(canvas);
  relayout(state);
  state.simTime = 0;
  state.playing = true;
  state.lastFrame = performance.now();
  pickTracked(state.simData, state.simTime);
  for (const fn of applied) fn(data);
}

const applied: ((data: SimOutput) => void)[] = [];

/** Hear of every run that lands on screen (a new graph to describe, new results to say). */
export function onRunApplied(fn: (data: SimOutput) => void): void {
  applied.push(fn);
}
