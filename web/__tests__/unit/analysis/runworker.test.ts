// #81: a single run is computed in a worker, never on the page's thread. On the page an 8 000
// experiment week froze the tab for seconds and a panic left it stuck; in the worker a newer run
// stops the older one where it stands, and a panic loses that one run and its worker, no more.
import { it, expect, beforeEach, afterEach } from "vitest";
import { simulate } from "../../../pkg/simlab_wasm.js";
import { startSim, type RenderState } from "../../../apps/render/state.js";
import { stopRun, useRunWorkerFactory } from "../../../apps/analysis/runworker.js";
import type { RunReply, RunRequest } from "../../../lib/analysis/protocol.js";
import type { Graph, SimOutput } from "../../../lib/types.js";
import { idleState, stubPanel } from "../deploy/harness.js";
import { resetStore, setValue } from "../../../lib/settings/store.js";

// A stand-in worker that answers only when the test says so, and, like a real one, says
// nothing more once terminated.
class FakeRunWorker {
  onmessage: ((e: MessageEvent<RunReply>) => void) | null = null;
  onerror: ((e: ErrorEvent) => void) | null = null;
  seen = { posted: [] as RunRequest[], terminated: false };
  get posted(): RunRequest[] {
    return this.seen.posted;
  }
  get terminated(): boolean {
    return this.seen.terminated;
  }
  postMessage(m: RunRequest): void {
    this.seen.posted.push(m);
  }
  terminate(): void {
    this.seen.terminated = true;
  }
  reply(r: RunReply): void {
    if (!this.seen.terminated) this.onmessage?.({ data: r } as MessageEvent<RunReply>);
  }
}

function graph(): Graph {
  const traits = { capacity: "singlesample", duration: "shortduration" } as never;
  return { nodes: [0, 1].map((id) => ({ id, bench: 0, traits })), edges: [] };
}

function answer(eff: number): string {
  const results = {
    total: 3, completed: 3, rerouted: 0, avg_time: 41, sim_span: 10080,
    execution_efficiency: eff, facility_utilization: 55, avg_complexity: 4,
    experiments: [], failures: [], timeline: [],
  };
  return JSON.stringify({ graph: graph(), results } as unknown as SimOutput);
}

let workers: FakeRunWorker[];
let st: RenderState;
let canvas: HTMLCanvasElement;
const last = () => workers[workers.length - 1];

beforeEach(() => {
  document.body.replaceChildren();
  stubPanel();
  workers = [];
  useRunWorkerFactory(() => {
    workers.push(new FakeRunWorker());
    return last() as unknown as Worker;
  });
  st = idleState();
  canvas = document.createElement("canvas");
});

afterEach(() => (stopRun(), resetStore()));

it("computes the week in the worker and shows what it answers", async () => {
  const run = startSim(st, canvas, 42);

  expect(simulate).not.toHaveBeenCalled();
  expect(workers).toHaveLength(1);
  const sent = last().posted[0];
  expect(sent.run.seed).toBe(42);
  expect(sent.run.params.total_experiments).toBe(3);
  expect(sent.run.lab).toBeNull();
  expect(sent.run.experiments).toBeNull();
  // Nothing has landed until the worker answers: the page went on meanwhile.
  expect(st.simData).toBeNull();

  last().reply({ id: sent.id, json: answer(71.5) });
  expect(await run).toBeNull();
  expect(st.simData!.results.execution_efficiency).toBe(71.5);
  expect(st.playing).toBe(true);
});

it("stops a run still computing when a newer one starts, and never shows it", async () => {
  const older = startSim(st, canvas, 1);
  const first = last();
  const newer = startSim(st, canvas, 2);

  expect(first.terminated).toBe(true);
  expect(await older).toBe("a newer run took its place");
  // Even an answer that was already on its way is not heard.
  first.reply({ id: first.posted[0].id, json: answer(10) });
  expect(st.simData).toBeNull();

  last().reply({ id: last().posted[0].id, json: answer(64) });
  expect(await newer).toBeNull();
  expect(st.simData!.results.execution_efficiency).toBe(64);
});

it("says an engine refusal as the reason, and keeps the worker", async () => {
  const run = startSim(st, canvas, 3);
  last().reply({ id: last().posted[0].id, json: JSON.stringify({ error: "no trash instrument" }) });

  expect(await run).toBe("no trash instrument");
  expect(st.runError).toBe("no trash instrument");
  expect(last().terminated).toBe(false);
});

it("loses only the run a panic stopped, and starts the next on a fresh worker", async () => {
  const run = startSim(st, canvas, 4);
  const panicked = last();
  panicked.reply({ id: panicked.posted[0].id, error: "RuntimeError: unreachable" });

  expect(await run).toBe("the run was lost: RuntimeError: unreachable");
  expect(st.runError).toContain("RuntimeError");
  expect(panicked.terminated).toBe(true);

  const next = startSim(st, canvas, 5);
  expect(workers).toHaveLength(2);
  last().reply({ id: last().posted[0].id, json: answer(50) });
  expect(await next).toBeNull();
  expect(st.simData!.results.execution_efficiency).toBe(50);
});

it("stops a run still computing when the next one does not run in the worker", async () => {
  const older = startSim(st, canvas, 6);
  const first = last();
  // Past what the viewer draws: the next run is refused before any worker is asked.
  setValue("total_experiments", 1_000_000);
  expect(await startSim(st, canvas, 7)).toBe("run too large to view");

  expect(first.terminated).toBe(true);
  expect(await older).toBe("a newer run took its place");
  // The older week, had it been heard, would have cleared the limit and gone on screen.
  first.reply({ id: first.posted[0].id, json: answer(10) });
  expect(st.simData).toBeNull();
  expect(workers).toHaveLength(1);
});
