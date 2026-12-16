// An experiment as plate lanes (lib/work/lanes.ts), drawn in SVG: a plate where each line starts,
// the class icon of every step, and storage or the trash where each line ends. Geometry goes in as
// attributes and every colour is a class (lanes.css, icons.css). It is drawn at its own size and
// shrinks to the room it is given, never past it.
import { ICON_BOX } from "../../../lib/icons.js";
import type { ClassId } from "../../../lib/labsheet/classes.js";
import type { ListExperiment } from "../../../lib/work/explist.js";
import { MINI, layoutLanes, shortName, type LaneDrawing, type LaneMetrics } from "../../../lib/work/lanes.js";
import { svgEl } from "../work/svg.js";
import { ICON_TONE, iconPaths } from "./classicon.js";

/** An SBS plate from above: its footprint (127.76 × 85.48 mm) with three rows of four wells. */
function plate(x: number, y: number, w: number): SVGGElement {
  const h = (w * 85.48) / 127.76, g = svgEl("g", {}, "lane-plate");
  g.append(svgEl("rect", { x: x - w / 2, y: y - h / 2, width: w, height: h, rx: w / 10 }, "lane-plate-body"));
  for (let i = 0; i < 4; i++) {
    for (let j = 0; j < 3; j++) g.append(svgEl("circle", { cx: x - w / 2 + w * (0.22 + i * 0.19), cy: y - h / 2 + h * (0.27 + j * 0.23), r: w / 14 }, "lane-well"));
  }
  return g;
}

/** A class icon centred on (x, y), `size` across, on a patch of ground so the line stops at it. */
function icon(id: ClassId, x: number, y: number, size: number, title: string): SVGGElement {
  const g = svgEl("g", {}, "lane-stop");
  g.append(svgEl("rect", { x: x - size / 2 - 1, y: y - size / 2 - 1, width: size + 2, height: size + 2 }, "lane-ground"));
  const art = svgEl("g", { transform: `translate(${x - size / 2} ${y - size / 2}) scale(${size / ICON_BOX})` }, `class-icon-art ${ICON_TONE[id]}`);
  art.append(...iconPaths(id));
  const t = svgEl("title", {});
  t.textContent = title;
  g.append(art, t);
  return g;
}

function text(x: number, y: number, words: string, cls: string): SVGTextElement {
  const t = svgEl("text", { x, y, "text-anchor": cls === "lane-n" ? "end" : "middle" }, cls);
  t.textContent = words;
  return t;
}

/** Each step's name above it and its minutes below; ×n before a line of several plates. */
function labels(d: LaneDrawing): SVGTextElement[] {
  const steps = d.nodes.flatMap((n) => [text(n.x, n.y - 16, shortName(n.name), "lane-name"), ...(n.minutes ? [text(n.x, n.y + 24, `${n.minutes} min`, "lane-min")] : [])]);
  const counts = d.lanes.filter((l) => l.plates.length > 1).map((l) => text(d.startX - 16, l.y + 4, `×${l.plates.length}`, "lane-n"));
  return [...steps, ...counts];
}

/** The drawing, decorative where the experiment is named beside it. */
export function lanesSvg(e: ListExperiment, m: LaneMetrics = MINI): SVGSVGElement {
  const d = layoutLanes(e, m), size = Math.min(m.row - 2, 20);
  const svg = svgEl("svg", { viewBox: `0 0 ${d.w} ${d.h}`, width: d.w, height: d.h, "aria-hidden": "true" }, "lanes");
  svg.append(...d.paths.map((p) => svgEl("path", { d: p }, "lane-line")));
  for (const l of d.lanes) svg.append(plate(d.startX, l.y, size), icon(l.trash ? "tr" : "ss", d.endX, l.y, size, l.trash ? "Trash" : "Storage"));
  for (const n of d.nodes) svg.append(icon(n.tone as ClassId, n.x, n.y, size, n.type ? `${n.name}: ${n.type}` : n.name));
  if (m.labels) svg.append(...labels(d));
  return svg;
}
