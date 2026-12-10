// The sweep beside the lever table: one of the table's top levers
// stepped across a range around the lab's own value, plotting execution efficiency,
// utilization and balance with "your lab" marked, a legend, and one line read off the points
// (lib/analysis/sweep.ts). Geometry goes in as SVG attributes; colours are classes in
// analysis.css.
import type { Base } from "../../lib/analysis/levers.js";
import { CHART, line, points, sweep, sweepTab, takeaway, ticks, yAt, xAt, youAt, type Point, type Sweep, type SweepLever } from "../../lib/analysis/sweep.js";
import { el } from "../render/editor/dom.js";
import { svgEl } from "../render/work/svg.js";
import { runLatest } from "./client.js";
import { progressLine } from "./progress.js";

// Each series' line and legend classes, spelled out whole so a search for a class finds its use.
const SERIES: ["exec" | "util" | "sys", string, string, string][] = [
  ["exec", "Execution efficiency", "chart-line line-exec", "legend-swatch swatch-exec"],
  ["util", "Utilization", "chart-line line-util", "legend-swatch swatch-util"],
  ["sys", "Balance", "chart-line line-sys", "legend-swatch swatch-sys"],
];

function frame(svg: SVGSVGElement): void {
  for (const y of [20, 80, 140, 200]) svg.append(svgEl("line", { x1: CHART.left, x2: CHART.right, y1: y, y2: y }, "chart-grid"));
  svg.append(svgEl("line", { x1: CHART.left, x2: CHART.right, y1: CHART.bottom, y2: CHART.bottom }, "chart-axis"));
  for (const [v, label] of [[100, "100%"], [50, "50%"], [0, "0%"]] as const) {
    const t = svgEl("text", { x: CHART.left - 8, y: yAt(v) + 4, "text-anchor": "end" }, "chart-label");
    t.textContent = label;
    svg.append(t);
  }
}

function you(svg: SVGSVGElement, pts: readonly Point[], i: number): void {
  if (i < 0) return;
  const x = xAt(i, pts.length);
  svg.append(svgEl("line", { x1: x, x2: x, y1: CHART.top, y2: CHART.bottom }, "chart-you"));
  svg.append(svgEl("circle", { cx: x, cy: yAt(pts[i].sys), r: 5 }, "chart-you-dot"));
  const t = svgEl("text", { x, y: CHART.top - 6, "text-anchor": "middle" }, "chart-you-label");
  t.textContent = "your lab";
  svg.append(t);
}

function chart(s: Sweep, pts: readonly Point[]): SVGSVGElement {
  const aria = `Execution efficiency, utilization and their geometric mean as ${s.axis.toLowerCase()} changes`;
  const svg = svgEl("svg", { viewBox: `0 0 ${CHART.width} ${CHART.height}`, role: "img", "aria-label": aria }, "sweep-chart");
  frame(svg);
  you(svg, pts, youAt(s, pts));
  for (const [key, , cls] of SERIES) svg.append(svgEl("polyline", { points: line(pts, key), fill: "none" }, cls));
  for (const t of ticks(s.lever, pts)) {
    const label = svgEl("text", { x: t.x, y: CHART.labels, "text-anchor": "middle" }, "chart-label");
    label.textContent = t.label;
    svg.append(label);
  }
  return svg;
}

function legend(): HTMLElement {
  const box = el("div", "sweep-legend");
  for (const [, name, , swatch] of SERIES) {
    const item = el("span", "legend-item");
    item.append(el("span", swatch), document.createTextNode(name));
    box.append(item);
  }
  return box;
}

export interface SweepPanel {
  el: HTMLElement;
  /** Offer `levers` (the table's top ones) on `b`; the one being looked at stays if it is among them. */
  offer(b: Base, levers: readonly SweepLever[]): Promise<void>;
}

export function sweepPanel(): SweepPanel {
  const box = el("section", "sweep-panel");
  box.setAttribute("aria-label", "Sweep one lever");
  const segs = el("div", "seg-group");
  segs.setAttribute("role", "group");
  segs.setAttribute("aria-label", "Lever to sweep");
  const progress = progressLine("Running the sweep");
  const plot = el("div", "sweep-plot");
  const say = el("p", "sweep-say");
  box.append(segs, progress.el, plot, legend(), say);
  let lever: SweepLever | null = null;
  let last: Base | null = null;
  const run = async (b: Base, id: SweepLever): Promise<void> => {
    lever = id;
    segs.querySelectorAll<HTMLElement>(".seg").forEach((s) => s.classList.toggle("active", s.dataset.lever === id));
    const s = sweep(id, b);
    if ("unavailable" in s) return progress.hide(), plot.replaceChildren(), void (say.textContent = s.unavailable);
    say.textContent = "";
    const outcomes = await runLatest("sweep", s.jobs, progress.show);
    if (!outcomes || last !== b || s.lever !== lever) return;
    const pts = points(s, outcomes);
    plot.replaceChildren(chart(s, pts), el("span", "sweep-axis", s.axis));
    say.textContent = takeaway(s.lever, pts);
  };
  const tab = (id: SweepLever): HTMLButtonElement => {
    const b = el("button", "seg", sweepTab(id));
    b.type = "button";
    b.dataset.lever = id;
    b.addEventListener("click", () => last && void run(last, id));
    return b;
  };
  return {
    el: box,
    async offer(b, levers) {
      last = b;
      box.hidden = levers.length === 0;
      segs.replaceChildren(...levers.map(tab));
      if (levers.length) await run(b, lever && levers.includes(lever) ? lever : levers[0]);
    },
  };
}
