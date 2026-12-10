// S-168: whichever run is on screen, every cell on it must come from THAT run. The page runs a
// local sim on load and re-runs on every parameter change, so a local result WILL land in the
// middle of a cloud run — measured: three of another run's metrics beside the fleet's true
// counts for over three minutes, with the replay clock animating that other run's dots.
//
// The local runs here are forced down the SERVER route (9000 experiments, past
// MAX_WASM_EXPERIMENTS) so their result arrives asynchronously and can straddle a watch. The
// route is incidental: ownership is decided in `applySimData`, which both routes go through.
import { it, expect, beforeEach, afterEach, vi } from "vitest";
import { resetFidelityMode, setFidelityMode } from "../../../lib/fidelitymode.js";
import { startSim, type RenderState } from "../../../apps/render/state.js";
import { watchFleet } from "../../../apps/render/live/index.js";
import type { Graph, SimOutput } from "../../../lib/types.js";
import { idleState, stubPanel } from "./harness.js";

function graph(): Graph {
  const traits = { capacity: "singlesample", duration: "shortduration" } as never;
  return { nodes: [0, 1, 2, 3].map((id) => ({ id, bench: id < 2 ? 0 : 1, traits })), edges: [] };
}

// A finished run, identifiable by its efficiency. 82.1% is the number the bug actually put in a
// cloud run's readout — a local run's real measurement, beside another run's live fleet counts.
function answer(eff: number): SimOutput {
  return {
    graph: graph(),
    results: {
      total: 9000, completed: 9000, rerouted: 3, avg_time: 41, sim_span: 10080,
      execution_efficiency: eff, facility_utilization: 55, avg_complexity: 12,
      experiments: [], failures: [], timeline: [],
    },
  } as SimOutput;
}

const SNAPSHOT = {
  phase: "running", elapsed_secs: 9.1,
  submitted: 4, completed: 2, refused: 0,
  active: [{ node: 1, experiment: 0 }],
  done: [{ node: 2, from: 0, experiment: 0, arrival: 3, departure: 33, idle: 0 }],
};

let st: RenderState;
let canvas: HTMLCanvasElement;
let eff: number;
let polls: string[];

beforeEach(() => {
  vi.useFakeTimers();
  document.body.replaceChildren();
  // totalexp 9000 routes to the server; the WASM branch is `simulate()`, which
  // vitest.setup.ts stubs.
  stubPanel({ total_experiments: 9000 });
  eff = 82.1;
  polls = [];
  vi.stubGlobal("fetch", vi.fn(async (url: string) => {
    const progress = String(url).startsWith("/api/progress");
    if (progress) polls.push(String(url));
    const body = progress ? { ...SNAPSHOT, graph: graph() } : answer(eff);
    return { ok: true, status: 200, json: async () => body } as Response;
  }));
  st = idleState();
  canvas = document.createElement("canvas");
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  resetFidelityMode();
});

// The race, in the order it happens on the page: the watch takes the screen, the fleet's facility
// is adopted, and THEN a debounced local re-run answers. Dropped silently — nothing asked for
// that run any more, and its own numbers are not an error, just not this screen's.
it("drops a local run that answers while a cloud watch owns the screen", async () => {
  setFidelityMode("cloud");
  let close: (v: string | null) => void = () => {};
  const cloud = new Promise<string | null>((res) => { close = res; });
  const watched = watchFleet(cloud, st, canvas);
  await vi.advanceTimersByTimeAsync(1000);

  await startSim(st, canvas, 42, "local");

  expect(st.simData!.results.execution_efficiency).toBeNaN();
  expect(st.simData!.results.total).toBe(0);
  // The two things a local result restores, and the two the watch deliberately zeroes.
  expect(st.playing).toBe(false);
  expect(st.simTime).toBe(0);
  close(null);
  await watched;
});

// The other half: the guard must not silence the run the screen belongs to. `startSim` is
// invoked BEFORE `watchFleet` (controls.ts), so the cloud run is already in flight when the
// watch claims ownership — and `stop` releases in a `finally`, which runs after its own `then`.
it("lets the cloud run write the result it was watching for", async () => {
  setFidelityMode("cloud");
  eff = 74.2;
  const watched = watchFleet(startSim(st, canvas, 42, "cloud"), st, canvas);

  await watched;

  expect(st.simData!.results.execution_efficiency).toBe(74.2);
  expect(st.simData!.results.total).toBe(9000);
  expect(st.playing).toBe(true);
  expect(st.owner).toBe("local");
});

// The other end of ownership: what the watch does to a screen that already holds another run.
it("takes the screen from whatever run was on it", () => {
  setFidelityMode("cloud");
  st.simData = answer(93.4);
  st.layout = { pos: new Map(), benches: [] } as never;
  st.simTime = 1778;

  watchFleet(new Promise<string | null>(() => {}), st, canvas);

  expect(st.owner).toBe("cloud");
  expect(st.simData).toBeNull();
  expect(st.layout).toBeNull();
  // The replay clock stops: it animates a recording, and the last run's is not this run's.
  expect(st.simTime).toBe(0);
  expect(st.playing).toBe(false);
});

// `poll` used to ask "is the canvas empty" instead of "has THIS watch adopted", and any earlier
// run answers that — so the first cloud run in a tab adopted and no later one asked for a graph
// again, leaving run 1's facility and metrics under run 2's live counts for the whole run.
it("adopts the fleet's facility again on a second cloud run in one tab", async () => {
  setFidelityMode("cloud");
  let close: (v: string | null) => void = () => {};
  const first = new Promise<string | null>((res) => { close = res; });
  const watched = watchFleet(first, st, canvas);
  await vi.advanceTimersByTimeAsync(2000);
  expect(polls).toEqual(["/api/progress?graph=true", "/api/progress?graph=false"]);
  close(null);
  await watched;

  polls = [];
  watchFleet(new Promise<string | null>(() => {}), st, canvas);
  await vi.advanceTimersByTimeAsync(1000);

  expect(polls).toEqual(["/api/progress?graph=true"]);
  expect(st.simData!.graph.nodes).toHaveLength(4);
});
