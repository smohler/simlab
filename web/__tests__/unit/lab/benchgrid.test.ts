// The bench overview (user, 2026-11-29: "what about 20 benches huh"): past four benches the Lab
// view is a grid of tiles, one per bench, one mark per instrument coloured by its class and
// shaped by its state now; clicking a tile drills into that bench's detailed view, and the back
// control or Escape returns.
import { describe, it, expect, beforeAll, beforeEach } from "vitest";
import type { Graph, NodeTraits, Outcome, Results, SimOutput } from "../../../lib/types.js";
import { nodeStates } from "../../../lib/benchstate.js";
import { ICONS } from "../../../lib/icons.js";
import { mountBenchGrid, paintBenches } from "../../../apps/render/shell/benchgrid.js";
import type { RenderState } from "../../../apps/render/state.js";

const SS = { capacity: "singlesample", duration: "shortduration" } as NodeTraits;
const MS = { capacity: "multisample", duration: "shortduration" } as NodeTraits;
const SL = { capacity: "singlesample", duration: "longduration" } as NodeTraits;

/** `benches` benches of three instruments each (SS, MS, SL), ids bench-major. */
function lab(benches: number): Graph {
  const traits = [SS, MS, SL];
  return { nodes: [...Array(benches * 3).keys()].map((id) => ({ id, bench: Math.floor(id / 3), traits: traits[id % 3] })), edges: [] };
}

/** One plate: waits at node 0 over [10, 15), is worked on there over [15, 30), then at node 4 over [40, 60). */
function plate(): Outcome {
  const dot = { dot_id: 0, steps: [0, 4], arrivals: [10, 40], departures: [30, 60], idles: [5, 0], measured: true, trashed: false };
  return {
    path: { experiment_id: 0, dots: [dot], total_time: 50, total_idle_time: 5, overhead_pct: 0, rerouted: false, samples: 1, steps: 1, failures: [] },
    requested: 10, arrival: 10, finish: 60, backlog_time: 0, priority: null,
  };
}

function results(): Results {
  return {
    total: 1, completed: 1, rerouted: 0, avg_time: 50, avg_idle_time: 5, avg_backlog_time: 0, sim_span: 100,
    execution_efficiency: 90, facility_utilization: 10, avg_complexity: 2,
    experiments: [plate()], failures: [{ node: 7, time: 0, end: 100 }], timeline: [],
  };
}

describe("instrument state at a minute", () => {
  it("reads idle, waiting, busy and down off the visit stamps and failures", () => {
    const r = results();
    expect(nodeStates(9, r.experiments, r.failures, 12).slice(0, 8)).toEqual(["queued", "idle", "idle", "idle", "idle", "idle", "idle", "down"]);
    expect(nodeStates(9, r.experiments, r.failures, 20)[0]).toBe("busy");
    expect(nodeStates(9, r.experiments, r.failures, 30)[0]).toBe("idle");
    expect(nodeStates(9, r.experiments, r.failures, 45)[4]).toBe("busy");
  });

  it("lets a failure outrank work, and a cloud device's open operation count as busy", () => {
    const r = results();
    expect(nodeStates(9, r.experiments, [{ node: 0, time: 0, end: 50 }], 12)[0]).toBe("down");
    expect(nodeStates(9, [], [], 12, [3])[3]).toBe("busy");
  });

  it("tells a queue at a working instrument from one at an idle one", () => {
    const waits = plate();
    const works = plate();
    works.path.dots[0].idles = [0, 0];
    expect(nodeStates(9, [waits], [], 12)[0]).toBe("queued");
    expect(nodeStates(9, [waits, works], [], 12)[0]).toBe("waiting");
    expect(nodeStates(9, [works, waits], [], 12)[0]).toBe("waiting");
  });

  it("treats a visit without per-visit waits as worked on throughout", () => {
    const o = plate();
    delete o.path.dots[0].idles;
    expect(nodeStates(9, [o], [], 12)[0]).toBe("busy");
  });
});

const state: RenderState = {
  simData: null, layout: null, simTime: 0, speed: 10, playing: false, lastFrame: 0, viewMode: "2d", nodeR: 7, dotR: 4, owner: "local",
};

function page(): void {
  document.body.innerHTML = `
    <div id="bench-crumb" hidden><button id="bench-back" type="button">All benches</button><span id="bench-name"></span><span id="bench-cell" hidden></span></div>
    <div id="stage"><div id="bench-grid" hidden></div></div>
    <span id="stage-key" hidden></span><span id="stage-hint"></span>`;
  document.body.dataset.view = "lab";
}

const grid = () => document.getElementById("bench-grid")!;
const tiles = () => [...grid().querySelectorAll<HTMLButtonElement>("button.bench-tile")];
const show = (benches: number): void => {
  state.simData = { graph: lab(benches), results: results() } as SimOutput;
  paintBenches(state);
};
const esc = () => document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));

describe("the overview", () => {
  beforeAll(() => {
    page();
    mountBenchGrid(state, (bench) => {
      state.focus = bench;
      paintBenches(state);
    });
  });

  beforeEach(() => {
    state.focus = null;
    state.viewMode = "2d";
    state.simTime = 12;
  });

  it("draws one tile per bench at the largest size that fits the stage, the smallest when none does", () => {
    // jsdom lays nothing out, so stand in for it: a 400px grid, and tiles whose total height
    // shrinks with each size step (grid-size-0 the largest).
    const perTile = [40, 30, 20, 12, 8];
    const size = (): number => Number(/grid-size-(\d)/.exec(grid().className)?.[1] ?? 0);
    Object.defineProperty(grid(), "clientHeight", { configurable: true, get: () => 400 });
    Object.defineProperty(grid(), "scrollHeight", { configurable: true, get: () => tiles().length * perTile[size()] });
    for (const [n, fits] of [[5, "grid-size-0"], [20, "grid-size-2"], [50, "grid-size-4"], [80, "grid-size-4"]] as const) {
      show(n);
      expect(grid().hidden).toBe(false);
      expect(tiles()).toHaveLength(n);
      expect(grid().className).toBe(`bench-grid ${fits}`);
    }
    expect(tiles()[49].querySelector(".tile-name")!.textContent).toBe("Bench 50");
    delete (grid() as Partial<HTMLElement>).clientHeight;
    delete (grid() as Partial<HTMLElement>).scrollHeight;
  });

  it("puts one mark per instrument in its bench's tile, icon by class and form by state", () => {
    show(5);
    const marks = (b: number) => [...tiles()[b].querySelectorAll<HTMLElement>(".mark")];
    expect(tiles().map((t) => t.querySelectorAll(".mark").length)).toEqual([3, 3, 3, 3, 3]);
    // Storage, then the multi-sample instrument, then the measurement, whatever the id order.
    expect(marks(0).map((m) => m.className)).toEqual(["mark icon-ss mark-queued", "mark icon-ms mark-idle", "mark icon-sl mark-idle"]);
    const drawn = (m: HTMLElement) => m.querySelector(".icon-body")!.getAttribute("d") + m.querySelector(".icon-glyph")!.getAttribute("d");
    expect(marks(0).map(drawn)).toEqual([ICONS.ss, ICONS.ms, ICONS.sl].map((i) => i.body + i.glyph));
    expect(marks(2).map((m) => m.dataset.node)).toEqual(["6", "7", "8"]);
    expect(marks(2)[1].classList.contains("mark-down")).toBe(true);
    expect(tiles()[0].getAttribute("aria-label")).toBe("Bench 1: 0 busy, 1 queueing, 2 idle. Open this bench.");
    state.simTime = 20;
    paintBenches(state);
    expect(marks(0)[0].className).toBe("mark icon-ss mark-busy");
  });

  it("drills into a bench on click, and back with the back control", () => {
    show(20);
    tiles()[6].click();
    expect(state.focus).toBe(6);
    expect(grid().hidden).toBe(true);
    expect(document.getElementById("bench-crumb")!.hidden).toBe(false);
    expect(document.getElementById("bench-name")!.textContent).toBe("Bench 7");
    document.getElementById("bench-back")!.click();
    expect(state.focus).toBeNull();
    paintBenches(state);
    expect(grid().hidden).toBe(false);
    expect(document.getElementById("bench-crumb")!.hidden).toBe(true);
  });

  it("goes back on Escape and returns focus to the tile that was opened", () => {
    show(20);
    tiles()[3].click();
    expect(state.focus).toBe(3);
    esc();
    expect(state.focus).toBeNull();
    expect(document.activeElement).toBe(tiles()[3]);
  });

  it("leaves an Escape that something else handled, or one typed in a field, alone", () => {
    show(20);
    tiles()[2].click();
    const handled = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    handled.preventDefault();
    document.body.dispatchEvent(handled);
    expect(state.focus).toBe(2);
    const field = document.body.appendChild(document.createElement("input"));
    field.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
    expect(state.focus).toBe(2);
    field.remove();
  });

  // A two-bench workcell built 12 times: A 1..A 12 are built benches 0-11, B 1..B 12 are 12-23
  // (graph/copies.rs). Each copy is one group, its two benches together, named by its copy.
  it("groups a zone's copies, each labelled, and says the copy drilled into", () => {
    const graph = lab(24);
    for (const n of graph.nodes) n.ops = { zone: "cell", copy: (n.bench % 12) + 1 };
    graph.lab = { benches: [...Array(24).keys()].map((b) => `${b < 12 ? "A" : "B"} ${(b % 12) + 1}`), defaulted: [], zones: [{ name: "cell", copies: 12 }] };
    const r = results();
    r.experiments = [{ ...plate(), copy: 1 }];
    state.simData = { graph, results: r } as SimOutput;
    paintBenches(state);
    const groups = [...grid().querySelectorAll<HTMLElement>(".cell-copy")];
    expect(groups).toHaveLength(12);
    expect(groups[0].querySelector(".copy-label")!.textContent).toBe("cell 1 of 12");
    expect([...groups[0].querySelectorAll<HTMLElement>(".bench-tile")].map((t) => t.dataset.bench)).toEqual(["0", "12"]);
    expect([...groups[11].querySelectorAll<HTMLElement>(".bench-tile")].map((t) => t.dataset.bench)).toEqual(["11", "23"]);
    groups[0].querySelectorAll<HTMLButtonElement>(".bench-tile")[1].click();
    expect(state.focus).toBe(12);
    expect(document.getElementById("bench-cell")!.hidden).toBe(false);
    expect(document.getElementById("bench-cell")!.textContent).toBe("cell 1 of 12 · 1 experiment");
    document.getElementById("bench-back")!.click();
    paintBenches(state);
    expect(document.getElementById("bench-cell")!.hidden).toBe(true);
  });

  it("shows no overview for a small lab, which the canvas draws in full, nor on a Gantt view", () => {
    show(4);
    expect(grid().hidden).toBe(true);
    expect(document.getElementById("bench-crumb")!.hidden).toBe(true);
    show(5);
    state.viewMode = "gantt-jobs";
    paintBenches(state);
    expect(grid().hidden).toBe(true);
  });
});
