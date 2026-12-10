// Live sim readout: the three headline metrics plus run status, as a horizontal
// strip across the nav. It was a nine-row vertical stack in the 280px tracker
// sidebar, which pushed the tracked experiment's flow diagram below the fold —
// while 1400px of nav sat empty. Global run state is chrome, not sidebar
// content. Values come straight from results/liveStats; this module only
// formats (no metric math).
import type { Fleet, Results } from "../../lib/types.js";
import { metricRows } from "./metrics.js";

export interface Live {
  done: number; rerouted: number; avg: number; arrived: number;
  total: number; time: number; simSpan: number; speed: number;
}

export function mountReadout(host: HTMLElement): HTMLElement {
  const el = document.createElement("div");
  el.className = "readout";
  el.id = "readout";
  host.appendChild(el);
  return el;
}

function pct(num: number, den: number): string {
  return den === 0 ? "0.0%" : ((100 * num) / den).toFixed(1) + "%";
}

// No `speed` cell: the nav's speed slider prints the same number three cells
// away, and two live copies of one value is how a status bar stops being read.
function statusLines(l: Live): string[][] {
  return [
    ["sim time", `${l.time.toFixed(0)} / ${l.simSpan.toFixed(0)} min`],
    ["progress", `${l.done} / ${l.arrived} / ${l.total}`],
    ["rerouted", `${l.rerouted} (${pct(l.rerouted, l.done)})`],
    ["avg time", `${l.avg.toFixed(1)} min`],
  ];
}

function cellHtml([label, value]: string[], band = ""): string {
  const cls = band ? ` readout-${band}` : "";
  return `<div class="stat"><span class="cell-label">${label}</span><span class="readout-val${cls}">${value}</span></div>`;
}

// Behavior 1: "even if I am viewing from the web I should see more containers
// deployed" — so the fleet's own count is rendered, not the lab's instrument total.
// Absent for a local run, and then the strip is exactly what it always was.
//
// TWO sources, because a cloud run has two shapes and only one of them counts containers
// (S-163). A run that BROUGHT THE FLEET UP carries a `Fleet` and can report both cells. A run
// that ADOPTED a fleet already listening carries none — `queue::run` is handed a queue and
// deliberately never counts what is behind it — so its count comes from what the Deploy tab
// last measured. `startup_secs` is NOT filled in for that case: nobody timed a bring-up this
// run did not do, and 0.0 s would read as an instant fleet.
function fleetLines(f?: Fleet, containers?: number | null): string[][] {
  if (f)
    return [
      ["containers", String(f.containers_up)],
      ["startup", `${f.startup_secs.toFixed(1)} s real`],
    ];
  return containers == null ? [] : [["containers", String(containers)]];
}

/** `progress` is the live cloud counts (S-164), pre-formatted by the poller and appended to the
 * fleet block: it belongs beside `containers` because both describe the fleet, not the lab. */
export function updateReadout(
  el: HTMLElement,
  results: Results,
  l: Live,
  fleet?: Fleet,
  containers?: number | null,
  progress: string[][] = [],
): void {
  const metrics = metricRows(results).map((r) => cellHtml([r.label, r.value], r.band)).join("");
  const status = statusLines(l).map((r) => cellHtml(r)).join("");
  const dv = `<span class="stat-divide"></span>`;
  const lines = [...fleetLines(fleet, containers), ...progress];
  const fl = lines.length ? dv + lines.map((r) => cellHtml(r)).join("") : "";
  el.innerHTML = `${metrics}${dv}${status}${fl}`;
}

/** Wipe the strip. With no run on screen every cell describes one that is no longer being
 * shown, and a Cloud page reading a local run's 76.9% is a false claim (S-144). */
export function clearReadout(): void {
  const el = document.getElementById("readout");
  if (el) el.innerHTML = "";
}
