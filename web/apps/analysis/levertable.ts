// "Change one thing": each lever's row — what changes, the change in utilization as a bar that
// diverges from zero (left, amber, for a fall; right, blue, for a rise) beside its value, and
// the change in balance. The rows themselves are computed in lib/analysis/leverrows.ts.
import { delta, type LeverRow } from "../../lib/analysis/leverrows.js";
import { el } from "../render/editor/dom.js";
import { svgEl } from "../render/work/svg.js";

/** Zero sits mid-box; each direction owns 100 units of the 200-wide box. */
function bar(r: LeverRow): SVGSVGElement {
  const svg = svgEl("svg", { viewBox: "0 0 200 10", preserveAspectRatio: "none", "aria-hidden": "true" }, "lever-bar");
  svg.append(svgEl("rect", { x: 0, y: 0, width: 200, height: 10 }, "bar-track"));
  if (r.neg) svg.append(svgEl("rect", { x: 100 - r.neg, y: 0, width: r.neg, height: 10 }, "bar-fall"));
  if (r.pos) svg.append(svgEl("rect", { x: 100, y: 0, width: r.pos, height: 10 }, "bar-rise"));
  svg.append(svgEl("line", { x1: 100, x2: 100, y1: 0, y2: 10 }, "bar-zero"));
  return svg;
}

function row(r: LeverRow): HTMLElement {
  const box = el("div", r.strong ? "lever-row strong" : "lever-row");
  const what = el("span", "lever-what");
  what.append(el("span", "lever-name", r.name), el("span", "lever-change", r.change));
  const util = el("span", "lever-util");
  util.append(bar(r), el("span", "lever-num", delta(r.du)));
  box.append(what, util, el("span", "lever-num", delta(r.ds)));
  return box;
}

/** The table's header and its rows, into `host`. */
export function paintLeverTable(host: HTMLElement, rows: readonly LeverRow[]): void {
  const head = el("div", "lever-head");
  head.append(el("span", "", "Change one thing"), el("span", "", "Utilization"), el("span", "lever-right", "Balance"));
  host.replaceChildren(head, ...rows.map(row));
}
