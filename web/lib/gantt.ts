import { DESIGN } from "./design-tokens";
import { drawResourceLabel } from "./ganttlabel";
import type { Outcome, SimOutput } from "./types";

const ROW_HEIGHT = 8;
const LEFT_MARGIN = 120;
const RIGHT_MARGIN = 20;
const TOP_MARGIN = 60;
const BOTTOM_MARGIN = 30;

export type GanttViewMode = "jobs" | "resources";

const MAX_RESOURCE_ROWS = 50;

// Pixel height the gantt needs to draw every row (jobs = one per experiment,
// resources = capped at 50 nodes). The canvas is sized to this so nothing
// clips below the fold; #main-content scrolls when it exceeds the viewport.
export function ganttContentHeight(
  simData: SimOutput | null,
  viewMode: GanttViewMode,
): number {
  if (!simData) return 0;
  const rows =
    viewMode === "jobs"
      ? simData.results.experiments.length
      : Math.min(MAX_RESOURCE_ROWS, countUsedNodes(simData));
  return TOP_MARGIN + rows * ROW_HEIGHT + BOTTOM_MARGIN;
}

function countUsedNodes(simData: SimOutput): number {
  return collectNodeUsage(simData).size;
}

interface NodeUsageSlot {
  start: number;
  end: number;
  expId: number;
}

function calculateChartStats(experiments: Outcome[]) {
  const avgDuration =
    experiments.reduce((sum, e) => sum + (e.finish - e.arrival), 0) /
    experiments.length;
  const rerouted = experiments.filter((e) => e.path.rerouted).length;
  const maxDuration = Math.max(...experiments.map((e) => e.finish - e.arrival));
  return { avgDuration, maxDuration, rerouted };
}

function drawChartHeader(
  ctx: CanvasRenderingContext2D,
  xStart: number,
  label: string,
  stats: { avgDuration: number; maxDuration: number; rerouted: number },
) {
  ctx.fillStyle = DESIGN.colors.ink;
  ctx.font = DESIGN.canvas.benchLabelFont;
  ctx.textAlign = "left";
  ctx.fillText(label, xStart + 10, 20);

  ctx.fillStyle = DESIGN.colors.muted;
  ctx.font = "11px monospace";
  ctx.fillText(
    `Avg: ${stats.avgDuration.toFixed(1)}m  Max: ${stats.maxDuration.toFixed(0)}m  Rerouted: ${stats.rerouted}`,
    xStart + 10,
    40,
  );
}

function drawTimeAxis(
  ctx: CanvasRenderingContext2D,
  chartLeft: number,
  chartWidth: number,
  timeSpan: number,
  minTime: number,
  timeScale: number,
) {
  ctx.strokeStyle = DESIGN.colors.rule;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(chartLeft, TOP_MARGIN);
  ctx.lineTo(chartLeft + chartWidth, TOP_MARGIN);
  ctx.stroke();

  ctx.fillStyle = DESIGN.colors.muted;
  ctx.font = "10px monospace";
  ctx.textAlign = "center";
  for (let i = 0; i <= 4; i++) {
    const relTime = (timeSpan / 4) * i;
    const x = chartLeft + relTime * timeScale;
    ctx.fillText(`${(minTime + relTime).toFixed(0)}m`, x, TOP_MARGIN - 5);
  }
}

function drawCurrentTimeIndicator(
  ctx: CanvasRenderingContext2D,
  time: number,
  minTime: number,
  maxTime: number,
  chartLeft: number,
  timeScale: number,
  experimentCount: number,
) {
  if (time < minTime || time > maxTime) return;
  const currentX = chartLeft + (time - minTime) * timeScale;
  ctx.strokeStyle = DESIGN.colors.accent;
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(currentX, TOP_MARGIN);
  ctx.lineTo(currentX, TOP_MARGIN + experimentCount * ROW_HEIGHT);
  ctx.stroke();
}

function drawBarWithBorder(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  width: number,
  color: string,
) {
  ctx.fillStyle = color;
  ctx.fillRect(x, y, width, ROW_HEIGHT - 2);
  if (width > 2) {
    ctx.strokeStyle = DESIGN.colors.nodeStroke;
    ctx.lineWidth = 0.5;
    ctx.strokeRect(x, y, width, ROW_HEIGHT - 2);
  }
}

function getJobBarColor(duration: number, rerouted: boolean): string {
  if (rerouted) return DESIGN.colors.accent;
  if (duration > 80) return DESIGN.colors.warning;
  return DESIGN.colors.chartBlue;
}

function drawJobLabel(
  ctx: CanvasRenderingContext2D,
  expId: number,
  chartLeft: number,
  y: number,
) {
  ctx.fillStyle = DESIGN.colors.muted;
  ctx.font = "7px monospace";
  ctx.textAlign = "right";
  ctx.fillText(`${expId}`, chartLeft - 5, y + 5);
}

function drawJobRow(
  ctx: CanvasRenderingContext2D,
  outcome: Outcome,
  idx: number,
  chartLeft: number,
  minTime: number,
  timeScale: number,
  totalExperiments: number,
) {
  const y = TOP_MARGIN + idx * ROW_HEIGHT + 1;
  const duration = outcome.finish - outcome.arrival;
  if (totalExperiments < 30 || idx % 10 === 0) {
    drawJobLabel(ctx, outcome.path.experiment_id, chartLeft, y);
  }
  const startX = chartLeft + (outcome.arrival - minTime) * timeScale;
  const width = duration * timeScale;
  const barColor = getJobBarColor(duration, outcome.path.rerouted);
  drawBarWithBorder(ctx, startX, y, width, barColor);
}

function drawJobsView(
  ctx: CanvasRenderingContext2D,
  simData: SimOutput,
  chartLeft: number,
  timeScale: number,
  minTime: number,
) {
  simData.results.experiments.forEach((outcome, idx) => {
    drawJobRow(
      ctx,
      outcome,
      idx,
      chartLeft,
      minTime,
      timeScale,
      simData.results.experiments.length,
    );
  });
}

function ensureNodeInMap(
  nodeUsage: Map<number, NodeUsageSlot[]>,
  nodeId: number,
) {
  if (!nodeUsage.has(nodeId)) {
    nodeUsage.set(nodeId, []);
  }
}

function addDotToUsage(
  nodeUsage: Map<number, NodeUsageSlot[]>,
  dot: { steps: number[]; arrivals: number[]; departures: number[] },
  expId: number,
) {
  for (let i = 0; i < dot.steps.length; i++) {
    const nodeId = dot.steps[i];
    const arrival = dot.arrivals[i] || 0;
    const departure = dot.departures[i] || arrival;
    ensureNodeInMap(nodeUsage, nodeId);
    nodeUsage.get(nodeId)!.push({
      start: arrival,
      end: departure,
      expId,
    });
  }
}

function collectNodeUsage(simData: SimOutput): Map<number, NodeUsageSlot[]> {
  const nodeUsage = new Map<number, NodeUsageSlot[]>();
  simData.results.experiments.forEach((outcome) => {
    outcome.path.dots.forEach((dot) => {
      addDotToUsage(nodeUsage, dot, outcome.path.experiment_id);
    });
  });
  return nodeUsage;
}

function drawResourcesView(
  ctx: CanvasRenderingContext2D,
  simData: SimOutput,
  chartLeft: number,
  timeScale: number,
  minTime: number,
) {
  const nodeUsage = collectNodeUsage(simData);
  const nodeIds = Array.from(nodeUsage.keys())
    .sort((a, b) => a - b)
    .slice(0, MAX_RESOURCE_ROWS);

  nodeIds.forEach((nodeId, idx) => {
    const y = TOP_MARGIN + idx * ROW_HEIGHT + 1;
    drawResourceLabel(ctx, simData, nodeId, chartLeft, y);

    const usage = nodeUsage.get(nodeId)!;
    usage.forEach((slot) => {
      const startX = chartLeft + (slot.start - minTime) * timeScale;
      const width = (slot.end - slot.start) * timeScale;
      const colorIdx = slot.expId % 6;
      const colors = [
        DESIGN.colors.chartBlue,
        DESIGN.colors.chartGreen,
        DESIGN.colors.chartYellow,
        DESIGN.colors.chartPurple,
        DESIGN.colors.accent,
        DESIGN.colors.warning,
      ];
      drawBarWithBorder(ctx, startX, y, width, colors[colorIdx]);
    });
  });
}

export function drawGanttChart(
  ctx: CanvasRenderingContext2D,
  simData: SimOutput | null,
  xStart: number,
  xEnd: number,
  time: number,
  label: string,
  viewMode: GanttViewMode,
) {
  if (!simData) return;
  const chartWidth = xEnd - xStart - LEFT_MARGIN - RIGHT_MARGIN;
  const chartLeft = xStart + LEFT_MARGIN;
  const minTime = Math.min(
    ...simData.results.experiments.map((e) => e.arrival),
  );
  const maxTime = Math.max(...simData.results.experiments.map((e) => e.finish));
  const timeSpan = maxTime - minTime;
  const stats = calculateChartStats(simData.results.experiments);

  drawChartHeader(ctx, xStart, label, stats);

  const timeScale = chartWidth / timeSpan;
  drawTimeAxis(ctx, chartLeft, chartWidth, timeSpan, minTime, timeScale);
  drawCurrentTimeIndicator(
    ctx,
    time,
    minTime,
    maxTime,
    chartLeft,
    timeScale,
    simData.results.experiments.length,
  );

  if (viewMode === "jobs") {
    drawJobsView(ctx, simData, chartLeft, timeScale, minTime);
  } else {
    drawResourcesView(ctx, simData, chartLeft, timeScale, minTime);
  }
}
