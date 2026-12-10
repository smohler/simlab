// "How many, and when": the run on screen's arrivals per hour, redrawn whenever a run lands.
// The run's own week, not a second draw: what the sheet shows is what the lab just served.
// A week that runs longer (a file can) is drawn to its last arrival.
import { DAY, hourlyCounts, histogram, histogramLabel } from "../../../lib/work/arrivals.js";
import { num } from "../../../lib/settings/store.js";
import type { SimOutput } from "../../../lib/types.js";
import { onRunApplied } from "../state.js";
import { svgEl } from "./svg.js";

const HEIGHT = 64;

function draw(host: SVGSVGElement, note: HTMLElement, data: SimOutput): void {
  // `requested` is when an experiment was submitted; `arrival` is when storage let it in.
  const arrivals = data.results.experiments.map((e) => e.requested);
  const span = Math.max(num("sim_duration"), ...arrivals);
  const counts = hourlyCounts(arrivals, span);
  const h = histogram(counts, HEIGHT);
  note.textContent = `Day 1 to ${Math.ceil(span / DAY)}`;
  host.setAttribute("viewBox", `0 0 ${Math.max(1, h.width)} ${HEIGHT}`);
  host.setAttribute("aria-label", histogramLabel(counts));
  host.replaceChildren(...h.bars.map((b) => svgEl("rect", { x: b.x, y: b.y, width: b.w, height: b.h }, "arr-bar")));
}

/** The histogram and its caption. */
export function mountHistogram(): HTMLElement {
  const box = document.createElement("div");
  box.className = "arr-box";
  const chart = svgEl("svg", { preserveAspectRatio: "none", role: "img" }, "arr-chart");
  chart.setAttribute("aria-label", "Arrivals per hour: no run yet");
  const note = document.createElement("span");
  note.className = "work-note";
  box.append(chart, note);
  onRunApplied((data) => draw(chart, note, data));
  return box;
}
