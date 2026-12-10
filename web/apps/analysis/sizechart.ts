// One curve of a question of size (lib/analysis/sizecurve.ts): lines, a crosshair that snaps to the
// nearest point, and "your lab" where the point is the lab on hand. Pointing moves the crosshair,
// pressing keeps it there; the slider in sizeview.ts does the same from the keyboard.
import { CHART } from "../../lib/analysis/sweep.js";
import { nearest, polyline, xOf, xTicks, yOf, yTicks, type Curve, type Scale } from "../../lib/analysis/sizecurve.js";
import type { Figures } from "../../lib/analysis/sizing.js";
import { count } from "../../lib/week/sentences.js";
import { el } from "../render/editor/dom.js";
import { svgEl } from "../render/work/svg.js";

export interface Plot {
  figures: readonly Figures[];
  xs: readonly number[];
  axis: string;
  /** The lab on hand's point, or -1. */
  you: number;
}

export interface Pointing {
  over(i: number | null): void;
  pick(i: number): void;
}

export interface SizeChart {
  el: HTMLElement;
  cursor(i: number | null): void;
}

function text(x: number, y: number, anchor: string, said: string, cls = "chart-label"): SVGElement {
  const t = svgEl("text", { x, y, "text-anchor": anchor }, cls);
  t.textContent = said;
  return t;
}

function axes(svg: SVGSVGElement, p: Plot, scale: Scale, unit: string): void {
  for (const v of yTicks(scale)) {
    const y = yOf(v, scale);
    svg.append(svgEl("line", { x1: CHART.left, x2: CHART.right, y1: y, y2: y }, v === scale.lo ? "chart-axis" : "chart-grid"));
    svg.append(text(CHART.left - 8, y + 4, "end", `${v < 1 ? v : count(v)}${unit}`));
  }
  for (const x of xTicks(p.xs)) svg.append(text(xOf(x, p.xs), CHART.labels - 4, "middle", count(x)));
}

function yours(svg: SVGSVGElement, p: Plot): void {
  if (p.you < 0) return;
  const x = xOf(p.xs[p.you], p.xs);
  svg.append(svgEl("line", { x1: x, x2: x, y1: CHART.top, y2: CHART.bottom }, "chart-you"), text(x, CHART.top - 6, "middle", "your lab", "chart-you-label"));
}

function legend(curve: Curve): HTMLElement {
  const box = el("div", "sweep-legend");
  for (const s of curve.series) {
    const item = el("span", "legend-item");
    item.append(el("span", s.swatch), document.createTextNode(s.name));
    box.append(item);
  }
  return box;
}

function follow(svg: SVGSVGElement, p: Plot, on: Pointing): void {
  const at = (e: MouseEvent): number => {
    const r = svg.getBoundingClientRect();
    return nearest(((e.clientX - r.left) / (r.width || 1)) * CHART.width, p.xs);
  };
  svg.addEventListener("pointermove", (e) => on.over(at(e)));
  svg.addEventListener("pointerleave", () => on.over(null));
  svg.addEventListener("click", (e) => on.pick(at(e)));
}

function drawCursor(g: SVGGElement, curve: Curve, p: Plot, scale: Scale, i: number | null): void {
  g.replaceChildren();
  if (i === null || !p.figures[i]) return;
  const x = xOf(p.xs[i], p.xs);
  g.append(svgEl("line", { x1: x, x2: x, y1: CHART.top, y2: CHART.bottom }, "chart-cursor"));
  g.append(...curve.series.map((s) => svgEl("circle", { cx: x, cy: yOf(s.of(p.figures[i]), scale), r: 4.5 }, "chart-cursor-dot")));
}

export function sizeChart(curve: Curve, p: Plot, on: Pointing): SizeChart {
  const box = el("section", "size-chart");
  const svg = svgEl("svg", { viewBox: `0 0 ${CHART.width} ${CHART.height}`, role: "img", "aria-label": `${curve.title} against ${p.axis.toLowerCase()}` }, "sweep-chart");
  const g = svgEl("g", {});
  const scale = curve.scale(p.figures);
  if (p.figures.length) {
    axes(svg, p, scale, curve.unit);
    yours(svg, p);
    svg.append(...curve.series.map((s) => svgEl("polyline", { points: polyline(s, p.figures, p.xs, scale), fill: "none" }, s.line)), g);
    follow(svg, p, on);
  }
  box.append(el("h2", "size-chart-title", curve.title), legend(curve), svg, el("span", "sweep-axis", p.axis));
  return { el: box, cursor: (i) => drawCursor(g, curve, p, scale, i) };
}
