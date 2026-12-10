// S-173: the WEB half of S-169. A cold fleet takes minutes to come up — MEASURED 223 s — and for
// all of it the counters are honestly zero, so the canvas drew nothing and the page read as dead:
// *"i see zero activity in the simulation"*. `/api/progress` already answers from the FIRST poll
// of a bring-up and carries both the facility and a `phase`, so the view has something true to
// say the whole time. These pin what it may say, and what it must not: a bring-up performs no
// visits, and inventing one is the failure `transport::progress`'s own doc forbids.
import { it, expect, beforeEach, afterEach, vi } from "vitest";
import { resetFidelityMode, setFidelityMode } from "../../../lib/fidelitymode.js";
import type { Graph } from "../../../lib/types.js";
import type { RenderState } from "../../../apps/render/state.js";
import { drawFleet, fleetCells, watchFleet } from "../../../apps/render/live/index.js";

function graph(): Graph {
  const traits = { capacity: "singlesample", duration: "shortduration" } as never;
  return { nodes: [0, 1, 2, 3].map((id) => ({ id, bench: id < 2 ? 0 : 1, traits })), edges: [] };
}

// A bring-up snapshot: the facility is known, nothing has run on it yet. The counters are all
// zero and they are not wrong — no device has been asked for anything.
function deploying(elapsed: number): Record<string, unknown> {
  return {
    phase: "deploying", elapsed_secs: elapsed, graph: graph(),
    submitted: 0, completed: 0, refused: 0, active: [], done: [],
  };
}

function running(): Record<string, unknown> {
  return {
    phase: "running", elapsed_secs: 231.4,
    submitted: 7, completed: 4, refused: 1,
    active: [{ node: 1, experiment: 0 }],
    done: [{ node: 2, from: 0, experiment: 0, arrival: 3, departure: 33, idle: 0 }],
  };
}

function state(): RenderState {
  return {
    simData: null, layout: null, simTime: 0, speed: 10, playing: false,
    lastFrame: 0, viewMode: "2d", nodeR: 8, dotR: 3, owner: "local",
  };
}

let answers: Record<string, unknown>[];
let open: (v: string | null) => void;
let run: Promise<string | null>;
let st: RenderState;
let canvas: HTMLCanvasElement;

beforeEach(() => {
  vi.useFakeTimers();
  answers = [deploying(0.4)];
  vi.stubGlobal("fetch", vi.fn(async () => {
    const body = answers.length > 1 ? answers.shift() : answers[0];
    return { json: async () => body } as Response;
  }));
  run = new Promise<string | null>((res) => { open = res; });
  st = state();
  canvas = document.createElement("canvas");
  setFidelityMode("cloud");
  watchFleet(run, st, canvas);
});

afterEach(async () => {
  open(null);
  await run.catch(() => {});
  await vi.runOnlyPendingTimersAsync();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  resetFidelityMode();
});

// The clock is the whole point. Zero visits describes a fleet being built AND a fleet that is
// hung, so the counters cannot separate them — this number can, and it is why it is on the wire.
it("shows the elapsed bring-up clock while docker is still building the fleet", async () => {
  answers = [deploying(0.4), deploying(42.7)];
  await vi.advanceTimersByTimeAsync(1000);
  expect(fleetCells()).toEqual([
    ["bringing up", "0 s"],
    ["fleet visits", "waiting for devices"],
  ]);

  await vi.advanceTimersByTimeAsync(1000);

  expect(fleetCells()[0]).toEqual(["bringing up", "43 s"]);
});

// The facility comes on the first poll of a bring-up, which is what makes the minutes watchable:
// the lab it is waiting FOR is a true thing to draw before any device exists to answer.
it("draws the lab the run is waiting for before any device answers", async () => {
  await vi.advanceTimersByTimeAsync(1000);

  expect(st.simData?.graph.nodes).toHaveLength(4);
  expect(st.layout?.pos.size).toBe(4);
  // Still nobody's measurement, and still no recording to replay.
  expect(st.simData?.results.execution_efficiency).toBeNaN();
  expect(st.playing).toBe(false);
});

// The counters stay the ONLY thing that may animate. A bring-up has no visits, so a ring or a
// leg here would be a claim about work no device has been asked to do.
it("animates nothing while the fleet is being built", async () => {
  await vi.advanceTimersByTimeAsync(3000);
  const ctx = canvas.getContext("2d")!;

  drawFleet(ctx, st.layout!.pos, st.nodeR);

  expect(ctx.stroke).not.toHaveBeenCalled();
  expect(ctx.moveTo).not.toHaveBeenCalled();
});

// Read as a NAME, so a phase this build has never heard of degrades to the counters. Blanking the
// strip on an unknown name would make adding a phase to the Rust enum a web outage.
it("falls back to the counters for a phase it has never heard of", async () => {
  answers = [{ ...running(), phase: "quiescing" }];
  await vi.advanceTimersByTimeAsync(1000);

  expect(fleetCells()[0]).toEqual(["fleet visits", "4 of 7 sent"]);
});
