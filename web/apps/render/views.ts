// View mode rendering (2D facility, Gantt charts)
import type { Ctx, Layout, SimOutput } from "../../lib/types.js";
import { drawGanttChart, type GanttViewMode } from "../../lib/gantt.js";
import { clear, drawBench, drawBenchLabel, drawNames, drawNode } from "./drawing.js";
import { drawPaths, drawPlates, liveStats, downNodes } from "./simulation.js";
import { drawTransit } from "./stage/transit.js";
import { movesOf } from "../../lib/transit.js";
import { drawHourChart } from "./stage/hourchart.js";
import { instrumentNames } from "../../lib/labsheet/classes.js";
import type { Live } from "./readout.js";

const MARGIN = 48;
// The hourly chart's band along the canvas bottom (hourchart.ts).
const SERIES_H = 96;
// Leave room below the last row so it is not clipped at the canvas bottom edge.
const SERIES_PAD = 14;

export function renderGanttView(
  ctx: Ctx,
  simData: SimOutput,
  w: number,
  simTime: number,
  viewMode: "gantt-jobs" | "gantt-resources",
): void {
  const ganttViewMode: GanttViewMode = viewMode === "gantt-jobs" ? "jobs" : "resources";
  drawGanttChart(ctx, simData, 0, w, simTime, "Simulation", ganttViewMode);
}

export function renderFacilityView(
  ctx: Ctx,
  simData: SimOutput,
  layout: Layout,
  w: number,
  h: number,
  simTime: number,
  speed: number,
  nodeR: number,
  dotR: number,
): Live {
  clear(ctx, w, h);
  // The overview's benches are DOM tiles over the canvas (shell/benchgrid.ts); the canvas keeps
  // only the hourly chart under them.
  if (layout.benches.length > 0) drawFacility(ctx, simData, layout, simTime, speed, nodeR, dotR);
  drawHourChart(ctx, simData.results, { x: MARGIN, y: h - SERIES_H - SERIES_PAD, w: w - 2 * MARGIN, h: SERIES_H }, simTime);
  return liveReadout(simData, simTime, speed);
}

// Every bench in the layout in detail: instruments, the paths plates took, the plates. On a
// drill-in the layout holds one bench, and only that bench's instruments have positions.
function drawFacility(ctx: Ctx, simData: SimOutput, layout: Layout, simTime: number, speed: number, nodeR: number, dotR: number): void {
  const { benches, pos } = layout;
  benches.forEach((rect) => drawBench(ctx, rect));
  drawPaths(ctx, simData.results.experiments, pos, simTime);
  const down = downNodes(simData.results.failures, simTime);
  for (const node of simData.graph.nodes) {
    const at = pos.get(node.id);
    if (at) drawNode(ctx, at, node.traits, down.has(node.id), nodeR);
  }
  drawTransit(ctx, simData, layout, simTime, speed, dotR, (b) => benchName(simData, b));
  drawPlates(ctx, simData.results.experiments, pos, simTime, nodeR, dotR, movesOf(simData.graph));
  // One bench has the room to say what each instrument is.
  if (layout.benchIds) drawNames(ctx, instrumentNames(simData.graph), pos, nodeR);
  // A declared lab's own bench names; the random layout's are numbered from 1, as the Lab
  // sheet's Exact table and the Start card number them. After the dots, so none covers one.
  benches.forEach((rect, i) => drawBenchLabel(ctx, rect, benchName(simData, layout.benchIds?.[i] ?? i)));
}

/** A bench's name as the Lab view shows it: the declared lab's own, else "Bench N" from 1. */
export function benchName(simData: SimOutput, bench: number): string {
  return simData.graph.lab?.benches[bench] ?? `Bench ${bench + 1}`;
}

// The sidebar readout's per-frame inputs: completed-count stats plus the run
// framing. Formatting/metric rows live in readout.ts.
function liveReadout(simData: SimOutput, simTime: number, speed: number): Live {
  const arrived = simData.results.experiments.filter((o) => o.requested <= simTime).length;
  const [done, rerouted, avg] = liveStats(simData.results.experiments, simTime);
  return { done, rerouted, avg, arrived, total: simData.results.total,
    time: simTime, simSpan: simData.results.sim_span, speed };
}
