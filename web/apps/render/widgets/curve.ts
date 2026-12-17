// A Start answer's curve (startplan.ts, startanswer.ts): one figure against a count, as the engine
// measured it point by point, the points to pick from by click or arrow keys, a few of them named
// ("1 of each", "you"), and a what-if's own curve dashed over it. Only the drawing: the figures and
// the names come from lib/week/answer.ts.
import { niceWidth } from "../../../lib/week/answer.js";
import { svgEl } from "../work/svg.js";

export interface Series {
  xs: readonly number[];
  ys: readonly number[];
}

export interface CurveSpec {
  /** What it shows, said to a screen reader. */
  label: string;
  x: string;
  y: string;
  now: Series;
  /** A what-if's curve, dashed. */
  then?: Series | null;
  /** A part of `now` drawn under it, named at its end: what of the figure nothing on the x lowers. */
  floor?: Series | null;
  floorName?: string;
  /** Index into `now`; null when none is picked (nor can be). */
  picked?: number | null;
  /** Names drawn over these points of `now`. */
  marks?: ReadonlyMap<number, string>;
  pick?: (i: number) => void;
  /** The point read out as it is picked ("12 instruments, 8.0 h"). */
  says?: (i: number) => string;
  size?: [number, number];
}

const PAD = { left: 52, right: 16, top: 26, bottom: 40 };

interface Frame {
  x: (v: number) => number;
  y: (v: number) => number;
  w: number;
  h: number;
  top: number;
}

function frame(s: CurveSpec): Frame {
  const [w, h] = s.size ?? [960, 300];
  const xs = [...s.now.xs, ...(s.then?.xs ?? [])], ys = [...s.now.ys, ...(s.then?.ys ?? [])].filter(Number.isFinite);
  const [lo, hi] = [Math.min(...xs), Math.max(...xs)];
  const step = niceWidth(Math.max(...ys, 0) * 1.05, 4), top = step * Math.max(1, Math.ceil((Math.max(...ys, 0) * 1.05) / step));
  const x = (v: number): number => PAD.left + (hi > lo ? ((v - lo) / (hi - lo)) * (w - PAD.left - PAD.right) : (w - PAD.left - PAD.right) / 2);
  const y = (v: number): number => h - PAD.bottom - (v / top) * (h - PAD.top - PAD.bottom);
  return { x, y, w, h, top };
}

const text = (attrs: Record<string, string | number>, said: string, cls = "answer-axis"): SVGElement => Object.assign(svgEl("text", attrs, cls), { textContent: said });

/** The axes, a few values along each, and what each measures. */
function axes(svg: SVGSVGElement, f: Frame, s: CurveSpec): void {
  const [x0, y0] = [PAD.left, f.h - PAD.bottom];
  svg.append(svgEl("line", { x1: x0, y1: y0, x2: f.w - PAD.right, y2: y0 }, "answer-rule"), svgEl("line", { x1: x0, y1: PAD.top, x2: x0, y2: y0 }, "answer-rule"));
  const every = Math.max(1, Math.ceil(s.now.xs.length / 8));
  s.now.xs.forEach((v, i) => i % every === 0 && svg.append(text({ x: f.x(v), y: y0 + 16, "text-anchor": "middle" }, String(v))));
  [0, f.top / 2, f.top].forEach((v) => svg.append(text({ x: x0 - 8, y: f.y(v) + 4, "text-anchor": "end" }, Number(v.toFixed(1)).toString())));
  svg.append(text({ x: (x0 + f.w - PAD.right) / 2, y: f.h - 6, "text-anchor": "middle" }, s.x, "answer-name"));
  svg.append(text({ x: 14, y: (PAD.top + y0) / 2, "text-anchor": "middle", transform: `rotate(-90 14 ${(PAD.top + y0) / 2})` }, s.y, "answer-name"));
}

const path = (f: Frame, s: Series): string => s.xs.map((v, i) => `${f.x(v)},${f.y(s.ys[i])}`).filter((_, i) => Number.isFinite(s.ys[i])).join(" ");

/** The points of `now` to pick, the picked one larger. Drawn as dots while they stand apart; past
 * that only the picked and named ones are, the rest picked on the line itself. */
function points(svg: SVGSVGElement, f: Frame, s: CurveSpec): void {
  const gap = (f.w - PAD.left - PAD.right) / Math.max(1, s.now.xs.length), apart = gap >= 24;
  s.now.xs.forEach((v, i) => {
    if (!Number.isFinite(s.now.ys[i])) return;
    const [on, cx, cy] = [i === s.picked, f.x(v), f.y(s.now.ys[i])], g = svgEl("g", {}, "answer-pt-hit");
    g.append(svgEl("circle", { cx, cy, r: Math.max(4, Math.min(12, gap / 2)) }, "answer-pt-area"));
    if (on || apart || s.marks?.has(i)) g.append(svgEl("circle", { cx, cy, r: on ? 7 : 4 }, on ? "answer-pt answer-pt-on" : "answer-pt"));
    if (s.pick) g.addEventListener("click", () => s.pick!(i));
    svg.append(g);
  });
}

/** The names, the picked point's first; one that would crowd a name already drawn is left out. */
function names(svg: SVGSVGElement, f: Frame, s: CurveSpec): void {
  const drawn: number[] = [];
  const order = [...(s.marks ?? new Map<number, string>())].sort(([a], [b]) => Number(b === s.picked) - Number(a === s.picked));
  for (const [i, name] of order) {
    const x = f.x(s.now.xs[i]);
    if (!Number.isFinite(s.now.ys[i]) || drawn.some((d) => Math.abs(d - x) < 90)) continue;
    drawn.push(x);
    // A name at either end reads inwards, so it is never cut off by the edge.
    const anchor = x > f.w - PAD.right - 70 ? "end" : x < PAD.left + 40 ? "start" : "middle";
    svg.append(text({ x, y: f.y(s.now.ys[i]) - 14, "text-anchor": anchor }, name, "answer-name"));
  }
}

/** The floor's line, and its name as a key in the plot's top right corner, which a falling curve
 * leaves empty: a swatch of the line, then the name. */
function floor(svg: SVGSVGElement, f: Frame, s: Series, name = ""): void {
  svg.append(svgEl("polyline", { points: path(f, s) }, "answer-floor"));
  if (!name) return;
  const [x, y] = [f.w - PAD.right, PAD.top];
  const said = text({ x, y: y + 4, "text-anchor": "end" }, name, "answer-name");
  const width = name.length * 6.5;
  svg.append(svgEl("line", { x1: x - width - 30, y1: y, x2: x - width - 8, y2: y }, "answer-floor"), said);
}

/** Left and right pick the point before and after, as a slider does. */
function keys(svg: SVGSVGElement, s: CurveSpec): void {
  if (!s.pick || !s.now.xs.length) return;
  const at = s.picked ?? 0;
  Object.entries({ tabindex: "0", role: "slider", "aria-valuemin": "0", "aria-valuemax": String(s.now.xs.length - 1), "aria-valuenow": String(at), "aria-valuetext": s.says?.(at) ?? "" }).forEach(([k, v]) => svg.setAttribute(k, v));
  svg.addEventListener("keydown", (e) => {
    const step = e.key === "ArrowRight" || e.key === "ArrowUp" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowDown" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    s.pick!(Math.min(s.now.xs.length - 1, Math.max(0, at + step)));
  });
}

export function curveChart(s: CurveSpec): SVGSVGElement {
  const f = frame(s);
  const svg = svgEl("svg", { viewBox: `0 0 ${f.w} ${f.h}`, "aria-label": s.label }, "answer-curve");
  if (!s.pick) svg.setAttribute("role", "img");
  axes(svg, f, s);
  if (s.floor?.xs.length) floor(svg, f, s.floor, s.floorName);
  if (s.then?.xs.length) svg.append(svgEl("polyline", { points: path(f, s.then) }, "answer-then"));
  svg.append(svgEl("polyline", { points: path(f, s.now) }, "answer-line"));
  points(svg, f, s);
  names(svg, f, s);
  keys(svg, s);
  return svg;
}
