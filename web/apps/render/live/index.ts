// What the fleet is doing WHILE a cloud run runs (S-164, behavior 15).
//
// A cloud run is ONE `POST /api/simulate` that answers when the whole run is over — 37 measured
// seconds for 8 experiments, an estimated 22 hours for the page's 900 default. `applySimData` is
// the only writer of `state.simData`, so until that call the canvas had nothing at all and every
// dot moved afterwards, from stamps: "I see zero activity in the simulation but I do see some
// logs" (user, 2026-09-06).
//
// So while the run's request is open, this polls `GET /api/progress` and draws what came back.
// Two halves, because they arrive on different schedules: the GRAPH comes once and lets the
// facility be drawn at all, and the fleet's in-flight set comes every poll and is the movement.
//
// Nothing here is computed. A marker is drawn because a device has an operation open, and it
// disappears because that device answered — never from a predicted schedule, which on patience
// expiry is most of a run and would animate smoothly while every device was 500ing.
import type { Ctx, Graph, Pt, SimOutput } from "../../../lib/types.js";
import { DESIGN } from "../../../lib/design-tokens.js";
import { iconRing } from "../../../utils/canvas.js";
import { fidelityMode } from "../../../lib/fidelitymode.js";
import type { RenderState } from "../state.js";
import { relayout, sizeCanvas } from "../canvas.js";

/** Real milliseconds between polls. The route reads numbers already in the server's memory —
 * no container, no Postgres — so this is cheap enough to hold for hours. */
const EVERY_MS = 1000;

interface Fleet {
  graph?: Graph;
  /** The run's own phase, by NAME (S-173): `"deploying"` while docker is bringing the fleet up,
   * `"running"` once devices are answering. A name because that is how it is serialized on
   * purpose, so this cannot depend on the declaration order of a Rust enum. */
  phase: string;
  /** Real seconds since the run started. The only thing that separates a fleet being built from
   * one that is hung — the counters below are honestly zero for both. */
  elapsed_secs: number;
  submitted: number;
  completed: number;
  refused: number;
  active: { node: number; experiment: number }[];
  done: {
    node: number;
    /** Where the operation's dots came from (S-165). Equal to `node` when it moved nothing. */
    from: number;
    experiment: number;
    arrival: number;
    departure: number;
    idle: number;
  }[];
}

let timer: ReturnType<typeof setInterval> | null = null;
let latest: Fleet | null = null;
/** Has THIS watch taken the facility yet (S-168)? Per watch, not per page. `poll` used to ask
 * "is the canvas empty" instead, which a boot run or a previous cloud run answers — so the
 * first cloud run in a tab adopted and no later one ever asked for a graph again. */
let adopted = false;

/** Is a cloud run being watched right now? The renderer asks before drawing anything of the
 * fleet's, so a finished run's last snapshot cannot outlive the run it describes. */
export function watching(): boolean {
  return timer !== null;
}

export function fleet(): Fleet | null {
  return latest;
}

/** Poll for as long as `run` is open, and only in Cloud: a local run finishes in ~0.05 s, so
 * there is nothing to watch and its progress record would be a previous cloud run's. */
export function watchFleet(
  run: Promise<string | null>,
  state: RenderState,
  canvas: HTMLCanvasElement,
): Promise<string | null> {
  if (fidelityMode() !== "cloud") return run;
  latest = null;
  adopted = false;
  take(state);
  timer = setInterval(() => void poll(state, canvas), EVERY_MS);
  return run.finally(() => stop(state));
}

/** The cloud run takes the screen. Whatever is on it belongs to another run — the boot sim, a
 * previous cloud run — and leaving it there is what MEASURED three of another run's metrics
 * beside this fleet's true counts, with the replay clock animating that run's dots (S-168).
 * `playing` false because there is no recording to play: the poll advances this view. */
function take(state: RenderState): void {
  state.owner = "cloud";
  state.simData = null;
  state.layout = null;
  state.simTime = 0;
  state.playing = false;
}

/** Ownership goes back to local AFTER the run's own result has applied — `startSim` resolves
 * through its `then` before this `finally`, so the cloud run still writes its own metrics. */
function stop(state: RenderState): void {
  if (timer !== null) clearInterval(timer);
  timer = null;
  latest = null;
  adopted = false;
  state.owner = "local";
}

// A failed poll is deliberately silent and does not stop the watch: the run is the thing that
// matters and it is still going. Its own failure arrives through the run promise.
//
// `graph=true`, spelled out, NOT `graph=1`. Rocket's bool does not accept `1`, and the route takes
// an `Option<bool>`, so an unparseable value arrives as absent rather than as an error: MEASURED
// 2026-09-06, `graph=1` polled 51 times across a run and never once carried the facility, so the
// canvas stayed blank for the whole thing and looked exactly like the bug this ticket is about.
async function poll(state: RenderState, canvas: HTMLCanvasElement): Promise<void> {
  try {
    const res = await fetch(`/api/progress?graph=${adopted ? "false" : "true"}`);
    const seen = (await res.json()) as Fleet | null;
    if (!seen) return;
    latest = seen;
    if (seen.graph) adopt(state, canvas, seen.graph);
  } catch {
    /* still running; the next poll asks again */
  }
}

// The facility, drawn from the graph the run is using, with a results block that claims nothing:
// no experiments, no failures, no timeline. Every metric cell therefore reads 0 until the run
// answers with real ones, which is honest — the host has not measured them yet either.
//
// `playing` stays FALSE. The replay clock animates recorded stamps, and there is no recording to
// play; the poll is what advances this view.
function adopt(state: RenderState, canvas: HTMLCanvasElement, graph: Graph): void {
  adopted = true;
  state.simData = provisional(graph);
  sizeCanvas(canvas);
  relayout(state);
  state.simTime = 0;
  state.playing = false;
}

// The three headline metrics are NaN, not 0 (S-168). `metricRows` already renders a non-finite
// metric as `—`, and that is the true answer: nobody has measured this run's efficiency yet. As
// 0 they read `0.0%` and `0.0 visits/exp`, which is a measurement, and a wrong one — the bug this
// replaces put another run's 82.1% in the same three cells, so a plausible number there is
// exactly what must not appear. Counts stay 0 because 0 visits recorded locally is a fact.
function provisional(graph: Graph): SimOutput {
  return {
    graph,
    results: {
      total: 0, completed: 0, rerouted: 0, avg_time: 0, sim_span: 0, avg_idle_time: NaN, avg_backlog_time: NaN,
      execution_efficiency: NaN, facility_utilization: NaN, avg_complexity: NaN,
      experiments: [], failures: [], timeline: [],
    },
  };
}

/** Trails first, then rings, so a busy instrument's ring sits on top of the line into it. */
export function drawFleet(ctx: Ctx, pos: Map<number, Pt>, nodeR: number): void {
  if (!watching() || !latest) return;
  trail(ctx, legs(latest.done, pos));
  for (const op of latest.active) {
    const at = pos.get(op.node);
    if (at) ring(ctx, at, nodeR);
  }
}

// One leg per finished operation that MOVED something, from the origin it reported to the
// instrument it ran on — an edge the facility charged transit for (S-165). It used to join an
// experiment's visits in stamped order instead, which draws a line no plate travelled: a
// converge serves a whole group at one instrument, so the sequence hops between the group's
// members. Those contribute nothing here, and so do a retrieval and a disposal: `from === node`.
//
// Deduplicated by edge, because a diverge submits one operation per dot over the same hop and
// four segments stacked on one line are one line.
function legs(done: Fleet["done"], pos: Map<number, Pt>): [Pt, Pt][] {
  const seen = new Map<string, [Pt, Pt]>();
  for (const v of done) {
    const [a, b] = [pos.get(v.from), pos.get(v.node)];
    if (v.from !== v.node && a && b) seen.set(`${v.from}>${v.node}`, [a, b]);
  }
  return [...seen.values()];
}

// Solid: each leg is one operation's own hop, not an ordering inferred across operations. Drawn
// as a single path so the whole history is one stroke however long the run gets.
function trail(ctx: Ctx, legs: [Pt, Pt][]): void {
  if (legs.length === 0) return;
  ctx.beginPath();
  for (const [a, b] of legs) {
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
  }
  ctx.strokeStyle = DESIGN.colors.liveTrail;
  ctx.lineWidth = DESIGN.canvas.liveTrailWidth;
  ctx.stroke();
}

function ring(ctx: Ctx, at: Pt, nodeR: number): void {
  ctx.beginPath();
  ctx.arc(at.x, at.y, iconRing(nodeR) + DESIGN.canvas.liveRingGap, 0, Math.PI * 2);
  ctx.strokeStyle = DESIGN.colors.liveRing;
  ctx.lineWidth = DESIGN.canvas.liveRingWidth;
  ctx.stroke();
}

/** The readout's fleet cells while a run is open, `[]` otherwise. Only the literal `"deploying"`
 * takes the bring-up shape; every other phase, INCLUDING one this build has never heard of,
 * degrades to the counters (S-173). An unknown name must never blank the strip. */
export function fleetCells(): string[][] {
  if (!watching() || !latest) return [];
  return latest.phase === "deploying" ? bringingUp(latest) : counts(latest);
}

// A bring-up performs no visits, so every counter is zero for its whole duration — 223 s measured
// on a cold fleet — and a hung deploy shows those same zeros. The elapsed clock is the one cell
// that tells them apart, which is why S-169 put it on the wire. `docker` is what is slow here, so
// the number is real seconds, not simulated minutes.
function bringingUp(f: Fleet): string[][] {
  return [
    ["bringing up", `${f.elapsed_secs.toFixed(0)} s`],
    ["fleet visits", "waiting for devices"],
  ];
}

// The counts are VISITS, not experiments: a device answers one operation at a time and that is
// what it reported.
function counts(f: Fleet): string[][] {
  return [
    ["fleet visits", `${f.completed} of ${f.submitted} sent`],
    ["refused", String(f.refused)],
    ["in flight", String(f.active.length)],
  ];
}
