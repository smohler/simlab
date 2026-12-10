// S-164: the 2D lab must move DURING a cloud run, and only from what the fleet reported.
// These pin the two halves separately — the poll that adopts the facility, and the ring that
// marks an instrument a container has an operation open on — plus the two ways a live view
// lies if it is careless: drawing after the run is over, and drawing when nothing has run.
import { describe, it, expect, beforeEach, afterEach, vi } from "vitest";
import { resetFidelityMode, setFidelityMode } from "../../lib/fidelitymode.js";
import type { Graph } from "../../lib/types.js";
import type { RenderState } from "../../apps/render/state.js";
import { drawFleet, fleet, fleetCells, watchFleet, watching } from "../../apps/render/live/index.js";
import { metricRows } from "../../apps/render/metrics.js";

function graph(): Graph {
  const traits = { capacity: "singlesample", duration: "shortduration" } as never;
  return {
    nodes: [0, 1, 2, 3].map((id) => ({ id, bench: id < 2 ? 0 : 1, traits })),
    edges: [],
  };
}

function snapshot(over: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    phase: "running", elapsed_secs: 12.5,
    submitted: 4, completed: 2, refused: 1,
    active: [{ node: 1, experiment: 0 }],
    // A retrieval: `from === node`, so it moved nothing and draws no leg (S-165).
    done: [{ node: 0, from: 0, experiment: 0, arrival: 3, departure: 33, idle: 0 }],
    ...over,
  };
}

function state(): RenderState {
  return {
    simData: null, layout: null, simTime: 0, speed: 10, playing: true,
    lastFrame: 0, viewMode: "2d", nodeR: 7, dotR: 4, owner: "local",
  };
}

let answers: (Record<string, unknown> | null)[];
let urls: string[];
let open: (v: string | null) => void;
let run: Promise<string | null>;
let st: RenderState;
let canvas: HTMLCanvasElement;

beforeEach(() => {
  vi.useFakeTimers();
  answers = [snapshot({ graph: graph() }), snapshot()];
  urls = [];
  globalThis.fetch = vi.fn(async (url: string) => {
    urls.push(String(url));
    const body = answers.length > 1 ? answers.shift() : answers[0];
    if (body === undefined) throw new Error("connection reset");
    return { json: async () => body } as Response;
  }) as never;
  run = new Promise<string | null>((res) => { open = res; });
  st = state();
  canvas = document.createElement("canvas");
});

afterEach(async () => {
  open(null);
  await run.catch(() => {});
  await vi.runOnlyPendingTimersAsync();
  vi.useRealTimers();
  resetFidelityMode();
});

it("a local run is never polled, because there is nothing to watch", async () => {
  const watched = watchFleet(run, st, canvas);
  await vi.advanceTimersByTimeAsync(3000);
  expect(watched).toBe(run);
  expect(watching()).toBe(false);
  expect(fetch).not.toHaveBeenCalled();
});

// S-168's two ownership tests live in `deploy/ownership.test.ts`, beside the `applySimData` half
// of the same rule: they call `watchFleet` on an already-populated screen, which this file's
// harness starts a watch too early for.

describe("while a cloud run's request is open", () => {
  beforeEach(() => {
    setFidelityMode("cloud");
    watchFleet(run, st, canvas);
  });

  // The literal matters, not just the intent: Rocket's bool rejects `1` and the route's
  // `Option<bool>` turns a rejected value into an absent one, so `graph=1` asks for nothing and
  // says nothing. Measured against a live fleet — 51 polls, no facility, blank canvas.
  it("asks for the graph once, spelled the way the route parses it", async () => {
    await vi.advanceTimersByTimeAsync(2000);
    expect(urls).toEqual(["/api/progress?graph=true", "/api/progress?graph=false"]);
  });

  // "I just see dots getting highlighted but no paths connecting them" — the trail is the answer,
  // and since S-165 each leg is one operation's own reported hop, drawn from its origin to the
  // instrument it ran on. The direction is still the fleet's: 0 -> 2, never 2 -> 0.
  it("draws each finished leg from the origin the operation reported", async () => {
    answers = [snapshot({
      graph: graph(),
      done: [
        { node: 2, from: 0, experiment: 0, arrival: 40, departure: 70, idle: 0 },
        { node: 0, from: 0, experiment: 0, arrival: 3, departure: 33, idle: 0 },
        { node: 3, from: 3, experiment: 1, arrival: 5, departure: 35, idle: 0 },
      ],
    })];
    await vi.advanceTimersByTimeAsync(1000);
    const ctx = canvas.getContext("2d")!;
    drawFleet(ctx, st.layout!.pos, st.nodeR);
    const p = (n: number) => st.layout!.pos.get(n)!;
    // The one operation that moved anything. The other two are `from === node`.
    expect(ctx.moveTo).toHaveBeenCalledExactlyOnceWith(p(0).x, p(0).y);
    expect(ctx.lineTo).toHaveBeenCalledExactlyOnceWith(p(2).x, p(2).y);
    // Solid now: the leg is an edge the facility charged for, not an ordering guessed across
    // operations, and dashes were how that guess said so.
    expect(ctx.setLineDash).not.toHaveBeenCalled();
  });

  // The case S-165 exists for. A converge serves a whole group at one instrument and its dots
  // are already there — `compute_sync_time` charged each its own way — so it moved nothing. The
  // old trail joined visits in stamped order and drew a hop between the group's members instead.
  it("draws nothing for an operation whose dots were already at the instrument", async () => {
    answers = [snapshot({
      graph: graph(),
      done: [
        { node: 1, from: 1, experiment: 0, arrival: 40, departure: 70, idle: 0 },
        { node: 3, from: 3, experiment: 0, arrival: 80, departure: 90, idle: 0 },
      ],
    })];
    await vi.advanceTimersByTimeAsync(1000);
    const ctx = canvas.getContext("2d")!;
    drawFleet(ctx, st.layout!.pos, st.nodeR);
    expect(ctx.moveTo).not.toHaveBeenCalled();
    expect(ctx.lineTo).not.toHaveBeenCalled();
  });

  // A diverge submits one operation per dot over the same hop, so four identical legs arrive.
  // Stacked on one line they ARE one line, and a fleet's own repeats must not thicken it.
  it("draws one leg per edge however many operations travelled it", async () => {
    const leg = { from: 0, node: 2, experiment: 0, arrival: 40, departure: 70, idle: 0 };
    answers = [snapshot({ graph: graph(), done: [leg, leg, leg, { ...leg, experiment: 1 }] })];
    await vi.advanceTimersByTimeAsync(1000);
    const ctx = canvas.getContext("2d")!;
    drawFleet(ctx, st.layout!.pos, st.nodeR);
    expect(ctx.moveTo).toHaveBeenCalledOnce();
    expect(ctx.lineTo).toHaveBeenCalledOnce();
  });

  // "cells are either the cloud run's or blank" (S-168). The three headline metrics are NaN in
  // the provisional record, which `metricRows` already renders as `—`. As 0 they read `0.0%`,
  // which is a measurement and a wrong one — and the bug this replaces put ANOTHER run's 82.1%
  // in these same three cells, so a plausible number here is exactly what must not appear.
  it("leaves the headline metrics blank until the run answers", async () => {
    await vi.advanceTimersByTimeAsync(1000);
    const rows = metricRows(st.simData!.results);
    expect(rows.map((r) => r.label)).toEqual(["exec efficiency", "facility util", "complexity"]);
    expect(rows.map((r) => r.value)).toEqual(["—", "—", "—"]);
    // The counts beside them stay 0, which is not a guess: nothing has been recorded locally.
    expect(st.simData!.results.total).toBe(0);
  });

  // A poll that fails says nothing about the run, which is still going. Giving up on the
  // watch here would blank the canvas for the remaining hours over one dropped request.
  it("keeps watching after a failed poll", async () => {
    answers = [undefined as never, snapshot({ submitted: 9, completed: 7 })];
    await vi.advanceTimersByTimeAsync(2000);
    expect(watching()).toBe(true);
    expect(fleet()?.completed).toBe(7);
  });

  it("stops claiming anything once the run answers", async () => {
    await vi.advanceTimersByTimeAsync(1000);
    open("done");
    await vi.advanceTimersByTimeAsync(0);
    expect(watching()).toBe(false);
    expect(fleetCells()).toEqual([]);
    const ctx = canvas.getContext("2d")!;
    drawFleet(ctx, st.layout!.pos, st.nodeR);
    expect(ctx.stroke).not.toHaveBeenCalled();
  });
});
